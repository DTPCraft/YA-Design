//! Pictures of fills for Relleno's choices (asked for on 2026-12-27): each kind of fill, pattern,
//! texture, dot shape and procedural kind drawn as the Lienzo draws it, small, in the tiles and in
//! the lists that choose them, with the colours and settings in use.

use crate::model::Paint;
use crate::theme::Pal;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Vec2};
use std::cell::RefCell;

thread_local! {
    /// The pictures made so far (their fill's key and the texture); the last ones are kept.
    static PICTURES: RefCell<Vec<(u64, egui::TextureHandle)>> = const { RefCell::new(Vec::new()) };
}

/// How wide a picture stands for, in points: a fill's motif shows as it would across an object
/// this wide (a small picture of a large pattern would show a piece of one tile).
const SHOWN_W: f64 = 120.0;

fn key_of(p: &Paint, w: u32, h: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(p).unwrap_or_default().hash(&mut s);
    (w, h).hash(&mut s);
    s.finish()
}

/// `p` drawn `w` × `h` points (at the screen's pixels) as the Lienzo draws it across an object
/// `SHOWN_W` points wide.
fn picture(ctx: &egui::Context, p: &Paint, w: f32, h: f32) -> Option<egui::TextureHandle> {
    let ppp = ctx.pixels_per_point();
    let (pw, ph) = ((w * ppp).round().max(2.0) as u32, (h * ppp).round().max(2.0) as u32);
    let key = key_of(p, pw, ph);
    if let Some(t) = PICTURES.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, t)| t.clone())) {
        return Some(t);
    }
    let mut pm = tiny_skia::Pixmap::new(pw, ph)?;
    let vw = SHOWN_W.max(w as f64);
    let vh = vw * h as f64 / w.max(1.0) as f64;
    let bbox = kurbo::Rect::new(0.0, 0.0, vw, vh);
    let local = kurbo::Shape::to_path(&bbox, 0.1);
    let path = crate::render::to_skia_path(&local)?;
    crate::paints::fill_path(&mut pm, &path, &local, p, bbox, kurbo::Affine::scale(pw as f64 / vw), None);
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let t = ctx.load_texture("fill-picture", img, egui::TextureOptions::LINEAR);
    PICTURES.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() >= 96 {
            let _ = v.remove(0);
        }
        v.push((key, t.clone()));
    });
    Some(t)
}

/// `p` drawn in `r` (a checkerboard under what is see-through; «Sin relleno» its red slash).
pub fn draw(ui: &egui::Ui, r: Rect, p: &Paint) {
    if matches!(p, Paint::None | Paint::Solid(_)) {
        crate::theme::paint_chip(ui.painter(), r, p, 4.0);
        return;
    }
    crate::theme::checker(ui.painter(), r, 4.0);
    if let Some(t) = picture(ui.ctx(), p, r.width(), r.height()) {
        ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
}

/// A row of a list: `p`'s picture and its name, lit when `on`.
pub fn row(ui: &mut egui::Ui, pal: &Pal, p: &Paint, name: &str, on: bool) -> Response {
    let w = ui.available_width().max(210.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, 6.0, pal.sel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, pal.hover);
    }
    let pic = Rect::from_min_size(r.min + Vec2::new(4.0, 4.0), Vec2::new(62.0, 26.0));
    draw(ui, pic, p);
    ui.painter().rect_stroke(pic, 3.0, egui::Stroke::new(1.0, Color32::from_black_alpha(36)), egui::StrokeKind::Inside);
    ui.painter().text(Pos2::new(pic.right() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), pal.ink);
    resp
}
