//! Pixel's «Pinceles» (asked for on 2026-12-27): every brush in a list that opens with a picture
//! of each one's stroke, a picture of the brush as it is set now (its Tamaño, Dureza, Opacidad,
//! Flujo and Espaciado), and «Prueba», a white pad to try the brush on, with «Limpiar» under it to
//! clear it. The pictures are painted by the brushes' own engine (src/raster.rs), as they paint
//! on a layer.

use crate::model::Rgba;
use crate::raster::{BrushMode, BrushParams, StrokeBuf};
use crate::theme::Pal;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Vec2};
use std::cell::RefCell;

/// A stroke painted with `bp` along `pts` (pixels) on clear paper, `w` × `h` pixels.
pub fn stroke_picture(bp: &BrushParams, w: u32, h: u32, pts: &[(f32, f32)]) -> Option<tiny_skia::Pixmap> {
    let mut pm = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    let mut sb = StrokeBuf::new(pm.clone());
    for (x, y) in pts {
        crate::raster::stroke_to(&mut pm, &mut sb, *x, *y, bp, &|_, _| 1.0);
    }
    Some(pm)
}

/// The points of a gentle wave across `w` × `h` pixels, `margin` in from each end.
pub fn wave(w: f32, h: f32, margin: f32) -> Vec<(f32, f32)> {
    let n = 96;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            (margin + (w - 2.0 * margin).max(1.0) * t, h / 2.0 + h * 0.2 * (t * std::f32::consts::TAU).sin())
        })
        .collect()
}

thread_local! {
    /// The pictures made so far (their settings' key and the texture); the last ones are kept.
    static PICTURES: RefCell<Vec<(u64, egui::TextureHandle)>> = const { RefCell::new(Vec::new()) };
    /// «Prueba»'s pad.
    static PAD: RefCell<Option<Pad>> = const { RefCell::new(None) };
}

fn key_of(bp: &BrushParams, w: u32, h: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    for v in [bp.size, bp.hardness, bp.opacity, bp.flow, bp.spacing, bp.grain, bp.scatter, bp.strength, bp.color.r, bp.color.g, bp.color.b, bp.color.a] {
        v.to_bits().hash(&mut s);
    }
    format!("{:?}", bp.mode).hash(&mut s);
    (w, h).hash(&mut s);
    s.finish()
}

/// The picture of `bp`'s stroke across `w` × `h` pixels (made once for those settings), and
/// whether it shows on white paper (the texture holds the stroke alone).
fn picture(ctx: &egui::Context, bp: &BrushParams, w: u32, h: u32) -> Option<egui::TextureHandle> {
    let key = key_of(bp, w, h);
    if let Some(t) = PICTURES.with(|p| p.borrow().iter().find(|(k, _)| *k == key).map(|(_, t)| t.clone())) {
        return Some(t);
    }
    let margin = (bp.size / 2.0 + 4.0).min(w as f32 / 4.0);
    let pm = stroke_picture(bp, w, h, &wave(w as f32, h as f32, margin))?;
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let t = ctx.load_texture("brush-picture", img, egui::TextureOptions::LINEAR);
    PICTURES.with(|p| {
        let mut v = p.borrow_mut();
        if v.len() >= 64 {
            let _ = v.remove(0);
        }
        v.push((key, t.clone()));
    });
    Some(t)
}

/// The settings of brush `size`… as the engine takes them, painting `color` (the pixel pencil
/// always hard, without grain or scatter).
#[allow(clippy::too_many_arguments)]
pub fn params(b: &crate::tools::BrushSettings, color: Rgba, mode: BrushMode, pencil: bool) -> BrushParams {
    BrushParams {
        size: b.size,
        hardness: if pencil { 1.0 } else { b.hardness },
        opacity: b.opacity,
        flow: if pencil { 1.0 } else { b.flow },
        spacing: b.spacing,
        color,
        mode,
        strength: b.strength,
        pen: None,
        grain: if pencil { 0.0 } else { b.grain },
        scatter: if pencil { 0.0 } else { b.scatter },
    }
}

/// What a Pixel tool paints with on the test pad: the eraser erases, the retouching tools
/// retouch, the rest paint.
pub fn mode_for(tool: crate::tools::Tool) -> BrushMode {
    use crate::tools::Tool;
    match tool {
        Tool::Eraser => BrushMode::Erase,
        Tool::Blur => BrushMode::Blur,
        Tool::Sharpen => BrushMode::Sharpen,
        Tool::Smudge => BrushMode::Smudge,
        Tool::Dodge => BrushMode::Dodge,
        Tool::Burn => BrushMode::Burn,
        Tool::Sponge => BrushMode::Sponge,
        Tool::Solarize => BrushMode::Solarize,
        _ => BrushMode::Paint,
    }
}

/// A brush's stroke drawn in `r` on white paper, its size cut down to fit the picture's height.
pub fn draw_stroke(ui: &egui::Ui, r: Rect, bp: &BrushParams) {
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = ((r.width() * ppp).round().max(2.0) as u32, (r.height() * ppp).round().max(2.0) as u32);
    let mut fit = *bp;
    fit.size = bp.size.min(h as f32 * 0.62).max(1.0);
    ui.painter().rect_filled(r, 4.0, Color32::WHITE);
    if let Some(t) = picture(ui.ctx(), &fit, w, h) {
        ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
}

/// A row of the brushes' list: the picture of its stroke and its name, lit when `on`.
pub fn preset_row(ui: &mut egui::Ui, pal: &Pal, name: &str, bp: &BrushParams, on: bool) -> Response {
    let w = ui.available_width().max(230.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, 6.0, pal.sel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, pal.hover);
    }
    let pic = Rect::from_min_size(r.min + Vec2::new(4.0, 4.0), Vec2::new(110.0, 26.0));
    draw_stroke(ui, pic, bp);
    ui.painter().text(Pos2::new(pic.right() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), pal.ink);
    resp
}

/// «Prueba»'s pad: what has been painted on it (clear where nothing has), the stroke being
/// painted, and its texture.
struct Pad {
    pm: tiny_skia::Pixmap,
    stroke: Option<StrokeBuf>,
    tex: Option<egui::TextureHandle>,
    changed: bool,
}

/// «Prueba»: a white pad `h` points tall the width of the card, to try brush `bp` on (pressed
/// and dragged, it paints as on a layer); «Limpiar» under it clears it.
pub fn test_pad(ui: &mut egui::Ui, bp: &BrushParams, h: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let w = ui.available_width().max(60.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let (pw, ph) = ((w * ppp).round() as u32, (h * ppp).round() as u32);
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let down = resp.is_pointer_button_down_on();
    PAD.with(|pad| {
        let mut pad = pad.borrow_mut();
        // A new pad where there was none, or where the card changed width.
        if pad.as_ref().is_none_or(|p| p.pm.width() != pw || p.pm.height() != ph) {
            if let Some(pm) = tiny_skia::Pixmap::new(pw.max(1), ph.max(1)) {
                *pad = Some(Pad { pm, stroke: None, tex: None, changed: true });
            }
        }
        let Some(p) = pad.as_mut() else { return };
        // Pressed: the brush paints where the pointer goes, a dab where it's only clicked.
        match (down, pointer) {
            (true, Some(q)) => {
                let (x, y) = ((q.x - r.left()) * ppp, (q.y - r.top()) * ppp);
                if p.stroke.is_none() {
                    p.stroke = Some(StrokeBuf::new(p.pm.clone()));
                }
                if let Some(sb) = p.stroke.as_mut() {
                    crate::raster::stroke_to(&mut p.pm, sb, x, y, bp, &|_, _| 1.0);
                    p.changed = true;
                }
                ui.ctx().request_repaint();
            }
            _ => p.stroke = None,
        }
        ui.painter().rect_filled(r, 6.0, Color32::WHITE);
        if p.changed || p.tex.is_none() {
            let img = egui::ColorImage::from_rgba_premultiplied([p.pm.width() as usize, p.pm.height() as usize], p.pm.data());
            match &mut p.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => p.tex = Some(ui.ctx().load_texture("brush-test-pad", img, egui::TextureOptions::LINEAR)),
            }
            p.changed = false;
        }
        if let Some(t) = &p.tex {
            ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        ui.painter().rect_stroke(r, 6.0, egui::Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
    });
    let _ = resp.on_hover_cursor(egui::CursorIcon::Crosshair);
}

/// «Limpiar»: the test pad clear again.
pub fn clear_pad() {
    PAD.with(|pad| {
        if let Some(p) = pad.borrow_mut().as_mut() {
            p.pm.fill(tiny_skia::Color::TRANSPARENT);
            p.stroke = None;
            p.changed = true;
        }
    });
}

/// Whether anything has been painted on the test pad (for the checks).
pub fn pad_inked() -> bool {
    PAD.with(|pad| pad.borrow().as_ref().is_some_and(|p| p.pm.pixels().iter().any(|q| q.alpha() > 0)))
}
