//! Form's windows: «Numeración y sección» (a Lienzo's section: how its Lienzos are numbered and
//! its marker), «Insertar Lienzos» (how many, where, with which master) and «Buscar y cambiar»
//! (text or GREP, whole words, in the document or one story; found one by one, changed one by
//! one or all at once, with a paragraph or character style for what's changed).

use crate::app::App;
use crate::dialogs_ui::{primary, secondary};
use crate::formpages::{PageNumStyle, Section};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText};

pub enum FormDialog {
    /// `page`'s section: `on` starts one there (always on the first Lienzo); `auto` goes on from
    /// the Lienzo before instead of starting at `start`.
    Section { page: usize, on: bool, auto: bool, start: u32, sec: Section },
    /// `count` new Lienzos `place`d (0 after, 1 before Lienzo `page`, 2 at the start, 3 at the
    /// end), with `master`.
    Insert { count: usize, place: u8, page: usize, master: Option<usize> },
    Find(Box<FindState>),
}

impl FormDialog {
    pub fn title(&self) -> String {
        match self {
            FormDialog::Section { .. } => "Numeración y sección".into(),
            FormDialog::Insert { .. } => "Insertar Lienzos".into(),
            FormDialog::Find(_) => "Buscar y cambiar".into(),
        }
    }
}

/// What «Buscar y cambiar» looks for and how.
#[derive(Clone, Debug, Default)]
pub struct FindState {
    pub find: String,
    pub change: String,
    pub case: bool,
    pub word: bool,
    pub grep: bool,
    /// 0 the whole document, 1 the story being written in (or the chosen frame's).
    pub scope: u8,
    /// Given to what's changed (None: left as it is).
    pub para_style: Option<String>,
    pub char_style: Option<String>,
    /// The match chosen now: story, paragraph, first character, length (characters).
    pub found: Option<(u64, usize, usize, usize)>,
    /// What the last search or change said.
    pub status: String,
}

/// Ready-made GREP patterns: name, what to find, what to change it to.
pub const PATTERNS: [(&str, &str, &str); 8] = [
    ("Espacios dobles", " {2,}", " "),
    ("Espacio antes de puntuación", r" +([.,;:!?»)])", "$1"),
    ("Espacios al final del párrafo", r"[ \t]+$", ""),
    ("Comillas rectas a angulares", "\"([^\"]*)\"", "«$1»"),
    ("Guion entre cifras a semirraya", r"(\d)-(\d)", "$1–$2"),
    ("Números", r"\d+([.,]\d+)?", ""),
    ("Correos electrónicos", r"[\w.+-]+@[\w-]+\.[\w.-]+", ""),
    ("Direcciones web", r"https?://\S+", ""),
];

/// The pattern the window searches with: the text as it is (or a GREP pattern), as a whole word
/// when asked, with or without telling capitals apart. None when there's nothing (or a pattern
/// that isn't valid).
pub fn find_regex(st: &FindState) -> Option<regex::Regex> {
    if st.find.is_empty() {
        return None;
    }
    let core = if st.grep { st.find.clone() } else { regex::escape(&st.find) };
    let core = if st.word { format!(r"\b(?:{core})\b") } else { core };
    let pat = if st.case { core } else { format!("(?i){core}") };
    regex::RegexBuilder::new(&pat).multi_line(true).size_limit(1 << 20).build().ok()
}

/// The stories in reading order: by the Lienzo of their first frame (Lienzos before masters),
/// then down and across it.
pub fn story_order(doc: &Document) -> Vec<u64> {
    let mut v: Vec<((bool, usize, i64, i64), u64)> = doc
        .stories
        .iter()
        .map(|s| {
            let key = s
                .frames
                .first()
                .and_then(|f| doc.find(*f).map(|p| (p, doc.get(*f).and_then(|n| n.page_bounds()))))
                .map(|(p, b)| (p.master, p.page, b.map(|b| b.y0.round() as i64).unwrap_or(0), b.map(|b| b.x0.round() as i64).unwrap_or(0)))
                .unwrap_or((true, usize::MAX, 0, 0));
            (key, s.id)
        })
        .collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Every match in `stories`, in order: story, paragraph, first character, length (characters).
pub fn all_matches(doc: &Document, re: &regex::Regex, stories: &[u64]) -> Vec<(u64, usize, usize, usize)> {
    let mut out = vec![];
    for sid in stories {
        let Some(s) = doc.story(*sid) else { continue };
        for (pi, p) in s.paras.iter().enumerate() {
            for m in re.find_iter(&p.text) {
                if m.as_str().is_empty() {
                    continue;
                }
                let ci = p.text[..m.start()].chars().count();
                out.push((*sid, pi, ci, m.as_str().chars().count()));
            }
        }
    }
    out
}

/// What a match is changed to: the text asked for, its groups ($1…) filled in with GREP.
fn replacement(st: &FindState, re: &regex::Regex, matched: &str) -> String {
    if !st.grep {
        return st.change.clone();
    }
    match re.captures(matched) {
        Some(caps) => {
            let mut out = String::new();
            caps.expand(&st.change, &mut out);
            out
        }
        None => st.change.clone(),
    }
}

/// Changes the match `(sid, pi, ci, len)` in `doc` as `st` asks (its text, then the styles
/// chosen); the changed text's length, or None when the text there no longer matches.
pub fn change_one(doc: &mut Document, st: &FindState, re: &regex::Regex, at: (u64, usize, usize, usize)) -> Option<usize> {
    let (sid, pi, ci, len) = at;
    let para_style = st.para_style.as_ref().and_then(|n| doc.para_style(n).cloned());
    let char_style = st.char_style.as_ref().and_then(|n| doc.char_style(n));
    let p = doc.story_mut(sid)?.paras.get_mut(pi)?;
    let chars: Vec<char> = p.text.chars().collect();
    if ci + len > chars.len() {
        return None;
    }
    let matched: String = chars[ci..ci + len].iter().collect();
    // Still what was found (the text may have changed since).
    if !re.find(&matched).is_some_and(|m| m.start() == 0 && m.end() == matched.len()) {
        return None;
    }
    // Only a style asked for and nothing to change to: the text stays as it is.
    let keep_text = st.change.is_empty() && (para_style.is_some() || char_style.is_some());
    let new_len = if keep_text {
        len
    } else {
        let with = replacement(st, re, &matched);
        let f = p.fmt_at(ci).clone();
        p.delete(ci, ci + len);
        if !with.is_empty() {
            p.insert(ci, &with, f);
        }
        with.chars().count()
    };
    if let Some(ps) = &para_style {
        p.style = ps.name.clone();
        p.fmt = ps.para.clone();
        for r in &mut p.runs {
            r.fmt = ps.char.clone();
        }
        p.normalize();
    }
    if let Some(cs) = &char_style {
        if new_len > 0 {
            p.format_range(ci, ci + new_len, &|f| cs.apply(f));
        }
    }
    Some(new_len)
}

impl App {
    /// «Numeración y sección» of Lienzo `pi`.
    pub(crate) fn open_section_dialog(&mut self, pi: usize) {
        let Some(t) = self.tab() else { return };
        if t.doc.pages.is_empty() {
            return;
        }
        let pi = pi.min(t.doc.pages.len() - 1);
        let own = t.doc.pages[pi].section.clone();
        let first = pi == 0;
        let shown = crate::formpages::number_value(&t.doc, pi);
        let inherited = crate::formpages::section_of(&t.doc, pi);
        let sec = own.clone().unwrap_or(if first { inherited } else { Section { start: None, style: inherited.style, ..Default::default() } });
        let auto = !first && sec.start.is_none();
        let start = sec.start.unwrap_or(if first { shown } else { 1 });
        self.dialog = Some(crate::dialogs::Dialog::Form(Box::new(FormDialog::Section { page: pi, on: first || own.is_some(), auto, start, sec })));
    }

    /// «Insertar Lienzos», after the Lienzo in view, with its master.
    pub(crate) fn open_insert_dialog(&mut self) {
        let Some(t) = self.tab() else { return };
        let page = t.page.min(t.doc.pages.len().saturating_sub(1));
        let master = if t.masters_view { None } else { t.doc.pages.get(page).and_then(|p| p.master) };
        self.dialog = Some(crate::dialogs::Dialog::Form(Box::new(FormDialog::Insert { count: 1, place: 0, page, master })));
    }

    /// «Buscar y cambiar», with the text chosen in the story (when it's short) to look for.
    pub(crate) fn open_find_dialog(&mut self) {
        let mut st = FindState::default();
        if let Some(t) = self.tab() {
            if let Some(te) = t.text.as_ref().filter(|te| te.has_sel() && te.caret.0 == te.anchor.0) {
                let (a, b) = te.range();
                if let Some(p) = t.doc.story(te.story).and_then(|s| s.paras.get(a.0)) {
                    let s: String = p.text.chars().skip(a.1).take(b.1 - a.1).collect();
                    if s.chars().count() <= 80 {
                        st.find = s;
                    }
                }
            }
        }
        self.dialog = Some(crate::dialogs::Dialog::Form(Box::new(FormDialog::Find(Box::new(st)))));
    }

    /// Form's windows; true when the window should close.
    pub(crate) fn form_dialog(&mut self, ui: &mut egui::Ui, d: &mut FormDialog, escape: bool) -> bool {
        match d {
            FormDialog::Section { page, on, auto, start, sec } => self.section_window(ui, *page, on, auto, start, sec, escape),
            FormDialog::Insert { count, place, page, master } => self.insert_window(ui, count, place, page, master, escape),
            FormDialog::Find(st) => self.find_window(ui, st, escape),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn section_window(&mut self, ui: &mut egui::Ui, page: usize, on: &mut bool, auto: &mut bool, start: &mut u32, sec: &mut Section, escape: bool) -> bool {
        let pal = self.pal;
        let mut close = escape;
        let first = page == 0;
        let (label, before) = match self.tab() {
            Some(t) => (crate::formpages::label(&t.doc, page), if page > 0 { crate::formpages::number_value(&t.doc, page - 1) } else { 0 }),
            None => return true,
        };
        ui.set_width(420.0);
        ui.label(RichText::new(format!("Lienzo {label}")).size(12.0).color(pal.muted));
        ui.add_space(4.0);
        ui.add_enabled_ui(!first, |ui| {
            crate::theme::checkbox(ui, on, "Iniciar sección").tip(if first { "El primer Lienzo siempre empieza una sección" } else { "Desde este Lienzo, los siguientes se numeran como esta sección dice" });
        });
        ui.add_space(6.0);
        ui.add_enabled_ui(*on || first, |ui| {
            egui::Grid::new("form-section").num_columns(2).spacing([10.0, 7.0]).show(ui, |ui| {
                ui.label("Numeración");
                ui.vertical(|ui| {
                    ui.add_enabled_ui(!first, |ui| {
                        ui.radio_value(auto, true, "Automática").tip("Sigue la numeración del Lienzo anterior");
                    });
                    ui.horizontal(|ui| {
                        ui.radio_value(auto, false, "Empezar en");
                        ui.add_enabled_ui(!*auto || first, |ui| {
                            crate::theme::num_field!(ui, start, 1..=9999, ui.add(crate::units::Num::new(start).range(1..=9999)));
                        });
                    });
                });
                ui.end_row();
                ui.label("Estilo");
                crate::theme::combo("form-section-style").width(180.0).selected_text(sec.style.name()).show_ui(ui, |ui| {
                    for s in PageNumStyle::ALL {
                        ui.selectable_value(&mut sec.style, s, s.name());
                    }
                });
                ui.end_row();
                ui.label("Prefijo").tip("Delante de cada número en el panel Lienzos: «A-», «Anexo »");
                ui.add(egui::TextEdit::singleline(&mut sec.prefix).desired_width(180.0).char_limit(12));
                ui.end_row();
                ui.label("");
                crate::theme::checkbox(ui, &mut sec.prefix_in_numbers, "Incluir el prefijo al numerar").tip("El campo «Número de Lienzo», los índices y la tabla de contenido lo muestran también");
                ui.end_row();
                ui.label("Marcador").tip("Lo que muestra el campo Texto ▸ Insertar ▸ Campos ▸ Marcador de sección en los Lienzos de esta sección: el título de un capítulo en la cabecera");
                ui.add(egui::TextEdit::singleline(&mut sec.marker).desired_width(260.0));
                ui.end_row();
            });
        });
        // How the section's first Lienzos will read.
        let n0 = if *auto && !first { before.saturating_add(1) } else { *start };
        let shown: Vec<String> = (0..3).map(|k| format!("{}{}", sec.prefix, sec.style.format(n0 + k))).collect();
        ui.add_space(6.0);
        ui.label(RichText::new(format!("Vista previa: {}…", shown.join(", "))).size(12.0).color(pal.muted));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if secondary(ui, "Cancelar") {
                close = true;
            }
            if primary(ui, &pal, "Aplicar") {
                let new = (*on || first).then(|| Section { start: if *auto && !first { None } else { Some(*start) }, ..sec.clone() });
                let st = *start;
                self.edit("Numeración y sección", |t| {
                    if let Some(p) = t.doc.pages.get_mut(page) {
                        p.section = new;
                    }
                    // The document's own start follows the first section (older files read it).
                    if first {
                        t.doc.start_number = st;
                    }
                    t.need_fit = true;
                });
                close = true;
            }
        });
        close
    }

    fn insert_window(&mut self, ui: &mut egui::Ui, count: &mut usize, place: &mut u8, page: &mut usize, master: &mut Option<usize>, escape: bool) -> bool {
        let pal = self.pal;
        let mut close = escape;
        let Some(t) = self.tab() else { return true };
        let labels = crate::formpages::all_labels(&t.doc);
        let masters: Vec<String> = t.doc.masters.iter().map(|m| m.name.clone()).collect();
        let n = labels.len();
        *page = (*page).min(n.saturating_sub(1));
        egui::Grid::new("form-insert").num_columns(2).spacing([10.0, 7.0]).show(ui, |ui| {
            ui.label("Lienzos");
            crate::theme::num_field!(ui, count, 1..=500, ui.add(crate::units::Num::new(count).range(1..=500)));
            ui.end_row();
            ui.label("Insertar");
            ui.horizontal(|ui| {
                let names = ["Después del Lienzo", "Antes del Lienzo", "Al principio del documento", "Al final del documento"];
                crate::theme::combo("form-insert-place").width(190.0).selected_text(names[(*place as usize).min(3)]).show_ui(ui, |ui| {
                    for (k, name) in names.iter().enumerate() {
                        ui.selectable_value(place, k as u8, *name);
                    }
                });
                ui.add_enabled_ui(*place < 2, |ui| {
                    crate::theme::combo("form-insert-page").width(90.0).selected_text(labels.get(*page).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                        for (i, l) in labels.iter().enumerate() {
                            ui.selectable_value(page, i, l);
                        }
                    });
                });
            });
            ui.end_row();
            ui.label("Maestro");
            let shown = master.and_then(|m| masters.get(m)).cloned().unwrap_or_else(|| "[Ninguno]".into());
            crate::theme::combo("form-insert-master").width(190.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(master, None, "[Ninguno]");
                for (i, m) in masters.iter().enumerate() {
                    ui.selectable_value(master, Some(i), m);
                }
            });
            ui.end_row();
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if secondary(ui, "Cancelar") {
                close = true;
            }
            if primary(ui, &pal, "Insertar") {
                let at = match *place {
                    0 => *page + 1,
                    1 => *page,
                    2 => 0,
                    _ => n,
                };
                let (c, m, like) = (*count, *master, *page);
                self.edit("Insertar Lienzos", |t| {
                    t.masters_view = false;
                    let first = crate::formpages::insert_pages(&mut t.doc, at, c, m, like);
                    t.page = first;
                    t.sel.clear();
                    t.need_fit = true;
                    t.thumbs.retain(|k, _| k.0);
                });
                close = true;
            }
        });
        close
    }

    /// The stories «Buscar y cambiar» works in: every one, or the one being written in (or the
    /// chosen frame's).
    fn find_scope(&self, scope: u8) -> Vec<u64> {
        let Some(t) = self.tab() else { return vec![] };
        if scope == 1 {
            let own = t.text.as_ref().map(|te| te.story).or_else(|| t.selected().iter().find_map(|n| if let Kind::Text(td) = &n.kind { Some(td.story) } else { None }));
            return own.into_iter().collect();
        }
        story_order(&t.doc)
    }

    /// Shows match `m`: its Lienzo, its frame chosen and its text selected.
    fn show_match(&mut self, m: (u64, usize, usize, usize)) {
        let (sid, pi, ci, len) = m;
        let Some(t) = self.tab_mut() else { return };
        let Some(s) = t.doc.story(sid) else { return };
        // The frame the text is set in (the last one when it doesn't fit).
        let frame = t
            .layouts
            .get(&sid)
            .and_then(|l| l.frames.iter().find(|f| f.lines.iter().any(|ln| ln.para == pi && ci >= ln.start && ci <= ln.end)).map(|f| f.node))
            .or_else(|| s.frames.last().copied());
        let Some(frame) = frame else { return };
        let Some(np) = t.doc.find(frame) else { return };
        if t.masters_view != np.master || t.page != np.page {
            t.masters_view = np.master;
            t.page = np.page;
            t.need_fit = true;
        }
        t.text = Some(crate::app::TextEdit { node: frame, story: sid, caret: (pi, ci + len), anchor: (pi, ci) });
        t.sel = vec![frame];
    }

    fn find_window(&mut self, ui: &mut egui::Ui, st: &mut FindState, escape: bool) -> bool {
        let pal = self.pal;
        let mut close = escape;
        let bad = st.grep && !st.find.is_empty() && find_regex(st).is_none();
        let (paras, chars): (Vec<String>, Vec<String>) = match self.tab() {
            Some(t) => (t.doc.para_styles.iter().map(|s| s.name.clone()).collect(), t.doc.char_styles.iter().map(|s| s.name.clone()).collect()),
            None => return true,
        };
        ui.set_width(540.0);
        let before = (st.find.clone(), st.case, st.word, st.grep, st.scope);
        egui::Grid::new("form-find").num_columns(2).spacing([10.0, 7.0]).show(ui, |ui| {
            ui.label("Buscar");
            ui.add(egui::TextEdit::singleline(&mut st.find).desired_width(400.0).text_color_opt(bad.then_some(pal.warn))).tip(if st.grep { "Un patrón: \\d+ cifras, \\s espacios, [A-Z]+ mayúsculas, (…) grupos" } else { "El texto tal cual" });
            ui.end_row();
            ui.label("Cambiar por");
            ui.add(egui::TextEdit::singleline(&mut st.change).desired_width(400.0)).tip(if st.grep { "$1, $2… lo que halló cada grupo; vacío con un estilo elegido: solo el estilo" } else { "El texto nuevo; vacío con un estilo elegido: solo el estilo" });
            ui.end_row();
            ui.label("");
            ui.horizontal(|ui| {
                crate::theme::checkbox(ui, &mut st.case, "Mayúsculas y minúsculas").tip("Distingue «Casa» de «casa»");
                crate::theme::checkbox(ui, &mut st.word, "Palabra completa").tip("No encuentra «mar» dentro de «marea»");
                crate::theme::checkbox(ui, &mut st.grep, "GREP").tip("Buscar con patrones");
            });
            ui.end_row();
            if st.grep {
                ui.label("Patrones");
                crate::theme::combo("form-find-patterns").width(260.0).selected_text("Elegir un patrón…").show_ui(ui, |ui| {
                    for (name, find, change) in PATTERNS {
                        if ui.selectable_label(false, name).clicked() {
                            st.find = find.to_string();
                            st.change = change.to_string();
                        }
                    }
                });
                ui.end_row();
            }
            ui.label("Ámbito");
            crate::theme::segmented(ui, &pal, &mut st.scope, &[(0u8, "Documento"), (1u8, "Historia")], 220.0);
            ui.end_row();
            ui.label("Estilo de párrafo");
            let shown = st.para_style.clone().unwrap_or_else(|| "Sin cambiar".into());
            crate::theme::combo("form-find-para").width(260.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.para_style, None, "Sin cambiar");
                for n in &paras {
                    ui.selectable_value(&mut st.para_style, Some(n.clone()), n);
                }
            });
            ui.end_row();
            ui.label("Estilo de carácter");
            let shown = st.char_style.clone().unwrap_or_else(|| "Sin cambiar".into());
            crate::theme::combo("form-find-char").width(260.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.char_style, None, "Sin cambiar");
                for n in &chars {
                    ui.selectable_value(&mut st.char_style, Some(n.clone()), n);
                }
            });
            ui.end_row();
        });
        // A new search starts again from the beginning.
        if before != (st.find.clone(), st.case, st.word, st.grep, st.scope) {
            st.found = None;
            st.status.clear();
        }
        ui.add_space(6.0);
        ui.label(RichText::new(if st.status.is_empty() { " ".to_string() } else { st.status.clone() }).size(12.0).color(pal.muted));
        ui.add_space(8.0);
        let re = find_regex(st);
        let can = re.is_some();
        let mut todo = 0u8;
        ui.horizontal(|ui| {
            if secondary(ui, "Cerrar") {
                close = true;
            }
            ui.add_space(12.0);
            if ui.add_enabled(can, egui::Button::new("Buscar").min_size(egui::vec2(86.0, 24.0))).clicked() {
                todo = 1;
            }
            if ui.add_enabled(can && st.found.is_some(), egui::Button::new("Cambiar").min_size(egui::vec2(86.0, 24.0))).clicked() {
                todo = 2;
            }
            if ui.add_enabled(can && st.found.is_some(), egui::Button::new("Cambiar y buscar").min_size(egui::vec2(86.0, 24.0))).clicked() {
                todo = 3;
            }
            if ui.add_enabled(can, egui::Button::new(RichText::new("Cambiar todo").color(egui::Color32::WHITE)).fill(pal.accent).min_size(egui::vec2(86.0, 24.0))).clicked() {
                todo = 4;
            }
        });
        if let Some(re) = re {
            match todo {
                1 => self.find_step(st, &re),
                2 | 3 => {
                    self.change_step(st, &re);
                    if todo == 3 {
                        self.find_step(st, &re);
                    }
                }
                4 => self.change_all(st, &re),
                _ => {}
            }
        }
        close
    }

    /// The next match after the one chosen (or after the caret), going round to the first.
    pub(crate) fn find_step(&mut self, st: &mut FindState, re: &regex::Regex) {
        let stories = self.find_scope(st.scope);
        if stories.is_empty() {
            st.status = "Escribe en un texto o elige uno para buscar en su historia.".into();
            return;
        }
        let Some(t) = self.tab() else { return };
        let all = all_matches(&t.doc, re, &stories);
        if all.is_empty() {
            st.found = None;
            st.status = "Sin coincidencias.".into();
            return;
        }
        let order = |sid: u64| stories.iter().position(|s| *s == sid).unwrap_or(usize::MAX);
        // From the match chosen, else from the caret of the text being written in.
        let from = st.found.map(|(s, p, c, l)| (order(s), p, c + l.max(1) - 1)).or_else(|| t.text.as_ref().map(|te| (order(te.story), te.range().0 .0, te.range().0 .1)));
        let next = match from {
            Some(f) => all.iter().position(|m| (order(m.0), m.1, m.2) > f || (st.found.is_none() && (order(m.0), m.1, m.2) == f)),
            None => Some(0),
        };
        let (k, wrapped) = match next {
            Some(k) => (k, false),
            None => (0, true),
        };
        let m = all[k];
        st.found = Some(m);
        st.status = format!("{} de {}{}", k + 1, all.len(), if wrapped { " · desde el principio" } else { "" });
        self.show_match(m);
    }

    /// The match chosen, changed (one undo step); it stays chosen as changed.
    pub(crate) fn change_step(&mut self, st: &mut FindState, re: &regex::Regex) {
        let Some(at) = st.found else { return };
        let mut done = None;
        let s2 = st.clone();
        self.edit("Cambiar", |t| {
            done = change_one(&mut t.doc, &s2, re, at);
        });
        match done {
            Some(len) => {
                st.found = Some((at.0, at.1, at.2, len));
                st.status = "Cambiado.".into();
                self.show_match((at.0, at.1, at.2, len));
            }
            None => {
                // Nothing changed: the step taken for it goes.
                if let Some(t) = self.tab_mut() {
                    t.undo();
                    t.redo.clear();
                }
                st.found = None;
                st.status = "El texto ya no coincide: busca de nuevo.".into();
            }
        }
    }

    /// Every match in the scope changed at once (one undo step).
    pub(crate) fn change_all(&mut self, st: &mut FindState, re: &regex::Regex) {
        let stories = self.find_scope(st.scope);
        if stories.is_empty() {
            st.status = "Escribe en un texto o elige uno para buscar en su historia.".into();
            return;
        }
        let Some(t) = self.tab() else { return };
        let all = all_matches(&t.doc, re, &stories);
        if all.is_empty() {
            st.status = "Sin coincidencias.".into();
            return;
        }
        let s2 = st.clone();
        let mut n = 0usize;
        self.edit("Cambiar todo", |t| {
            // From the end, so the places found before stay right.
            for m in all.iter().rev() {
                if change_one(&mut t.doc, &s2, re, *m).is_some() {
                    n += 1;
                }
            }
            t.text = None;
        });
        st.found = None;
        st.status = format!("{n} cambio{}.", if n == 1 { "" } else { "s" });
    }
}
