//! Code's later additions: a QR with a clear area in the middle for a logo (and the check of how
//! much of its error correction that takes), a text under the code and a frame round it, the
//! reading check (contrast, size, margin), and a series of codes made from a list or numbered.

use crate::app::App;
use crate::codes::{Code, CodeBuilt, CodeKind};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText};
use kurbo::{Affine, Point, Rect};

/// How well a thing about the code stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Good,
    Warn,
    Bad,
}

/// The relative luminance of a colour (WCAG), 0 to 1.
fn luminance(c: Rgba) -> f64 {
    let lin = |v: f32| {
        let v = f64::from(v.clamp(0.0, 1.0));
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// How much of what a QR code corrects its clear area uses: 0 to 1 and over, and how it stands.
pub fn hole_use(built: &CodeBuilt) -> Option<(f64, Level)> {
    let (_, worst, corrects) = built.hole_damage?;
    let used = worst as f64 / corrects.max(1) as f64;
    let level = if used <= 0.6 {
        Level::Good
    } else if used <= 0.9 {
        Level::Warn
    } else {
        Level::Bad
    };
    Some((used, level))
}

/// What to look at before printing or showing a code: contrast, the module's size, the margin,
/// the bars' height and, for a QR, what its logo area costs. Each with how it stands.
pub fn reading_check(code: &Code, ink: Rgba, built: &CodeBuilt) -> Vec<(Level, String)> {
    let mut out = vec![];
    if let Some(e) = &built.error {
        out.push((Level::Bad, e.clone()));
        return out;
    }
    let mm = |pt: f64| pt * 25.4 / 72.0;
    // Ink against the background.
    if code.bg.a < 0.5 {
        out.push((Level::Warn, "Sin fondo: se lee sobre lo que haya detrás, que debe ser claro y liso.".to_string()));
    } else {
        let (li, lb) = (luminance(ink), luminance(code.bg));
        let ratio = (li.max(lb) + 0.05) / (li.min(lb) + 0.05);
        if li > lb {
            out.push((Level::Warn, "Código claro sobre fondo oscuro: muchos lectores no lo leen. Mejor oscuro sobre claro.".to_string()));
        } else if ratio < 3.0 {
            out.push((Level::Bad, format!("Poco contraste ({ratio:.1}:1): no se leerá bien. Usa un color más oscuro o un fondo más claro.")));
        } else if ratio < 5.0 {
            out.push((Level::Warn, format!("Contraste justo ({ratio:.1}:1): con poca luz puede fallar.")));
        } else {
            out.push((Level::Good, format!("Buen contraste ({ratio:.0}:1).")));
        }
    }
    // The smallest bar or module, as printed.
    let m = mm(code.module);
    let name = if code.kind.is_2d() { "El módulo" } else { "La barra estrecha" };
    if m < 0.19 {
        out.push((Level::Bad, format!("{name} mide {m:.2} mm: demasiado fino para imprimirse con nitidez. Hazlo mayor.")));
    } else if m < 0.33 && !code.kind.is_postal() {
        out.push((Level::Warn, format!("{name} mide {m:.2} mm: está en el límite de una impresora de oficina; mejor 0,33 mm o más.")));
    } else {
        out.push((Level::Good, format!("{name} mide {m:.2} mm: se imprime con nitidez.")));
    }
    // The whole size.
    if code.kind.is_2d() && mm(built.w.min(built.h)) < 15.0 {
        out.push((Level::Warn, format!("Mide {:.0} mm de lado: un móvil necesita verlo a unos 2 cm o más de ancho.", mm(built.w.min(built.h)))));
    }
    if !code.quiet {
        out.push((Level::Warn, "Sin margen de silencio: algunos lectores no encuentran dónde empieza.".to_string()));
    }
    if !code.kind.is_2d() && !code.kind.is_postal() && code.height < built.w * 0.12 {
        out.push((Level::Warn, "Barras muy bajas: el lector tiene que cruzarlas enteras; haz el código más alto.".to_string()));
    }
    // A QR's logo area.
    if let Some((used, level)) = hole_use(built) {
        let text = match level {
            Level::Good => format!("Con el hueco del logotipo usa el {:.0} % de lo que corrige el código: seguro.", used * 100.0),
            Level::Warn => format!("Con el hueco del logotipo usa el {:.0} % de lo que corrige el código: justo. Hazlo más pequeño o sube la corrección.", used * 100.0),
            Level::Bad => format!("El hueco del logotipo estropea más de lo que el código corrige ({:.0} %): puede no leerse. Hazlo más pequeño.", used * 100.0),
        };
        out.push((level, text));
        if code.ecc < 3 {
            out.push((Level::Warn, "Con un logotipo conviene la corrección H (30 %).".to_string()));
        }
    }
    if out.iter().all(|(l, _)| *l == Level::Good) {
        out.push((Level::Good, "Todo en orden para imprimirlo y leerlo.".to_string()));
    }
    out
}

/// A series of codes: a list of data, or a numbered run.
#[derive(Clone, Debug)]
struct Series {
    numbered: bool,
    list: String,
    prefix: String,
    start: f64,
    count: f64,
    digits: f64,
    suffix: String,
    cols: f64,
    gap: f64,
}

impl Default for Series {
    fn default() -> Self {
        Series { numbered: false, list: String::new(), prefix: "PIEZA-".into(), start: 1.0, count: 12.0, digits: 4.0, suffix: String::new(), cols: 4.0, gap: 14.0 }
    }
}

impl Series {
    /// What each code holds.
    fn entries(&self) -> Vec<String> {
        if self.numbered {
            let (start, count, digits) = (self.start.max(0.0) as u64, self.count.clamp(1.0, 2000.0) as u64, self.digits.clamp(1.0, 12.0) as usize);
            (0..count).map(|i| format!("{}{:0width$}{}", self.prefix, start + i, self.suffix, width = digits)).collect()
        } else {
            self.list.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).map(|l| l.to_string()).take(2000).collect()
        }
    }
}

/// The text of each code in a CSV or list: its first column.
pub fn first_column(text: &str) -> String {
    crate::boardfmt::parse_csv(text).into_iter().filter_map(|r| r.into_iter().next()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

impl App {
    /// The cards after «Aspecto»: the logo area and the text and frame, the reading check and the
    /// series. `code` is the one worked on (the draft or the chosen), its changes are kept by the caller.
    pub(crate) fn code_extras(&mut self, ui: &mut egui::Ui, code: &mut Code, ink: Rgba, target: Option<u64>, built: &CodeBuilt) {
        let pal = self.pal;
        let matrix = matches!(code.kind, CodeKind::Qr | CodeKind::DataMatrix | CodeKind::Pdf417 | CodeKind::Aztec);
        let mut logo = false;
        if matrix {
            crate::theme::section(ui, &pal, "Logotipo y marco", None, |ui| {
                if code.kind == CodeKind::Qr {
                    let mut pct = f64::from(code.hole);
                    if crate::theme::pslider(ui, "Hueco para el logotipo", &mut pct, 0.0..=35.0, " %", 0, false).tip("Deja libre el centro del QR, para poner ahí un logotipo; la corrección de errores compensa lo que tapa").changed() {
                        let was = code.hole;
                        code.hole = pct.round() as u8;
                        if was == 0 && code.hole > 0 {
                            // A logo asks for the highest correction.
                            code.ecc = 3;
                        }
                    }
                    if code.hole > 0 {
                        ui.label(RichText::new("Forma del hueco").size(11.0).color(pal.muted));
                        let w = ui.available_width();
                        crate::theme::segmented(ui, &pal, &mut code.hole_shape, &[(0, "Cuadrado"), (1, "Redondo")], w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("Texto").size(12.0));
                            let mut s = code.centre.clone();
                            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(f32::INFINITY).hint_text("Opcional, en el centro")).changed() {
                                code.centre = s.chars().take(8).collect();
                            }
                        });
                        match hole_use(built) {
                            Some((used, level)) => {
                                let (color, word) = match level {
                                    Level::Good => (pal.accent, "seguro"),
                                    Level::Warn => (egui::Color32::from_rgb(0xE0, 0x9A, 0x10), "justo"),
                                    Level::Bad => (pal.warn, "peligroso"),
                                };
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.5, color);
                                    ui.add(egui::Label::new(RichText::new(format!("Usa el {:.0} % de lo que corrige: {word}.", used * 100.0)).size(11.5).color(pal.ink)).wrap());
                                });
                            }
                            None => {
                                ui.label(RichText::new("El hueco necesita datos válidos.").size(11.0).color(pal.muted));
                            }
                        }
                        if code.ecc < 3 && ui.button("Subir la corrección a H (30 %)").tip("La más alta: tolera lo que tapa un logotipo").clicked() {
                            code.ecc = 3;
                        }
                        ui.add_enabled_ui(target.is_some(), |ui| {
                            if ui.button("Poner un logotipo…").tip("Elige una imagen o un SVG: queda en el hueco, a su medida").clicked() {
                                logo = true;
                            }
                        });
                        if target.is_none() {
                            crate::theme::note(ui, "Inserta el código en el Lienzo para poner el logotipo en su hueco.");
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Bajo el código").size(12.0));
                    ui.add(egui::TextEdit::singleline(&mut code.caption).desired_width(f32::INFINITY).hint_text("Ej.: Escanéame"));
                });
                crate::theme::checkbox(ui, &mut code.frame, "Marco redondeado").tip("Un marco alrededor del código y de su texto");
            });
        }
        // The reading check.
        crate::theme::section(ui, &pal, "Comprobar lectura", None, |ui| {
            for (level, text) in reading_check(code, ink, built) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let color = match level {
                        Level::Good => egui::Color32::from_rgb(0x30, 0xB0, 0x50),
                        Level::Warn => egui::Color32::from_rgb(0xE0, 0x9A, 0x10),
                        Level::Bad => pal.warn,
                    };
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(egui::pos2(r.center().x, r.top() + 7.0), 4.0, color);
                    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(pal.ink)).wrap());
                });
            }
        });
        self.code_series_card(ui, code, ink);
        if logo {
            if let Some(id) = target {
                let mut exts: Vec<&str> = crate::imgformats::READ_EXTS.to_vec();
                exts.push("svg");
                crate::modulos1::ask_open(crate::modulos1::Ask::CodeLogo(id), "Logotipo", "Imágenes y SVG", &exts);
            }
        }
    }

    /// «Serie de códigos»: many codes like this one, from a list or numbered, laid out in a grid.
    fn code_series_card(&mut self, ui: &mut egui::Ui, code: &Code, ink: Rgba) {
        let pal = self.pal;
        let key = egui::Id::unique("code-series-draft");
        let mut s: Series = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let mut make = false;
        let mut load = false;
        let in_list = crate::modulos1::take_code_list();
        if let Some(text) = in_list {
            s.list = first_column(&text);
            s.numbered = false;
        }
        crate::theme::section(ui, &pal, "Serie de códigos", None, |ui| {
            let w = ui.available_width();
            crate::theme::segmented(ui, &pal, &mut s.numbered, &[(false, "Una lista"), (true, "Numerada")], w);
            if s.numbered {
                egui::Grid::new("code-series-grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new("Prefijo").size(12.0));
                    ui.add(egui::TextEdit::singleline(&mut s.prefix).desired_width(f32::INFINITY));
                    ui.end_row();
                    ui.label(RichText::new("Desde").size(12.0));
                    crate::theme::num_field!(ui, &mut s.start, 0.0..=999_999_999.0, ui.add(crate::units::Num::new(&mut s.start).range(0.0..=999_999_999.0).speed(1.0).max_decimals(0)));
                    ui.end_row();
                    ui.label(RichText::new("Cantidad").size(12.0));
                    crate::theme::num_field!(ui, &mut s.count, 1.0..=2000.0, ui.add(crate::units::Num::new(&mut s.count).range(1.0..=2000.0).speed(0.5).max_decimals(0)));
                    ui.end_row();
                    ui.label(RichText::new("Cifras").size(12.0));
                    crate::theme::num_field!(ui, &mut s.digits, 1.0..=12.0, ui.add(crate::units::Num::new(&mut s.digits).range(1.0..=12.0).speed(0.1).max_decimals(0)));
                    ui.end_row();
                    ui.label(RichText::new("Sufijo").size(12.0));
                    ui.add(egui::TextEdit::singleline(&mut s.suffix).desired_width(f32::INFINITY));
                    ui.end_row();
                });
            } else {
                ui.add(egui::TextEdit::multiline(&mut s.list).desired_rows(5).desired_width(f32::INFINITY).hint_text("Un dato por línea"));
                if ui.button("Cargar de un archivo…").tip("La primera columna de un CSV, o un texto con una línea por código").clicked() {
                    load = true;
                }
            }
            let entries = s.entries();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Columnas").size(12.0));
                let fw = crate::theme::share_w(ui, &["Columnas", "Separación"], 2, 6.0).min(80.0);
                crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut s.cols, 1.0..=40.0, ui.add(crate::units::Num::new(&mut s.cols).range(1.0..=40.0).speed(0.1).max_decimals(0))));
                ui.label(RichText::new("Separación").size(12.0));
                crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut s.gap, 0.0..=200.0, ui.add(crate::units::Num::new(&mut s.gap).range(0.0..=200.0).speed(0.5).max_decimals(0).suffix(" pt"))));
            });
            if let (Some(a), Some(b)) = (entries.first(), entries.last()) {
                let text = if entries.len() == 1 { format!("1 código: {a}") } else { format!("{} códigos: {a} … {b}", entries.len()) };
                ui.add(egui::Label::new(RichText::new(text).size(11.0).color(pal.muted)).truncate());
            }
            ui.add_enabled_ui(!entries.is_empty(), |ui| {
                if crate::dialogs_ui::primary(ui, &pal, "Crear la serie") {
                    make = true;
                }
            });        });
        if load {
            crate::modulos1::ask_open(crate::modulos1::Ask::CodeList, "Lista para la serie", "Datos (CSV, TXT)", &["csv", "tsv", "txt"]);
        }
        if make {
            let entries = s.entries();
            self.code_make_series(code, ink, &entries, s.cols.round().max(1.0) as usize, s.gap);
        }
        ui.data_mut(|d| d.insert_temp(key, s));
    }

    /// The codes of a series on the page, in a grid, as many pages as they take.
    pub(crate) fn code_make_series(&mut self, code: &Code, ink: Rgba, entries: &[String], cols: usize, gap: f64) {
        let now = self.graph.now;
        let mut made: Vec<(String, Code, f64, f64)> = vec![];
        let mut skipped = 0usize;
        let mut first_bad = String::new();
        for e in entries {
            let mut c = code.clone();
            c.built = None;
            c.data = e.clone();
            c.fields = vec![e.clone()];
            c.content = 0;
            let b = c.outline(&self.fonts);
            if let Some(err) = &b.error {
                skipped += 1;
                if first_bad.is_empty() {
                    first_bad = format!("«{e}»: {err}");
                }
                continue;
            }
            made.push((e.clone(), c, b.w, b.h));
        }
        if made.is_empty() {
            self.notify(if first_bad.is_empty() { "No hay datos para la serie.".to_string() } else { format!("Ningún dato vale para este código. {first_bad}") }, now);
            return;
        }
        let (cw, ch) = made.iter().fold((0.0f64, 0.0f64), |a, m| (a.0.max(m.2), a.1.max(m.3)));
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let Some(pg) = tab.pages().get(page).cloned() else { return };
        let margins = pg.margins;
        let content_w = (pg.w - margins[1] - margins[3]).max(cw);
        let content_h = (pg.h - margins[0] - margins[2]).max(ch);
        // As many columns as were asked for, fewer when they don't fit the page's width.
        let fit = (((content_w + gap) / (cw + gap)).floor() as usize).max(1);
        let cols = cols.min(fit).max(1);
        let rows_per_page = (((content_h + gap) / (ch + gap)).floor() as usize).max(1);
        let per_page = cols * rows_per_page;
        let total = made.len();
        let name = format!("Código {}", code.kind.name());
        let mut ids = vec![];
        let (x0, y0) = (margins[1], margins[0]);
        let kind_name = name.clone();
        self.edit("Serie de códigos", |t| {
            for (k, (entry, c, w, h)) in made.into_iter().enumerate() {
                let (pi, within) = (page + k / per_page, k % per_page);
                while t.pages().len() <= pi {
                    let id = t.doc.new_id();
                    let mut p = Page::new(id, "", pg.w, pg.h);
                    p.margins = pg.margins;
                    p.columns = pg.columns;
                    p.gutter = pg.gutter;
                    p.master = pg.master;
                    p.bg = pg.bg;
                    let lid = t.doc.new_id();
                    p.layers.push(Node::new(lid, "Capa 1", Kind::Group));
                    let masters = t.masters_view;
                    t.doc.page_list_mut(masters).push(p);
                    crate::ops::renumber(&mut t.doc);
                }
                let (col, row) = (within % cols, within / cols);
                let at = Point::new(x0 + col as f64 * (cw + gap) + (cw - w) / 2.0, y0 + row as f64 * (ch + gap) + (ch - h) / 2.0);
                let id = t.doc.new_id();
                let short: String = entry.chars().take(24).collect();
                let node = Node::new(id, &format!("{kind_name} · {short}"), Kind::Shape(ShapeData { geom: Geom::Code(Box::new(c)), fill: Paint::Solid(ink), stroke: StrokeStyle::default(), xf: Xf::translate(at.x, at.y), frame: false }));
                t.insert(pi, node);
                ids.push(id);
            }
            t.page = page;
            t.sel = ids.clone();
        });
        let pages = total.div_ceil(per_page);
        let extra = if skipped > 0 { format!(" {skipped} datos no valían para este código ({first_bad}).") } else { String::new() };
        self.notify(format!("Serie creada: {total} códigos en {pages} {}.{extra}", if pages == 1 { "Lienzo" } else { "Lienzos" }), now);
    }

    /// A logo chosen for a QR's clear area: placed, then fitted into the area (80 % of it).
    pub(crate) fn code_logo_loaded(&mut self, code_id: u64, path: &std::path::Path) {
        let now = self.graph.now;
        let Some((target, page)) = self.tab().and_then(|t| {
            let n = t.doc.get(code_id)?;
            let Kind::Shape(s) = &n.kind else { return None };
            let Geom::Code(c) = &s.geom else { return None };
            Some((hole_rect_in(s.xf.a(), &c.outline(&self.fonts))?, t.page_of(code_id)?))
        }) else {
            self.notify("El código ya no tiene hueco para el logotipo.", now);
            return;
        };
        let before: std::collections::HashSet<u64> = self.tab().map(|t| all_ids(&t.doc).into_iter().collect()).unwrap_or_default();
        self.place_path(path, page, now);
        // What came in: the container made first (a picture, or the group of an SVG's objects).
        let Some(new_id) = self.tab().and_then(|t| all_ids(&t.doc).into_iter().filter(|i| !before.contains(i)).min()) else { return };
        self.edit("Logotipo en el hueco", |t| {
            if let Some(n) = t.doc.get_mut(new_id) {
                let Some(b) = n.page_bounds() else { return };
                let k = (target.width() * 0.8 / b.width().max(1e-6)).min(target.height() * 0.8 / b.height().max(1e-6));
                let m = Affine::translate(target.center().to_vec2()) * Affine::scale(k) * Affine::translate(-b.center().to_vec2());
                crate::tools::resize_node(n, m, true);
            }
            t.sel = vec![new_id];
        });
        self.notify("Logotipo puesto en el hueco del código.", now);
    }
}

/// Every object's id in a document.
fn all_ids(doc: &Document) -> Vec<u64> {
    let mut out = vec![];
    fn walk(n: &Node, out: &mut Vec<u64>) {
        out.push(n.id);
        for c in &n.children {
            walk(c, out);
        }
    }
    for p in &doc.pages {
        for l in &p.layers {
            walk(l, &mut out);
        }
    }
    out
}

/// A rectangle for a code's clear area in page units, for the checks.
pub fn hole_rect_in(xf: Affine, built: &CodeBuilt) -> Option<Rect> {
    built.hole.map(|h| xf.transform_rect_bbox(h))
}

/// The self test's checks of Code's later additions.
pub fn self_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::codes::content_data;
    let mut v = vec![];
    // Content forms: a calendar event and a chat with a message.
    let ev = content_data(8, &["Reunión".into(), "Oficina, planta 2".into(), "2026-12-31 18:30".into(), "2026-12-31 20:00".into(), "Traer el informe".into()]);
    let wa = content_data(9, &["+34 600 111 222".into(), "Hola mundo".into()]);
    v.push((
        "códigos: un evento de calendario y un chat de WhatsApp con su mensaje".to_string(),
        ev.contains("BEGIN:VEVENT") && ev.contains("DTSTART:20261231T183000") && ev.contains("DTEND:20261231T200000") && ev.contains("LOCATION:Oficina\\, planta 2") && wa == "https://wa.me/34600111222?text=Hola%20mundo",
    ));
    // A QR's clear area: the more it covers and the less it corrects, the more of the correction it takes.
    let qr = |ecc: u8, hole: u8| {
        let mut c = Code::new(CodeKind::Qr);
        c.data = "https://ya.design/hola-mundo".into();
        c.ecc = ecc;
        c.hole = hole;
        c.outline(fonts)
    };
    let (small, big, weak) = (qr(3, 10), qr(3, 30), qr(0, 30));
    let (us, ub, uw) = (hole_use(&small).map(|x| x.0), hole_use(&big).map(|x| x.0), hole_use(&weak).map(|x| x.0));
    v.push((
        format!("códigos: el hueco del logotipo gasta más corrección cuanto mayor y cuanto menos corrige el código ({us:?} < {ub:?} < {uw:?})"),
        matches!((us, ub, uw), (Some(a), Some(b), Some(c)) if a < b && b < c) && small.hole.is_some() && qr(3, 0).hole.is_none(),
    ));
    // The reading check warns of a pale ink and of a module too fine to print.
    let mut c = Code::new(CodeKind::Qr);
    c.module = 0.1;
    let b = c.outline(fonts);
    let pale = reading_check(&c, Rgba::hex(0xDDDDDD), &b);
    v.push(("códigos: la comprobación avisa de poco contraste y de un módulo demasiado fino".to_string(), pale.iter().filter(|(l, _)| *l == Level::Bad).count() >= 2));
    let mut ok = Code::new(CodeKind::Qr);
    ok.module = 3.0;
    let b = ok.outline(fonts);
    v.push(("códigos: un QR normal pasa la comprobación".to_string(), reading_check(&ok, Rgba::BLACK, &b).iter().all(|(l, _)| *l == Level::Good)));
    // Series: numbered, and from a list's first column.
    let s = Series { numbered: true, prefix: "A-".into(), start: 7.0, count: 3.0, digits: 3.0, suffix: "x".into(), ..Series::default() };
    v.push(("códigos: una serie numerada y una lista de la primera columna de un CSV".to_string(), s.entries() == ["A-007x", "A-008x", "A-009x"] && first_column("a;b\n c ;d\n\n") == "a\nc"));
    // The EAN add-ons: 47 and 20 modules, their start guard 1011, the digits' parities as the standard
    // gives them (52495 is G L G L L: even and odd counts of dark modules in turn).
    let modules = |kind: CodeKind, data: &str| {
        let mut c = Code::new(kind);
        c.data = data.into();
        match c.symbol() {
            Ok(crate::codes::Symbol::Linear { modules, .. }) => modules,
            _ => vec![],
        }
    };
    let five = modules(CodeKind::Ean5, "52495");
    let two = modules(CodeKind::Ean2, "05");
    let dark = |m: &[bool]| m.iter().filter(|b| **b).count();
    let groups: Vec<usize> = (0..5).map(|i| dark(&five[4 + i * 9..4 + i * 9 + 7])).collect();
    v.push((
        format!("códigos: los complementos EAN-5 y EAN-2 ({} y {} módulos; paridades de 52495: {:?})", five.len(), two.len(), groups.iter().map(|n| if n % 2 == 0 { 'G' } else { 'L' }).collect::<String>()),
        five.len() == 47 && two.len() == 20 && five[..4] == [true, false, true, true] && groups.iter().map(|n| if n % 2 == 0 { 'G' } else { 'L' }).collect::<String>() == "GLGLL" && modules(CodeKind::Ean5, "1234").is_empty(),
    ));
    v
}
