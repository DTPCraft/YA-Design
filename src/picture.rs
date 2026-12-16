//! Pixel: a picture opened with a double click holds layers — its children, drawn over its own
//! pixels and cut to its canvas — and the tools work in it: brushes paint one of its layers, what
//! is made goes in as a layer, an adjustment layer changes the picture alone. The Layers palette
//! shows them (each one shown or hidden, locked or unlocked); a click outside the picture closes
//! it, and it moves, scales and turns as one object again, its layers kept for next time. Also
//! the chosen picture's «Tamaño de imagen» and «Tamaño del lienzo», and which commands are
//! Pixel's own (dimmed elsewhere and with no picture chosen).

use crate::app::{App, DocTab, Persona};
use crate::menus::Action;
use crate::model::*;
use crate::theme::Tip;
use crate::tools::Tool;
use eframe::egui;
use kurbo::{Affine, Point, Rect};

/// Tools that work on an opened picture's pixels (or on the view) and leave it open when they
/// press outside it; any other one closes it there.
pub fn keeps_open(tool: Tool) -> bool {
    crate::tools::is_pixel_brush(tool) || matches!(tool, Tool::Hand | Tool::Zoom | Tool::Eyedropper | Tool::Crop | Tool::Gradient | Tool::Bucket | Tool::MarqueeRect | Tool::MarqueeEllipse | Tool::Lasso | Tool::PolyLasso | Tool::Wand)
}

/// Pixel's own commands: they work on a picture's pixels, or on a pixel selection over it.
pub fn pixel_only(a: &Action) -> bool {
    use Action as A;
    matches!(
        a,
        A::Adjust(_) | A::AutoTone | A::AutoContrast | A::AutoColor | A::Desaturate | A::Equalize | A::Filter(_) | A::LastFilter | A::SelectAlpha | A::SelectFromObject | A::ShowChannels | A::MixChannels | A::ConvertColorSpace | A::SelectInverse | A::Feather | A::Grow | A::Shrink | A::FillSelection | A::StrokeSelection | A::CropToSelection | A::MaskFromSelection | A::CopyMerged | A::NewPixelLayer | A::NewAdjustment(_) | A::MergeDown | A::ImageSize | A::CanvasSize
    )
}

/// Whether command `a` can act in mode `persona` with what `tab` has chosen: Pixel's own only in
/// Pixel with a picture chosen on the Lienzo (or one opened); an opened picture itself stays
/// whole and where it is while its layers are edited.
pub fn allows(persona: Persona, tab: &DocTab, a: &Action) -> bool {
    use Action as A;
    if pixel_only(a) && !(persona == Persona::Pixel && tab.chosen_picture().is_some()) {
        return false;
    }
    let whole = tab.open_pic.is_some_and(|p| tab.sel.contains(&p));
    !(whole
        && matches!(
            a,
            A::Cut | A::Delete | A::DeleteLayer | A::Duplicate | A::DuplicateLayer | A::Group | A::Ungroup | A::Arrange(_) | A::Lock | A::Hide | A::FlipH | A::FlipV | A::Rotate(_) | A::FreeTransform | A::TransformDialog | A::AlignObjects(_) | A::ClipMask | A::MergeDown | A::Rasterize | A::Repeat(_) | A::MakeSymbol | A::StepRepeat | A::AddMask
        ))
}

/// A picture's resolution: its pixels per inch on the page (across).
pub fn picture_ppi(p: &PixelData) -> f64 {
    let a = p.xf.a();
    72.0 / (a * Point::new(1.0, 0.0) - a * Point::ZERO).hypot().max(1e-9)
}

/// The resolution «Tamaño de imagen» shows (to a tenth).
pub fn shown_ppi(p: &PixelData) -> f64 {
    (picture_ppi(p) * 10.0).round() / 10.0
}

/// «Tamaño de imagen» of picture `n`: `w` × `h` pixels (resampled; with `resample` off they stay
/// as they are) at `dpi` pixels per inch, its top left corner and its turn kept; its layers
/// follow it.
pub fn resize_picture(n: &mut Node, w: u32, h: u32, dpi: f64, resample: bool) {
    let Kind::Pixel(p) = &n.kind else { return };
    let (w0, h0) = (p.raster.w(), p.raster.h());
    let (w, h) = if resample { (w.max(1), h.max(1)) } else { (w0, h0) };
    let xf = p.xf.a();
    let sx = (xf * Point::new(1.0, 0.0) - xf * Point::ZERO).hypot().max(1e-9);
    // The resolution as shown (unchanged): the picture keeps its own exactly.
    let f = if (dpi - shown_ppi(p)).abs() < 1e-9 { 1.0 } else { 72.0 / dpi.max(1.0) / sx };
    let (kx, ky) = (w as f64 / w0 as f64, h as f64 / h0 as f64);
    if (f - 1.0).abs() < 1e-12 && w == w0 && h == h0 {
        return;
    }
    n.transform_by(xf * Affine::scale(f) * Affine::scale_non_uniform(kx, ky) * xf.inverse());
    if resample && (w != w0 || h != h0) {
        n.walk_mut(&mut |c| {
            if let Kind::Pixel(px) = &mut c.kind {
                let rw = ((px.raster.w() as f64) * kx).round().max(1.0) as u32;
                let rh = ((px.raster.h() as f64) * ky).round().max(1.0) as u32;
                let (ax, ay) = (rw as f64 / px.raster.w() as f64, rh as f64 / px.raster.h() as f64);
                let new = crate::raster::resample(&px.raster.0, rw, rh);
                px.raster = Raster(std::sync::Arc::new(new));
                px.xf.set(px.xf.a() * Affine::scale_non_uniform(1.0 / ax, 1.0 / ay));
            }
        });
    }
}

fn same_xf(a: Affine, b: Affine) -> bool {
    a.as_coeffs().iter().zip(b.as_coeffs().iter()).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// A layer's box (the one its handles show: its own, turned and slanted with it; a group's round
/// its members) in its units, and what puts them on the page.
pub fn layer_box(c: &Node) -> Option<(Affine, Rect)> {
    c.own_box().filter(|(a, _)| a.determinant().abs() > 1e-12).or_else(|| c.box_page_bounds().map(|b| (Affine::IDENTITY, b)))
}

/// Whether page point `pt` is in box `b` (its units, `a` puts them on the page), or within `tol`
/// points of it.
fn box_holds(a: Affine, b: Rect, pt: Point, tol: f64) -> bool {
    let (sx, sy) = ((a * Point::new(1.0, 0.0) - a * Point::ZERO).hypot().max(1e-9), (a * Point::new(0.0, 1.0) - a * Point::ZERO).hypot().max(1e-9));
    b.inflate(tol / sx, tol / sy).contains(a.inverse() * pt)
}

/// How much of each pixel of `s`'s grid `path` (page units) covers, filled by `rule`.
fn fill_cover(s: &crate::raster::Selection, path: &kurbo::BezPath, rule: tiny_skia::FillRule) -> Option<Vec<u8>> {
    let mut mask = tiny_skia::Mask::new(s.w, s.h)?;
    if let Some(p) = crate::render::to_skia_path(path) {
        let k = s.scale as f32;
        mask.fill_path(&p, rule, true, tiny_skia::Transform::from_scale(k, k));
    }
    Some(mask.data().to_vec())
}

/// What a pixel selection made from object `n` covers on `s`'s grid (page units): a shape's area
/// as drawn (its fill and its stroke), a text's letters, a picture's opaque pixels (with its own
/// layers, cut to its canvas, however deep they go), a group's members together. None when it
/// has nothing to give.
pub fn coverage(ctx: &crate::render::Ctx, n: &Node, s: &crate::raster::Selection) -> Option<Vec<u8>> {
    if !n.visible {
        return None;
    }
    match &n.kind {
        Kind::Group => {
            let mut out: Option<Vec<u8>> = None;
            for c in &n.children {
                if let Some(cv) = coverage(ctx, c, s) {
                    match &mut out {
                        Some(o) => o.iter_mut().zip(&cv).for_each(|(a, b)| *a = (*a).max(*b)),
                        None => out = Some(cv),
                    }
                }
            }
            out
        }
        Kind::Shape(sd) => {
            // Its outline as drawn (bent by an envelope, a perspective or a warp): what its fill
            // covers, and its stroke where it has one (an open line's whole stroke; an inside or
            // outside one on that side of the outline).
            let raw = sd.geom.to_bez();
            let local = if n.vfx.warps() { n.vfx.warp_path(&raw, sd.local_bounds()) } else { raw };
            let a = sd.xf.a();
            let mut outline = local.clone();
            outline.apply_affine(a);
            let inside = fill_cover(s, &outline, tiny_skia::FillRule::EvenOdd)?;
            let stroked = sd.stroke.visible();
            let mut out = if stroked && matches!(sd.fill, Paint::None) { vec![0u8; inside.len()] } else { inside.clone() };
            if stroked {
                let closed = matches!(local.elements().last(), Some(kurbo::PathEl::ClosePath));
                let k = (a.determinant().abs().sqrt() * s.scale).max(1e-3) as f32;
                if let Some(line) = crate::strokes::stroke_area(&local, &sd.stroke, k, closed).and_then(|mut l| {
                    l.apply_affine(a);
                    fill_cover(s, &l, tiny_skia::FillRule::Winding)
                }) {
                    for ((o, l), i) in out.iter_mut().zip(&line).zip(&inside) {
                        let l = match sd.stroke.align {
                            StrokeAlign::Inside if closed => (*l as u32 * *i as u32 / 255) as u8,
                            StrokeAlign::Outside if closed => (*l as u32 * (255 - *i as u32) / 255) as u8,
                            _ => *l,
                        };
                        *o = (*o).max(l);
                    }
                }
            }
            Some(out)
        }
        Kind::Text(t) => {
            // Its letters (bent as they're drawn); its box when it has none laid out.
            let letters = ctx.layouts.get(&t.story).and_then(|l| l.frame(n.id)).map(|fl| crate::textfx::letters(fl, n, Rect::new(0.0, 0.0, t.w, t.h))).filter(|l| !l.elements().is_empty());
            let path = match letters {
                Some(mut l) => {
                    l.apply_affine(t.xf.a());
                    l
                }
                None => crate::booleans::node_outline(n)?,
            };
            fill_cover(s, &path, tiny_skia::FillRule::Winding)
        }
        Kind::Pixel(_) => {
            // Drawn alone (no opacity, blend mode or effects of its own), its alpha kept.
            let b = n.page_bounds()?;
            let k = s.scale;
            let dev = Rect::new(b.x0 * k, b.y0 * k, b.x1 * k, b.y1 * k).intersect(Rect::new(0.0, 0.0, s.w as f64, s.h as f64));
            if !(dev.width() > 0.0 && dev.height() > 0.0) {
                return None;
            }
            let (x0, y0) = (dev.x0.floor() as i64, dev.y0.floor() as i64);
            let (w, h) = ((dev.x1.ceil() as i64 - x0).max(1) as u32, (dev.y1.ceil() as i64 - y0).max(1) as u32);
            let mut pm = tiny_skia::Pixmap::new(w, h)?;
            let mut plain = n.clone();
            plain.opacity = 1.0;
            plain.blend = Blend::Normal;
            plain.effects = Effects::default();
            plain.vfx.fade = None;
            crate::render::render_node(ctx, &plain, &mut pm, Affine::translate((-(x0 as f64), -(y0 as f64))) * Affine::scale(k), None);
            let mut out = vec![0u8; (s.w * s.h) as usize];
            for yy in 0..h as i64 {
                let sy = y0 + yy;
                if sy < 0 || sy >= s.h as i64 {
                    continue;
                }
                for xx in 0..w as i64 {
                    let sx = x0 + xx;
                    if sx < 0 || sx >= s.w as i64 {
                        continue;
                    }
                    out[(sy * s.w as i64 + sx) as usize] = pm.pixels()[(yy * w as i64 + xx) as usize].alpha();
                }
            }
            Some(out)
        }
        Kind::Adjust(_) => None,
    }
}

/// «Tamaño del lienzo» of picture `n`: its canvas becomes `w` × `h` pixels, what it has staying
/// where it is on the page, placed at `anchor` (column, row: 0 left or top, 1 middle, 2 right or
/// bottom); its pixel layers on its grid get the same canvas. The Lienzo stays as it is.
pub fn extend_canvas(n: &mut Node, w: u32, h: u32, anchor: (u8, u8)) {
    let Kind::Pixel(p) = &n.kind else { return };
    let (w0, h0, grid) = (p.raster.w(), p.raster.h(), p.xf.a());
    let (w, h) = (w.max(1), h.max(1));
    if (w, h) == (w0, h0) {
        return;
    }
    let dx = ((w as f64 - w0 as f64) * anchor.0.min(2) as f64 / 2.0).round() as i32;
    let dy = ((h as f64 - h0 as f64) * anchor.1.min(2) as f64 / 2.0).round() as i32;
    let regrid = |px: &mut PixelData| {
        let Some(mut pm) = tiny_skia::Pixmap::new(w, h) else { return };
        pm.draw_pixmap(dx, dy, px.raster.0.as_ref().as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        px.raster = Raster(std::sync::Arc::new(pm));
        px.xf.set(px.xf.a() * Affine::translate((-dx as f64, -dy as f64)));
    };
    for c in &mut n.children {
        if let Kind::Pixel(px) = &mut c.kind {
            if px.raster.w() == w0 && px.raster.h() == h0 && same_xf(px.xf.a(), grid) {
                regrid(px);
                crate::pixfx::regrid(c, (w0, h0), (w, h), (dx, dy));
            }
        }
    }
    if let Kind::Pixel(px) = &mut n.kind {
        regrid(px);
    }
    // Its own channels and its live effects' zones go with its pixels (src/pixfx.rs).
    crate::pixfx::regrid(n, (w0, h0), (w, h), (dx, dy));
}

impl DocTab {
    /// The picture opened in Pixel (its layers being edited), while it is still there.
    pub fn open_picture(&self) -> Option<u64> {
        let id = self.open_pic?;
        matches!(self.doc.get(id).map(|n| &n.kind), Some(Kind::Pixel(_))).then_some(id)
    }

    /// The opened picture, its page, and its canvas (pixels) with where they go on the page.
    pub fn open_frame(&self) -> Option<(u64, usize, Affine, Rect)> {
        let id = self.open_pic?;
        let n = self.doc.get(id)?;
        let Kind::Pixel(p) = &n.kind else { return None };
        Some((id, self.page_of(id)?, p.xf.a(), p.local_bounds()))
    }

    /// Whether page point `pt` of `page` is on the opened picture's canvas, or within `margin`
    /// points of it.
    pub fn in_open(&self, page: usize, pt: Point, margin: f64) -> bool {
        self.open_frame().is_some_and(|(_, pg, a, r)| {
            let (sx, sy) = ((a * Point::new(1.0, 0.0) - a * Point::ZERO).hypot().max(1e-9), (a * Point::new(0.0, 1.0) - a * Point::ZERO).hypot().max(1e-9));
            pg == page && r.inflate(margin / sx, margin / sy).contains(a.inverse() * pt)
        })
    }

    /// What a click at `pt` takes inside the opened picture: its top layer there (shown and
    /// unlocked; a blend's ends and the path and objects of objects on a path on their own, as on
    /// the Lienzo), else the picture itself (its own pixels). Outside its canvas, a layer of it
    /// that reaches out there, by its box (`open_reach`); None elsewhere.
    pub fn open_hit(&self, page: usize, pt: Point, tol: f64) -> Option<u64> {
        if !self.in_open(page, pt, 0.0) {
            return self.open_reach(page, pt, tol);
        }
        let id = self.open_pic?;
        let n = self.doc.get(id)?;
        let own = |c: &Node| crate::blends::end_at(c, pt, tol).or_else(|| crate::onpath::own_at(c, pt, tol)).map(|e| e.id).unwrap_or(c.id);
        Some(n.children.iter().rev().find(|c| c.visible && !c.locked && crate::tools::node_hit(c, pt, tol)).map(own).unwrap_or(id))
    }

    /// `open_hit`, into groups and frames as a deep click on the Lienzo goes (a path inside a
    /// group of the opened picture).
    pub fn open_hit_deep(&self, page: usize, pt: Point, tol: f64) -> Option<u64> {
        let id = self.open_hit(page, pt, tol)?;
        if Some(id) == self.open_pic {
            return Some(id);
        }
        Some(crate::tools::deepest(self.doc.get(id)?, pt, tol))
    }

    /// Outside the opened picture's canvas: its top layer (shown and unlocked) whose box reaches
    /// out to `pt` — a picture or an object sticking out of it shows its box there, and is chosen,
    /// moved, scaled, turned and slanted from it.
    pub fn open_reach(&self, page: usize, pt: Point, tol: f64) -> Option<u64> {
        let (id, pg, _, _) = self.open_frame()?;
        if pg != page {
            return None;
        }
        let n = self.doc.get(id)?;
        n.children.iter().rev().filter(|c| c.visible && !c.locked).find(|c| layer_box(c).is_some_and(|(a, b)| box_holds(a, b, pt, tol))).map(|c| c.id)
    }

    /// The layer of the opened picture that is `id` or holds it (a blend whose end it is, the
    /// group it's in).
    pub fn open_layer_of(&self, id: u64) -> Option<u64> {
        let pic = self.doc.find(self.open_pic?)?;
        let p = self.doc.find(id)?;
        let k = pic.idx.len();
        if p.page != pic.page || p.master != pic.master || p.idx.len() <= k || p.idx[..k] != pic.idx[..] {
            return None;
        }
        self.doc.node(&NodePath { master: p.master, page: p.page, idx: p.idx[..=k].to_vec() }).map(|n| n.id)
    }

    /// «Crear selección»: a pixel selection the shape of what's chosen (the opened picture itself
    /// left out) — see `coverage` — cut to the opened picture's canvas (what shows of its layers).
    /// None when nothing chosen gives one.
    pub fn selection_from_objects(&self, fonts: &crate::text::FontDb) -> Option<crate::raster::Selection> {
        let ids: Vec<u64> = self.sel.iter().copied().filter(|id| self.open_pic != Some(*id)).collect();
        let page = ids.iter().find_map(|id| self.page_of(*id))?;
        let pg = self.pages().get(page)?.clone();
        let scale = (self.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let mut s = crate::raster::Selection::empty(page, pg.w, pg.h, scale);
        let ctx = crate::render::Ctx { doc: &self.doc, fonts, layouts: &self.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
        for id in ids.iter().filter(|id| self.page_of(**id) == Some(page)) {
            if let Some(shape) = self.doc.get(*id).and_then(|n| coverage(&ctx, n, &s)) {
                s.combine(&shape, crate::raster::SelOp::Add);
            }
        }
        if let Some((_, _, a, r)) = self.open_frame().filter(|f| f.1 == page) {
            let mut canvas = kurbo::Shape::to_path(&r, 0.1);
            canvas.apply_affine(a);
            let cut = s.rasterize(&canvas);
            s.combine(&cut, crate::raster::SelOp::Intersect);
        }
        (!s.is_empty()).then_some(s)
    }

    /// Adds `node` to picture `pic` as one of its layers, above its chosen layer (on top when
    /// none is chosen), and chooses it.
    pub fn insert_in_picture(&mut self, pic: u64, node: Node) -> u64 {
        let id = node.id;
        // (Its own pixels chosen, the bottom layer: just above them.)
        let above = self.sel.first().and_then(|s| if *s == pic { Some(0) } else { self.doc.get(pic)?.children.iter().position(|c| c.id == *s).map(|i| i + 1) });
        if let Some(n) = self.doc.get_mut(pic) {
            let at = above.unwrap_or(n.children.len()).min(n.children.len());
            n.children.insert(at, node);
        }
        self.sel = vec![id];
        self.touch();
        id
    }

    /// The picture chosen on the Lienzo: the one opened, else the first chosen picture.
    pub fn chosen_picture(&self) -> Option<u64> {
        self.open_picture().or_else(|| self.selected().into_iter().find(|n| matches!(n.kind, Kind::Pixel(_))).map(|n| n.id))
    }

    /// «Combinar hacia abajo» of an opened picture's bottom layer (chosen): drawn into the
    /// picture's own pixels, on its grid and cut to its canvas (one step to undo). None when the
    /// chosen one isn't that layer; Some(false) when its own pixels are hidden or locked.
    pub fn merge_into_picture(&mut self, fonts: &crate::text::FontDb) -> Option<bool> {
        let pic = self.open_picture()?;
        let id = *self.sel.first()?;
        let n = self.doc.get(pic)?;
        let Kind::Pixel(p) = &n.kind else { return None };
        let layer = n.children.first().filter(|c| c.id == id)?;
        if !n.base_shown() || n.base_locked() {
            return Some(false);
        }
        let mut pm = (*p.raster.0).clone();
        let ctx = crate::render::Ctx { doc: &self.doc, fonts, layouts: &self.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
        crate::render::render_node(&ctx, layer, &mut pm, p.xf.a().inverse(), None);
        self.snapshot("Combinar hacia abajo");
        if let Some(n) = self.doc.get_mut(pic) {
            n.children.remove(0);
            if let Kind::Pixel(px) = &mut n.kind {
                px.raster = Raster(std::sync::Arc::new(pm));
            }
        }
        crate::ops::tidy_stories(&mut self.doc);
        self.sel = vec![pic];
        self.touch();
        Some(true)
    }
}

impl App {
    /// Opens picture `id` (Pixel's double click): the tools work in its layers, the Layers
    /// palette shows them, its top layer chosen.
    pub fn open_picture(&mut self, id: u64) {
        let Some(t) = self.tab_mut() else { return };
        let Some(n) = t.doc.get(id) else { return };
        if !matches!(n.kind, Kind::Pixel(_)) {
            return;
        }
        let top = n.children.last().map(|c| c.id);
        t.open_pic = Some(id);
        t.sel = top.into_iter().collect();
        t.text = None;
        if let Some(p) = t.page_of(id) {
            t.page = p;
        }
        self.left_tab = 0;
    }

    /// In Pixel, the chosen picture opened (when none is), for a new layer to go in it.
    pub(crate) fn open_chosen_picture(&mut self) {
        if self.persona != Persona::Pixel {
            return;
        }
        let Some(t) = self.tab() else { return };
        if t.open_picture().is_some() {
            return;
        }
        if let Some(id) = t.chosen_picture() {
            self.open_picture(id);
        }
    }

    /// Back to object editing: the picture closes, chosen as one object.
    pub fn close_picture(&mut self) {
        let Some(t) = self.tab_mut() else { return };
        if let Some(id) = t.open_pic.take() {
            t.text = None;
            if t.doc.get(id).is_some() {
                t.sel = vec![id];
            }
        }
    }

    /// Every frame: an opened picture closes when it is gone (undone, deleted), on another Lienzo
    /// or out of Pixel; and the captures' steps (YADESIGN_TEST=pic…).
    pub fn picture_step(&mut self, ctx: &egui::Context) {
        let pixel = self.persona == Persona::Pixel;
        if let Some(t) = self.docs.get_mut(self.active) {
            if let Some(id) = t.open_pic {
                if !(pixel && t.open_picture().is_some() && t.page_of(id) == Some(t.page)) {
                    t.open_pic = None;
                }
            }
        }
        // The right bar's Estilos isn't there while a picture is edited: Capas shows instead.
        if self.left_tab == 2 && self.editing_picture() {
            self.left_tab = 0;
        }
        self.picture_test(ctx);
    }

    /// Whether a picture is being edited in Pixel (opened with a double click).
    pub(crate) fn editing_picture(&self) -> bool {
        self.persona == Persona::Pixel && self.tab().is_some_and(|t| t.open_picture().is_some())
    }

    /// Brushes on `page` with a picture opened there: the pixel layer they work on (Some(None):
    /// none) — the chosen one, its own pixels when chosen and unlocked, else (`create`) a new
    /// layer in it. None when no picture is open there.
    pub(crate) fn picture_pixel_layer(&mut self, page: usize, create: bool) -> Option<Option<u64>> {
        let tab = self.docs.get(self.active)?;
        let (pic, ppage, _, _) = tab.open_frame()?;
        if ppage != page {
            return None;
        }
        let n = tab.doc.get(pic)?;
        let usable = |c: &Node| c.visible && !c.locked && matches!(c.kind, Kind::Pixel(_));
        let own = n.base_shown() && !n.base_locked() && n.visible && !n.locked;
        if let Some(s) = tab.sel.first().copied() {
            if s == pic && own {
                return Some(Some(pic));
            }
            if n.children.iter().any(|c| c.id == s && usable(c)) {
                return Some(Some(s));
            }
        }
        if !create {
            let found = n.children.iter().rev().find(|c| usable(c)).map(|c| c.id).or(own.then_some(pic));
            if let Some(id) = found {
                self.docs[self.active].sel = vec![id];
            }
            return Some(found);
        }
        Some(self.new_pixel_sublayer(pic))
    }

    /// A new empty pixel layer in picture `pic`, on its pixel grid, above its chosen layer.
    pub(crate) fn new_pixel_sublayer(&mut self, pic: u64) -> Option<u64> {
        let tab = self.docs.get_mut(self.active)?;
        let n = tab.doc.get(pic)?;
        let Kind::Pixel(p) = &n.kind else { return None };
        let (w, h, xf) = (p.raster.w(), p.raster.h(), p.xf);
        let k = n.children.iter().filter(|c| matches!(c.kind, Kind::Pixel(_))).count() + 1;
        let id = tab.doc.new_id();
        let node = Node::new(id, &format!("Capa de píxeles {k}"), Kind::Pixel(PixelData { raster: Raster::new(w, h), xf, source: None }));
        Some(tab.insert_in_picture(pic, node))
    }

    /// «Nueva capa» and «Nueva capa de píxeles» with a picture opened: a pixel layer in it.
    pub(crate) fn picture_new_layer(&mut self) {
        let Some(pic) = self.tab().and_then(|t| t.open_picture()) else { return };
        if let Some(t) = self.tab_mut() {
            t.snapshot("Nueva capa de píxeles");
        }
        self.new_pixel_sublayer(pic);
    }

    /// The opened picture's canvas edge on the Lienzo, and the boxes of its layers that reach
    /// out of it, dashed (they're chosen from there; the chosen one's box and handles show whole).
    pub(crate) fn paint_open_picture(&self, painter: &egui::Painter, view: egui::Rect) {
        let Some(tab) = self.tab() else { return };
        let Some((id, page, a, r)) = tab.open_frame() else { return };
        let page_xf = crate::canvas::xf_to_screen(tab, view, page);
        let s = page_xf * a;
        let q: Vec<egui::Pos2> = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].iter().map(|p| crate::canvas::pt(s * *p)).collect();
        painter.add(egui::Shape::closed_line(q, egui::Stroke::new(1.5, self.pal.accent)));
        let Some(n) = tab.doc.get(id) else { return };
        let inside = |p: Point| r.inflate(0.01, 0.01).contains(a.inverse() * p);
        for c in n.children.iter().filter(|c| c.visible && !tab.sel.contains(&c.id)) {
            let Some((f, b)) = layer_box(c) else { continue };
            let corners = [Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)].map(|p| f * p);
            if corners.iter().all(|p| inside(*p)) {
                continue;
            }
            let mut pts: Vec<egui::Pos2> = corners.iter().map(|p| crate::canvas::pt(page_xf * *p)).collect();
            pts.push(pts[0]);
            painter.extend(egui::Shape::dashed_line(&pts, egui::Stroke::new(1.0, self.pal.accent.gamma_multiply(0.7)), 5.0, 3.0));
        }
    }

    /// Whether a press outside the opened picture's canvas still works in it: on a layer of it
    /// that reaches out there (its box), or on the handles and centre point of what's chosen in
    /// it (with the tools that show them).
    pub(crate) fn reaches_open(&self, tool: Tool, page: usize, pt: Point, pos: egui::Pos2) -> bool {
        let Some(tab) = self.tab() else { return false };
        let Some(pic) = tab.open_picture() else { return false };
        if tab.open_reach(page, pt, 4.0 / tab.zoom).is_some() {
            return true;
        }
        let inside = !tab.sel.is_empty() && tab.sel.iter().all(|id| *id != pic && tab.open_layer_of(*id).is_some());
        inside && crate::tools::shows_handles(tool) && self.sel_grab_at(pos)
    }

    /// The Layers palette's first line while a picture is open: the way back to the Lienzo's
    /// objects, and the picture's name. True when the way back was clicked.
    pub(crate) fn picture_header(&mut self, ui: &mut egui::Ui) -> bool {
        let pal = self.pal;
        let Some(name) = self.tab().and_then(|t| t.doc.get(t.open_picture()?)).map(|n| n.name.clone()) else { return false };
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, egui::CornerRadius::same(5), pal.hover);
        }
        crate::theme::chevron(ui.painter(), egui::pos2(r.left() + 10.0, r.center().y), 8.0, crate::theme::Dir::Left, pal.accent);
        crate::icons::paint(ui, "image", egui::Rect::from_center_size(egui::pos2(r.left() + 28.0, r.center().y), egui::Vec2::splat(14.0)), pal.ink);
        let font = crate::theme::semibold(12.5);
        let room = (r.right() - r.left() - 46.0).max(12.0);
        let mut shown = name.clone();
        let mut chars: Vec<char> = name.chars().collect();
        while ui.painter().layout_no_wrap(shown.clone(), font.clone(), pal.ink).size().x > room && !chars.is_empty() {
            chars.pop();
            shown = chars.iter().collect::<String>() + "…";
        }
        ui.painter().text(egui::pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, shown, font, pal.ink);
        let back = resp.tip("Volver a los objetos del Lienzo").clicked();
        ui.painter().line_segment([egui::pos2(r.left() + 4.0, r.bottom() + 2.0), egui::pos2(r.right() - 4.0, r.bottom() + 2.0)], egui::Stroke::new(1.0, pal.line));
        ui.add_space(6.0);
        back
    }

    /// «Tamaño de imagen» applied to picture `pic` (one step to undo).
    pub(crate) fn picture_image_size(&mut self, pic: u64, w: f64, h: f64, dpi: f64, resample: bool) {
        self.edit("Tamaño de imagen", |t| {
            if let Some(n) = t.doc.get_mut(pic) {
                resize_picture(n, w.round().max(1.0) as u32, h.round().max(1.0) as u32, dpi, resample);
            }
        });
    }

    /// «Tamaño del lienzo» applied to picture `pic` (one step to undo).
    pub(crate) fn picture_canvas_size(&mut self, pic: u64, w: f64, h: f64, anchor: (u8, u8)) {
        self.edit("Tamaño del lienzo", |t| {
            if let Some(n) = t.doc.get_mut(pic) {
                extend_canvas(n, w.round().max(1.0) as u32, h.round().max(1.0) as u32, anchor);
            }
        });
    }

    /// The first picture on the Lienzo in view chosen when none is (the windows' captures).
    pub(crate) fn choose_first_picture(&mut self) {
        let Some(t) = self.tab_mut() else { return };
        if t.chosen_picture().is_some() {
            return;
        }
        let mut first = None;
        if let Some(pg) = t.pages().get(t.page) {
            for l in &pg.layers {
                l.walk(&mut |n| {
                    if first.is_none() && matches!(n.kind, Kind::Pixel(_)) {
                        first = Some(n.id);
                    }
                });
            }
        }
        if let Some(id) = first {
            t.sel = vec![id];
        }
    }

    /// The test picture's page point at (u, v) of its canvas (0..1 across and down), on screen.
    fn pic_screen(&self, id: u64, u: f64, v: f64) -> Option<egui::Pos2> {
        let tab = self.tab()?;
        let page = tab.page_of(id)?;
        let Kind::Pixel(p) = &tab.doc.get(id)?.kind else { return None };
        let r = p.local_bounds();
        let at = p.xf.a() * Point::new(r.x0 + u * r.width(), r.y0 + v * r.height());
        Some(crate::canvas::page_to_screen(tab, self.canvas_rect, page, at))
    }

    /// YADESIGN_TEST=pic…, for captures (`--studio pixel` unless said): =piclayers a picture
    /// placed, opened with a double click, an adjustment layer, a brush stroke and an ellipse in
    /// it; =picclose then a click outside, the picture moved and turned as one object;
    /// =picmenu (`--studio draw`) and =picmenupixel the Image menu with a picture chosen,
    /// =picmenunone in Pixel with nothing chosen (and the adjustments palette);
    /// =picsize and =piccanvas their windows for the chosen picture; =picsized and =piccanvased
    /// half its pixels, and its canvas 300 px wider from its left side.
    fn picture_test(&mut self, ctx: &egui::Context) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        if !test.starts_with("pic") {
            return;
        }
        let f = self.frame_no;
        let press = |pos: egui::Pos2, down: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
        let pic = self.tab().and_then(|t| t.doc.pages.iter().flat_map(|p| p.layers.iter()).flat_map(|l| l.children.iter()).find(|n| n.name == "Retrato").map(|n| n.id));
        if f == 20 {
            let page = self.tab().map(|t| t.page).unwrap_or(0);
            let layers = matches!(test.as_str(), "piclayers" | "picclose");
            if let Some(t) = self.tab_mut() {
                t.sel.clear();
                // (The sample's pixel selection would hold the brush stroke inside it.)
                if layers {
                    t.psel = None;
                }
            }
            self.add_picture(page, crate::raster::landscape(760, 500, true), None, "Retrato");
            self.set_tool(Tool::Move);
            return;
        }
        let Some(pic) = pic else { return };
        match (test.as_str(), f) {
            ("piclayers" | "picclose", 30) => {
                if let Some(c) = self.pic_screen(pic, 0.5, 0.5) {
                    self.pending_events.push(egui::Event::PointerMoved(c));
                }
            }
            ("piclayers" | "picclose", 31 | 32 | 33 | 34) => {
                if let Some(c) = self.pic_screen(pic, 0.5, 0.5) {
                    self.pending_events.push(press(c, f % 2 == 1));
                }
            }
            // A black and white adjustment layer in it: the picture alone turns grey.
            ("piclayers" | "picclose", 44) => self.action(Action::NewAdjustment(7), ctx),
            ("piclayers" | "picclose", 50) => {
                self.set_tool(Tool::Brush);
                self.brush.size = 34.0;
                self.brush.hardness = 0.8;
                self.fg = Rgba::hex(0xFF5A1F);
            }
            ("piclayers" | "picclose", 60..=74) => {
                let k = (f - 60) as f64 / 14.0;
                if let Some(c) = self.pic_screen(pic, 0.12 + 0.76 * k, 0.45 + 0.18 * (k * std::f64::consts::TAU).sin()) {
                    self.pending_events.push(egui::Event::PointerMoved(c));
                    if f == 61 {
                        self.pending_events.push(press(c, true));
                    } else if f == 74 {
                        self.pending_events.push(press(c, false));
                    }
                }
            }
            ("piclayers" | "picclose", 90) => {
                self.set_tool(Tool::Ellipse);
                self.fill = Paint::Solid(Rgba::hex(0x2F80ED));
            }
            ("piclayers" | "picclose", 100..=112) => {
                let k = (f - 100) as f64 / 12.0;
                if let Some(c) = self.pic_screen(pic, 0.62 + 0.26 * k, 0.12 + 0.3 * k) {
                    self.pending_events.push(egui::Event::PointerMoved(c));
                    if f == 101 {
                        self.pending_events.push(press(c, true));
                    } else if f == 112 {
                        self.pending_events.push(press(c, false));
                    }
                }
            }
            ("piclayers" | "picclose", 125) => self.set_tool(Tool::Move),
            // A click outside it (on the Lienzo) closes it; a click on it chooses it whole.
            ("picclose", 150 | 151 | 152 | 160 | 161 | 162) => {
                let at = if f < 160 { self.tab().map(|t| crate::canvas::page_to_screen(t, self.canvas_rect, t.page, Point::new(60.0, 60.0))) } else { self.pic_screen(pic, 0.3, 0.7) };
                if let Some(c) = at {
                    self.pending_events.push(match f {
                        150 | 160 => egui::Event::PointerMoved(c),
                        151 | 161 => press(c, true),
                        _ => press(c, false),
                    });
                }
            }
            // Dragged (off its centre point, which would move that point), then turned 12° (its
            // layers go with it).
            ("picclose", 170..=180) => {
                let k = (f - 170) as f32 / 10.0;
                if f == 170 {
                    if let Some(c) = self.pic_screen(pic, 0.4, 0.3) {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("pic-drag-from"), c));
                        self.pending_events.push(egui::Event::PointerMoved(c));
                    }
                } else if let Some(c) = ctx.data(|d| d.get_temp::<egui::Pos2>(egui::Id::unique("pic-drag-from"))) {
                    let to = c + egui::vec2(-90.0, 40.0) * k;
                    self.pending_events.push(egui::Event::PointerMoved(to));
                    if f == 171 {
                        self.pending_events.push(press(c, true));
                    } else if f == 180 {
                        self.pending_events.push(press(to, false));
                    }
                }
            }
            ("picclose", 200) => self.transform_selection("Rotar", &|c| Affine::translate(c.to_vec2()) * Affine::rotate((-12f64).to_radians()) * Affine::translate(-c.to_vec2())),
            ("picmenu" | "picmenupixel" | "picmenunone", 30) => {
                if test != "picmenu" {
                    self.set_persona(Persona::Pixel);
                }
                let none = test == "picmenunone";
                if let Some(t) = self.tab_mut() {
                    t.sel = if none { vec![] } else { vec![pic] };
                }
                if none {
                    self.open_palette(crate::studio::P_ADJUST);
                }
            }
            // Imagen › Canales with the picture chosen, then its red channel shown (in greys).
            ("piccanal" | "piccanalrgb", 30) => {
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![pic];
                }
                self.action(Action::ShowChannels, ctx);
            }
            ("piccanal", 40) => self.channels.checked = Some((pic, 1)),
            ("picsize" | "piccanvas", 200) => {
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![pic];
                }
                self.action(if test == "picsize" { Action::ImageSize } else { Action::CanvasSize }, ctx);
            }
            ("picsized" | "piccanvased", 40) => {
                let size = self.tab().and_then(|t| t.doc.get(pic)).and_then(|n| if let Kind::Pixel(p) = &n.kind { Some((p.raster.w() as f64, p.raster.h() as f64, shown_ppi(p))) } else { None });
                if let Some((w, h, dpi)) = size {
                    if test == "picsized" {
                        self.picture_image_size(pic, (w / 2.0).round(), (h / 2.0).round(), dpi, true);
                    } else {
                        self.picture_canvas_size(pic, w + 300.0, h, (0, 1));
                    }
                }
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![pic];
                }
            }
            _ => {}
        }
    }
}

/// The checks of `--selftest`: pictures with layers drawn, kept, moved, filled by the tools,
/// their image and canvas sizes, and Pixel's own commands.
pub fn self_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut ck = |name: &str, ok: bool| out.push((name.to_string(), ok));
    // A Lienzo of 200 × 100 pt with a red background picture over all of it, and a blue picture
    // (40 × 20 px at 2 pt each: 80 × 40 pt) at (60, 30).
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Capas".into(),
        kind: DocKind::Pixel,
        w: 200.0,
        h: 100.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Px,
        color: ColorMode::Rgb,
        profile: None,
        transparent: true,
    });
    let solid = |w: u32, h: u32, c: tiny_skia::Color| {
        let mut r = Raster::new(w, h);
        r.make_mut().fill(c);
        r
    };
    let bg = doc.new_id();
    let pid = doc.new_id();
    let back = Node::new(bg, "Fondo", Kind::Pixel(PixelData { raster: solid(200, 100, tiny_skia::Color::from_rgba8(220, 30, 30, 255)), xf: Xf::default(), source: None }));
    let grid = Affine::translate((60.0, 30.0)) * Affine::scale(2.0);
    let pic = Node::new(pid, "Foto", Kind::Pixel(PixelData { raster: solid(40, 20, tiny_skia::Color::from_rgba8(30, 60, 220, 255)), xf: Xf::from(grid), source: None }));
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(back);
        l.children.push(pic);
    }
    let mut tab = DocTab::new(doc, None);
    tab.sel = vec![pid];
    // Opened: what is made goes into it, above its chosen layer.
    tab.open_pic = Some(pid);
    tab.sel.clear();
    let lid = tab.doc.new_id();
    // A pixel layer on its grid, green over its left half and past its left edge (that part
    // is cut off by its canvas).
    let mut paint = Raster::new(40, 20);
    {
        let pm = paint.make_mut();
        let mut p = tiny_skia::Paint::default();
        p.set_color_rgba8(20, 200, 40, 255);
        pm.fill_rect(tiny_skia::Rect::from_xywh(0.0, 0.0, 20.0, 20.0).unwrap(), &p, tiny_skia::Transform::identity(), None);
    }
    let layer = Node::new(lid, "Capa de píxeles 1", Kind::Pixel(PixelData { raster: paint, xf: Xf::from(grid), source: None }));
    tab.insert(0, layer);
    let sid = tab.doc.new_id();
    let wide = Node::new(sid, "Raya", Kind::Shape(ShapeData { geom: Geom::Rect { w: 200.0, h: 6.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::hex(0xFFD60A)), stroke: StrokeStyle::default(), xf: Xf::translate(0.0, 62.0), frame: false }));
    tab.insert(0, wide);
    let kids: Vec<u64> = tab.doc.get(pid).map(|n| n.children.iter().map(|c| c.id).collect()).unwrap_or_default();
    ck("una imagen abierta recibe lo que se crea como capas suyas", kids == vec![lid, sid] && tab.sel == vec![sid]);
    ck("lo creado con una imagen abierta no va a la capa del Lienzo", tab.doc.pages[0].layers[0].children.len() == 2);
    ck("la imagen elegida es la abierta", tab.chosen_picture() == Some(pid));
    let hit = tab.open_hit(0, Point::new(70.0, 40.0), 0.5);
    ck("un clic dentro de la imagen abierta toma su capa", hit == Some(lid));
    ck("un clic fuera de la imagen abierta no la toma", tab.open_hit(0, Point::new(20.0, 20.0), 0.5).is_none() && tab.in_open(0, Point::new(59.0, 40.0), 2.0) && !tab.in_open(0, Point::new(50.0, 40.0), 2.0));
    let render = |tab: &DocTab| {
        let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
        crate::render::render_page_image(&ctx, &tab.doc.pages[0], 1.0, true)
    };
    let px = |pm: &Option<tiny_skia::Pixmap>, x: u32, y: u32| pm.as_ref().and_then(|p| p.pixel(x, y)).map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0, 0, 0]);
    let pm = render(&tab);
    // Its layer over its pixels (green left, blue right), the stripe only inside its canvas.
    ck("las capas de una imagen se dibujan sobre sus píxeles", px(&pm, 70, 40)[1] > 150 && px(&pm, 125, 40)[2] > 150);
    ck("las capas de una imagen se recortan a su lienzo", px(&pm, 100, 64)[0] > 200 && px(&pm, 100, 64)[1] > 150 && px(&pm, 20, 64) == [220, 30, 30] && px(&pm, 180, 64) == [220, 30, 30]);
    // An adjustment layer in it changes it alone.
    let aid = tab.doc.new_id();
    tab.insert(0, Node::new(aid, "Invertir", Kind::Adjust(Adj::Invert)));
    let pm = render(&tab);
    ck("un ajuste dentro de la imagen cambia solo la imagen", px(&pm, 125, 40)[0] > 200 && px(&pm, 20, 20) == [220, 30, 30]);
    if let Some(n) = tab.doc.get_mut(pid) {
        n.children.retain(|c| c.id != aid);
    }
    // Its own pixels hidden: its layers still show.
    if let Some(n) = tab.doc.get_mut(pid) {
        n.pic_base = Some(PicBase { hidden: true, locked: false });
    }
    let pm = render(&tab);
    ck("los píxeles propios de una imagen se ocultan sin ocultar sus capas", px(&pm, 125, 40) == [220, 30, 30] && px(&pm, 70, 40)[1] > 150);
    // Saved and opened again: its layers and its own pixels' state; older documents load.
    let bytes = crate::fileio::document_bytes(&tab.doc).unwrap_or_default();
    let back = crate::fileio::document_from_bytes(&bytes).ok();
    let kept = back.as_ref().and_then(|d| d.get(pid)).is_some_and(|n| n.children.len() == 2 && n.pic_base == Some(PicBase { hidden: true, locked: false }) && matches!(n.children[0].kind, Kind::Pixel(_)));
    ck("una imagen con capas se guarda y se abre igual", kept);
    let old = serde_json::to_value(Node::new(9, "Vieja", Kind::Group)).ok().map(|mut v| {
        if let Some(o) = v.as_object_mut() {
            o.remove("pic_base");
        }
        v
    });
    ck("los documentos anteriores se abren (sin capas de imagen)", old.and_then(|v| serde_json::from_value::<Node>(v).ok()).is_some_and(|n| n.pic_base.is_none() && n.base_shown()));
    // Exported as SVG and PDF with its layers, cut to its canvas (its own pixels only when shown).
    let images = |tab: &DocTab| {
        let svg = crate::export::svg_page(tab, 0);
        let pdf = crate::pdfwrite::vector_pdf(tab, fonts, &[0], None, None);
        (svg.matches("<image").count(), svg.contains("clip-path=\"url(#"), String::from_utf8_lossy(&pdf).matches("/Subtype /Image").count())
    };
    let hidden = images(&tab);
    if let Some(n) = tab.doc.get_mut(pid) {
        n.pic_base = None;
    }
    let shown = images(&tab);
    ck("una imagen con capas se exporta con ellas (SVG y PDF)", shown.0 >= 3 && shown.0 == hidden.0 + 1 && shown.1 && shown.2 > hidden.2 && hidden.2 >= 2);
    // Brushes: a picture opened with nothing chosen gets a new pixel layer; its own pixels,
    // locked, are left as they are.
    tab.sel = vec![pid];
    if let Some(n) = tab.doc.get_mut(pid) {
        n.pic_base = Some(PicBase { hidden: false, locked: true });
    }
    ck("los píxeles propios bloqueados no se editan", tab.active_pixel().is_none() && tab.sel_box().is_none());
    if let Some(n) = tab.doc.get_mut(pid) {
        n.pic_base = None;
    }
    // «Combinar hacia abajo» of its bottom layer: into its own pixels (green left, blue right),
    // the layer gone; undone, back as it was.
    tab.sel = vec![lid];
    let merged = tab.merge_into_picture(fonts) == Some(true);
    let own = |tab: &DocTab, x: u32| match tab.doc.get(pid).map(|n| &n.kind) {
        Some(Kind::Pixel(p)) => p.raster.0.pixel(x, 10).map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0, 0, 0]),
        _ => [0, 0, 0],
    };
    let into = merged && own(&tab, 5) == [20, 200, 40] && own(&tab, 30) == [30, 60, 220] && tab.doc.get(pid).is_some_and(|n| n.children.len() == 1);
    tab.undo();
    let back = own(&tab, 5) == [30, 60, 220] && tab.doc.get(pid).is_some_and(|n| n.children.len() == 2);
    ck("combinar hacia abajo la capa inferior de una imagen va a sus píxeles (y se deshace)", into && back);
    // Closed: it moves, scales and turns as one object, its layers with it.
    tab.open_pic = None;
    let before = tab.doc.get(pid).cloned();
    let m = Affine::translate((100.0, 50.0)) * Affine::rotate(0.3) * Affine::scale(1.5) * Affine::translate((-100.0, -50.0));
    if let Some(n) = tab.doc.get_mut(pid) {
        crate::tools::resize_node(n, m, true);
    }
    let follow = |id: u64| -> bool {
        let was = before.as_ref().and_then(|b| b.children.iter().find(|c| c.id == id)).and_then(|c| c.xf());
        let now = tab.doc.get(id).and_then(|c| c.xf());
        matches!((was, now), (Some(a), Some(b)) if same_xf(m * a, b))
    };
    ck("una imagen cerrada se transforma con sus capas", follow(lid) && follow(sid) && tab.doc.get(pid).and_then(|n| n.xf()).is_some_and(|x| before.as_ref().and_then(|b| b.xf()).is_some_and(|a| same_xf(m * a, x))));
    // Pixel's own commands: dimmed outside Pixel and with no picture chosen.
    tab.sel = vec![pid];
    let pixel_ok = allows(Persona::Pixel, &tab, &Action::ImageSize) && allows(Persona::Pixel, &tab, &Action::NewAdjustment(0));
    let draw_off = !allows(Persona::Vector, &tab, &Action::ImageSize) && !allows(Persona::Vector, &tab, &Action::Filter(crate::menus::FilterKind::Gaussian));
    tab.sel = vec![bg];
    let still = allows(Persona::Pixel, &tab, &Action::CanvasSize);
    tab.sel.clear();
    let none_off = !allows(Persona::Pixel, &tab, &Action::CanvasSize) && !allows(Persona::Pixel, &tab, &Action::Adjust(0)) && allows(Persona::Pixel, &tab, &Action::Flatten);
    ck("los menús de Pixel solo actúan en Pixel con una imagen elegida", pixel_ok && draw_off && still && none_off);
    // «Tamaño de imagen»: the picture's pixels (half), at its place; the Lienzo stays; its
    // layer on its grid follows.
    let (pw, ph) = (tab.doc.pages[0].w, tab.doc.pages[0].h);
    let mut n = Node::new(1, "Foto", Kind::Pixel(PixelData { raster: solid(40, 20, tiny_skia::Color::WHITE), xf: Xf::from(grid), source: None }));
    n.children.push(Node::new(2, "Capa", Kind::Pixel(PixelData { raster: solid(40, 20, tiny_skia::Color::BLACK), xf: Xf::from(grid), source: None })));
    let mut half = n.clone();
    resize_picture(&mut half, 20, 10, 36.0, true);
    let ok_half = matches!(&half.kind, Kind::Pixel(p) if p.raster.w() == 20 && p.raster.h() == 10 && (shown_ppi(p) - 36.0).abs() < 0.05 && (p.xf.a() * Point::ZERO - Point::new(60.0, 30.0)).hypot() < 1e-6 && (p.xf.a() * Point::new(20.0, 10.0) - Point::new(100.0, 50.0)).hypot() < 1e-6);
    let ok_layer = matches!(&half.children[0].kind, Kind::Pixel(p) if p.raster.w() == 20 && same_xf(p.xf.a(), match &half.kind { Kind::Pixel(q) => q.xf.a(), _ => Affine::IDENTITY }));
    let mut same = n.clone();
    resize_picture(&mut same, 40, 20, match &n.kind { Kind::Pixel(p) => shown_ppi(p), _ => 36.0 }, true);
    ck("Tamaño de imagen cambia los píxeles de la imagen elegida y no el Lienzo", ok_half && ok_layer && same == n && tab.doc.pages[0].w == pw && tab.doc.pages[0].h == ph);
    // «Tamaño del lienzo» from the left: 10 px more across, its pixels in place.
    let mut wider = n.clone();
    extend_canvas(&mut wider, 50, 20, (0, 1));
    let ok_canvas = matches!(&wider.kind, Kind::Pixel(p) if p.raster.w() == 50 && p.raster.h() == 20 && (p.xf.a() * Point::ZERO - Point::new(60.0, 30.0)).hypot() < 1e-6 && p.raster.0.pixel(45, 10).is_some_and(|c| c.alpha() == 0) && p.raster.0.pixel(5, 10).is_some_and(|c| c.alpha() == 255));
    let mut centred = n.clone();
    extend_canvas(&mut centred, 60, 30, (1, 1));
    let ok_mid = matches!(&centred.kind, Kind::Pixel(p) if (p.xf.a() * Point::new(10.0, 5.0) - Point::new(60.0, 30.0)).hypot() < 1e-6) && matches!(&centred.children[0].kind, Kind::Pixel(p) if p.raster.w() == 60 && p.raster.0.pixel(30, 15).is_some_and(|c| c.alpha() == 255 && c.red() == 0));
    ck("Tamaño del lienzo agranda el lienzo de la imagen con su ancla", ok_canvas && ok_mid);
    out
}
