//! Board's later cards: «Formato de número» (money, percentage, dates…), «Formato condicional»
//! (rules, colour scales and data bars) and «Datos» (what the chosen cells add up to, the
//! autosum, CSV in and out), and «Importar CSV…», which makes a new table from a file.

use crate::app::App;
use crate::boardfmt::*;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText};
use kurbo::Point;

/// The rule being made (or changed, when `editing` says which).
#[derive(Clone, Debug)]
struct CondDraft {
    rule: CondRule,
    editing: Option<usize>,
    kind_ix: usize,
}

impl CondDraft {
    fn new() -> CondDraft {
        CondDraft { rule: CondRule::default(), editing: None, kind_ix: 0 }
    }
}

/// How the CSV separates its fields (kept between uses).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sep {
    Semi,
    Comma,
    Tab,
}

impl App {
    /// The separator the CSV is written with (the one chosen in «Datos»).
    pub(crate) fn board_csv_sep(&self) -> char {
        match self.settings_temp_sep() {
            Sep::Semi => ';',
            Sep::Comma => ',',
            Sep::Tab => '\t',
        }
    }

    fn settings_temp_sep(&self) -> Sep {
        SEP.with(|s| s.get())
    }

    /// «Importar CSV…» next to «Crear tabla»: a new table from a file.
    pub(crate) fn board_import_button(&mut self, ui: &mut egui::Ui) {
        if ui.button("Importar CSV…").tip("Una tabla nueva con los datos de un archivo CSV o TSV").clicked() {
            crate::modulos1::ask_open(crate::modulos1::Ask::TableCsvIn, "Importar datos", "Datos (CSV, TSV, TXT)", &["csv", "tsv", "txt"]);
        }
    }

    /// A new table from CSV text, in the middle of the view.
    pub(crate) fn board_table_from_text(&mut self, text: &str, name: &str) {
        let rows = parse_csv(text);
        if rows.iter().all(|r| r.iter().all(|c| c.trim().is_empty())) {
            let now = self.graph.now;
            self.notify("El archivo no tiene datos para una tabla.", now);
            return;
        }
        self.board_table_from_rows(&rows, name, "Importar CSV", |n, cols| format!("Tabla importada: {n} filas y {cols} columnas."));
    }

    /// A new table from rows of text, in the middle of the view, chosen; `notice` words what was
    /// made from its rows and columns.
    pub(crate) fn board_table_from_rows(&mut self, rows: &[Vec<String>], name: &str, undo: &str, notice: impl Fn(usize, usize) -> String) {
        let now = self.graph.now;
        let Some(table) = table_from_rows(rows) else {
            self.notify("No hay datos para una tabla.", now);
            return;
        };
        let Some((page, mid)) = self.tab().map(|t| self.page_point(t, self.canvas_rect.center())) else { return };
        let (w, h) = (table.w, table.h);
        let (cols, n) = (table.cols, table.rows);
        let label = if name.trim().is_empty() { "Tabla".to_string() } else { name.trim().to_string() };
        let mut made = 0;
        self.edit(undo, |t| {
            let id = t.doc.new_id();
            made = id;
            let (pw, ph) = t.pages().get(page).map(|p| (p.w, p.h)).unwrap_or((595.0, 842.0));
            let at = Point::new((mid.x - w / 2.0).clamp(0.0, (pw - w).max(0.0)), (mid.y - h / 2.0).clamp(0.0, (ph - h).max(0.0)));
            t.insert(page, Node::new(id, &label, Kind::Shape(ShapeData { geom: Geom::Table(Box::new(table)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::translate(at.x, at.y), frame: false })));
            t.page = page;
            t.sel = vec![id];
        });
        self.table_cell = Some((made, 0, 0));
        self.table_cell_end = None;
        self.notify(notice(n, cols), now);
    }

    /// The Board cards after «Propiedades de celda»: number format, conditional formatting and data.
    pub(crate) fn board_extras(&mut self, ui: &mut egui::Ui, id: u64, t0: &TableData, range: Option<(usize, usize, usize, usize)>) {
        self.board_format_card(ui, id, t0, range);
        self.board_cond_card(ui, id, t0, range);
        self.board_sort_card(ui, id, t0, range);
        self.board_data_card(ui, id, t0, range);
    }

    /// «Formato de número»: how the chosen cells show their numbers (the text stays as typed).
    fn board_format_card(&mut self, ui: &mut egui::Ui, id: u64, t0: &TableData, range: Option<(usize, usize, usize, usize)>) {
        let pal = self.pal;
        let cur: NumFmt = range.and_then(|(ra, ca, _, _)| t0.cell_look(t0.anchor(ra, ca).0, t0.anchor(ra, ca).1).and_then(|l| l.num.clone())).unwrap_or_default();
        let mut f = cur.clone();
        let sample = range.and_then(|(ra, ca, _, _)| cell_number(t0, ra, ca));
        if cur.kind == NumKind::General {
            start_folded(ui, "Formato de número");
        }
        crate::theme::section(ui, &pal, "Formato de número", None, |ui| {
            ui.add_enabled_ui(range.is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Formato").size(12.0));
                    crate::theme::combo("board-numfmt-kind").width((ui.available_width() - 4.0).max(100.0)).selected_text(f.kind.name()).show_ui(ui, |ui| {
                        for k in NumKind::ALL {
                            if ui.selectable_label(f.kind == k, k.name()).clicked() && f.kind != k {
                                f = NumFmt::of(k);
                            }
                        }
                    });
                });
                if f.kind.has_decimals() || f.kind == NumKind::Time {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if f.kind == NumKind::Time {
                            let mut secs = f.decimals > 0;
                            if crate::theme::checkbox(ui, &mut secs, "Con segundos").changed() {
                                f.decimals = secs as u8;
                            }
                        } else {
                            ui.label(RichText::new("Decimales").size(12.0));
                            let fw = crate::theme::share_w(ui, &[], 1, 4.0).min(78.0);
                            let mut d = f.decimals as f64;
                            if crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut d, 0.0..=10.0, ui.add(crate::units::Num::new(&mut d).range(0.0..=10.0).speed(0.1).max_decimals(0)))).tip("Cuántos decimales muestra").changed() {
                                f.decimals = d.round().clamp(0.0, 10.0) as u8;
                            }
                            if f.kind != NumKind::Scientific {
                                crate::theme::checkbox(ui, &mut f.thousands, "Miles").tip("Separa los miles: 1.234.567");
                            }
                        }
                    });
                }
                if f.kind == NumKind::Currency {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new("Símbolo").size(12.0));
                        crate::theme::combo("board-numfmt-symbol").width(64.0).selected_text(f.symbol.clone()).show_ui(ui, |ui| {
                            for s in SYMBOLS {
                                if ui.selectable_label(f.symbol == s, s).clicked() {
                                    f.symbol = s.to_string();
                                    f.before = !matches!(s, "€" | "COP");
                                }
                            }
                        });
                        crate::theme::checkbox(ui, &mut f.before, "Delante").tip("El símbolo antes del número ($1.234,50) o después (1.234,50 €)");
                    });
                }
                if matches!(f.kind, NumKind::Number | NumKind::Currency | NumKind::Percent) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new("Negativos").size(12.0));
                        crate::theme::combo("board-numfmt-neg").width((ui.available_width() - 4.0).max(90.0)).selected_text(f.negative.name()).show_ui(ui, |ui| {
                            for n in Negative::ALL {
                                ui.selectable_value(&mut f.negative, n, n.name());
                            }
                        });
                    });
                }
                if f.kind == NumKind::Date {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new("Estilo").size(12.0));
                        crate::theme::combo("board-numfmt-date").width((ui.available_width() - 4.0).max(100.0)).selected_text(f.date.sample()).show_ui(ui, |ui| {
                            for s in DateStyle::ALL {
                                ui.selectable_value(&mut f.date, s, s.sample());
                            }
                        });
                    });
                }
                if f.kind != NumKind::General {
                    let v = match f.kind {
                        NumKind::Date | NumKind::Time => sample.filter(|v| *v > 1.0).unwrap_or_else(|| serial_of(2026, 12, 31) + 0.5),
                        NumKind::Percent => sample.unwrap_or(0.256),
                        _ => sample.unwrap_or(1234.5),
                    };
                    ui.label(RichText::new(format!("Vista previa: {}", format_value(v, &f))).size(11.0).color(pal.muted));
                }
                // The usual ones in a click.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = crate::theme::share_w(ui, &[], 4, 4.0);
                    for (label, tip, kind) in [("€", "Moneda", NumKind::Currency), ("%", "Porcentaje", NumKind::Percent), ("1.234", "Número con miles", NumKind::Number), ("General", "Sin formato: el texto como se escribió", NumKind::General)] {
                        if crate::theme::fit_button(ui, w, label).tip(tip).clicked() {
                            f = NumFmt::of(kind);
                        }
                    }
                });
            });        });
        if let (Some((ra, ca, rb, cb)), true) = (range, f != cur) {
            let fmt = f;
            self.live_edit("Formato de número", |t| {
                if let Some(tb) = crate::tablemode::table_mut(t, id) {
                    for r in ra..=rb.min(tb.rows - 1) {
                        for c in ca..=cb.min(tb.cols - 1) {
                            if !tb.covered(r, c) {
                                tb.look_mut(r, c).num = (fmt.kind != NumKind::General).then(|| fmt.clone());
                            }
                        }
                    }
                    tb.tidy_looks();
                }
            });
        }
    }

    /// «Formato condicional»: the table's rules and a form for a new one.
    fn board_cond_card(&mut self, ui: &mut egui::Ui, id: u64, t0: &TableData, range: Option<(usize, usize, usize, usize)>) {
        let pal = self.pal;
        let key = egui::Id::unique(("board-cond-draft", id));
        let mut draft: CondDraft = ui.data(|d| d.get_temp(key)).unwrap_or_else(CondDraft::new);
        let menu = CondKind::menu();
        let mut remove: Option<usize> = None;
        let mut load: Option<usize> = None;
        let mut add = false;
        let mut quick: Option<CondRule> = None;
        let mut clear = false;
        let target = range.map(|(ra, ca, rb, cb)| [ra, ca, rb, cb]);
        if t0.cond.is_empty() {
            start_folded(ui, "Formato condicional");
        }
        crate::theme::section(ui, &pal, "Formato condicional", None, |ui| {
            // The rules, in the order that decides (the first to set a colour wins).
            for (i, rule) in t0.cond.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    paint_rule_chip(ui, r, rule);
                    let editing = draft.editing == Some(i);
                    let w = (ui.available_width() - 24.0).max(40.0);
                    let label = RichText::new(rule.summary()).size(11.5).color(if editing { pal.accent } else { pal.ink });
                    if ui.add_sized([w, 18.0], egui::Button::new(label).frame(false).truncate()).tip("Un clic la lleva abajo para cambiarla").clicked() {
                        load = Some(i);
                    }
                    if crate::theme::icon_button(ui, &pal, "x", 18.0, false, "Quitar la regla").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if t0.cond.is_empty() {
                crate::theme::note(ui, "Sin reglas: elige celdas, una condición y los colores para marcarlas solas.");
            }
            ui.add_space(4.0);
            let target_name = match target {
                Some([a, b, c, d]) if (a, b) != (c, d) => format!("{}{}:{}{}", crate::formulas::col_name(b), a + 1, crate::formulas::col_name(d), c + 1),
                Some([a, b, ..]) => format!("{}{}", crate::formulas::col_name(b), a + 1),
                None => String::new(),
            };
            let title = match (draft.editing, target) {
                (Some(i), _) => format!("Cambiar la regla {}", i + 1),
                (None, Some(_)) => format!("Regla nueva para {target_name}"),
                (None, None) => "Regla nueva".to_string(),
            };
            ui.label(RichText::new(title).font(crate::theme::semibold(12.0)).color(pal.ink));
            ui.add_enabled_ui(range.is_some() || draft.editing.is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let before = draft.kind_ix;
                    crate::theme::combo("board-cond-kind").width((ui.available_width() - 4.0).max(100.0)).height(380.0).selected_text(menu.get(draft.kind_ix).map(|m| m.0).unwrap_or("Regla")).show_ui(ui, |ui| {
                        for (i, (name, _)) in menu.iter().enumerate() {
                            if i == 7 || i == 12 || i == 14 || i == 18 || i == 21 {
                                ui.separator();
                            }
                            ui.selectable_value(&mut draft.kind_ix, i, *name);
                        }
                    });
                    if draft.kind_ix != before {
                        draft.rule.kind = menu[draft.kind_ix].1.clone();
                    }
                });
                match &mut draft.rule.kind {
                    CondKind::Greater(v) | CondKind::GreaterEq(v) | CondKind::Less(v) | CondKind::LessEq(v) | CondKind::Equal(v) | CondKind::NotEqual(v) => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Valor").size(12.0));
                            let w = crate::theme::share_w(ui, &["Valor"], 1, 4.0);
                            crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut *v, f64::NEG_INFINITY..=f64::INFINITY, ui.add(crate::units::Num::new(&mut *v).speed(0.5).max_decimals(4))));
                        });
                    }
                    CondKind::Between(a, b) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let w = crate::theme::share_w(ui, &["entre", "y"], 2, 4.0);
                            ui.label(RichText::new("entre").size(12.0));
                            crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut *a, f64::NEG_INFINITY..=f64::INFINITY, ui.add(crate::units::Num::new(&mut *a).speed(0.5).max_decimals(4))));
                            ui.label(RichText::new("y").size(12.0));
                            crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut *b, f64::NEG_INFINITY..=f64::INFINITY, ui.add(crate::units::Num::new(&mut *b).speed(0.5).max_decimals(4))));
                        });
                    }
                    CondKind::Contains(s) | CondKind::NotContains(s) | CondKind::BeginsWith(s) | CondKind::EndsWith(s) | CondKind::TextIs(s) => {
                        ui.add(egui::TextEdit::singleline(s).desired_width(f32::INFINITY).hint_text("El texto"));
                    }
                    CondKind::Top(k) | CondKind::Bottom(k) => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Cuántos").size(12.0));
                            let w = crate::theme::share_w(ui, &["Cuántos"], 1, 4.0);
                            let mut v = *k as f64;
                            if crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut v, 1.0..=1000.0, ui.add(crate::units::Num::new(&mut v).range(1.0..=1000.0).speed(0.2).max_decimals(0)))).changed() {
                                *k = v.round().max(1.0) as u32;
                            }
                        });
                    }
                    CondKind::Scale(lo, mid, hi) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("Menor").size(11.5).color(pal.muted));
                            crate::colorui::edit(ui, lo);
                            let mut with_mid = mid.is_some();
                            if crate::theme::checkbox(ui, &mut with_mid, "Medio").changed() {
                                *mid = with_mid.then(|| Rgba::hex(0xFFD60A));
                            }
                            if let Some(m) = mid.as_mut() {
                                crate::colorui::edit(ui, m);
                            }
                            ui.label(RichText::new("Mayor").size(11.5).color(pal.muted));
                            crate::colorui::edit(ui, hi);
                        });
                    }
                    CondKind::Bars(c) => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Color de las barras").size(12.0));
                            crate::colorui::edit(ui, c);
                        });
                    }
                    _ => {}
                }
                if !draft.rule.kind.by_value() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new("Relleno").size(12.0));
                        let mut c = draft.rule.fill.unwrap_or(Rgba::CLEAR);
                        if crate::colorui::edit_or_none(ui, &mut c) {
                            draft.rule.fill = (c.a > 0.0).then_some(c);
                        }
                        ui.label(RichText::new("Texto").size(12.0));
                        let mut c = draft.rule.ink.unwrap_or(Rgba::CLEAR);
                        if crate::colorui::edit_or_none(ui, &mut c) {
                            draft.rule.ink = (c.a > 0.0).then_some(c);
                        }
                        crate::theme::checkbox(ui, &mut draft.rule.bold, "Negrita");
                    });
                }
                ui.horizontal(|ui| {
                    let label = if draft.editing.is_some() { "Guardar cambios" } else { "Añadir regla" };
                    if crate::dialogs_ui::primary(ui, &pal, label) {
                        add = true;
                    }
                    if draft.editing.is_some() && crate::dialogs_ui::secondary(ui, "Nueva") {
                        draft = CondDraft::new();
                    }
                });
                // The usual ones.
                ui.label(RichText::new("Ya hechas").size(11.0).color(pal.muted));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for (label, tip, make) in [
                        ("Negativos", "Los números menores que cero, en rojo", CondRule { kind: CondKind::Less(0.0), fill: Some(Rgba::hex(0xFFD6D1)), ink: Some(Rgba::hex(0xB3261E)), bold: false, ..Default::default() }),
                        ("Repetidos", "Los valores que se repiten, en amarillo", CondRule { kind: CondKind::Duplicates, fill: Some(Rgba::hex(0xFFE98A)), ink: Some(Rgba::hex(0x5C4400)), bold: false, ..Default::default() }),
                        ("Semáforo", "Rojo, amarillo y verde según el valor", CondRule { kind: CondKind::Scale(Rgba::hex(0xFF8F86), Some(Rgba::hex(0xFFE27A)), Rgba::hex(0x7BDC8E)), fill: None, ink: None, bold: false, ..Default::default() }),
                        ("Barras", "Una barra en cada celda, más larga cuanto mayor el valor", CondRule { kind: CondKind::Bars(Rgba::hex(0x7FB6FF)), fill: None, ink: None, bold: false, ..Default::default() }),
                        ("Los 3 mayores", "Las tres celdas de mayor valor, en negrita y verde", CondRule { kind: CondKind::Top(3), fill: Some(Rgba::hex(0xCFF0D6)), ink: Some(Rgba::hex(0x14532D)), bold: true, ..Default::default() }),
                    ] {
                        if ui.small_button(label).tip(tip).clicked() {
                            quick = Some(make);
                        }
                    }
                });
            });
            if !t0.cond.is_empty() && ui.button("Quitar todas las reglas").clicked() {
                clear = true;
            }
        });
        if let Some(i) = load {
            if let Some(rule) = t0.cond.get(i) {
                let ix = match &rule.kind {
                    CondKind::Scale(_, Some(_), _) => 22,
                    k => menu.iter().position(|m| std::mem::discriminant(&m.1) == std::mem::discriminant(k)).unwrap_or(0),
                };
                draft = CondDraft { rule: rule.clone(), editing: Some(i), kind_ix: ix };
            }
        }
        if let Some(mut rule) = quick {
            if let Some(r) = target {
                rule.range = r;
                self.table_edit(id, "Formato condicional", |tb| tb.cond.push(rule));
            }
        }
        if add {
            let mut rule = draft.rule.clone();
            match (draft.editing, target) {
                (Some(i), _) => {
                    // A rule changed keeps the cells it had.
                    if let Some(old) = t0.cond.get(i) {
                        rule.range = old.range;
                    }
                    self.table_edit(id, "Cambiar regla", |tb| {
                        if i < tb.cond.len() {
                            tb.cond[i] = rule;
                        }
                    });
                    draft = CondDraft::new();
                }
                (None, Some(r)) => {
                    rule.range = r;
                    self.table_edit(id, "Formato condicional", |tb| tb.cond.push(rule));
                }
                _ => {}
            }
        }
        if let Some(i) = remove {
            self.table_edit(id, "Quitar regla", |tb| {
                if i < tb.cond.len() {
                    tb.cond.remove(i);
                }
            });
            if draft.editing == Some(i) {
                draft = CondDraft::new();
            }
        }
        if clear {
            self.table_edit(id, "Quitar las reglas", |tb| tb.cond.clear());
            draft = CondDraft::new();
        }
        ui.data_mut(|d| d.insert_temp(key, draft));
    }

    /// «Datos»: what the chosen cells add up to, the autosum and CSV in and out.
    fn board_data_card(&mut self, ui: &mut egui::Ui, id: u64, t0: &TableData, range: Option<(usize, usize, usize, usize)>) {
        let pal = self.pal;
        let mut sum_cell: Option<(usize, usize, String)> = None;
        let mut copy = false;
        let mut save = false;
        let mut paste = false;
        let mut sep = SEP.with(|s| s.get());
        crate::theme::section(ui, &pal, "Datos y resumen", None, |ui| {
            if let Some((ra, ca, rb, cb)) = range {
                let s = stats(t0, ra, ca, rb, cb);
                let n = |v: f64| crate::formulas::fmt_num(v);
                if s.numbers == 0 {
                    ui.label(RichText::new(if s.filled == 0 { "Las celdas elegidas están vacías.".to_string() } else { format!("{} con texto", s.filled) }).size(11.5).color(pal.muted));
                } else {
                    egui::Grid::new("board-stats").num_columns(2).spacing([14.0, 2.0]).show(ui, |ui| {
                        for (name, value) in [("Suma", n(s.sum)), ("Promedio", s.average().map(n).unwrap_or_default()), ("Mínimo", n(s.min)), ("Máximo", n(s.max)), ("Números", s.numbers.to_string())] {
                            ui.label(RichText::new(name).size(11.5).color(pal.muted));
                            ui.label(RichText::new(value).size(11.5).color(pal.ink));
                            ui.end_row();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = crate::theme::share_w(ui, &[], 2, 4.0);
                    let auto = autosum(t0, ra, ca, rb, cb);
                    ui.add_enabled_ui(auto.is_some() && s.numbers > 0, |ui| {
                        if crate::theme::fit_button(ui, w, "Autosuma").tip("Escribe la suma de las celdas elegidas en la celda de debajo (o de al lado)").clicked() {
                            sum_cell = auto.clone();
                        }
                    });
                    if crate::theme::fit_button(ui, w, "Pegar datos").tip("Los datos copiados de una hoja de cálculo o un CSV, desde la celda elegida").clicked() {
                        paste = true;
                    }
                });
            } else {
                crate::theme::note(ui, "Elige celdas para ver su suma, su promedio y sus mínimos y máximos.");
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("CSV · separador").size(12.0));
                let shown = match sep {
                    Sep::Semi => "Punto y coma",
                    Sep::Comma => "Coma",
                    Sep::Tab => "Tabulador",
                };
                crate::theme::combo("board-csv-sep").width((ui.available_width() - 4.0).max(80.0)).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut sep, Sep::Semi, "Punto y coma");
                    ui.selectable_value(&mut sep, Sep::Comma, "Coma");
                    ui.selectable_value(&mut sep, Sep::Tab, "Tabulador");
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = crate::theme::share_w(ui, &[], 2, 4.0);
                if crate::theme::fit_button(ui, w, "Copiar CSV").tip("Los datos de la tabla como texto, para pegarlos en una hoja de cálculo").clicked() {
                    copy = true;
                }
                if crate::theme::fit_button(ui, w, "Guardar CSV…").tip("Un archivo CSV con lo que muestran las celdas").clicked() {
                    save = true;
                }
            });
        });
        SEP.with(|s| s.set(sep));
        let now = self.graph.now;
        if let Some((r, c, f)) = sum_cell {
            self.table_edit(id, "Autosuma", |tb| tb.set_cell(r, c, &f));
            self.table_cell = Some((id, r, c));
            self.table_cell_end = None;
        }
        if copy {
            crate::fileio::set_clipboard_text(&to_csv(t0, self.board_csv_sep()));
            self.notify("Datos copiados.", now);
        }
        if save {
            let name = if t0.name.trim().is_empty() { "tabla".to_string() } else { t0.name.trim().to_string() };
            crate::modulos1::ask_save(crate::modulos1::Ask::TableCsvOut(id), "Guardar CSV", &format!("{name}.csv"), "CSV", &["csv"]);
        }
        if paste {
            match (crate::modulos1::clipboard_text(), range) {
                (Some(text), Some((ra, ca, ..))) if !text.trim().is_empty() => {
                    let rows = parse_csv(&text);
                    let (n, m) = (rows.len(), rows.iter().map(|r| r.len()).max().unwrap_or(0));
                    self.table_edit(id, "Pegar datos", |tb| {
                        paste_rows(tb, (ra, ca), &rows);
                    });
                    self.notify(format!("Pegadas {n} filas y {m} columnas."), now);
                }
                _ => self.notify("No hay datos que pegar.", now),
            }
        }
    }
}

thread_local! {
    static SEP: std::cell::Cell<Sep> = const { std::cell::Cell::new(Sep::Semi) };
}

/// A section that starts folded: until it is opened (or asked for) it shows only its title.
fn start_folded(ui: &egui::Ui, title: &str) {
    let key = ui.scope_id().with(("section-open", title));
    if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
        ui.data_mut(|d| d.insert_temp(key, false));
    }
}

/// A rule's chip: its fill with its text colour as an «A», or its colours as a ramp or a bar.
fn paint_rule_chip(ui: &egui::Ui, r: egui::Rect, rule: &CondRule) {
    let c32 = |c: Rgba| {
        let [r, g, b, a] = c.to_u8();
        egui::Color32::from_rgba_unmultiplied(r, g, b, a)
    };
    let p = ui.painter();
    match &rule.kind {
        CondKind::Scale(lo, mid, hi) => {
            let n = 8;
            for i in 0..n {
                let u = i as f32 / (n - 1) as f32;
                let col = match mid {
                    Some(m) if u < 0.5 => mix_c(*lo, *m, u * 2.0),
                    Some(m) => mix_c(*m, *hi, (u - 0.5) * 2.0),
                    None => mix_c(*lo, *hi, u),
                };
                let cell = egui::Rect::from_min_max(egui::pos2(r.left() + r.width() * i as f32 / n as f32, r.top()), egui::pos2(r.left() + r.width() * (i + 1) as f32 / n as f32, r.bottom()));
                p.rect_filled(cell, 0.0, c32(col));
            }
        }
        CondKind::Bars(c) => {
            p.rect_filled(r, 3.0, egui::Color32::from_gray(235));
            p.rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(r.left() + r.width() * 0.7, r.bottom())), 3.0, c32(*c));
        }
        _ => {
            p.rect_filled(r, 3.0, rule.fill.map(c32).unwrap_or(egui::Color32::from_gray(235)));
            p.text(r.center(), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(11.0), rule.ink.map(c32).unwrap_or(egui::Color32::from_gray(90)));
        }
    }
    p.rect_stroke(r, 3.0, egui::Stroke::new(0.8, egui::Color32::from_black_alpha(50)), egui::StrokeKind::Inside);
}

fn mix_c(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: 1.0 }
}
