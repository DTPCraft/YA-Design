//! Board's «Ordenar y filtrar»: the table sorted by a column from the options (as its column menu
//! does), and a filter that makes a new table of the rows that meet a condition.

use crate::app::App;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText};

/// What a row's cell has to be for the row to stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Equal,
    NotEqual,
    Contains,
    NotContains,
    Begins,
    Ends,
    Greater,
    GreaterEq,
    Less,
    LessEq,
    Empty,
    NotEmpty,
}

impl Cond {
    pub const ALL: [Cond; 12] = [Cond::Equal, Cond::NotEqual, Cond::Contains, Cond::NotContains, Cond::Begins, Cond::Ends, Cond::Greater, Cond::GreaterEq, Cond::Less, Cond::LessEq, Cond::Empty, Cond::NotEmpty];
    pub fn name(self) -> &'static str {
        match self {
            Cond::Equal => "es igual a",
            Cond::NotEqual => "es distinto de",
            Cond::Contains => "contiene",
            Cond::NotContains => "no contiene",
            Cond::Begins => "empieza por",
            Cond::Ends => "termina en",
            Cond::Greater => "es mayor que",
            Cond::GreaterEq => "es mayor o igual que",
            Cond::Less => "es menor que",
            Cond::LessEq => "es menor o igual que",
            Cond::Empty => "está vacía",
            Cond::NotEmpty => "no está vacía",
        }
    }
    fn needs_value(self) -> bool {
        !matches!(self, Cond::Empty | Cond::NotEmpty)
    }
}

/// Text without capitals or accents, to compare.
fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

/// The body rows of `t` whose column `col` meets the condition (numbers compare as numbers when
/// the cell and the value are both numbers; text without capitals or accents).
pub fn matching_rows(t: &TableData, col: usize, cond: Cond, value: &str) -> Vec<usize> {
    let want_num = crate::chart::parse_number(value);
    let want = fold(value);
    (t.header_count()..t.rows)
        .filter(|&r| {
            let shown = t.display(r, col);
            let text = fold(&shown);
            let num = crate::boardfmt::cell_number(t, r, col).or_else(|| crate::chart::parse_number(&shown));
            let order = |f: fn(std::cmp::Ordering) -> bool| matches!((num, want_num), (Some(a), Some(b)) if f(a.total_cmp(&b)));
            let same = match (num, want_num) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                _ => text == want,
            };
            match cond {
                Cond::Empty => shown.trim().is_empty(),
                Cond::NotEmpty => !shown.trim().is_empty(),
                Cond::Equal => same,
                Cond::NotEqual => !same,
                Cond::Contains => text.contains(&want),
                Cond::NotContains => !text.contains(&want),
                Cond::Begins => text.starts_with(&want),
                Cond::Ends => text.ends_with(&want),
                Cond::Greater => order(|o| o.is_gt()),
                Cond::GreaterEq => order(|o| o.is_ge()),
                Cond::Less => order(|o| o.is_lt()),
                Cond::LessEq => order(|o| o.is_le()),
            }
        })
        .collect()
}

/// The text of a filtered table: its header rows (the columns' letters when it has none), then the
/// `rows` chosen, each cell as it is shown.
pub fn rows_of(t: &TableData, rows: &[usize]) -> Vec<Vec<String>> {
    let head = t.header_count();
    let mut out: Vec<Vec<String>> = vec![];
    if head == 0 {
        out.push((0..t.cols).map(crate::formulas::col_name).collect());
    }
    for r in (0..head).chain(rows.iter().copied()) {
        out.push((0..t.cols).map(|c| t.display(r, c)).collect());
    }
    out
}

/// What the card keeps between frames: the column (None: the chosen cell's), the condition and its
/// value.
#[derive(Clone, Debug)]
struct Draft {
    col: Option<usize>,
    cond: Cond,
    value: String,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { col: None, cond: Cond::Greater, value: String::new() }
    }
}

impl App {
    /// «Ordenar y filtrar»: the table in order by a column, or a new table of the rows that meet a
    /// condition.
    pub(crate) fn board_sort_card(&mut self, ui: &mut egui::Ui, id: u64, t0: &TableData, range: Option<(usize, usize, usize, usize)>) {
        let pal = self.pal;
        let key = egui::Id::unique(("board-filter-draft", id));
        let mut d: Draft = ui.data(|x| x.get_temp(key)).unwrap_or_default();
        let col = d.col.or(range.map(|r| r.1)).unwrap_or(0).min(t0.cols.saturating_sub(1));
        let mut sort: Option<bool> = None;
        let mut make = false;
        let head = t0.header_count();
        let label = |c: usize| {
            let name = crate::formulas::col_name(c);
            let h = if head > 0 { t0.display(head - 1, c) } else { String::new() };
            if h.trim().is_empty() {
                format!("Columna {name}")
            } else {
                format!("{name} · {}", h.trim().chars().take(22).collect::<String>())
            }
        };
        let found = matching_rows(t0, col, d.cond, &d.value);
        let ready = !d.cond.needs_value() || !d.value.trim().is_empty();
        crate::theme::section(ui, &pal, "Ordenar y filtrar", None, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Columna").size(12.0));
                crate::theme::combo("board-sort-col").width((ui.available_width() - 4.0).max(100.0)).height(320.0).selected_text(label(col)).show_ui(ui, |ui| {
                    for c in 0..t0.cols {
                        if ui.selectable_label(col == c, label(c)).clicked() {
                            d.col = Some(c);
                        }
                    }
                });
            });
            ui.add_enabled_ui(t0.can_sort(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = crate::theme::share_w(ui, &[], 2, 4.0);
                    if crate::theme::fit_button(ui, w, "A → Z").tip("Ordena las filas por esta columna: de menor a mayor").clicked() {
                        sort = Some(true);
                    }
                    if crate::theme::fit_button(ui, w, "Z → A").tip("Ordena las filas por esta columna: de mayor a menor").clicked() {
                        sort = Some(false);
                    }
                });
            });
            if !t0.can_sort() {
                crate::theme::note(ui, "Una tabla con celdas combinadas en sus filas no se puede ordenar.");
            }
            ui.label(RichText::new("Filtrar las filas donde la columna").size(11.0).color(pal.muted));
            crate::theme::combo("board-filter-cond").width((ui.available_width() - 4.0).max(100.0)).selected_text(d.cond.name()).show_ui(ui, |ui| {
                for c in Cond::ALL {
                    ui.selectable_value(&mut d.cond, c, c.name());
                }
            });
            if d.cond.needs_value() {
                ui.add(egui::TextEdit::singleline(&mut d.value).desired_width(f32::INFINITY).hint_text("Valor"));
            }
            let body = t0.rows.saturating_sub(head);
            ui.label(RichText::new(if ready { format!("Cumplen {} de {} filas", found.len(), body) } else { "Escribe el valor para filtrar".to_string() }).size(11.0).color(pal.muted));
            let bw = ui.available_width();
            ui.add_enabled_ui(ready && !found.is_empty(), |ui| {
                if crate::theme::fit_button(ui, bw, "Crear tabla con las filas").tip("Una tabla nueva con solo las filas que cumplen; la de ahora no cambia").clicked() {
                    make = true;
                }
            });
        });
        ui.data_mut(|x| x.insert_temp(key, d.clone()));
        if let Some(asc) = sort {
            self.table_edit(id, "Ordenar", |tb| {
                tb.sort_rows(col, asc);
            });
        }
        if make {
            let rows = rows_of(t0, &found);
            let name = if t0.name.trim().is_empty() { "Tabla".to_string() } else { t0.name.trim().to_string() };
            self.board_table_from_rows(&rows, &format!("{name} (filtrada)"), "Filtrar la tabla", |n, c| format!("Tabla filtrada: {n} filas y {c} columnas."));
        }
    }
}

/// The self test's checks of the filter.
pub fn self_checks() -> Vec<(String, bool)> {
    let text = |rows: &[&[&str]]| rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect::<Vec<_>>()).collect::<Vec<_>>();
    let rows = text(&[&["Producto", "Unidades"], &["Cuadernos", "120"], &["Lápices", "300"], &["Carpetas", "75"], &["Cuadernos grandes", "40"], &["Gomas", ""]]);
    let Some(t) = crate::boardfmt::table_from_rows(&rows) else { return vec![("tablas: el filtro de filas".to_string(), false)] };
    let f = |col, cond, v: &str| matching_rows(&t, col, cond, v);
    let ok = f(1, Cond::Greater, "100") == [1, 2]
        && f(1, Cond::LessEq, "75") == [3, 4]
        && f(0, Cond::Contains, "CUADERNO") == [1, 4]
        && f(0, Cond::Equal, "lapices") == [2]
        && f(0, Cond::Begins, "go") == [5]
        && f(1, Cond::Empty, "") == [5]
        && f(1, Cond::NotEmpty, "") == [1, 2, 3, 4]
        && f(0, Cond::NotContains, "cuaderno") == [2, 3, 5];
    let made = rows_of(&t, &f(1, Cond::Greater, "100"));
    vec![(format!("tablas: el filtro deja las filas que cumplen, con su encabezado ({} filas en la tabla nueva)", made.len()), ok && made.len() == 3 && made[0][0] == "Producto" && made[2][0] == "Lápices")]
}
