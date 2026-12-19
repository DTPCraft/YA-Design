//! Form's checks before printing, as page layout applications keep them live:
//! - the problems found in the document while it changes (text that doesn't fit, fonts that
//!   aren't installed, pictures too coarse for print or whose file is gone, empty picture frames,
//!   objects that leave the Lienzo but stop short of the bleed), counted in the info bar and
//!   listed in Comprobación, each one a click away;
//! - Vínculos: the pictures placed from files, with their file's state, Lienzo and effective
//!   resolution, to go to, update from the file, link to another file or keep only inside.

use crate::app::App;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2};
use std::cell::RefCell;

/// What a problem is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    Overset,
    Font,
    LowRes,
    Missing,
    EmptyFrame,
    Bleed,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: IssueKind,
    pub text: String,
    /// The object to go to.
    pub node: Option<u64>,
}

/// Effective resolution under which a picture is too coarse for print (ppp).
pub const MIN_PPI: f64 = 150.0;

/// A picture's effective resolution where it's placed (pixels per inch on the Lienzo).
pub fn effective_ppi(px: &PixelData) -> f64 {
    72.0 / px.xf.a().determinant().abs().sqrt().max(1e-9)
}

/// Every problem in the document, Lienzos first, then masters.
pub fn issues(doc: &Document, layouts: &std::collections::HashMap<u64, crate::compose::StoryLayout>, fonts: &crate::text::FontDb) -> Vec<Issue> {
    let mut out = vec![];
    for s in &doc.stories {
        if layouts.get(&s.id).is_some_and(|l| l.overset) {
            out.push(Issue { kind: IssueKind::Overset, text: "Texto desbordado: no cabe en sus marcos".into(), node: s.frames.last().copied() });
        }
    }
    // Each font missing once, with the first text that uses it.
    if fonts.ready {
        let mut seen: Vec<&str> = vec![];
        for s in &doc.stories {
            for p in &s.paras {
                for r in &p.runs {
                    let fam = r.fmt.family.as_str();
                    if !seen.contains(&fam) && !fonts.has_family(fam) {
                        seen.push(fam);
                        out.push(Issue { kind: IssueKind::Font, text: format!("Falta la fuente «{fam}»"), node: s.frames.first().copied() });
                    }
                }
            }
        }
    }
    let layout = doc.kind == DocKind::Layout;
    for (master, list) in [(false, &doc.pages), (true, &doc.masters)] {
        for (pi, p) in list.iter().enumerate() {
            for l in &p.layers {
                l.walk(&mut |n| {
                    if let Kind::Pixel(px) = &n.kind {
                        let ppi = effective_ppi(px);
                        if layout && n.visible && ppi < MIN_PPI {
                            out.push(Issue { kind: IssueKind::LowRes, text: format!("«{}» a {:.0} ppp efectivos (baja para imprenta)", n.name, ppi), node: Some(n.id) });
                        }
                        if px.source.as_deref().is_some_and(|s| !std::path::Path::new(s).exists()) {
                            out.push(Issue { kind: IssueKind::Missing, text: format!("Falta el archivo de «{}»", n.name), node: Some(n.id) });
                        }
                    }
                    if let Kind::Shape(s) = &n.kind {
                        if s.frame && n.children.is_empty() {
                            out.push(Issue { kind: IssueKind::EmptyFrame, text: "Marco de imagen vacío".into(), node: Some(n.id) });
                        }
                    }
                });
            }
            // Objects that leave the Lienzo but stop short of the bleed (a white line once cut);
            // facing Lienzos have none at the spine.
            if layout && !master && doc.bleed > 0.5 {
                let left = doc.is_left_page(pi);
                let (spine_left, spine_right) = (doc.facing && !left, left);
                for l in p.layers.iter().filter(|l| l.visible) {
                    for c in l.children.iter().filter(|c| c.visible) {
                        let Some(b) = c.page_bounds() else { continue };
                        let short = |by: f64| by > 0.05 && by < doc.bleed - 0.25;
                        if (!spine_left && short(-b.x0)) || (!spine_right && short(b.x1 - p.w)) || short(-b.y0) || short(b.y1 - p.h) {
                            out.push(Issue { kind: IssueKind::Bleed, text: format!("«{}» sale del Lienzo sin llegar al sangrado", c.name), node: Some(c.id) });
                        }
                    }
                }
            }
        }
    }
    out
}

thread_local! {
    /// The problems counted for the info bar: (document, revision, fonts ready, time bucket) → count.
    static COUNT: RefCell<Option<((usize, u64, bool, i64), usize)>> = const { RefCell::new(None) };
    /// A file window for «Volver a vincular»: the picture and the answer to come.
    static RELINK: RefCell<Option<(u64, crate::fileio::FileAnswer)>> = const { RefCell::new(None) };
}

/// How many problems the document in front has (worked out again when it changes, and every few
/// seconds for files that come and go).
pub fn issue_count(app: &App, now: f64) -> usize {
    let Some(t) = app.tab() else { return 0 };
    let key = (app.active, t.rev, app.fonts.ready, (now / 4.0) as i64);
    if let Some((k, n)) = COUNT.with(|c| c.borrow().clone()) {
        if k == key {
            return n;
        }
    }
    let n = issues(&t.doc, &t.layouts, &app.fonts).len();
    COUNT.with(|c| *c.borrow_mut() = Some((key, n)));
    n
}

/// A picture placed from a file.
#[derive(Clone, Debug)]
pub struct Link {
    pub node: u64,
    pub name: String,
    pub path: String,
    pub exists: bool,
    pub master: bool,
    pub page: usize,
    pub ppi: f64,
    pub px: (u32, u32),
}

/// Every picture with a file, Lienzos first, in their order.
pub fn links(doc: &Document) -> Vec<Link> {
    let mut out = vec![];
    for (master, list) in [(false, &doc.pages), (true, &doc.masters)] {
        for (pi, p) in list.iter().enumerate() {
            for l in &p.layers {
                l.walk(&mut |n| {
                    if let Kind::Pixel(px) = &n.kind {
                        if let Some(src) = &px.source {
                            out.push(Link { node: n.id, name: n.name.clone(), path: src.clone(), exists: std::path::Path::new(src).exists(), master, page: pi, ppi: effective_ppi(px), px: (px.raster.w(), px.raster.h()) });
                        }
                    }
                });
            }
        }
    }
    out
}

/// Picture `id` takes the pixels of `pm` (from `path`): as wide on the Lienzo as it was, in the
/// same place and turn (its height follows the new picture's shape). True when it was there.
pub fn replace_picture(doc: &mut Document, id: u64, pm: tiny_skia::Pixmap, path: &str, rename: bool) -> bool {
    let Some(n) = doc.get_mut(id) else { return false };
    let Kind::Pixel(px) = &mut n.kind else { return false };
    let k = px.raster.w() as f64 / pm.width().max(1) as f64;
    px.xf = Xf::from(px.xf.a() * kurbo::Affine::scale(k));
    px.raster = Raster(std::sync::Arc::new(pm));
    px.source = Some(path.to_string());
    if rename {
        if let Some(f) = std::path::Path::new(path).file_name() {
            n.name = f.to_string_lossy().to_string();
        }
    }
    true
}

fn chosen_key() -> egui::Id {
    egui::Id::unique("form-link-chosen")
}

/// Asked from the info bar's badge: open Comprobación.
fn open_key() -> egui::Id {
    egui::Id::unique("form-check-open")
}

/// The info bar's badge (Form): a green dot and «Sin problemas», or a red one and how many there
/// are; a click opens Comprobación. Drawn right of the info bar (`bar`).
pub fn hud_badge(app: &App, ui: &egui::Ui, bar: Rect) {
    if app.persona != crate::app::Persona::Layout || app.tab().is_none_or(|t| t.doc.kind != DocKind::Layout) {
        return;
    }
    let pal = app.pal;
    let now = ui.input(|i| i.time);
    let n = issue_count(app, now);
    let text = match n {
        0 => "Sin problemas".to_string(),
        1 => "1 problema".to_string(),
        n => format!("{n} problemas"),
    };
    let p = ui.painter();
    let g = p.layout_no_wrap(text, FontId::proportional(11.0), pal.muted);
    let r = Rect::from_min_size(egui::pos2(bar.right() + 6.0, bar.top()), Vec2::new(g.size().x + 30.0, bar.height()));
    let resp = ui.interact(r, egui::Id::unique("form-check-badge"), Sense::click());
    p.rect_filled(r, CornerRadius::same(7), if resp.hovered() { pal.hover } else if pal.dark { Color32::from_rgba_unmultiplied(30, 30, 31, 220) } else { Color32::from_rgba_unmultiplied(250, 250, 252, 230) });
    p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
    let dot = if n == 0 { pal.ok } else { Color32::from_rgb(0xE5, 0x3E, 0x3E) };
    p.circle_filled(egui::pos2(r.left() + 12.0, r.center().y), 4.0, dot);
    p.galley(egui::pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g, pal.muted);
    if resp.tip("Comprobación: clic para ver la lista").clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(open_key(), true));
    }
}

impl App {
    /// Form's step each frame: the badge's click, the relink window's answer.
    pub(crate) fn form_check_step(&mut self, ctx: &egui::Context) {
        if ctx.data_mut(|d| d.remove_temp::<bool>(open_key())).unwrap_or(false) {
            self.open_palette(crate::studio::P_PREFLIGHT);
        }
        let answer = RELINK.with(|r| {
            let mut r = r.borrow_mut();
            let (_, fut) = r.as_mut()?;
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            match fut.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(a) => r.take().map(|(id, _)| (id, a)),
                std::task::Poll::Pending => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                    None
                }
            }
        });
        if let Some((id, Some(paths))) = answer {
            if let Some(p) = paths.first() {
                let now = ctx.input(|i| i.time);
                self.relink_picture(id, p, now);
            }
        }
    }

    /// Picture `id` linked to the file at `path` (its pixels read again from it).
    pub(crate) fn relink_picture(&mut self, id: u64, path: &std::path::Path, now: f64) {
        match crate::fileio::load_image(path) {
            Ok(pm) => {
                let p = path.display().to_string();
                let mut ok = false;
                self.edit("Volver a vincular", |t| ok = replace_picture(&mut t.doc, id, pm, &p, true));
                if ok {
                    self.notify("La imagen se vinculó al archivo nuevo.", now);
                }
            }
            Err(e) => self.notify(format!("No se pudo leer el archivo: {e}"), now),
        }
    }

    /// Picture `id`'s pixels read again from its file.
    pub(crate) fn update_picture(&mut self, id: u64, now: f64) {
        let Some(path) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| if let Kind::Pixel(px) = &n.kind { px.source.clone() } else { None }) else { return };
        match crate::fileio::load_image(std::path::Path::new(&path)) {
            Ok(pm) => {
                self.edit("Actualizar vínculo", |t| {
                    replace_picture(&mut t.doc, id, pm, &path, false);
                });
                self.notify("Imagen actualizada desde su archivo.", now);
            }
            Err(e) => self.notify(format!("No se pudo leer el archivo: {e}"), now),
        }
    }

    /// Shows object `id`: its Lienzo (or master) in view and it chosen.
    pub(crate) fn go_to_node(&mut self, id: u64) {
        let Some(t) = self.tab_mut() else { return };
        let Some(np) = t.doc.find(id) else { return };
        if t.masters_view != np.master || t.page != np.page {
            t.masters_view = np.master;
            t.page = np.page;
            t.need_fit = true;
        }
        t.text = None;
        t.sel = vec![id];
    }

    /// Comprobación (Form): the problems found and the pictures' files.
    pub(crate) fn form_preflight_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let Some(t) = self.tab() else { return };
        let found = issues(&t.doc, &t.layouts, &self.fonts);
        let labels = crate::formpages::all_labels(&t.doc);
        let place = |id: Option<u64>| -> String {
            match id.and_then(|i| t.doc.find(i)) {
                Some(np) if np.master => t.doc.masters.get(np.page).map(|m| m.name.clone()).unwrap_or_default(),
                Some(np) => format!("Lienzo {}", labels.get(np.page).cloned().unwrap_or_default()),
                None => String::new(),
            }
        };
        let rows: Vec<(String, String, Option<u64>)> = found.iter().map(|i| (i.text.clone(), place(i.node), i.node)).collect();
        let links = links(&t.doc);
        let link_rows: Vec<(Link, String)> = links.into_iter().map(|l| {
            let at = if l.master { t.doc.masters.get(l.page).map(|m| m.name.clone()).unwrap_or_default() } else { format!("Lienzo {}", labels.get(l.page).cloned().unwrap_or_default()) };
            (l, at)
        }).collect();
        let now = ui.input(|i| i.time);
        let mut go: Option<u64> = None;
        // The summary, as the info bar shows it.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            if rows.is_empty() {
                crate::icons::paint(ui, "circle-check", r, pal.ok);
                ui.label(RichText::new("Sin problemas").color(pal.ok));
            } else {
                ui.painter().circle_filled(r.center(), 5.0, Color32::from_rgb(0xE5, 0x3E, 0x3E));
                ui.label(RichText::new(if rows.len() == 1 { "1 problema".to_string() } else { format!("{} problemas", rows.len()) }).color(pal.ink));
            }
        });
        if !rows.is_empty() {
            crate::theme::fold_section(ui, &pal, "form-check-issues", "Problemas", true, |ui| {
                for (k, (text, at, node)) in rows.iter().enumerate() {
                    if wrapped_row(ui, &pal, ("issue", k), pal.warn, &format!("⚠︎ {text}"), at, false).clicked() {
                        go = *node;
                    }
                }
            });
        }
        let chosen: Option<u64> = ui.data(|d| d.get_temp(chosen_key())).filter(|id: &u64| link_rows.iter().any(|(l, _)| l.node == *id));
        let mut act: Option<(u8, u64)> = None;
        crate::theme::fold_section(ui, &pal, "form-check-links", &format!("Vínculos ({})", link_rows.len()), true, |ui| {
            if link_rows.is_empty() {
                crate::theme::empty_state(ui, &pal, "Ninguna imagen colocada desde un archivo", "Archivo ▸ Colocar… pone una imagen y recuerda su archivo");
                return;
            }
            for (l, at) in &link_rows {
                let low = l.ppi < MIN_PPI;
                let state = if !l.exists { "Falta el archivo" } else { "Vinculado" };
                let sub = format!("{at} · {:.0} ppp{} · {state}", l.ppi, if low { " (baja)" } else { "" });
                let resp = wrapped_row(ui, &pal, ("link", l.node), if l.exists { pal.ok } else { Color32::from_rgb(0xE5, 0x3E, 0x3E) }, &format!("● {}", l.name), &sub, chosen == Some(l.node));
                let resp = resp.tip(format!("{}\n{} × {} px", l.path, l.px.0, l.px.1));
                if resp.clicked() {
                    ui.data_mut(|d| d.insert_temp(chosen_key(), l.node));
                }
                if resp.double_clicked() {
                    go = Some(l.node);
                }
            }
            // What the chosen picture's file can do.
            let pick = chosen.and_then(|c| link_rows.iter().find(|(l, _)| l.node == c));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let on = pick.is_some();
                if ui.add_enabled(on, egui::Button::new("Ir")).tip("Muestra la imagen en su Lienzo y la elige").clicked() {
                    act = pick.map(|(l, _)| (0, l.node));
                }
                if ui.add_enabled(pick.is_some_and(|(l, _)| l.exists), egui::Button::new("Actualizar")).tip("Lee de nuevo la imagen de su archivo").clicked() {
                    act = pick.map(|(l, _)| (1, l.node));
                }
                if ui.add_enabled(on, egui::Button::new("Volver a vincular…")).tip("Toma la imagen de otro archivo, en el mismo sitio y con el mismo ancho").clicked() {
                    act = pick.map(|(l, _)| (2, l.node));
                }
                if ui.add_enabled(on, egui::Button::new("Incrustar")).tip("La imagen queda solo dentro del documento, sin su archivo").clicked() {
                    act = pick.map(|(l, _)| (3, l.node));
                }
            });
        });
        if let Some(id) = go {
            self.go_to_node(id);
        }
        match act {
            Some((0, id)) => self.go_to_node(id),
            Some((1, id)) => self.update_picture(id, now),
            Some((2, id)) => {
                if RELINK.with(|r| r.borrow().is_none()) {
                    let fut = ask_relink();
                    RELINK.with(|r| *r.borrow_mut() = Some((id, fut)));
                }
            }
            Some((3, id)) => self.edit("Incrustar imagen", |t| {
                if let Some(Node { kind: Kind::Pixel(px), .. }) = t.doc.get_mut(id) {
                    px.source = None;
                }
            }),
            _ => {}
        }
    }
}

/// A row of a list as wide as the palette: its text wrapped to fit (in `color`), `sub` under it
/// in grey; `on` draws it chosen. Its response answers clicks.
fn wrapped_row(ui: &mut egui::Ui, pal: &crate::theme::Pal, salt: (&str, impl std::hash::Hash + std::fmt::Debug), color: Color32, text: &str, sub: &str, on: bool) -> egui::Response {
    let w = ui.available_width();
    let main = ui.painter().layout(text.to_string(), FontId::proportional(12.0), color, (w - 10.0).max(20.0));
    let small = (!sub.is_empty()).then(|| ui.painter().layout(sub.to_string(), FontId::proportional(10.5), pal.muted, (w - 10.0).max(20.0)));
    let h = main.size().y + small.as_ref().map(|g| g.size().y + 1.0).unwrap_or(0.0) + 6.0;
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let resp = ui.interact(r, ui.scope_id().with(salt), Sense::click());
    if on {
        ui.painter().rect_filled(r, CornerRadius::same(5), pal.sel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover);
    }
    let y = r.top() + 3.0;
    let main_h = main.size().y;
    ui.painter().galley(egui::pos2(r.left() + 5.0, y), main, color);
    if let Some(g) = small {
        ui.painter().galley(egui::pos2(r.left() + 5.0, y + main_h + 1.0), g, pal.muted);
    }
    resp
}

/// «Volver a vincular»: a picture file (a sheet on macOS, as «Colocar»).
fn ask_relink() -> crate::fileio::FileAnswer {
    #[cfg(target_os = "macos")]
    {
        let d = rfd::AsyncFileDialog::new().set_title("Volver a vincular").add_filter("Imágenes", crate::imgformats::READ_EXTS);
        Box::pin(async move { d.pick_file().await.map(|h| vec![h.path().to_path_buf()]) })
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let r = rfd::FileDialog::new().set_title("Volver a vincular").add_filter("Imágenes", crate::imgformats::READ_EXTS).pick_file().map(|p| vec![p]);
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let r: Option<Vec<std::path::PathBuf>> = None;
        Box::pin(std::future::ready(r))
    }
}
