//! The Character and Paragraph panels (character, paragraph, OpenType typography, justification,
//! hyphenation, tabs, paragraph rules and shading, keep options), in YA! Design's look: rows of a
//! name and its field across the card, groups that fold. A change goes only where it changed, so
//! a selection of mixed sizes keeps them when its colour changes.

use crate::app::App;
use crate::model::*;
use crate::studio::small_label;
use crate::theme::{fold_section, icon_button};
use eframe::egui::{self, RichText, Vec2};
use crate::theme::Tip;

/// Languages for hyphenation and the fonts' local forms: (ISO code, name).
pub const LANGS: [(&str, &str); 9] = [("es", "Español"), ("en", "English"), ("pt", "Português"), ("fr", "Français"), ("de", "Deutsch"), ("it", "Italiano"), ("ca", "Català"), ("gl", "Galego"), ("nl", "Nederlands")];

thread_local! {
    /// While a text's own Carácter panel is drawn: it has no «Color» row (the text's colour is its
    /// fill's: the Color palette and its Relleno chip set it, also for the characters chosen or
    /// typed in). The windows of a style and the texts of a chart, a diagram or a table keep it.
    static NO_COLOR_ROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A row: a name in a narrow column, then its field across the rest of the card.
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let lw = 104.0;
    let fw = (ui.available_width() - lw - 8.0).max(60.0);
    ui.horizontal(|ui| {
        // A mode's object keeps only part of the format: what it can't keep is dimmed (unify.rs).
        if !crate::unify::takes(label) {
            ui.disable();
        }
        ui.allocate_ui_with_layout(Vec2::new(lw, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(label).size(12.0)).truncate());
        });
        ui.allocate_ui_with_layout(Vec2::new(fw, 20.0), egui::Layout::left_to_right(egui::Align::Center), add);
    });
}

fn num(ui: &mut egui::Ui, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> egui::Response {
    crate::theme::num_field!(ui, v, range, ui.add(crate::units::Num::new(v).range(range.clone()).speed(0.2).max_decimals(2).suffix(suffix)))
}

/// Three values side by side (minimum, desired, maximum).
fn triple(ui: &mut egui::Ui, v: &mut [f64; 3], range: std::ops::RangeInclusive<f64>) {
    for x in v.iter_mut() {
        crate::theme::num_field!(ui, x, range.clone(), ui.add(crate::units::Num::new(x).range(range.clone()).speed(0.5).max_decimals(0).suffix("%")));
    }
}

/// The character fields that differ between `a` and `b`, put on `f`.
pub(crate) fn char_changes(a: &CharFmt, b: &CharFmt, f: &mut CharFmt) {
    macro_rules! take {
        ($($x:ident),*) => {
            $( if a.$x != b.$x { f.$x = b.$x.clone(); } )*
        };
    }
    take!(family, style, size, color, tracking, baseline, underline, strike, caps, position, kerning, kern, hscale, vscale, skew, lang, nobreak, highlight, under, strike_opts, link);
    // OpenType features one by one, so mixed text keeps what wasn't touched.
    macro_rules! take_ot {
        ($($x:ident),*) => {
            $( if a.ot.$x != b.ot.$x { f.ot.$x = b.ot.$x.clone(); } )*
        };
    }
    take_ot!(liga, dlig, calt, swsh, frac, ordn, zero, salt, figures);
    if a.ot.ss != b.ot.ss {
        let changed = a.ot.ss ^ b.ot.ss;
        f.ot.ss = (f.ot.ss & !changed) | (b.ot.ss & changed);
    }
}

/// The paragraph fields that differ between `a` and `b`, put on `p`.
pub(crate) fn para_changes(a: &ParaFmt, b: &ParaFmt, p: &mut ParaFmt) {
    macro_rules! take {
        ($($x:ident),*) => {
            $( if a.$x != b.$x { p.$x = b.$x.clone(); } )*
        };
    }
    take!(align, first_indent, left_indent, right_indent, last_indent, space_before, space_after, leading, drop_lines, drop_chars, list, hyphenate, keep_next, keep_together, keep_start, start, hyph, justify, composer, rule_above, rule_below, shading, tabs, tab_every, list_style, hang, list_level, restart, grid, border, nested, grep);
}

impl App {
    pub(crate) fn panel_character(&mut self, ui: &mut egui::Ui) {
        // Lengths of text show in the document's text unit.
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(crate::model::Unit::Pt);
        crate::units::scope(unit, || self.panel_character_body(ui))
    }

    fn panel_character_body(&mut self, ui: &mut egui::Ui) {
        // A chart's, a diagram's, a table's or a formula's text chosen (src/unify.rs).
        if self.host_character(ui) {
            return;
        }
        let cf = self.current_char_fmt();
        let mut v = cf.clone();
        let before = NO_COLOR_ROW.with(|c| c.replace(true));
        let picked = self.char_fields(ui, &mut v);
        NO_COLOR_ROW.with(|c| c.set(before));
        if let Some((fam, sty)) = picked {
            self.format_text("Fuente", &move |f| {
                f.family = fam.clone();
                f.style = sty.clone();
            });
            return;
        }
        if v != cf {
            // Manual kerning at a caret goes between the two letters there.
            let kern_only = v.kern != cf.kern && { let mut a = cf.clone(); a.kern = v.kern; a == v };
            if kern_only && self.tab().and_then(|t| t.text.as_ref()).is_some_and(|te| !te.has_sel()) {
                let k = v.kern;
                self.format_before_caret("Interletraje", &move |f| f.kern = k);
            } else {
                let (a, b) = (cf.clone(), v.clone());
                self.format_text("Carácter", &move |f| char_changes(&a, &b, f));
            }
        }
    }

    /// The Character panel's fields on `v` (also the paragraph style window's): a font chosen in
    /// the list comes back on its own.
    pub(crate) fn char_fields(&mut self, ui: &mut egui::Ui, v: &mut CharFmt) -> Option<(String, String)> {
        let pal = self.pal;
        let cf = v.clone();
        let mut picked = None;
        // The font row's place, kept at the top; it's drawn after the rest (see the end).
        let font_row = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover()).0;
        // Each number with a chevron after it that lists its usual values (src/presetfield.rs).
        row(ui, "Tamaño", |ui| {
            if let Some(x) = crate::presetfield::sizes(ui, v.size, |ui| num(ui, &mut v.size, 1.0..=1296.0, " pt")) {
                v.size = x;
            }
        });
        // The pop-up for the kerning's kind gives up room to the number and its chevron when the
        // card is narrow (the palette kept in the sidebar).
        let kern_room = ui.available_width() - crate::theme::text_w(ui, "Interletraje", 12.0) - ui.spacing().item_spacing.x;
        row(ui, "Interletraje", |ui| {
            let combo_w = (kern_room - ui.spacing().item_spacing.x - 44.0 - crate::presetfield::CHEVRON_W - crate::presetfield::TIGHT - ui.spacing().item_spacing.x).clamp(66.0, 84.0);
            crate::theme::combo("kerning").width(combo_w).selected_text(match v.kerning {
                Kerning::None => "Ninguno",
                Kerning::Optical => "Óptico",
                Kerning::Metrics => "Métrico",
            }).show_ui(ui, |ui| {
                ui.selectable_value(&mut v.kerning, Kerning::Metrics, "Métrico").tip("Los pares de la fuente");
                ui.selectable_value(&mut v.kerning, Kerning::Optical, "Óptico").tip("Calculado con la forma de las letras");
                ui.selectable_value(&mut v.kerning, Kerning::None, "Ninguno");
            });
            if let Some(x) = crate::presetfield::kerns(ui, v.kern, |ui| crate::theme::num_field!(ui, &mut v.kern, -500.0..=1000.0, ui.add(crate::units::Num::new(&mut v.kern).range(-500.0..=1000.0).speed(1.0).max_decimals(0))).tip("Interletraje manual tras la letra (milésimas de eme): con el cursor entre dos letras, solo ese par")) {
                v.kern = x;
            }
        });
        row(ui, "Espaciado", |ui| {
            if let Some(x) = crate::presetfield::tracking(ui, v.tracking, |ui| crate::theme::num_field!(ui, &mut v.tracking, -500.0..=2000.0, ui.add(crate::units::Num::new(&mut v.tracking).range(-500.0..=2000.0).speed(1.0).max_decimals(0))).tip("Milésimas de eme entre todas las letras")) {
                v.tracking = x;
            }
        });
        row(ui, "Escala H / V", |ui| {
            // The two fields share the row's room (the palette kept in the sidebar is narrower).
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor().min(76.0);
            crate::theme::fit_num(ui, half, |ui| crate::theme::num_field!(ui, &mut v.hscale, 1.0..=1000.0, ui.add(crate::units::Num::new(&mut v.hscale).range(1.0..=1000.0).speed(0.5).max_decimals(1).suffix("%"))));
            crate::theme::fit_num(ui, half, |ui| crate::theme::num_field!(ui, &mut v.vscale, 1.0..=1000.0, ui.add(crate::units::Num::new(&mut v.vscale).range(1.0..=1000.0).speed(0.5).max_decimals(1).suffix("%"))));
        });
        row(ui, "Línea base", |ui| {
            if let Some(x) = crate::presetfield::baselines(ui, v.baseline, |ui| num(ui, &mut v.baseline, -200.0..=200.0, " pt")) {
                v.baseline = x;
            }
        });
        row(ui, "Inclinación", |ui| {
            crate::theme::num_field!(ui, &mut v.skew, -60.0..=60.0, ui.add(crate::units::Num::new(&mut v.skew).range(-60.0..=60.0).speed(0.2).max_decimals(1).suffix("°"))).tip("Cursiva falsa: inclina las letras");
        });
        if !NO_COLOR_ROW.with(|c| c.get()) {
            row(ui, "Color", |ui| {
                crate::colorui::edit(ui, &mut v.color);
            });
        }
        // Its colour well is always there (dimmed while the highlight is off); the one last used
        // comes back when it's turned on again.
        row(ui, "Resaltado", |ui| {
            let kept = egui::Id::unique("char-highlight-colour");
            let mut on = v.highlight.is_some();
            let mut c = v.highlight.or_else(|| ui.data(|d| d.get_temp::<Rgba>(kept))).unwrap_or(Rgba::hex(0xFFF176));
            if crate::theme::checkbox(ui, &mut on, "").tip("Un color detrás de las letras, como un rotulador").changed() {
                v.highlight = on.then_some(c);
            }
            ui.add_enabled_ui(on, |ui| {
                if crate::colorui::edit(ui, &mut c) {
                    v.highlight = Some(c);
                }
            });
            if on {
                ui.data_mut(|d| d.insert_temp(kept, c));
            }
        });
        row(ui, "Idioma", |ui| {
            let code = if v.lang.is_empty() { "es".to_string() } else { v.lang.clone() };
            let name = LANGS.iter().find(|(c, _)| *c == code).map(|(_, n)| *n).unwrap_or("Español");
            crate::theme::combo("lang").width(120.0).selected_text(name).show_ui(ui, |ui| {
                for (c, n) in LANGS {
                    if ui.selectable_label(code == c, n).clicked() {
                        v.lang = c.to_string();
                    }
                }
            });
        });
        let w = ui.available_width();
        // What a mode's object can't keep is dimmed (unify.rs).
        let more = crate::unify::takes("Más");
        ui.add_enabled_ui(more, |ui| crate::theme::segmented(ui, &pal, &mut v.caps, &[(Caps::Normal, "Aa"), (Caps::All, "AA"), (Caps::Small, "Versalitas"), (Caps::AllSmall, "Todo vers.")], w));
        ui.add_enabled_ui(more, |ui| crate::theme::segmented(ui, &pal, &mut v.position, &[(0i8, "Normal"), (1i8, "Superíndice"), (-1i8, "Subíndice")], w));
        ui.add_enabled_ui(more, |ui| ui.horizontal_wrapped(|ui| {
            crate::theme::checkbox(ui, &mut v.underline, "Subrayado");
            crate::theme::checkbox(ui, &mut v.strike, "Tachado");
            crate::theme::checkbox(ui, &mut v.nobreak, "No separar").tip("Nunca se parte al final de una línea");
        }));
        // OpenType: what the font offers is listed with its stylistic sets.
        let font = self.fonts.face(&cf.family, &cf.style);
        ui.add_enabled_ui(more, |ui| fold_section(ui, &pal, "char-ot", "Tipografía (OpenType)", false, |ui| {
            let has = |t: &[u8; 4]| font.as_ref().map(|f| f.has_feature(t)).unwrap_or(true);
            let tick = |ui: &mut egui::Ui, on: &mut bool, label: &str, tag: &[u8; 4]| {
                let offered = has(tag);
                ui.add_enabled_ui(offered || *on, |ui| crate::theme::checkbox(ui, on, label)).response.tip(if offered { "La fuente lo ofrece" } else { "Esta fuente no lo tiene" });
            };
            tick(ui, &mut v.ot.liga, "Ligaduras estándar", b"liga");
            tick(ui, &mut v.ot.dlig, "Ligaduras discrecionales", b"dlig");
            tick(ui, &mut v.ot.calt, "Alternativas contextuales", b"calt");
            tick(ui, &mut v.ot.swsh, "Rasgos (swash)", b"swsh");
            tick(ui, &mut v.ot.salt, "Alternativas estilísticas", b"salt");
            tick(ui, &mut v.ot.frac, "Fracciones", b"frac");
            tick(ui, &mut v.ot.ordn, "Ordinales", b"ordn");
            tick(ui, &mut v.ot.zero, "Cero barrado", b"zero");
            row(ui, "Cifras", |ui| {
                let names = [(Figures::Default, "Predeterminadas"), (Figures::TabularLining, "Tabulares de caja alta"), (Figures::ProportionalOldstyle, "Elzevirianas proporcionales"), (Figures::ProportionalLining, "Proporcionales de caja alta"), (Figures::TabularOldstyle, "Elzevirianas tabulares")];
                let shown = names.iter().find(|(f, _)| *f == v.ot.figures).map(|(_, n)| *n).unwrap_or("Predeterminadas");
                crate::theme::combo("figures").width(140.0).selected_text(shown).show_ui(ui, |ui| {
                    for (f, n) in names {
                        ui.selectable_value(&mut v.ot.figures, f, n);
                    }
                });
            });
            // The font's stylistic sets.
            let sets: Vec<u32> = (0..20u32).filter(|i| font.as_ref().map(|f| f.has_feature(format!("ss{:02}", i + 1).as_bytes().try_into().unwrap_or(&[0; 4]))).unwrap_or(false)).collect();
            if sets.is_empty() {
                small_label(ui, &pal, "Esta fuente no tiene conjuntos estilísticos.");
            } else {
                ui.label(RichText::new("Conjuntos estilísticos").size(11.0).color(pal.muted));
                ui.horizontal_wrapped(|ui| {
                    for i in sets {
                        let mut on = v.ot.ss & (1 << i) != 0;
                        if ui.toggle_value(&mut on, format!("{:02}", i + 1)).changed() {
                            v.ot.ss ^= 1 << i;
                        }
                    }
                });
            }
        }));
        // Underline and strikethrough options.
        ui.add_enabled_ui(more, |ui| fold_section(ui, &pal, "char-lines", "Subrayado y tachado", false, |ui| {
            for (title, o) in [("Subrayado", &mut v.under), ("Tachado", &mut v.strike_opts)] {
                ui.label(RichText::new(title).size(11.0).color(pal.muted));
                row(ui, "Grosor", |ui| {
                    num(ui, &mut o.weight, 0.0..=100.0, " pt").tip("0: el de la fuente");
                });
                row(ui, "Desplazamiento", |ui| {
                    num(ui, &mut o.offset, -100.0..=100.0, " pt");
                });
                row(ui, "Color", |ui| {
                    let mut own = o.color.is_some();
                    if crate::theme::checkbox(ui, &mut own, "").tip("Sin marcar: el color del texto").changed() {
                        o.color = own.then_some(v.color);
                    }
                    if let Some(c) = &mut o.color {
                        crate::colorui::edit(ui, c);
                    }
                    crate::theme::checkbox(ui, &mut o.double, "Doble");
                });
            }
        }));
        // The font row, drawn last into its place: its family and style lists are the panel's
        // last controls, so nothing under them answers for them (Accessibility's hit test, which
        // font managers such as YA! Font use to pick a style, goes by that order).
        ui.scope_builder(egui::UiBuilder::new().max_rect(font_row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            picked = self.font_picker(ui, &cf);
        });
        picked
    }

    pub(crate) fn panel_paragraph(&mut self, ui: &mut egui::Ui) {
        // Lengths of text show in the document's text unit.
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(crate::model::Unit::Pt);
        crate::units::scope(unit, || self.panel_paragraph_body(ui))
    }

    fn panel_paragraph_body(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        if self.host_paragraph(ui) {
            return;
        }
        let Some((pf, _)) = self.current_para() else {
            crate::theme::empty_state(ui, &pal, "Sin texto elegido", "Haz clic en un texto o selecciona un marco de texto.");
            return;
        };
        let mut v = pf.clone();
        self.para_fields(ui, &mut v);
        if v != pf {
            let (a, b) = (pf.clone(), v.clone());
            self.format_para("Párrafo", &move |p| para_changes(&a, &b, p));
        }
    }

    /// The Paragraph panel's fields on `v` (also the paragraph style window's).
    pub(crate) fn para_fields(&mut self, ui: &mut egui::Ui, v: &mut ParaFmt) {
        let pal = self.pal;
        let char_styles: Vec<String> = self.tab().map(|t| t.doc.char_styles.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        // Alignment: the four usual ones, then how a justified paragraph's last line goes and
        // the spine (nine in all).
        ui.horizontal(|ui| {
            // Close together, so the row fits the palette kept in the narrower sidebar too.
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, a, tip) in [("text-align-start", Align::Left, "Izquierda"), ("text-align-center", Align::Center, "Centro"), ("text-align-end", Align::Right, "Derecha"), ("text-align-justify", Align::Justify, "Justificar")] {
                let on = v.align == a || (a == Align::Justify && matches!(v.align, Align::JustifyAll | Align::JustifyCenter | Align::JustifyRight));
                // A mode's object keeps only some alignments (unify.rs).
                if ui.add_enabled_ui(crate::unify::takes_align(a), |ui| icon_button(ui, &pal, icon, 28.0, on, tip)).inner.clicked() {
                    v.align = a;
                }
            }
            ui.separator();
            for (label, a, tip) in [("⇥", Align::ToSpine, "Hacia el lomo"), ("⇤", Align::AwayFromSpine, "Lejos del lomo")] {
                if ui.add_enabled_ui(crate::unify::takes_align(a), |ui| ui.selectable_label(v.align == a, label)).inner.tip(tip).clicked() {
                    v.align = a;
                }
            }
        });
        if matches!(v.align, Align::Justify | Align::JustifyAll | Align::JustifyCenter | Align::JustifyRight) {
            let w = ui.available_width();
            ui.label(RichText::new("Última línea").size(11.0).color(pal.muted));
            ui.add_enabled_ui(crate::unify::takes("Última línea"), |ui| crate::theme::segmented(ui, &pal, &mut v.align, &[(Align::Justify, "Izquierda"), (Align::JustifyCenter, "Centro"), (Align::JustifyRight, "Derecha"), (Align::JustifyAll, "Justificada")], w));
        }
        row(ui, "Sangría izquierda", |ui| {
            num(ui, &mut v.left_indent, 0.0..=500.0, " pt");
        });
        row(ui, "Sangría derecha", |ui| {
            num(ui, &mut v.right_indent, 0.0..=500.0, " pt");
        });
        row(ui, "Primera línea", |ui| {
            num(ui, &mut v.first_indent, -200.0..=500.0, " pt");
        });
        row(ui, "Última línea", |ui| {
            num(ui, &mut v.last_indent, 0.0..=500.0, " pt").tip("Sangría derecha de la última línea");
        });
        let mut auto = matches!(v.leading, Leading::Auto(_));
        let mut val = match v.leading {
            Leading::Auto(p) | Leading::Fixed(p) => p,
        };
        row(ui, "Interlineado", |ui| {
            // The chevron lists «Auto», the percentages (while the field is in %) and the leadings.
            let was_auto = auto;
            let (now_auto, now_val) = (auto, val);
            match crate::presetfield::leadings(ui, now_auto, now_val, |ui| crate::theme::num_field!(ui, &mut val, 1.0..=1000.0, ui.add(crate::units::Num::new(&mut val).range(1.0..=1000.0).speed(0.2).max_decimals(1).suffix(if now_auto { " %" } else { " pt" })))) {
                Some(crate::presetfield::LeadingPick::Auto) if !was_auto => {
                    auto = true;
                    val = 120.0;
                }
                Some(crate::presetfield::LeadingPick::Percent(p)) => {
                    auto = true;
                    val = p;
                }
                Some(crate::presetfield::LeadingPick::Points(p)) => {
                    auto = false;
                    val = p;
                }
                _ => {}
            }
            if crate::theme::checkbox(ui, &mut auto, "auto").changed() {
                val = if auto { 120.0 } else { 14.0 };
            }
        });
        v.leading = if auto { Leading::Auto(val) } else { Leading::Fixed(val) };
        row(ui, "Espacio antes", |ui| {
            num(ui, &mut v.space_before, 0.0..=500.0, " pt");
        });
        row(ui, "Espacio después", |ui| {
            num(ui, &mut v.space_after, 0.0..=500.0, " pt");
        });
        row(ui, "Capitular", |ui| {
            crate::theme::num_field!(ui, &mut v.drop_lines, 0..=10, ui.add(crate::units::Num::new(&mut v.drop_lines).range(0..=10).suffix(" líneas")));
            crate::theme::num_field!(ui, &mut v.drop_chars, 0..=10, ui.add(crate::units::Num::new(&mut v.drop_chars).range(0..=10).suffix(" letras")));
        });
        // Lists: bullets (their mark) or numbers (style, separator, start), and the mark's room.
        let w = ui.available_width();
        ui.add_enabled_ui(crate::unify::takes("Lista"), |ui| crate::theme::segmented(ui, &pal, &mut v.list, &[(ListKind::None, "Sin lista"), (ListKind::Bullet, "• Viñetas"), (ListKind::Number, "1. Números")], w));
        match v.list {
            ListKind::Bullet => {
                row(ui, "Viñeta", |ui| {
                    for b in ["•", "–", "▪", "◦", "✓", "★", "→"] {
                        if ui.selectable_label(v.list_style.bullet == b, b).clicked() {
                            v.list_style.bullet = b.to_string();
                        }
                    }
                });
            }
            ListKind::Number => {
                row(ui, "Números", |ui| {
                    let names = [(NumStyle::Arabic, "1, 2, 3"), (NumStyle::LowerAlpha, "a, b, c"), (NumStyle::UpperAlpha, "A, B, C"), (NumStyle::LowerRoman, "i, ii, iii"), (NumStyle::UpperRoman, "I, II, III")];
                    let shown = names.iter().find(|(s, _)| *s == v.list_style.numbers).map(|(_, n)| *n).unwrap_or("1, 2, 3");
                    crate::theme::combo("numstyle").width(90.0).selected_text(shown).show_ui(ui, |ui| {
                        for (s, n) in names {
                            ui.selectable_value(&mut v.list_style.numbers, s, n);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut v.list_style.sep).desired_width(22.0)).tip("Tras el número");
                });
                row(ui, "Empieza en", |ui| {
                    crate::theme::num_field!(ui, &mut v.list_style.start, 1..=9999, ui.add(crate::units::Num::new(&mut v.list_style.start).range(1..=9999)));
                });
            }
            ListKind::None => {}
        }
        if v.list != ListKind::None {
            row(ui, "Sangría de la marca", |ui| {
                num(ui, &mut v.list_style.indent, 0.0..=200.0, " pt").tip("0: según el tamaño del texto");
            });
            row(ui, "Nivel", |ui| {
                let mut lv = v.list_level + 1;
                if crate::theme::num_field!(ui, &mut lv, 1..=9, ui.add(crate::units::Num::new(&mut lv).range(1..=9))).changed() {
                    v.list_level = lv.clamp(1, 9) - 1;
                }
            });
            if v.list == ListKind::Number {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::checkbox(ui, &mut v.list_style.chain, "Con los niveles superiores").tip("1.1, 1.2, 1.2.1…");
                    crate::theme::checkbox(ui, &mut v.restart, "Reiniciar la numeración");
                });
            }
        }
        // The rest, dimmed for a mode's object (its paragraphs keep no more; unify.rs).
        if !crate::unify::takes("Más") {
            ui.disable();
        }
        ui.horizontal_wrapped(|ui| {
            crate::theme::checkbox(ui, &mut v.hyphenate, "Separación de sílabas");
            crate::theme::checkbox(ui, &mut v.hang, "Puntuación colgante").tip("Comillas, guiones y puntos quedan fuera del margen (alineación óptica)");
        });
        fold_section(ui, &pal, "para-hyph", "Separación de sílabas", false, |ui| {
            row(ui, "Palabras de", |ui| {
                crate::theme::num_field!(ui, &mut v.hyph.min_word, 2..=30, ui.add(crate::units::Num::new(&mut v.hyph.min_word).range(2..=30).suffix(" letras o más")));
            });
            row(ui, "Tras las primeras", |ui| {
                crate::theme::num_field!(ui, &mut v.hyph.before, 1..=10, ui.add(crate::units::Num::new(&mut v.hyph.before).range(1..=10).suffix(" letras")));
            });
            row(ui, "Antes de las últimas", |ui| {
                crate::theme::num_field!(ui, &mut v.hyph.after, 1..=10, ui.add(crate::units::Num::new(&mut v.hyph.after).range(1..=10).suffix(" letras")));
            });
            row(ui, "Guiones seguidos", |ui| {
                crate::theme::num_field!(ui, &mut v.hyph.limit, 0..=20, ui.add(crate::units::Num::new(&mut v.hyph.limit).range(0..=20).custom_formatter(|x, _| if x < 1.0 { "sin límite".into() } else { format!("{x:.0} como máximo") })));
            });
            crate::theme::checkbox(ui, &mut v.hyph.caps, "Separar palabras en mayúsculas");
        });
        fold_section(ui, &pal, "para-just", "Justificación", false, |ui| {
            ui.label(RichText::new("Mínimo · deseado · máximo").size(11.0).color(pal.muted));
            row(ui, "Entre palabras", |ui| triple(ui, &mut v.justify.word, 0.0..=1000.0));
            row(ui, "Entre letras", |ui| triple(ui, &mut v.justify.letter, -100.0..=500.0));
            row(ui, "Escala de glifos", |ui| triple(ui, &mut v.justify.glyph, 50.0..=200.0));
            row(ui, "Una sola palabra", |ui| {
                let names = [(Align::Left, "A la izquierda"), (Align::Center, "Al centro"), (Align::Right, "A la derecha"), (Align::Justify, "Justificada")];
                let shown = names.iter().find(|(a, _)| *a == v.justify.single).map(|(_, n)| *n).unwrap_or("A la izquierda");
                crate::theme::combo("single-word").width(120.0).selected_text(shown).show_ui(ui, |ui| {
                    for (a, n) in names {
                        ui.selectable_value(&mut v.justify.single, a, n);
                    }
                });
            });
            let w = ui.available_width();
            ui.label(RichText::new("Composición").size(11.0).color(pal.muted));
            crate::theme::segmented(ui, &pal, &mut v.composer, &[(Composer::Paragraph, "De párrafo"), (Composer::SingleLine, "Línea a línea")], w);
        });
        fold_section(ui, &pal, "para-tabs", "Tabulaciones", false, |ui| {
            let mut del = None;
            for (i, t) in v.tabs.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    num(ui, &mut t.pos, 0.0..=5000.0, " pt");
                    let names = [(TabAlign::Left, "Izq."), (TabAlign::Center, "Centro"), (TabAlign::Right, "Der."), (TabAlign::Decimal, "Decimal")];
                    let shown = names.iter().find(|(a, _)| *a == t.align).map(|(_, n)| *n).unwrap_or("Izq.");
                    crate::theme::combo(("tab-align", i)).width(64.0).selected_text(shown).show_ui(ui, |ui| {
                        for (a, n) in names {
                            ui.selectable_value(&mut t.align, a, n);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut t.leader).desired_width(26.0).hint_text("…")).tip("Relleno: «.» para puntos");
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar la tabulación").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.tabs.remove(i);
            }
            ui.horizontal(|ui| {
                if ui.button("+ Tabulación").clicked() {
                    let next = v.tabs.iter().map(|t| t.pos).fold(0.0, f64::max) + 72.0;
                    v.tabs.push(TabStop { pos: next, align: TabAlign::Left, leader: String::new() });
                }
                ui.label(RichText::new("Por defecto cada").size(11.0).color(pal.muted));
                num(ui, &mut v.tab_every, 4.0..=500.0, " pt");
            });
        });
        fold_section(ui, &pal, "para-rules", "Filetes, sombreado y borde", false, |ui| {
            for (title, rule) in [("Filete superior", &mut v.rule_above), ("Filete inferior", &mut v.rule_below)] {
                let mut on = rule.is_some();
                if crate::theme::checkbox(ui, &mut on, title).changed() {
                    *rule = on.then(ParaRule::default);
                }
                if let Some(r) = rule {
                    row(ui, "Grosor · color", |ui| {
                        num(ui, &mut r.weight, 0.1..=50.0, " pt");
                        crate::colorui::stroke_fields(true, || crate::colorui::edit(ui, &mut r.color));
                    });
                    row(ui, "Desplazamiento", |ui| {
                        num(ui, &mut r.offset, -100.0..=200.0, " pt");
                    });
                    row(ui, "Sangrías", |ui| {
                        num(ui, &mut r.left, -100.0..=500.0, " pt");
                        num(ui, &mut r.right, -100.0..=500.0, " pt");
                    });
                    crate::theme::checkbox(ui, &mut r.column, "Ancho de la columna (si no, del texto)");
                }
            }
            let mut on = v.shading.is_some();
            if crate::theme::checkbox(ui, &mut on, "Sombreado").changed() {
                v.shading = on.then(Shading::default);
            }
            if let Some(s) = &mut v.shading {
                row(ui, "Color", |ui| {
                    crate::colorui::edit(ui, &mut s.color);
                });
                row(ui, "Margen", |ui| {
                    num(ui, &mut s.pad[0], 0.0..=100.0, "");
                    num(ui, &mut s.pad[1], 0.0..=100.0, "");
                    num(ui, &mut s.pad[2], 0.0..=100.0, "");
                    num(ui, &mut s.pad[3], 0.0..=100.0, "");
                });
            }
            // Paragraph border: each side its own weight.
            let mut on = v.border.is_some();
            if crate::theme::checkbox(ui, &mut on, "Borde").changed() {
                v.border = on.then(ParaBorder::default);
            }
            if let Some(b) = &mut v.border {
                row(ui, "Color", |ui| {
                    crate::colorui::stroke_fields(true, || crate::colorui::edit(ui, &mut b.color));
                });
                row(ui, "Grosor", |ui| {
                    for k in 0..4 {
                        num(ui, &mut b.weight[k], 0.0..=50.0, "").tip(["Arriba", "Derecha", "Abajo", "Izquierda"][k]);
                    }
                });
                row(ui, "Margen", |ui| {
                    for k in 0..4 {
                        num(ui, &mut b.pad[k], 0.0..=100.0, "").tip(["Arriba", "Derecha", "Abajo", "Izquierda"][k]);
                    }
                });
            }
        });
        fold_section(ui, &pal, "para-keep", "Opciones de conservación", false, |ui| {
            row(ui, "Con las siguientes", |ui| {
                crate::theme::num_field!(ui, &mut v.keep_next, 0..=5, ui.add(crate::units::Num::new(&mut v.keep_next).range(0..=5).suffix(" líneas")));
            });
            row(ui, "Al inicio, al menos", |ui| {
                crate::theme::num_field!(ui, &mut v.keep_start, 0..=10, ui.add(crate::units::Num::new(&mut v.keep_start).range(0..=10).suffix(" líneas")));
            });
            crate::theme::checkbox(ui, &mut v.keep_together, "Mantener todas las líneas juntas");
            row(ui, "Empieza", |ui| {
                let names = [(ParaStart::Anywhere, "En cualquier lugar"), (ParaStart::NextColumn, "En la columna siguiente"), (ParaStart::NextFrame, "En el marco siguiente"), (ParaStart::NextPage, "En el Lienzo siguiente"), (ParaStart::OddPage, "En el siguiente Lienzo impar"), (ParaStart::EvenPage, "En el siguiente Lienzo par")];
                let shown = names.iter().find(|(s, _)| *s == v.start).map(|(_, n)| *n).unwrap_or("En cualquier lugar");
                crate::theme::combo("para-start").width(150.0).selected_text(shown).show_ui(ui, |ui| {
                    for (s, n) in names {
                        ui.selectable_value(&mut v.start, s, n);
                    }
                });
            });
        });
        // The document's baseline grid.
        fold_section(ui, &pal, "para-grid", "Cuadrícula base", false, |ui| {
            let w = ui.available_width();
            crate::theme::segmented(ui, &pal, &mut v.grid, &[(GridAlign::None, "No alinear"), (GridAlign::All, "Todas las líneas"), (GridAlign::First, "Solo la primera")], w);
        });
        // Nested styles: character styles on the start.
        fold_section(ui, &pal, "para-nested", "Estilos anidados", false, |ui| {
            if char_styles.is_empty() {
                small_label(ui, &pal, "Crea un estilo de carácter para usarlo aquí.");
            }
            let mut del = None;
            for (i, ns) in v.nested.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::combo(("nested-style", i)).width(92.0).selected_text(if ns.style.is_empty() { "[Ninguno]" } else { ns.style.as_str() }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut ns.style, String::new(), "[Ninguno]");
                        for c in &char_styles {
                            ui.selectable_value(&mut ns.style, c.clone(), c);
                        }
                    });
                    crate::theme::combo(("nested-through", i)).width(56.0).selected_text(if ns.through { "hasta, incl." } else { "hasta" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut ns.through, true, "hasta, incluido");
                        ui.selectable_value(&mut ns.through, false, "hasta, sin incluir");
                    });
                    crate::theme::num_field!(ui, &mut ns.count, 1..=999, ui.add(crate::units::Num::new(&mut ns.count).range(1..=999)));
                    let units = [NestUnit::Words, NestUnit::Chars, NestUnit::Letters, NestUnit::Digits, NestUnit::Sentences, NestUnit::Tabs, NestUnit::Char(":".into())];
                    crate::theme::combo(("nested-unit", i)).width(74.0).selected_text(ns.unit.name()).show_ui(ui, |ui| {
                        for u in units {
                            let on = std::mem::discriminant(&u) == std::mem::discriminant(&ns.unit);
                            if ui.selectable_label(on, u.name()).clicked() && !on {
                                ns.unit = u;
                            }
                        }
                    });
                    if let NestUnit::Char(c) = &mut ns.unit {
                        ui.add(egui::TextEdit::singleline(c).desired_width(22.0)).tip("Los caracteres que lo terminan");
                    }
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.nested.remove(i);
            }
            if ui.button("+ Estilo anidado").clicked() {
                v.nested.push(NestedStyle { style: char_styles.first().cloned().unwrap_or_default(), count: 1, unit: NestUnit::Words, through: true });
            }
        });
        // GREP styles: a character style on what a pattern finds.
        fold_section(ui, &pal, "para-grep", "Estilos GREP", false, |ui| {
            let mut del = None;
            for (i, gs) in v.grep.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::theme::combo(("grep-style", i)).width(92.0).selected_text(if gs.style.is_empty() { "[Ninguno]" } else { gs.style.as_str() }).show_ui(ui, |ui| {
                        for c in &char_styles {
                            ui.selectable_value(&mut gs.style, c.clone(), c);
                        }
                    });
                    let ok = gs.pattern.is_empty() || crate::compose::grep_regex(&gs.pattern).is_some();
                    let w = (ui.available_width() - 30.0).max(60.0);
                    ui.add(egui::TextEdit::singleline(&mut gs.pattern).desired_width(w).hint_text("\\d+").text_color_opt((!ok).then_some(pal.warn))).tip(if ok { "Patrón (GREP): \\d+ cifras, [A-Z]+ mayúsculas, \\bpalabra\\b…" } else { "El patrón no es válido" });
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.grep.remove(i);
            }
            if ui.button("+ Estilo GREP").clicked() {
                v.grep.push(GrepStyle { style: char_styles.first().cloned().unwrap_or_default(), pattern: String::new() });
            }
        });
    }
}
