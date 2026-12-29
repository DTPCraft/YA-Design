//! Chart's later additions (2026-12-16): each text of a chart with Draw's «Carácter» and
//! «Párrafo» of its own (src/charttext.rs keeps and draws them), what its card calls each piece,
//! and the checks of all that.

use crate::app::App;
use crate::chart::charttext::TextFmt;
use crate::chart::{Chart, ChartKind, Part};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui;
use std::cell::Cell;

// Draw's own Carácter and Párrafo cards for Chart's and Graph's texts, the 3D view's card and
// turn control both share, and their checks (2026-12-19).
#[path = "modetext.rs"]
pub(crate) mod modetext;
#[path = "view3dui.rs"]
pub(crate) mod view3dui;
#[path = "textos3dtest.rs"]
pub(crate) mod textos3dtest;

thread_local! {
    /// While Párrafo is drawn for a chart's piece: the rows of it the piece keeps.
    static PARA_ROWS: Cell<&'static [&'static str]> = const { Cell::new(&[]) };
}

/// Where a picture chosen in the file window goes: a series' fill, a category's piece, or the
/// chart's background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PicTarget {
    Series(u64, usize),
    Point(u64, usize),
    Background(u64),
    /// The plot area's picture («Fondo del área»).
    PlotArea(u64),
}

type PicAnswer = std::pin::Pin<Box<dyn std::future::Future<Output = Option<std::path::PathBuf>>>>;

thread_local! {
    /// The file window open for a chart's picture (one at a time).
    static PIC_ASK: std::cell::RefCell<Option<(PicAnswer, PicTarget)>> = const { std::cell::RefCell::new(None) };
}

/// A file window for a picture (the app keeps running while it is open).
pub fn ask_picture(to: PicTarget) {
    if PIC_ASK.with(|a| a.borrow().is_some()) {
        return;
    }
    let exts: Vec<&str> = crate::imgformats::READ_EXTS.to_vec();
    #[cfg(target_os = "macos")]
    let fut: PicAnswer = {
        let d = rfd::AsyncFileDialog::new().set_title("Imagen para el gráfico").add_filter("Imágenes", &exts);
        Box::pin(async move { d.pick_file().await.map(|h| h.path().to_path_buf()) })
    };
    #[cfg(all(not(target_os = "macos"), not(any(target_os = "android", target_os = "ios"))))]
    let fut: PicAnswer = Box::pin(std::future::ready(rfd::FileDialog::new().set_title("Imagen para el gráfico").add_filter("Imágenes", &exts).pick_file()));
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let fut: PicAnswer = {
        let _ = exts;
        Box::pin(std::future::ready(None))
    };
    PIC_ASK.with(|a| *a.borrow_mut() = Some((fut, to)));
}

thread_local! {
    /// The file window open for a chart's data from a CSV file (one at a time), and the chart.
    static CSV_ASK: std::cell::RefCell<Option<(PicAnswer, u64)>> = const { std::cell::RefCell::new(None) };
}

/// A file window for a CSV file to take a chart's data from (asked for on 2026-12-28: «Datos
/// CSV» in «Datos del gráfico»).
pub fn ask_csv(chart: u64) {
    if CSV_ASK.with(|a| a.borrow().is_some()) {
        return;
    }
    let exts = ["csv", "tsv", "txt"];
    #[cfg(target_os = "macos")]
    let fut: PicAnswer = {
        let d = rfd::AsyncFileDialog::new().set_title("Datos para el gráfico").add_filter("Tablas (CSV)", &exts);
        Box::pin(async move { d.pick_file().await.map(|h| h.path().to_path_buf()) })
    };
    #[cfg(all(not(target_os = "macos"), not(any(target_os = "android", target_os = "ios"))))]
    let fut: PicAnswer = Box::pin(std::future::ready(rfd::FileDialog::new().set_title("Datos para el gráfico").add_filter("Tablas (CSV)", &exts).pick_file()));
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let fut: PicAnswer = {
        let _ = exts;
        Box::pin(std::future::ready(None))
    };
    CSV_ASK.with(|a| *a.borrow_mut() = Some((fut, chart)));
}

/// The CSV file window's answer, once it closes.
fn csv_answer(ctx: &egui::Context) -> Option<(u64, std::path::PathBuf)> {
    CSV_ASK.with(|a| {
        let mut slot = a.borrow_mut();
        let (fut, chart) = slot.as_mut()?;
        let chart = *chart;
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(answer) => {
                *slot = None;
                answer.map(|p| (chart, p))
            }
            std::task::Poll::Pending => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                None
            }
        }
    })
}

/// A CSV file's text (UTF-8, else Latin-1 as spreadsheets in Spanish often write it), without
/// its byte-order mark.
pub fn csv_text(bytes: &[u8]) -> String {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    };
    text.trim_start_matches('\u{feff}').to_string()
}

/// The picture file window's answer, once it closes.
fn pic_answer(ctx: &egui::Context) -> Option<(PicTarget, std::path::PathBuf)> {
    PIC_ASK.with(|a| {
        let mut slot = a.borrow_mut();
        let (fut, to) = slot.as_mut()?;
        let to = *to;
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(answer) => {
                *slot = None;
                answer.map(|p| (to, p))
            }
            std::task::Poll::Pending => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                None
            }
        }
    })
}

/// A picture put where it was asked for (None: taken away), as one step to undo.
pub fn set_pic(c: &mut Chart, to: PicTarget, pic: Option<crate::chart::chartmore::Pic>) {
    use crate::chart::chartmore::PicFill;
    let put = |f: &mut Option<PicFill>, pic: Option<crate::chart::chartmore::Pic>| match pic {
        Some(p) => {
            let mut v = f.clone().unwrap_or_default();
            v.pic = Some(p);
            *f = Some(v);
        }
        None => *f = None,
    };
    match to {
        PicTarget::Series(_, s) => {
            if let Some(x) = c.series.get_mut(s) {
                put(&mut x.pic, pic);
            }
        }
        PicTarget::Point(_, i) => {
            let mut f = c.more.point_pics.iter().find(|(k, _)| *k as usize == i).map(|(_, f)| f.clone());
            c.more.point_pics.retain(|(k, _)| *k as usize != i);
            put(&mut f, pic);
            if let Some(f) = f {
                c.more.point_pics.push((i as u32, f));
            }
        }
        PicTarget::Background(_) => put(&mut c.more.bg, pic),
        PicTarget::PlotArea(_) => put(&mut c.more.plot_pic, pic),
    }
}

/// Whether the Párrafo row named `what` acts for the chart's piece whose Párrafo is drawn
/// (src/unify.rs `takes`).
pub fn para_row(what: &str) -> bool {
    PARA_ROWS.with(|r| r.get().contains(&what))
}

/// A chart picture's small version as a texture (made once for each picture).
fn pic_texture(ctx: &egui::Context, p: &crate::chart::chartmore::Pic) -> Option<egui::TextureHandle> {
    let slot = egui::Id::unique(("chart-pic", p.key()));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(slot)) {
        return Some(t);
    }
    let src = &p.raster().0;
    let k = (96.0 / src.width().max(src.height()).max(1) as f32).min(1.0);
    let (w, h) = (((src.width() as f32 * k).round() as u32).max(1), ((src.height() as f32 * k).round() as u32).max(1));
    let mut small = tiny_skia::Pixmap::new(w, h)?;
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
    small.draw_pixmap(0, 0, src.as_ref().as_ref(), &paint, tiny_skia::Transform::from_scale(w as f32 / src.width() as f32, h as f32 / src.height() as f32), None);
    let img = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], small.data());
    let t = ctx.load_texture(format!("chart-pic-{}", p.key()), img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(slot, t.clone()));
    Some(t)
}

/// A legend entry's name: its series' or its category's.
fn entry_name(c: &Chart, i: usize) -> String {
    match c.legend_target(i) {
        Some((Some(s), None)) => c.series.get(s).map(|x| x.name.clone()).unwrap_or_default(),
        Some((_, Some(k))) => c.category(k),
        _ => match c.kind {
            ChartKind::Waterfall => ["Aumento", "Disminución", "Total"].get(i).map(|s| s.to_string()).unwrap_or_default(),
            ChartKind::Stock => ["Sube", "Baja"].get(i).map(|s| s.to_string()).unwrap_or_default(),
            _ => format!("{}", i + 1),
        },
    }
}

fn series_name(c: &Chart, s: u32) -> String {
    c.series.get(s as usize).map(|x| x.name.clone()).unwrap_or_else(|| format!("Serie {}", s + 1))
}

/// What a piece's card is called: its kind and which one it is.
pub fn part_title(c: &Chart, p: Part) -> String {
    match p {
        Part::LegendEntry(i) => format!("Leyenda: «{}»", entry_name(c, i as usize)),
        Part::SeriesValues(s) => format!("Etiquetas de «{}»", series_name(c, s)),
        Part::PointValue(s, i) => format!("Etiqueta de «{}» en «{}»", series_name(c, s), c.category(i as usize)),
        Part::Equation(s) => format!("Ecuación de «{}»", series_name(c, s)),
        Part::Note(k) => format!("Nota {}", k + 1),
        p => p.name().to_string(),
    }
}

/// A piece's name among the pieces holding it (the card's choice of how wide).
pub fn scope_name(p: Part) -> &'static str {
    match p {
        Part::Legend => "Toda la leyenda",
        Part::LegendEntry(_) => "Esta entrada",
        Part::Values => "Todas",
        Part::SeriesValues(_) => "Su serie",
        Part::PointValue(..) => "Este dato",
        Part::YLabels => "Ambos ejes",
        Part::Y2Labels | Part::Y2Title => "Segundo eje",
        Part::YTitle => "Ambos títulos",
        Part::Total => "El total",
        Part::Equation(_) => "La ecuación",
        p => p.name(),
    }
}

/// A piece's words, when they are typed in its card (titles, notes, a legend entry's name).
pub fn part_words(c: &Chart, p: Part) -> Option<String> {
    match p {
        Part::Title => Some(c.title.clone()),
        Part::Subtitle => Some(c.subtitle.clone()),
        Part::XTitle => Some(c.x.title.clone()),
        Part::YTitle => Some(c.y.title.clone()),
        Part::Y2Title => Some(c.y2.title.clone()),
        Part::Note(k) => c.more.notes.get(k as usize).map(|n| n.text.clone()),
        Part::LegendEntry(i) => match c.legend_target(i as usize) {
            Some((Some(s), None)) => c.series.get(s).map(|x| x.name.clone()),
            Some((_, Some(k))) => Some(c.category(k)),
            _ => None,
        },
        _ => None,
    }
}

pub fn set_part_words(c: &mut Chart, p: Part, s: &str) {
    match p {
        Part::Title => c.title = s.to_string(),
        Part::Subtitle => c.subtitle = s.to_string(),
        Part::XTitle => c.x.title = s.to_string(),
        Part::YTitle => c.y.title = s.to_string(),
        Part::Y2Title => c.y2.title = s.to_string(),
        Part::Note(k) => {
            if let Some(n) = c.more.notes.get_mut(k as usize) {
                n.text = s.to_string();
            }
        }
        Part::LegendEntry(i) => match c.legend_target(i as usize) {
            Some((Some(si), None)) => {
                if let Some(x) = c.series.get_mut(si) {
                    x.name = s.to_string();
                }
            }
            Some((_, Some(k))) => {
                while c.categories.len() <= k {
                    c.categories.push(String::new());
                }
                c.categories[k] = s.to_string();
            }
            _ => {}
        },
        _ => {}
    }
}

/// How far a chart's 3D view turns and tilts (the «Vista 3D» card's sliders).
pub fn turn_limits(kind: ChartKind) -> ((f64, f64), (f64, f64)) {
    let most = if crate::chart::chart3d::lying(kind) { 180.0 } else { 90.0 };
    ((-most, most), (-20.0, 89.0))
}

/// A 3D view turned by a drag of `dx`, `dy` points from where it was (`yaw`, `pitch`): across
/// turns it round its upright axis, down tilts it to be seen more from above; ⇧ keeps to the
/// larger of the two. Within the ranges of the «Vista 3D» card's sliders (view3dui.rs, which a
/// diagram's turn control shares).
pub fn turned(kind: ChartKind, yaw: f64, pitch: f64, dx: f64, dy: f64, shift: bool) -> (f64, f64) {
    let (yaws, pitches) = turn_limits(kind);
    view3dui::turn_by(yaw, pitch, dx, dy, shift, yaws, pitches)
}

impl App {
    /// Once a frame (src/app.rs): the turn control over a chosen chart in 3D, and the checks'
    /// pictures of this file (YADESIGN_TEST=chartturn…).
    pub(crate) fn chart_step(&mut self, ctx: &egui::Context) {
        self.chart_plus_test(ctx);
        self.chart_turn_control(ctx);
        // A CSV file chosen for a chart's data: its table becomes the chart's data, one step to
        // undo.
        if let Some((id, path)) = csv_answer(ctx) {
            let now = self.chart.now;
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let text = csv_text(&bytes);
                    let mut ok = false;
                    self.chart_edit(id, "Datos CSV", |c| ok = c.from_table(&text));
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    self.notify(if ok { format!("Datos tomados de «{name}».") } else { format!("«{name}» no tiene una tabla de números.") }, now);
                }
                Err(e) => self.notify(format!("No se pudo abrir el archivo: {e}"), now),
            }
        }
        // A picture chosen in the file window goes where it was asked for.
        if let Some((to, path)) = pic_answer(ctx) {
            let now = self.chart.now;
            match crate::fileio::load_image(&path) {
                Ok(pm) => {
                    let id = match to {
                        PicTarget::Series(id, _) | PicTarget::Point(id, _) | PicTarget::Background(id) | PicTarget::PlotArea(id) => id,
                    };
                    let pic = crate::chart::chartmore::Pic::new(pm);
                    self.edit("Imagen del gráfico", |t| {
                        if let Some(c) = crate::chartui::chart_mut(t, id) {
                            set_pic(c, to, Some(pic));
                        }
                    });
                }
                Err(e) => self.notify(format!("No se pudo abrir la imagen: {e}"), now),
            }
        }
    }

    /// A picture's row in a chart's card: its small picture, «Imagen…» to choose one, and once
    /// there how it fills («Rellenar», «Estirar», «Mosaico»), the tiles' size, the markers, and
    /// «Quitar». True when its settings changed (`fill` holds them).
    pub(crate) fn pic_row(&mut self, ui: &mut egui::Ui, key: &str, label: &str, fill: &mut Option<crate::chart::chartmore::PicFill>, to: PicTarget, markers: bool) -> bool {
        use crate::chart::chartmore::PicFit;
        let pal = self.pal;
        let mut changed = false;
        let has = fill.as_ref().and_then(|f| f.pic.clone());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let lw = crate::theme::text_w(ui, label, 12.0) + 4.0;
            crate::theme::fit_label(ui, lw, egui::RichText::new(label).size(12.0));
            if let Some(p) = &has {
                let size = egui::vec2(34.0, 24.0);
                let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                if let Some(tex) = pic_texture(ui.ctx(), p) {
                    egui::Image::new((tex.id(), size)).corner_radius(4).paint_at(ui, r);
                }
                ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(0.5, pal.line), egui::StrokeKind::Inside);
            }
            let names = if has.is_some() { ["Cambiar…", "Quitar"].as_slice() } else { ["Imagen…"].as_slice() };
            let bw = crate::theme::share_w(ui, &[], names.len(), 6.0);
            if crate::theme::fit_button(ui, bw, names[0]).tip("Elige una imagen de un archivo").clicked() {
                ask_picture(to);
            }
            if has.is_some() && crate::theme::fit_button(ui, bw, names[1]).clicked() {
                *fill = None;
                changed = true;
            }
        });
        if let Some(f) = fill.as_mut().filter(|f| f.pic.is_some()) {
            let opts: Vec<(PicFit, &str)> = PicFit::ALL.iter().map(|x| (*x, x.name())).collect();
            let w = ui.available_width();
            changed |= crate::theme::segmented(ui, &pal, &mut f.fit, &opts, w);
            if f.fit == PicFit::Tile {
                changed |= crate::theme::pslider(ui, "Tamaño del mosaico", &mut f.tile, 4.0..=400.0, " pt", 0, true).changed();
            }
            if markers {
                changed |= crate::theme::checkbox(ui, &mut f.markers, "También en los marcadores").changed();
            }
        }
        let _ = key;
        changed
    }

    /// A chosen picture's settings in a chart's card (the plot area's, under «Fondo del área»):
    /// its small picture, how it fills («Rellenar», «Estirar», «Mosaico»), the tiles' size and
    /// «Quitar». True when they changed.
    pub(crate) fn pic_settings(&mut self, ui: &mut egui::Ui, fill: &mut Option<crate::chart::chartmore::PicFill>) -> bool {
        use crate::chart::chartmore::PicFit;
        let pal = self.pal;
        let mut changed = false;
        let Some(p) = fill.as_ref().and_then(|f| f.pic.clone()) else { return false };
        ui.horizontal(|ui| {
            let size = egui::vec2(34.0, 24.0);
            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            if let Some(tex) = pic_texture(ui.ctx(), &p) {
                egui::Image::new((tex.id(), size)).corner_radius(4).paint_at(ui, r);
            }
            ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(0.5, pal.line), egui::StrokeKind::Inside);
            // «Eliminar» as the bin's icon, blue under the pointer and while pressed (2026-12-28).
            if crate::theme::bare_icon(ui, &pal, "trash-2", false, "Eliminar la imagen del área").clicked() {
                *fill = None;
                changed = true;
            }
        });
        if let Some(f) = fill.as_mut() {
            let opts: Vec<(PicFit, &str)> = PicFit::ALL.iter().map(|x| (*x, x.name())).collect();
            let w = ui.available_width();
            changed |= crate::theme::segmented(ui, &pal, &mut f.fit, &opts, w);
            if f.fit == PicFit::Tile {
                changed |= crate::theme::pslider(ui, "Tamaño del mosaico", &mut f.tile, 4.0..=400.0, " pt", 0, true).changed();
            }
        }
        changed
    }

    /// YADESIGN_TEST=chartturn: Chart's sample in 3D, the first chart chosen with its turn
    /// control and the turn and tilt beside it, and the «Vista 3D» card.
    /// YADESIGN_TEST=chartparts: the sample with a legend's entry and a value's label in types of
    /// their own, the entry chosen.
    fn chart_plus_test(&mut self, ctx: &egui::Context) {
        let Some(test) = std::env::var("YADESIGN_TEST").ok().filter(|t| matches!(t.as_str(), "chartturn" | "chartparts" | "chartmore")) else { return };
        if self.frame_no != 60 {
            return;
        }
        self.set_persona(crate::app::Persona::Chart);
        if test == "chartmore" {
            self.chart_more_page();
            return;
        }
        let mut tab = self.chart_sample_tab();
        let ids: Vec<u64> = tab.doc.pages.first().map(|p| p.layers.iter().flat_map(|l| l.children.iter().map(|n| n.id)).collect()).unwrap_or_default();
        let first = ids.first().copied();
        for nid in &ids {
            if let Some(c) = crate::chartui::chart_mut(&mut tab, *nid) {
                if test == "chartturn" {
                    c.view3d = c.view3d.turned_on(c.kind);
                    c.view3d.lighting = crate::chart::chart3d::Lighting::Plastic;
                    c.view3d.bevel = 45.0;
                    c.view3d.shadow = 60.0;
                } else if c.kind == ChartKind::Column {
                    c.show_values = true;
                    c.set_fmt(Some(Part::LegendEntry(1)), &TextFmt { family: Some("Georgia".into()), style: Some("Italic".into()), size: Some(13.0), color: Some(Rgba::hex(0xD62828)), ..TextFmt::default() });
                    c.set_fmt(Some(Part::PointValue(2, 3)), &TextFmt { style: Some("Bold".into()), size: Some(15.0), color: Some(Rgba::hex(0x5E2BFF)), underline: Some(true), ..TextFmt::default() });
                    c.set_fmt(Some(Part::Title), &TextFmt { family: Some("Georgia".into()), style: Some("Bold Italic".into()), tracking: Some(40.0), ..TextFmt::default() });
                }
            }
        }
        self.docs.push(tab);
        self.active = self.docs.len() - 1;
        self.set_tool(crate::tools::Tool::Move);
        if test == "chartparts" {
            if let Some(id) = first {
                self.chart.part = Some((id, Part::LegendEntry(1)));
                self.chart.deep = Some((id, Part::LegendEntry(1)));
            }
        }
        let card = if test == "chartturn" { "Vista 3D" } else { "Leyenda: «2025»" };
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), card.to_string()));
    }

    /// YADESIGN_TEST=chartmore: a page with this round's kinds and options: «Rayos de sol» flat
    /// and in 3D, dials plain and with bands, a data table with labels in bubbles, lines with
    /// their highest and lowest joined and a note, overlapping columns, a dial in 3D; its PDF and
    /// SVG written beside the capture.
    fn chart_more_page(&mut self) {
        use crate::chart::{LabelPos, LegendPos};
        let mut tab = self.chart_sample_tab();
        if let Some(pg) = tab.doc.pages.get_mut(0) {
            pg.w = 1300.0;
            pg.h = 900.0;
            pg.keep_own_setup();
        }
        let ids: Vec<u64> = tab.doc.pages.first().map(|p| p.layers.iter().flat_map(|l| l.children.iter().map(|n| n.id)).collect()).unwrap_or_default();
        for id in ids {
            if let Some(l) = tab.doc.pages[0].layers.first_mut() {
                l.children.retain(|n| n.id != id);
            }
        }
        let (w, h) = (400.0, 270.0);
        let mut cells: Vec<Chart> = vec![];
        let c = Chart::new(ChartKind::Sunburst);
        cells.push(c.clone());
        let mut c3 = Chart::new(ChartKind::Sunburst);
        c3.view3d = c3.view3d.turned_on(c3.kind);
        c3.title = "Rayos de sol en 3D".into();
        cells.push(c3);
        let mut by = Chart::new(ChartKind::Column);
        by.set_kind(ChartKind::Sunburst);
        by.title = "Cada serie con sus categorías".into();
        by.show_values = true;
        cells.push(by);
        let g = Chart::new(ChartKind::Gauge);
        cells.push(g);
        let mut gb = Chart::new(ChartKind::Gauge);
        gb.more.gauge.bands = true;
        gb.more.gauge.sweep = 180.0;
        gb.title = "Con bandas y aguja".into();
        gb.categories.truncate(1);
        gb.series[0].values.truncate(1);
        cells.push(gb);
        let mut g3 = Chart::new(ChartKind::Gauge);
        g3.view3d = g3.view3d.turned_on(g3.kind);
        g3.title = "Medidor en 3D".into();
        cells.push(g3);
        let mut t = Chart::new(ChartKind::Column);
        t.more.table = true;
        t.show_values = true;
        t.label_pos = LabelPos::Callout;
        t.legend = LegendPos::None;
        t.title = "Tabla de datos y llamadas".into();
        cells.push(t);
        let mut l = Chart::new(ChartKind::Line);
        l.more.high_low = true;
        l.title = "Máximos y mínimos, con una nota".into();
        l.w = w;
        l.h = h;
        let _ = l.add_note("Rebajas de verano");
        if let Some(n) = l.more.notes.first_mut() {
            n.x = w * 0.62;
            n.y = h * 0.3;
        }
        l.set_fmt(Some(Part::Note(0)), &TextFmt { style: Some("Bold".into()), color: Some(Rgba::hex(0xFF3B30)), ..TextFmt::default() });
        cells.push(l);
        let mut o = Chart::new(ChartKind::Column);
        o.bar_gap = -45.0;
        o.title = "Columnas superpuestas".into();
        cells.push(o);
        for (k, mut c) in cells.into_iter().enumerate() {
            c.w = w;
            c.h = h;
            let (x, y) = (30.0 + (k % 3) as f64 * (w + 20.0), 30.0 + (k / 3) as f64 * (h + 20.0));
            let id = tab.doc.new_id();
            let name = c.kind.name().to_string();
            tab.insert(0, Node::new(id, &name, Kind::Shape(ShapeData { geom: Geom::Chart(Box::new(c)), fill: Paint::Solid(Rgba::WHITE), stroke: StrokeStyle::default(), xf: Xf::translate(x, y), frame: false })));
        }
        tab.sel.clear();
        tab.need_fit = true;
        tab.relayout(&self.fonts);
        // Its PDF and SVG beside the capture.
        if let Some(shot) = self.screenshot.clone() {
            let pdf = crate::pdfwrite::vector_pdf(&tab, &self.fonts, &[0], None, None);
            let _ = std::fs::write(shot.with_extension("pdf"), &pdf);
            let _ = std::fs::write(shot.with_extension("svg"), crate::export::svg_page(&tab, 0));
        }
        self.docs.push(tab);
        self.active = self.docs.len() - 1;
        self.set_tool(crate::tools::Tool::Move);
    }

    /// The chart in 3D chosen alone with the selection or Chart tool: where its turn control goes
    /// on the screen (the middle of its plot).
    pub(crate) fn turn_control_at(&self) -> Option<(u64, egui::Pos2)> {
        if !matches!(self.tool(), crate::tools::Tool::Move | crate::tools::Tool::Chart) {
            return None;
        }
        let tab = self.tab()?;
        if tab.text.is_some() {
            return None;
        }
        let [id] = tab.sel.as_slice() else { return None };
        let (c, xf, page) = self.chart_of(*id)?;
        if !c.view3d.on {
            return None;
        }
        let mid = c.built.as_ref().map(|b| b.plot.center()).unwrap_or(kurbo::Point::new(c.w / 2.0, c.h / 2.0));
        let at = crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * mid);
        self.canvas_rect.shrink(24.0).contains(at).then_some((*id, at))
    }

    /// The turn control over a chart in 3D (a round handle with arrows in its middle): dragging
    /// it turns the chart (across: round its upright axis; up and down: tilting it), ⇧ keeps to
    /// one of them, and the turn and tilt show beside it while it moves; the «Vista 3D» card's
    /// sliders follow. One step to undo per drag.
    pub(crate) fn chart_turn_control(&mut self, ctx: &egui::Context) {
        let Some((id, at)) = self.turn_control_at() else {
            self.chart.turning = None;
            return;
        };
        let Some((c, _, _)) = self.chart_of(id) else { return };
        let (kind, yaw, pitch) = (c.kind, c.view3d.yaw, c.view3d.pitch);
        let pal = self.pal;
        // The round handle a diagram in 3D has too (view3dui.rs).
        let view3dui::Knob { started, moved, ended, .. } = view3dui::knob(ctx, "chart", at, &pal);
        if started {
            self.chart.turning = Some((id, yaw, pitch));
            if let Some(t) = self.tab_mut() {
                t.snapshot("Girar en 3D");
            }
        }
        if let (Some((x, y)), Some((tid, y0, p0))) = (moved, self.chart.turning) {
            if tid == id {
                let (ny, np) = turned(kind, y0, p0, x, y, false);
                if (ny, np) != (yaw, pitch) {
                    if let Some(t) = self.tab_mut() {
                        if let Some(c) = crate::chartui::chart_mut(t, id) {
                            c.view3d.yaw = ny;
                            c.view3d.pitch = np;
                        }
                        t.dirty = true;
                        t.touch();
                    }
                }
            }
        }
        // The turn and tilt beside it while it moves.
        let showing = self.chart.turning.is_some_and(|(t, _, _)| t == id) || std::env::var("YADESIGN_TEST").is_ok_and(|t| t == "chartturn");
        if showing {
            let (y, p) = self.chart_of(id).map(|(c, _, _)| (c.view3d.yaw, c.view3d.pitch)).unwrap_or((yaw, pitch));
            view3dui::readout(ctx, "chart", at, &pal, y, p);
        }
        if ended {
            self.chart.turning = None;
        }
    }
}

/// The self test's checks of this round (src/selftest.rs): each text of a chart on its own, the
/// 3D view's light, bevel, shadow and turn.
pub fn self_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::chart::chart3d::Lighting;
    use crate::chart::Prim;
    let mut out = vec![];
    let texts = |c: &Chart| -> Vec<crate::chart::TextPrim> {
        c.build(fonts).prims.into_iter().filter_map(|p| if let Prim::Text(t) = p { Some(t) } else { None }).collect()
    };
    // A legend's entry and a value's label, each in a type of its own; the rest as they were.
    let red = Rgba::hex(0xD62828);
    let mut c = Chart::new(ChartKind::Column);
    c.show_values = true;
    let plain = texts(&c);
    c.set_fmt(Some(Part::LegendEntry(1)), &TextFmt { color: Some(red), style: Some("Italic".into()), size: Some(14.0), ..TextFmt::default() });
    c.set_fmt(Some(Part::PointValue(0, 2)), &TextFmt { size: Some(20.0), ..TextFmt::default() });
    let now = texts(&c);
    let name1 = c.series[1].name.clone();
    let entry = now.iter().find(|t| t.text == name1);
    let entry_ok = entry.is_some_and(|t| t.color == red && (t.size - 14.0).abs() < 1e-9 && t.fmt.as_ref().is_some_and(|f| f.style == "Italic"));
    let others_ok = now.iter().filter(|t| t.text == c.series[0].name).all(|t| t.color != red && t.fmt.is_none());
    let big = now.iter().filter(|t| (t.size - 20.0).abs() < 1e-9).count();
    let same_count = plain.len() == now.len();
    out.push((format!("gráficos: una entrada de la leyenda y la etiqueta de un dato con su propio tipo, el resto igual (entrada {entry_ok}, las demás {others_ok}, etiquetas de 20 pt {big}, textos {} y {})", plain.len(), now.len()), entry_ok && others_ok && big == 1 && same_count));
    // The legend as a whole: its entries take it and forget their own size; the whole chart's
    // colour reaches every piece.
    c.set_fmt(Some(Part::Legend), &TextFmt { size: Some(11.0), ..TextFmt::default() });
    let legend_ok = (c.char_fmt(Some(Part::LegendEntry(1))).size - 11.0).abs() < 1e-9 && (c.char_fmt(Some(Part::LegendEntry(0))).size - 11.0).abs() < 1e-9 && c.char_fmt(Some(Part::LegendEntry(1))).style == "Italic";
    let blue = Rgba::hex(0x0A84FF);
    c.set_fmt(None, &TextFmt { color: Some(blue), ..TextFmt::default() });
    let all_ok = c.char_fmt(Some(Part::LegendEntry(1))).color == blue && c.char_fmt(Some(Part::Title)).color == blue && c.ink == blue;
    out.push((format!("gráficos: la leyenda entera cambia sus entradas (tamaño {legend_ok}) y el gráfico entero todas sus partes (color {all_ok})"), legend_ok && all_ok));
    // Kept and read back; a chart of before (a title's size, colour and weight of old) keeps its
    // look, drawn as before.
    let round = serde_json::to_string(&c).ok().and_then(|s| serde_json::from_str::<Chart>(&s).ok()).is_some_and(|b| b.fmts == c.fmts && b.text == c.text);
    let mut old = Chart::new(ChartKind::Line);
    let green = Rgba::hex(0x34C759);
    old.set_look(Part::Title, crate::chart::PartLook { size: Some(22.0), color: Some(green), bold: Some(false), ..Default::default() });
    let json = serde_json::to_string(&old).unwrap_or_default();
    let keys_ok = !json.contains("\"fmts\"") && !json.contains("\"text\"") && !json.contains("\"more\"");
    let f = old.char_fmt(Some(Part::Title));
    let title = texts(&old).into_iter().find(|t| t.text == old.title);
    let old_ok = (f.size - 22.0).abs() < 1e-9 && f.color == green && f.style == "Regular" && title.is_some_and(|t| t.fmt.is_none() && (t.size - 22.0).abs() < 1e-9 && t.color == green && !t.bold);
    out.push((format!("gráficos: los tipos propios se guardan y se leen ({round}); los de antes se abren igual ({old_ok}, sin campos nuevos {keys_ok})"), round && old_ok && keys_ok));
    // The turn control: across turns, up and down tilts, ⇧ keeps to one, within the sliders'
    // ranges.
    let a = turned(ChartKind::Column, 22.0, 18.0, 40.0, 10.0, false);
    let b = turned(ChartKind::Column, 22.0, 18.0, 40.0, 10.0, true);
    let far = turned(ChartKind::Column, 22.0, 18.0, 4000.0, 4000.0, false);
    let lying = turned(ChartKind::Pie, 0.0, 40.0, 4000.0, -4000.0, false);
    let turn_ok = a == (42.0, 22.0) && b == (42.0, 18.0) && far == (90.0, 89.0) && lying == (180.0, -20.0);
    out.push((format!("gráficos 3D: el control de giro gira, inclina y con ⇧ solo en un sentido ({a:?} {b:?} {far:?} {lying:?})"), turn_ok));
    // The light's looks, the bevel and the shadow change the 3D drawing.
    let mut d = Chart::new(ChartKind::Column);
    d.view3d = d.view3d.turned_on(d.kind);
    let fills = |c: &Chart| c.build(fonts).prims.iter().filter(|p| matches!(p, Prim::Fill { .. })).count();
    let colours = |c: &Chart| -> Vec<[u8; 4]> { c.build(fonts).prims.iter().filter_map(|p| if let Prim::Fill { color, .. } = p { Some(color.to_u8()) } else { None }).collect() };
    let base = colours(&d);
    let mut looks_differ = 0;
    for l in [Lighting::Soft, Lighting::Bright, Lighting::Metal, Lighting::Plastic, Lighting::Matte] {
        let mut e = d.clone();
        e.view3d.lighting = l;
        if colours(&e) != base {
            looks_differ += 1;
        }
    }
    let n0 = fills(&d);
    let mut e = d.clone();
    e.view3d.bevel = 60.0;
    let n_bevel = fills(&e);
    let mut e = d.clone();
    e.view3d.shadow = 80.0;
    let n_shadow = fills(&e);
    out.push((format!("gráficos 3D: cinco estilos de luz distintos ({looks_differ}), bisel ({n0} → {n_bevel} caras) y sombra en el suelo ({n_shadow})"), looks_differ == 5 && n_bevel > n0 && n_shadow > n0));
    out
}

impl App {
    /// A family's own name for a style given as regular or bold.
    fn family_style(&self, family: &str, style: &str) -> String {
        let styles = self.fonts.styles(family);
        if styles.is_empty() || styles.iter().any(|s| s == style) {
            return style.to_string();
        }
        let flags = crate::unify::style_flags(style);
        styles.iter().find(|s| crate::unify::style_flags(s) == flags).cloned().unwrap_or_else(|| style.to_string())
    }

    /// Draw's Carácter on a chart's piece (None: the whole chart), every field acting: what
    /// changes becomes that piece's own (src/charttext.rs).
    pub(crate) fn chart_character(&mut self, ui: &mut egui::Ui, id: u64, part: Option<Part>) {
        // Its words typed in on the Lienzo: what is chosen of them (src/richedit.rs).
        if let Some(p) = part {
            if self.rich_fields(ui, crate::richedit::Target::Chart(id, p), false) {
                return;
            }
        }
        let Some((c, _, _)) = self.chart_of(id) else { return };
        let mut cf = c.char_fmt(part);
        cf.style = self.family_style(&cf.family, &cf.style);
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(Unit::Pt);
        let mut v = cf.clone();
        // No preview of the families under the pointer: that shows on Draw's texts.
        let quiet = std::mem::replace(&mut self.no_font_preview, true);
        let picked = crate::units::scope(unit, || self.char_fields(ui, &mut v));
        self.no_font_preview = quiet;
        let mut ch = TextFmt::between(&cf, &v);
        if let Some((fam, sty)) = picked {
            if fam != cf.family {
                ch.family = Some(fam);
            }
            ch.style = Some(sty);
        }
        if !ch.is_empty() {
            self.live_edit("Carácter", |t| {
                if let Some(c) = crate::chartui::chart_mut(t, id) {
                    c.set_fmt(part, &ch);
                }
            });
        }
    }

    /// Draw's Párrafo on a chart's piece: its alignment, its lines' spacing, its indents and the
    /// room round it, where they act on it (the rest dimmed).
    pub(crate) fn chart_paragraph(&mut self, ui: &mut egui::Ui, id: u64, part: Option<Part>) {
        let Some((c, _, _)) = self.chart_of(id) else { return };
        let pf = c.para_fmt(part);
        let (aligns, rows) = Chart::para_takes(part);
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(Unit::Pt);
        let mut v = pf.clone();
        let takes = crate::unify::Takes { align: aligns, ..Default::default() };
        PARA_ROWS.with(|r| r.set(rows));
        crate::units::scope(unit, || crate::unify::keeping(takes, || ui.scope(|ui| self.para_fields(ui, &mut v))));
        PARA_ROWS.with(|r| r.set(&[]));
        let kept = |a: Align| match a {
            Align::Left => aligns[0],
            Align::Center => aligns[1],
            Align::Right => aligns[2],
            Align::Justify => aligns[3],
            _ => false,
        };
        let mut ch = TextFmt::para_between(&pf, &v, rows);
        if v.align != pf.align && kept(v.align) {
            ch.align = Some(v.align);
        }
        if !ch.is_empty() {
            self.live_edit("Párrafo", |t| {
                if let Some(c) = crate::chartui::chart_mut(t, id) {
                    c.set_fmt(part, &ch);
                }
            });
        }
    }
}
