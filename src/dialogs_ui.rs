//! How the windows look and what their buttons do (first part: document windows).

use crate::app::App;
use crate::dialogs::Dialog;
use crate::model::*;
use eframe::egui::{self, Color32, RichText, Vec2};
use crate::theme::Tip;

pub fn primary(ui: &mut egui::Ui, pal: &crate::theme::Pal, text: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(pal.accent).min_size(Vec2::new(86.0, 24.0))).clicked()
}

/// `primary` with what it does as its pop-up help.
pub fn primary_tip(ui: &mut egui::Ui, pal: &crate::theme::Pal, text: &str, tip: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(pal.accent).min_size(Vec2::new(86.0, 24.0))).tip(tip).clicked()
}

/// The document's three units in one row: General (the Lienzo, positions and sizes), Trazo and
/// Texto, each a list of every unit.
pub fn units_row(ui: &mut egui::Ui, pal: &crate::theme::Pal, id: &str, general: &mut Unit, units: &mut crate::model::DocUnits, width: f32) {
    let gap = 6.0;
    let w = ((width - gap * 2.0) / 3.0).max(64.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (k, (title, tip)) in [
            ("General", "El Lienzo, las posiciones y los tamaños de los objetos"),
            ("Trazo", "Los grosores, guiones y desplazamientos de los trazados"),
            ("Texto", "El tamaño, el interlineado, las sangrías y los espacios del texto"),
        ]
        .into_iter()
        .enumerate()
        {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).size(11.0).color(pal.muted)).tip(tip);
                let u = match k {
                    0 => &mut *general,
                    1 => &mut units.stroke,
                    _ => &mut units.text,
                };
                crate::theme::combo((id, k)).width(w).wrap_mode(egui::TextWrapMode::Truncate).selected_text(u.name()).show_ui(ui, |ui| {
                    for v in Unit::ALL {
                        ui.selectable_value(u, v, v.name());
                    }
                }).response.tip(format!("{title}: {}", u.name()));
            });
        }
    });
}

pub fn secondary(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(egui::Button::new(text).min_size(Vec2::new(86.0, 24.0))).clicked()
}

pub fn unit_field(ui: &mut egui::Ui, v: &mut f64, unit: Unit, dpi: f64) -> bool {
    let k = unit.pts(dpi);
    let mut x = *v / k;
    let r = crate::theme::num_field!(ui, &mut x, 0.01..=100000.0, ui.add(crate::units::Num::new(&mut x).speed(0.5).range(0.01..=100000.0).max_decimals(2).suffix(format!(" {}", unit.short()))));
    if r.changed() {
        *v = x * k;
    }
    r.changed()
}

impl App {
    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialog.take() else { return };
        if let Dialog::Print(st) = &mut d {
            let close = self.print_window(ctx, st);
            if !close && self.dialog.is_none() {
                self.dialog = Some(d);
            }
            return;
        }
        // A symbol being edited has a window of its own (src/symboledit.rs).
        if let Dialog::Symbol(ed) = &mut d {
            let close = self.symbol_window(ctx, ed);
            if !close {
                self.dialog = Some(d);
            }
            return;
        }
        // About has its own square window, the same in every app of the family (src/dialogs_ui2.rs).
        if matches!(d, Dialog::About) {
            if !self.about_window(ctx) {
                self.dialog = Some(d);
            }
            return;
        }
        // The start window (new document, recent, samples) has its own, larger window.
        if let Dialog::NewDocument(st) = &mut d {
            let close = self.start_window(ctx, st);
            if !close && self.dialog.is_none() {
                self.dialog = Some(d);
            }
            return;
        }
        let pal = self.pal;
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let title = d.title();
        let mut close = false;
        // Its top strip moves it (src/movewin.rs); each window keeps its own place.
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(20)).corner_radius(14);
        crate::movewin::show(ctx, egui::Id::unique("yadesign-dialog"), &title, frame, |ui| {
            ui.set_max_width(580.0);
            if !title.is_empty() {
                ui.label(RichText::new(&title).font(crate::theme::semibold(16.0)).color(pal.ink));
                ui.add_space(10.0);
            }
            close = self.dialog_doc(ui, &mut d, escape) || self.dialog_more(ui, &mut d, escape);
            crate::theme::note_overflow(&format!("Ventana «{title}»"), ui.min_rect().width() - 580.0);
        });
        if !close && self.dialog.is_none() {
            self.dialog = Some(d);
        }
    }

    /// Document windows; true when the window should close.
    fn dialog_doc(&mut self, ui: &mut egui::Ui, d: &mut Dialog, escape: bool) -> bool {
        let pal = self.pal;
        let now = ui.ctx().input(|i| i.time);
        let mut close = false;
        match d {
            // Drawn by `start_window`.
            Dialog::NewDocument(_) => {}
            Dialog::Arrowhead(ed) => close = self.dialog_arrowhead(ui, ed, escape),
            Dialog::Corner(ed) => close = self.dialog_corner(ui, ed, escape),
            Dialog::Motif(ed) => close = self.dialog_motif(ui, ed, escape),
            Dialog::CreateTable(d) => close = self.table_dialog(ui, d, escape),
            Dialog::Review(r) => close = self.review_dialog(ui, r, escape),
            Dialog::PixFx(p) => close = self.pixfx_dialog(ui, p, escape),
            Dialog::SavePdf { kind } => {
                close = escape;
                ui.set_width(380.0);
                ui.label(egui::RichText::new("Tipo de PDF").size(11.0).color(pal.muted));
                ui.add_space(2.0);
                for k in crate::model::PdfKind::ALL {
                    let on = *kind == k;
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(380.0, 30.0), egui::Sense::click());
                    ui.painter().rect_filled(r, 7.0, if on { pal.sel } else if resp.hovered() { pal.hover } else { pal.field });
                    if on {
                        ui.painter().rect_stroke(r, 7.0, egui::Stroke::new(1.5, pal.accent), egui::StrokeKind::Inside);
                    }
                    let c = r.left_center() + egui::vec2(16.0, 0.0);
                    ui.painter().circle_stroke(c, 6.0, egui::Stroke::new(1.2, if on { pal.accent } else { pal.muted }));
                    if on {
                        ui.painter().circle_filled(c, 3.2, pal.accent);
                    }
                    ui.painter().text(r.left_center() + egui::vec2(30.0, 0.0), egui::Align2::LEFT_CENTER, k.name(), egui::FontId::proportional(13.0), pal.ink);
                    if resp.on_hover_text(k.tip()).clicked() {
                        *kind = k;
                    }
                    ui.add_space(3.0);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if crate::dialogs_ui::secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if crate::dialogs_ui::primary(ui, &pal, "Guardar…") {
                        let k = *kind;
                        if let Some(t) = self.tab_mut() {
                            t.doc.pdf_kind = k;
                        }
                        self.save_to_new_path(now);
                        close = true;
                    }
                });
            }
            Dialog::Text(t) => close = self.text_dialog(ui, t, escape),
            Dialog::ShapeName { name } => close = self.shape_name_dialog(ui, name, escape),
            Dialog::PlacePages(st) => close = self.place_pages_dialog(ui, st, escape),
            Dialog::Form(f) => close = self.form_dialog(ui, f, escape),
            // The «Formato» list and the chosen format's options (exportui.rs).
            Dialog::Export(st) => close = self.export_dialog(ui, st, escape),
            Dialog::DocSetup { unit, units, dpi, w, h, facing, bleed, color, profile, scale, anchor, mgmt } => {
                close = escape;
                // The document's units (General, Trazo, Texto) in a row of their own.
                ui.label("Unidades");
                units_row(ui, &pal, "ds-units", unit, units, ui.available_width().min(420.0));
                ui.add_space(6.0);
                egui::Grid::new("docsetup").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Ancho");
                    unit_field(ui, w, *unit, *dpi);
                    ui.label("Alto");
                    unit_field(ui, h, *unit, *dpi);
                    ui.end_row();
                    // Vertical or apaisado: the width and the height change places (the content
                    // as «Contenido» says, below).
                    ui.label("Orientación").tip("Lienzo vertical o apaisado: intercambia el ancho y el alto de todos los Lienzos");
                    let mut landscape = *w > *h;
                    let was = landscape;
                    crate::theme::segmented(ui, &pal, &mut landscape, &[(false, "icon:lienzo-vertical"), (true, "icon:lienzo-apaisado")], 80.0);
                    if landscape != was {
                        std::mem::swap(w, h);
                    }
                    ui.end_row();
                    ui.label("Resolución");
                    crate::theme::num_field!(ui, dpi, 36.0..=1200.0, ui.add(crate::units::Num::new(dpi).range(36.0..=1200.0).suffix(" ppp")));
                    ui.end_row();
                    ui.label("Sangrado");
                    unit_field(ui, bleed, *unit, *dpi);
                    crate::theme::checkbox(ui, facing, "Lienzos enfrentados");
                    ui.end_row();
                    // The colour mode, and its profile among the ones that suit it (YA! Design's
                    // own and the computer's).
                    ui.label("Color");
                    let was = *color;
                    crate::theme::segmented(ui, &pal, color, &ColorMode::ALL, 220.0);
                    if *color != was {
                        *profile = crate::icc::default_for(*color);
                    }
                    ui.label("Perfil");
                    crate::colorui::profile_combo(ui, &pal, "ds-profile", *color, profile, 170.0);
                    ui.end_row();
                });
                // The profile chosen for the document's mode is that mode's working space too.
                match *color {
                    ColorMode::Rgb => mgmt.rgb = profile.clone(),
                    ColorMode::Cmyk => mgmt.cmyk = profile.clone(),
                    ColorMode::Gray => mgmt.gray = profile.clone(),
                    _ => {}
                }
                // What the page's content does when its size changes («Anclar al Lienzo» /
                // «Escalar con el Lienzo»).
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("Contenido").tip(if *scale { "Todo lo del Lienzo crece o se reduce con él (los trazos y el texto conservan su tamaño)." } else { "El contenido se queda en el punto elegido: una esquina, el centro de un lado o el centro del Lienzo." });
                    crate::theme::segmented(ui, &pal, scale, &[(false, "Anclar al Lienzo"), (true, "Escalar con el Lienzo")], 260.0);
                });
                if !*scale {
                    ui.horizontal(|ui| {
                        ui.add_space(70.0);
                        crate::theme::anchor_picker(ui, &pal, anchor);
                    });
                } else {
                }
                // Colour management: a working profile for each kind of colour and how colours
                // convert.
                ui.add_space(10.0);
                if crate::theme::fold_header(ui, &pal, "ds-color-mgmt", "Gestión del color", true) {
                    egui::Grid::new("docsetup-cm").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label("Perfil RGB");
                        crate::colorui::profile_combo(ui, &pal, "ds-cm-rgb", ColorMode::Rgb, &mut mgmt.rgb, 260.0);
                        ui.end_row();
                        ui.label("Perfil CMYK");
                        crate::colorui::profile_combo(ui, &pal, "ds-cm-cmyk", ColorMode::Cmyk, &mut mgmt.cmyk, 260.0);
                        ui.end_row();
                        ui.label("Perfil de gris");
                        crate::colorui::profile_combo(ui, &pal, "ds-cm-gray", ColorMode::Gray, &mut mgmt.gray, 260.0);
                        ui.end_row();
                        ui.label("Propósito");
                        crate::theme::combo("ds-cm-intent").width(260.0).selected_text(mgmt.intent.name()).show_ui(ui, |ui| {
                            for i in RenderIntent::ALL {
                                ui.selectable_value(&mut mgmt.intent, i, i.name()).tip(i.hint());
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        crate::theme::checkbox(ui, &mut mgmt.black_point, "Compensación de punto negro").tip("El negro más oscuro de un perfil se lleva al del otro: las sombras conservan su detalle al convertir");
                        ui.end_row();
                    });
                }
                // The document's own profile follows the working space of its mode.
                match *color {
                    ColorMode::Rgb if mgmt.rgb.is_some() => *profile = mgmt.rgb.clone(),
                    ColorMode::Cmyk if mgmt.cmyk.is_some() => *profile = mgmt.cmyk.clone(),
                    ColorMode::Gray if mgmt.gray.is_some() => *profile = mgmt.gray.clone(),
                    _ => {}
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if primary(ui, &pal, "Aplicar") {
                        let (u, us, r, ww, hh, f, b, c, pr, sc, (ax, ay)) = (*unit, *units, *dpi, *w, *h, *facing, *bleed, *color, profile.clone(), *scale, *anchor);
                        let cm = mgmt.clone();
                        self.edit("Configuración del documento", |t| {
                            t.doc.unit = u;
                            t.doc.units = us;
                            t.doc.dpi = r;
                            t.doc.facing = f;
                            t.doc.bleed = b;
                            t.doc.color_mgmt = cm;
                            crate::actions::set_color_mode(&mut t.doc, c, pr);
                            for p in t.doc.pages.iter_mut().chain(t.doc.masters.iter_mut()) {
                                crate::actions::resize_page_content(p, ww, hh, sc, (ax, ay));
                                p.w = ww;
                                p.h = hh;
                            }
                            t.need_fit = true;
                        });
                        close = true;
                    }
                });
            }
            Dialog::ImageSize { pic, w, h, dpi, keep, resample, w0, h0 } => {
                close = escape;
                // The picture it acts on (the Lienzo stays as it is).
                let name = self.tab().and_then(|t| t.doc.get(*pic)).map(|n| n.name.clone()).unwrap_or_default();
                ui.label(RichText::new(format!("«{name}» · {} × {} px", *w0, *h0)).size(12.0).color(pal.muted));
                ui.add_space(6.0);
                // Without resampling its pixels stay: only its resolution (its size on the page)
                // changes.
                if !*resample {
                    (*w, *h) = (*w0, *h0);
                }
                egui::Grid::new("imgsize").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Ancho");
                    if ui.add_enabled_ui(*resample, |ui| crate::theme::num_field!(ui, w, 1.0..=30000.0, ui.add(crate::units::Num::new(w).range(1.0..=30000.0).suffix(" px")))).inner.changed() && *keep {
                        *h = (*w * *h0 / *w0).round().max(1.0);
                    }
                    ui.end_row();
                    ui.label("Alto");
                    if ui.add_enabled_ui(*resample, |ui| crate::theme::num_field!(ui, h, 1.0..=30000.0, ui.add(crate::units::Num::new(h).range(1.0..=30000.0).suffix(" px")))).inner.changed() && *keep {
                        *w = (*h * *w0 / *h0).round().max(1.0);
                    }
                    ui.end_row();
                    ui.label("Resolución");
                    // (A picture enlarged on the page has few pixels per inch: its own isn't cut.)
                    crate::theme::num_field!(ui, dpi, 1.0..=9600.0, ui.add(crate::units::Num::new(dpi).range(1.0..=9600.0).suffix(" ppp")));
                    ui.end_row();
                    ui.label("");
                    ui.vertical(|ui| {
                        crate::theme::checkbox(ui, keep, "Mantener proporciones");
                        crate::theme::checkbox(ui, resample, "Remuestrear los píxeles");
                    });
                    ui.end_row();
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if primary(ui, &pal, "Aplicar") {
                        let (id, nw, nh, nd, rs) = (*pic, *w, *h, *dpi, *resample);
                        self.picture_image_size(id, nw, nh, nd, rs);
                        close = true;
                    }
                });
            }
            Dialog::CanvasSize { pic, w, h, anchor } => {
                close = escape;
                // The picture whose canvas it is (the Lienzo stays as it is).
                let size = self.tab().and_then(|t| t.doc.get(*pic)).and_then(|n| if let Kind::Pixel(p) = &n.kind { Some((n.name.clone(), p.raster.w(), p.raster.h())) } else { None });
                let (name, w0, h0) = size.unwrap_or_default();
                ui.label(RichText::new(format!("«{name}» · {w0} × {h0} px")).size(12.0).color(pal.muted));
                ui.add_space(6.0);
                egui::Grid::new("canvassize").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Ancho");
                    crate::theme::num_field!(ui, w, 1.0..=30000.0, ui.add(crate::units::Num::new(w).range(1.0..=30000.0).suffix(" px")));
                    ui.end_row();
                    ui.label("Alto");
                    crate::theme::num_field!(ui, h, 1.0..=30000.0, ui.add(crate::units::Num::new(h).range(1.0..=30000.0).suffix(" px")));
                    ui.end_row();
                    ui.label("Ancla");
                    crate::theme::anchor_picker(ui, &pal, anchor);
                    ui.end_row();
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if primary(ui, &pal, "Aplicar") {
                        let (id, nw, nh, an) = (*pic, *w, *h, *anchor);
                        self.picture_canvas_size(id, nw, nh, an);
                        close = true;
                    }
                });
            }
            Dialog::Margins { m, columns, gutter, all } => {
                close = escape;
                let (unit, rdpi) = self.tab().map(|t| (t.doc.unit, t.doc.dpi)).unwrap_or((Unit::Pt, 72.0));
                egui::Grid::new("margins").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Superior");
                    unit_field(ui, &mut m[0], unit, rdpi);
                    ui.label("Interior");
                    unit_field(ui, &mut m[1], unit, rdpi);
                    ui.end_row();
                    ui.label("Inferior");
                    unit_field(ui, &mut m[2], unit, rdpi);
                    ui.label("Exterior");
                    unit_field(ui, &mut m[3], unit, rdpi);
                    ui.end_row();
                    ui.label("Columnas");
                    crate::theme::num_field!(ui, columns, 1..=12, ui.add(crate::units::Num::new(columns).range(1..=12)));
                    ui.label("Medianil");
                    unit_field(ui, gutter, unit, rdpi);
                    ui.end_row();
                });
                crate::theme::checkbox(ui, all, "Todos los Lienzos y maestros");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if primary(ui, &pal, "Aplicar") {
                        let (mm, c, g, a) = (*m, *columns, *gutter, *all);
                        self.edit("Márgenes y columnas", |t| {
                            let (cur, masters) = (t.page, t.masters_view);
                            for (is_master, list) in [(false, &mut t.doc.pages), (true, &mut t.doc.masters)] {
                                for (i, p) in list.iter_mut().enumerate() {
                                    if a || (is_master == masters && i == cur) {
                                        p.margins = mm;
                                        p.columns = c;
                                        p.gutter = g;
                                        if !a {
                                            p.keep_own_setup();
                                        }
                                    }
                                }
                            }
                        });
                        close = true;
                    }
                });
            }
            Dialog::CreateGuides { rows, cols, gutter, margins } => {
                close = escape;
                egui::Grid::new("guides").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Filas");
                    crate::theme::num_field!(ui, rows, 1..=50, ui.add(crate::units::Num::new(rows).range(1..=50)));
                    ui.end_row();
                    ui.label("Columnas");
                    crate::theme::num_field!(ui, cols, 1..=50, ui.add(crate::units::Num::new(cols).range(1..=50)));
                    ui.end_row();
                    ui.label("Medianil");
                    crate::theme::num_field!(ui, gutter, 0.0..=500.0, ui.add(crate::units::Num::new(gutter).range(0.0..=500.0).suffix(" pt")));
                    ui.end_row();
                    ui.label("Ajustar a");
                    ui.horizontal(|ui| {
                        ui.radio_value(margins, true, "Márgenes");
                        ui.radio_value(margins, false, "Lienzo");
                    });
                    ui.end_row();
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar") {
                        close = true;
                    }
                    if primary(ui, &pal, "Crear") {
                        let (r, c, g, m) = (*rows, *cols, *gutter, *margins);
                        self.edit("Crear guías", |t| {
                            let i = t.page;
                            let Some(p) = t.pages_mut().get_mut(i) else { return };
                            let area = if m { kurbo::Rect::new(p.margins[1], p.margins[0], p.w - p.margins[3], p.h - p.margins[2]) } else { p.rect() };
                            let cw = (area.width() - g * (c as f64 - 1.0)) / c as f64;
                            for k in 1..c {
                                let x = area.x0 + k as f64 * (cw + g);
                                p.guides.push(Guide::new(true, x - g));
                                if g > 0.0 {
                                    p.guides.push(Guide::new(true, x));
                                }
                            }
                            let rh = (area.height() - g * (r as f64 - 1.0)) / r as f64;
                            for k in 1..r {
                                let y = area.y0 + k as f64 * (rh + g);
                                p.guides.push(Guide::new(false, y - g));
                                if g > 0.0 {
                                    p.guides.push(Guide::new(false, y));
                                }
                            }
                        });
                        close = true;
                    }
                });
            }
            _ => {}
        }
        close
    }

}
