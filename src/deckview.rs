//! Deck's views with layers of their own (asked for on 2026-12-24).
//!
//! Each view is a viewer of the Lienzo: its camera (where it looks and how close: its zoom), and
//! the layers of the Lienzo it shows (its «Capas»), each with its own zoom (round the middle of
//! what it holds) and its own place, so a view shows only the parts of the Lienzo wanted there,
//! as large as wanted. The Vistas tool shows the chosen view as that viewer in the Lienzo's
//! place: dragging moves the whole view (or the layer chosen in «Capas») within it, pinching or ⌘
//! with the wheel zooms it.
//!
//! Here too: the Lienzo drawn for the views (its paper and master items, and each layer apart,
//! for flights and miniatures), a view drawn whole (for the presentation at rest, the PDF and the
//! transitions), and the transitions that work on the two pictures, the one leaving and the one
//! coming.

use crate::app::App;
use crate::deck::{Cam, Deck, DeckFrame, Transition, ViewLayer};
use crate::model::{Node, Page};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use kurbo::{Affine, Point};
use std::cell::Cell;
use std::sync::Arc;

// ---------------------------------------------------------------------------------------------
// Layers in a view

/// Where a layer's zoom goes round: the middle of what it holds (the Lienzo's middle when empty).
pub fn anchor(layer: &Node, page: &Page) -> Point {
    layer_box(layer, page).center()
}

/// The box of what a layer holds (the whole Lienzo when it holds nothing), Lienzo units.
pub fn layer_box(layer: &Node, page: &Page) -> kurbo::Rect {
    let mut r: Option<kurbo::Rect> = None;
    let items: Vec<&Node> = if layer.is_group() { layer.children.iter().collect() } else { vec![layer] };
    for c in items {
        if let Some(b) = c.page_bounds() {
            r = Some(r.map_or(b, |x| x.union(b)));
        }
    }
    r.unwrap_or(page.rect())
}

/// A layer that comes into a view with an effect of its own: its id, its effect, when it starts
/// (seconds after the view is shown), how long it lasts (seconds) and its box.
pub type LayerEffect = (u64, crate::deck::LayerFx, f64, f64, kurbo::Rect);

/// The layers of view `f` that come in with an effect of their own once it's shown, one after
/// another, bottom first; and how long they take together (seconds).
pub fn layer_effects(f: &DeckFrame, page: &Page) -> (Vec<LayerEffect>, f64) {
    let mut out: Vec<LayerEffect> = vec![];
    for l in &page.layers {
        let vl = f.layer(l.id, l.visible);
        if vl.visible && !vl.effect.is_none() {
            let delay = out.len() as f64 * 0.18;
            out.push((l.id, vl.effect, delay, vl.effect_secs(), layer_box(l, page)));
        }
    }
    let total = out.iter().map(|(_, _, d, s, _)| d + s).fold(0.0, f64::max);
    (out, total)
}

/// A picture of the document drawn for Deck put through its colour view, as the Lienzo shows it
/// (its profile, a CMYK document as it prints, an HDR one with the view's exposure: asked for
/// on 2026-12-24); `draw` draws it.
fn as_on_lienzo(tab: &crate::app::DocTab, pm: &mut tiny_skia::Pixmap, draw: impl FnOnce(&mut tiny_skia::Pixmap)) {
    let view = crate::colormgmt::view_for(&tab.doc, tab.exposure);
    let was = crate::colormgmt::swap_exposure(view.hdr.then_some(tab.exposure));
    draw(pm);
    crate::colormgmt::swap_exposure(was);
    crate::colormgmt::proof_pixmap(&view, pm);
}

/// A layer's transform in a view (Lienzo units): its zoom round its middle, then its move.
pub fn layer_xf(vl: &ViewLayer, anchor: Point) -> Affine {
    let k = (vl.zoom / 100.0).clamp(0.01, 100.0);
    Affine::translate((anchor.x + vl.dx, anchor.y + vl.dy)) * Affine::scale(k) * Affine::translate((-anchor.x, -anchor.y))
}

/// What a view shows: its camera, and each layer's transform and how much it shows (0 to 1).
#[derive(Clone, Debug)]
pub struct Look {
    pub cam: Cam,
    pub layers: Vec<(u64, Affine, f32)>,
}

/// A view's look on its Lienzo.
pub fn look_of(f: &DeckFrame, page: &Page) -> Look {
    let layers = page
        .layers
        .iter()
        .map(|l| {
            let vl = f.layer(l.id, l.visible);
            (l.id, layer_xf(&vl, anchor(l, page)), if vl.visible { 1.0 } else { 0.0 })
        })
        .collect();
    Look { cam: Cam::of(f), layers }
}

/// Between two looks of one Lienzo (a flight): the camera given, each layer's transform and how
/// much it shows from the one to the other.
pub fn lerp_look(a: &Look, b: &Look, cam: Cam, t: f64) -> Look {
    let t = t.clamp(0.0, 1.0);
    let layers = b
        .layers
        .iter()
        .map(|(id, xb, ab)| {
            let (xa, aa) = a.layers.iter().find(|(i, ..)| i == id).map(|(_, x, al)| (*x, *al)).unwrap_or((*xb, *ab));
            let (ca, cb) = (xa.as_coeffs(), xb.as_coeffs());
            let mut c = [0.0; 6];
            for k in 0..6 {
                c[k] = ca[k] + (cb[k] - ca[k]) * t;
            }
            (*id, Affine::new(c), aa + (ab - aa) * t as f32)
        })
        .collect();
    Look { cam, layers }
}

/// The width a camera has to show the whole Lienzo in the presentation's proportions.
pub fn fit_width(page: &Page, aspect: f64) -> f64 {
    page.w.max(page.h * aspect.max(0.1)).max(1.0)
}

/// A view's zoom, in percent: 100 shows the whole Lienzo.
pub fn view_zoom(f: &DeckFrame, page: &Page, aspect: f64) -> f64 {
    fit_width(page, aspect) / f.w.max(1e-6) * 100.0
}

// ---------------------------------------------------------------------------------------------
// The Lienzo drawn for the views

/// A Lienzo drawn for Deck: its paper and master items, and each layer apart (clear around it),
/// `w` × `h` points.
pub struct Texes {
    pub base: egui::TextureHandle,
    pub layers: Vec<(u64, egui::TextureHandle)>,
    pub w: f64,
    pub h: f64,
}

/// The Lienzo with only one of its layers (`Some(id)`: shown, whatever the Capas palette says,
/// without the paper and the master items) or none of them (its paper and master items).
pub fn page_part(pg: &Page, keep: Option<u64>) -> Page {
    let mut p = pg.clone();
    match keep {
        // Its paper (a transparent one: the presentation's background through it) and master
        // items.
        None => {
            p.layers.clear();
            if p.bg.is_none() {
                p.bg = Some(crate::model::Rgba::CLEAR);
            }
        }
        // A layer alone on clear paper, so it lays over the paper and the layers under it (with
        // no paper of its own, the chequered «transparent» one would cover them).
        Some(id) => {
            p.layers.retain(|l| l.id == id);
            for l in &mut p.layers {
                l.visible = true;
            }
            p.bg = Some(crate::model::Rgba::CLEAR);
            p.master = None;
        }
    }
    p
}

impl App {
    /// Lienzo `page` drawn for Deck's views, `side` pixels on its longer side: made again when the
    /// document changes (no more than twice a second while something is dragged).
    pub(crate) fn deck_texes(&self, ctx: &egui::Context, page: usize, side: f64) -> Option<Arc<Texes>> {
        let tab = self.tab()?;
        let pg = tab.doc.pages.get(page)?;
        let key = egui::Id::unique(("deck-texes", self.active, page, side as u32));
        let now = ctx.input(|i| i.time);
        let cached: Option<(u64, f64, Arc<Texes>)> = ctx.data(|d| d.get_temp(key));
        if let Some((rev, at, t)) = &cached {
            if *rev == tab.rev {
                return Some(t.clone());
            }
            if now - *at < 0.5 {
                ctx.request_repaint_after(std::time::Duration::from_millis(520));
                return Some(t.clone());
            }
        }
        let scale = (side / pg.w.max(pg.h).max(1.0)).min(4.0);
        let c = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(page as u32 + 1)), grid: None, stitches: false };
        // Each part with the colours the Lienzo shows.
        let tex = |p: &Page, name: String| -> Option<egui::TextureHandle> {
            let (w, h) = (((p.w * scale).round() as u32).max(1), ((p.h * scale).round() as u32).max(1));
            let mut pm = tiny_skia::Pixmap::new(w, h)?;
            as_on_lienzo(tab, &mut pm, |pm| {
                if let Some(drawn) = crate::render::render_page_image(&c, p, scale, true) {
                    *pm = drawn;
                }
            });
            let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
            Some(ctx.load_texture(name, img, egui::TextureOptions::LINEAR))
        };
        let base = tex(&page_part(pg, None), format!("deck-base-{page}"))?;
        let layers = pg.layers.iter().filter_map(|l| tex(&page_part(pg, Some(l.id)), format!("deck-layer-{page}-{}", l.id)).map(|t| (l.id, t))).collect();
        let t = Arc::new(Texes { base, layers, w: pg.w, h: pg.h });
        ctx.data_mut(|d| d.insert_temp(key, (tab.rev, now, t.clone())));
        Some(t)
    }

    /// View `f` drawn whole, `w` × `h` pixels (see [`compose`]).
    pub(crate) fn deck_compose(&self, d: &Deck, f: &DeckFrame, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        compose(self.tab()?, &self.fonts, d, f, w, h)
    }

    /// The same, without the layers that come in with an effect of their own (`skip_fx`: the
    /// view on its way, before they come in).
    pub(crate) fn deck_compose_with(&self, d: &Deck, f: &DeckFrame, w: u32, h: u32, skip_fx: bool) -> Option<tiny_skia::Pixmap> {
        compose_with(self.tab()?, &self.fonts, d, f, w, h, skip_fx)
    }
}

/// View `f` of the document in `tab` drawn whole, `w` × `h` pixels, on the presentation's
/// background: the paper and master items through its camera, then each layer it shows with its
/// own zoom and place.
pub fn compose(tab: &crate::app::DocTab, fonts: &crate::text::FontDb, d: &Deck, f: &DeckFrame, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
    compose_with(tab, fonts, d, f, w, h, false)
}

/// `compose`; `skip_fx` leaves out the layers that come in with an effect of their own.
pub fn compose_with(tab: &crate::app::DocTab, fonts: &crate::text::FontDb, d: &Deck, f: &DeckFrame, w: u32, h: u32, skip_fx: bool) -> Option<tiny_skia::Pixmap> {
    let page = f.page.min(tab.doc.pages.len().saturating_sub(1));
    let pg = tab.doc.pages.get(page)?;
    let mut pm = tiny_skia::Pixmap::new(w.max(2), h.max(2))?;
    pm.fill(tiny_skia::Color::from_rgba8((d.background.r * 255.0) as u8, (d.background.g * 255.0) as u8, (d.background.b * 255.0) as u8, 255));
    let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32));
    let cam = Cam::of(f).to_screen(r, d.aspect);
    let c = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(page as u32 + 1)), grid: None, stitches: false };
    // The paper and every layer it shows, with the colours the Lienzo shows, over the
    // presentation's background (a colour of the presentation, as it is).
    let mut art = tiny_skia::Pixmap::new(w.max(2), h.max(2))?;
    as_on_lienzo(tab, &mut art, |art| {
        crate::render::render_page(&c, &page_part(pg, None), art, cam, true);
        for l in &pg.layers {
            let vl = f.layer(l.id, l.visible);
            if vl.visible && !(skip_fx && !vl.effect.is_none()) {
                crate::render::render_page(&c, &page_part(pg, Some(l.id)), art, cam * layer_xf(&vl, anchor(l, pg)), true);
            }
        }
    });
    pm.draw_pixmap(0, 0, art.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    Some(pm)
}

fn to_pos(p: Point) -> Pos2 {
    Pos2::new(p.x as f32, p.y as f32)
}

/// A drawing of the Lienzo (`w` × `h` points) through `xf` onto the screen, at `alpha`.
fn quad(p: &egui::Painter, tex: &egui::TextureHandle, xf: Affine, w: f64, h: f64, alpha: f32) {
    quad_lit(p, tex, xf, w, h, alpha, 1.0);
}

/// `quad`, its colours toward black by `bright` (0: black, keeping its shape; 1: as they are).
fn quad_lit(p: &egui::Painter, tex: &egui::TextureHandle, xf: Affine, w: f64, h: f64, alpha: f32, bright: f32) {
    if alpha <= 0.003 {
        return;
    }
    let mut mesh = egui::Mesh::with_texture(tex.id());
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round();
    let v = (a * bright.clamp(0.0, 1.0)).round() as u8;
    let color = Color32::from_rgba_premultiplied(v, v, v, a as u8);
    for (q, uv) in [((0.0, 0.0), (0.0, 0.0)), ((w, 0.0), (1.0, 0.0)), ((w, h), (1.0, 1.0)), ((0.0, h), (0.0, 1.0))] {
        mesh.vertices.push(egui::epaint::Vertex { pos: to_pos(xf * Point::new(q.0, q.1)), uv: Pos2::new(uv.0, uv.1), color });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(egui::Shape::mesh(mesh));
}

/// What a layer's effect does at one moment: its change of place (Lienzo units), how much of it
/// shows, the part of its box uncovered (fractions), its box, and how bright it is (0: black).
pub type LayerNow = (Affine, f32, [f64; 4], kurbo::Rect, f32);

/// A look drawn through its camera into `rect` with its layers coming in: `fx` says, for a layer,
/// what its effect does now (none: as it rests).
pub fn draw_look_fx(p: &egui::Painter, rect: Rect, look: &Look, aspect: f64, t: &Texes, fx: &dyn Fn(u64) -> Option<LayerNow>) {
    let xf = look.cam.to_screen(rect, aspect);
    quad(p, &t.base, xf, t.w, t.h, 1.0);
    for (id, lxf, a) in &look.layers {
        let Some((_, tex)) = t.layers.iter().find(|(i, _)| i == id) else { continue };
        match fx(*id) {
            Some((m, alpha, part, b, bright)) => {
                let all = xf * *lxf;
                if part == [0.0, 0.0, 1.0, 1.0] {
                    quad_lit(p, tex, all * m, t.w, t.h, a * alpha, bright);
                } else {
                    // Only the part of its box uncovered so far.
                    let shown = kurbo::Rect::new(b.x0 + b.width() * part[0], b.y0 + b.height() * part[1], b.x0 + b.width() * part[2], b.y0 + b.height() * part[3]);
                    let s = all.transform_rect_bbox(shown);
                    let clip = p.clip_rect().intersect(Rect::from_min_max(Pos2::new(s.x0 as f32, s.y0 as f32), Pos2::new(s.x1 as f32, s.y1 as f32)));
                    quad_lit(&p.with_clip_rect(clip), tex, all * m, t.w, t.h, a * alpha, bright);
                }
            }
            None => quad(p, tex, xf * *lxf, t.w, t.h, *a),
        }
    }
}

/// A look drawn through its camera into `rect` (the painter clips it), at `alpha`.
pub fn draw_look(p: &egui::Painter, rect: Rect, look: &Look, aspect: f64, t: &Texes, alpha: f32) {
    let xf = look.cam.to_screen(rect, aspect);
    quad(p, &t.base, xf, t.w, t.h, alpha);
    for (id, lxf, a) in &look.layers {
        if let Some((_, tex)) = t.layers.iter().find(|(i, _)| i == id) {
            quad(p, tex, xf * *lxf, t.w, t.h, alpha * a);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The viewer: the Vistas tool

thread_local! {
    /// The layer the viewer moves and zooms (None: the whole view).
    static CHOSEN: Cell<Option<u64>> = const { Cell::new(None) };
    /// A view's transition and its layers' effects playing in the viewer just after they were
    /// chosen (asked for on 2026-12-26): the view, when it started, and whether its transition
    /// plays first.
    static PREVIEW: Cell<Option<(usize, f64, bool)>> = const { Cell::new(None) };
}

/// Plays view `view`'s transition (`with_transition`) and then its layers' effects in the viewer,
/// from `now`.
pub fn preview(view: usize, now: f64, with_transition: bool) {
    PREVIEW.with(|c| c.set(Some((view, now, with_transition))));
}

/// The view playing in the viewer, when it started and whether with its transition.
pub fn previewing() -> Option<(usize, f64, bool)> {
    PREVIEW.with(|c| c.get())
}

pub fn stop_preview() {
    PREVIEW.with(|c| c.set(None));
}

/// What layer `id`'s own effect does `since` seconds after its view came to rest (`list`: the
/// view's layers with an effect); none for a layer without one.
pub fn effect_now(list: &[LayerEffect], id: u64, since: f64) -> Option<LayerNow> {
    let (_, e, delay, secs, b) = list.iter().find(|x| x.0 == id)?;
    if since < *delay {
        return Some((Affine::IDENTITY, 0.0, [0.0, 0.0, 1.0, 1.0], *b, 1.0));
    }
    let (m, a, part, bright) = e.at((since - delay) / secs.max(0.01), b.center(), b.width(), b.height());
    Some((m, a, part, *b, bright))
}

/// The layer chosen in «Capas» (None: the whole view).
pub fn chosen_layer() -> Option<u64> {
    CHOSEN.with(|c| c.get())
}

pub fn choose_layer(id: Option<u64>) {
    CHOSEN.with(|c| c.set(id));
}

/// The viewer's frame in the Lienzo's place: the presentation's proportions, as large as it fits
/// with a margin round it.
pub fn viewer_frame(canvas: Rect, aspect: f64) -> Rect {
    let r = canvas.shrink(36.0);
    let a = aspect.max(0.1) as f32;
    let (w, h) = if r.width() / r.height().max(1.0) > a { (r.height() * a, r.height()) } else { (r.width(), r.width() / a) };
    Rect::from_center_size(r.center(), Vec2::new(w.max(10.0), h.max(10.0)))
}

impl App {
    /// Whether the Lienzo's place shows the chosen view (Deck: the Vistas tool, and Mano and Zoom
    /// while a view is chosen, which move and zoom the Lienzo through it).
    pub(crate) fn deck_viewer_on(&self) -> bool {
        if self.persona != crate::app::Persona::Deck || self.deck_show.is_some() {
            return false;
        }
        // A transition or a layer's effect just chosen plays in the view, whatever the tool.
        if previewing().is_some_and(|(v, ..)| self.deck_sel == Some(v)) {
            return true;
        }
        match self.tool() {
            crate::tools::Tool::Deck => true,
            crate::tools::Tool::Hand | crate::tools::Tool::Zoom => self.viewed().is_some(),
            _ => false,
        }
    }

    /// The layer the viewer moves and zooms now: the one chosen in «Capas», with the Vistas tool
    /// and with Mano (asked for on 2026-12-26); with Zoom, or «Toda la vista» chosen, none (the
    /// whole Lienzo through the view).
    fn moved_layer(&self) -> Option<u64> {
        matches!(self.tool(), crate::tools::Tool::Deck | crate::tools::Tool::Hand).then(chosen_layer).flatten()
    }

    /// The chosen view (its number, a copy of it, its Lienzo and the presentation).
    fn viewed(&self) -> Option<(usize, DeckFrame, usize, Deck)> {
        let tab = self.tab()?;
        let d = tab.doc.deck.as_deref()?;
        let i = self.deck_sel.filter(|i| *i < d.frames.len())?;
        let f = d.frames[i].clone();
        let page = f.page.min(tab.doc.pages.len().saturating_sub(1));
        Some((i, f, page, d.clone()))
    }

    /// The viewer over the Lienzo's place: the chosen view in its frame (what's outside it shown
    /// faintly, to place things), or how to make one.
    pub(crate) fn deck_viewer_paint(&self, painter: &egui::Painter, view: Rect) {
        let pal = self.pal;
        painter.rect_filled(view, 0.0, if pal.dark { Color32::from_rgb(0x1C, 0x1C, 0x1E) } else { Color32::from_rgb(0xE5, 0xE5, 0xEA) });
        let Some((i, f, page, d)) = self.viewed() else {
            let msg = if self.tab().and_then(|t| t.doc.deck.as_deref()).is_some_and(|d| !d.frames.is_empty()) { "Elige una vista en «Vistas»" } else { "Crea una vista con «Nueva vista»" };
            painter.text(view.center(), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(15.0), pal.muted);
            return;
        };
        let frame = viewer_frame(view, d.aspect);
        let ctx = painter.ctx();
        let Some(t) = self.deck_texes(ctx, page, 2048.0) else { return };
        let Some(pg) = self.tab().and_then(|tab| tab.doc.pages.get(page)) else { return };
        let look = look_of(&f, pg);
        // Outside the frame, faintly; inside, as it shows (or its transition and its layers'
        // effects playing, just chosen).
        draw_look(&painter.with_clip_rect(view), frame, &look, d.aspect, &t, 0.28);
        painter.rect_filled(frame, 0.0, crate::deckmore::bg_color(&d));
        let inside = painter.with_clip_rect(frame.intersect(view));
        if !self.preview_frame(&inside, view, frame, i, &f, pg, &d, &t, &look) {
            draw_look(&inside, frame, &look, d.aspect, &t, 1.0);
        }
        painter.rect_stroke(frame, 0.0, egui::Stroke::new(1.5, pal.accent), egui::StrokeKind::Outside);
        let name = if f.name.trim().is_empty() { format!("Vista {}", i + 1) } else { f.name.clone() };
        let what = match self.moved_layer().and_then(|id| pg.layers.iter().find(|l| l.id == id)) {
            Some(l) => format!("{} · capa «{}»", name, l.name),
            None => name,
        };
        painter.text(Pos2::new(frame.left(), frame.top() - 10.0), egui::Align2::LEFT_BOTTOM, what, egui::FontId::proportional(12.5), pal.muted);
    }

    /// The chosen view's transition (from the view before it) and then its layers' own effects,
    /// playing in the viewer's `frame` just after one was chosen (asked for on 2026-12-26); false
    /// when none is playing. A press in `view`, or another view chosen, stops it.
    #[allow(clippy::too_many_arguments)]
    fn preview_frame(&self, p: &egui::Painter, view: Rect, frame: Rect, i: usize, f: &DeckFrame, pg: &Page, d: &Deck, t: &Texes, look: &Look) -> bool {
        let Some((v, t0, with_trans)) = previewing() else { return false };
        let ctx = p.ctx().clone();
        let pressed = ctx.input(|x| x.pointer.any_pressed() && x.pointer.interact_pos().is_some_and(|q| view.contains(q)));
        if v != i || pressed {
            stop_preview();
            return false;
        }
        // (YADESIGN_PREVIEW_AT: the captures' moment of it, seconds.)
        let el = std::env::var("YADESIGN_PREVIEW_AT").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or_else(|| (ctx.input(|x| x.time) - t0).max(0.0));
        let (list, total) = layer_effects(f, pg);
        let cut = f.transition == Transition::Cut || f.duration <= 0.0;
        // A moment on the view before, its way here, its layers coming in, and a moment at rest.
        let lead = if with_trans { 0.35 } else { 0.1 };
        let way = if with_trans && !cut { f.duration.min(30.0) } else { 0.0 };
        if el >= lead + way + total + 0.5 {
            stop_preview();
            return false;
        }
        ctx.request_repaint();
        if with_trans && el < lead + way {
            let k = if way > 0.0 { ((el - lead) / way).clamp(0.0, 1.0) } else if el < lead { 0.0 } else { 1.0 };
            let e = crate::deck::ease(f.ease, k);
            let n = d.frames.len();
            let before = if i > 0 { Some(i - 1) } else if d.loops && n > 1 { Some(n - 1) } else { None };
            let last = self.tab().map(|tab| tab.doc.pages.len().saturating_sub(1)).unwrap_or(0);
            let page = f.page.min(last);
            let from_page = before.and_then(|b| d.frames.get(b)).map(|b| b.page.min(last)).unwrap_or(page);
            // The layers that come in with an effect wait, hidden, till it's there.
            let hidden = |id: u64| -> Option<LayerNow> { list.iter().find(|x| x.0 == id).map(|x| (Affine::IDENTITY, 0.0, [0.0, 0.0, 1.0, 1.0], x.4, 1.0)) };
            if f.transition.camera() && from_page == page {
                // The camera flies over the Lienzo (from the whole Lienzo before the first view).
                let (from_cam, from_look) = match before.and_then(|b| d.frames.get(b)) {
                    Some(b) => (Cam::of(b), look_of(b, pg)),
                    None => {
                        let whole = DeckFrame { cx: pg.w / 2.0, cy: pg.h / 2.0, w: fit_width(pg, d.aspect), ..Default::default() };
                        (Cam::of(&whole), look_of(&whole, pg))
                    }
                };
                let cam = Cam::lerp(from_cam, Cam::of(f), e, if f.transition == Transition::Flight { f.zoom } else { 0.0 });
                draw_look_fx(p, frame, &lerp_look(&from_look, look, cam, e), d.aspect, t, &hidden);
            } else {
                // The pictures of the two views (only the background before the first one).
                let ppp = ctx.pixels_per_point();
                let (pw, ph) = ((frame.width() * ppp).max(2.0) as u32, (frame.height() * ppp).max(2.0) as u32);
                let from = self.preview_picture(&ctx, d, before, pw, ph, false);
                let to = self.preview_picture(&ctx, d, Some(i), pw, ph, !list.is_empty());
                if let (Some(a), Some(b)) = (from, to) {
                    draw_transition(p, frame, f.transition, k as f32, e as f32, &a, &b);
                }
            }
            return true;
        }
        // Its layers coming in, one after another; then at rest.
        let since = el - lead - way;
        if since < total {
            draw_look_fx(p, frame, look, d.aspect, t, &|id| effect_now(&list, id, since));
        } else {
            draw_look(p, frame, look, d.aspect, t, 1.0);
        }
        true
    }

    /// View `i` drawn whole, `pw` × `ph` pixels, for the viewer's preview (none: the
    /// presentation's background alone), kept while the document stays as it is; `skip` leaves
    /// out the layers that come in with an effect of their own.
    fn preview_picture(&self, ctx: &egui::Context, d: &Deck, i: Option<usize>, pw: u32, ph: u32, skip: bool) -> Option<egui::TextureHandle> {
        let rev = self.tab()?.rev;
        let key = egui::Id::unique(("deck-preview-picture", self.active, i, pw, ph, skip));
        if let Some((r, tex)) = ctx.data(|x| x.get_temp::<(u64, egui::TextureHandle)>(key)) {
            if r == rev {
                return Some(tex);
            }
        }
        let pm = match i {
            Some(i) => self.deck_compose_with(d, d.frames.get(i)?, pw, ph, skip)?,
            None => {
                let mut pm = tiny_skia::Pixmap::new(pw.max(2), ph.max(2))?;
                let c = d.background;
                pm.fill(tiny_skia::Color::from_rgba8((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255));
                pm
            }
        };
        let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
        let tex = ctx.load_texture(format!("deck-preview-{}-{skip}", i.map_or(-1, |i| i as i64)), img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|x| x.insert_temp(key, (rev, tex.clone())));
        Some(tex)
    }

    /// A press in the viewer (the Vistas tool and Mano): a drag moves the layer chosen in «Capas»
    /// within the view, or, with «Toda la vista», the whole Lienzo through it; `whole` the whole
    /// Lienzo, whatever is chosen.
    pub(crate) fn deck_viewer_press(&mut self, pos: Pos2, whole: bool) -> bool {
        if !self.deck_viewer_on() {
            return false;
        }
        let Some((i, f, _, _)) = self.viewed() else { return true };
        let layer = if whole { None } else { self.moved_layer() };
        self.drag = match layer {
            Some(layer) => {
                let shown = self.tab().and_then(|t| t.doc.pages.get(f.page)).and_then(|pg| pg.layers.iter().find(|l| l.id == layer)).is_some_and(|l| l.visible);
                let vl = f.layer(layer, shown);
                crate::tools::Drag::DeckLayer { index: i, layer, start: pos, dx: vl.dx, dy: vl.dy }
            }
            None => crate::tools::Drag::DeckPan { index: i, start: pos, cx: f.cx, cy: f.cy },
        };
        true
    }

    /// Zoom clicked in the viewer: the Lienzo closer through the view (`out`, ⌥: farther), the
    /// point clicked staying where it is.
    pub(crate) fn deck_viewer_zoom(&mut self, pos: Pos2, out: bool) -> bool {
        if !self.deck_viewer_on() {
            return false;
        }
        let Some((i, f, _, d)) = self.viewed() else { return true };
        let at = self.viewer_xf(&f, d.aspect).inverse() * Point::new(pos.x as f64, pos.y as f64);
        let k = if out { 1.25 } else { 0.8 };
        self.edit("Zoom de la vista", |t| {
            if let Some(f) = t.doc.deck.as_deref_mut().and_then(|dk| dk.frames.get_mut(i)) {
                let w = (f.w * k).clamp(4.0, 1.0e6);
                let r = w / f.w;
                f.cx = at.x + (f.cx - at.x) * r;
                f.cy = at.y + (f.cy - at.y) * r;
                f.w = w;
            }
        });
        true
    }

    /// The map from the Lienzo to the screen of the view being dragged in the viewer.
    fn viewer_xf(&self, f: &DeckFrame, aspect: f64) -> Affine {
        Cam::of(f).to_screen(viewer_frame(self.canvas_rect, aspect), aspect)
    }

    /// The pointer dragged in the viewer.
    pub(crate) fn deck_viewer_drag(&mut self, index: usize, pos: Pos2, start: Pos2, layer: Option<(u64, f64, f64)>, cam0: (f64, f64)) {
        let Some(d) = self.tab().and_then(|t| t.doc.deck.as_deref()).cloned() else { return };
        let Some(f) = d.frames.get(index) else { return };
        // The pointer's move, in the Lienzo's units (the camera as it was at the press for a pan).
        let mut at_press = f.clone();
        if layer.is_none() {
            (at_press.cx, at_press.cy) = cam0;
        }
        let inv = self.viewer_xf(&at_press, d.aspect).inverse();
        let a = inv * Point::new(start.x as f64, start.y as f64);
        let b = inv * Point::new(pos.x as f64, pos.y as f64);
        let (mx, my) = (b.x - a.x, b.y - a.y);
        match layer {
            Some((id, dx, dy)) => {
                let shown = self.tab().and_then(|t| t.doc.pages.get(f.page)).and_then(|pg| pg.layers.iter().find(|l| l.id == id)).is_some_and(|l| l.visible);
                self.live_edit("Mover la capa en la vista", |t| {
                    if let Some(f) = t.doc.deck.as_deref_mut().and_then(|dk| dk.frames.get_mut(index)) {
                        let vl = f.layer_mut(id, shown);
                        vl.dx = dx + mx;
                        vl.dy = dy + my;
                    }
                });
            }
            None => {
                self.live_edit("Mover la vista", |t| {
                    if let Some(f) = t.doc.deck.as_deref_mut().and_then(|dk| dk.frames.get_mut(index)) {
                        f.cx = cam0.0 - mx;
                        f.cy = cam0.1 - my;
                    }
                });
            }
        }
    }

    /// The wheel and the pinch over the viewer: they move (scrolling) and zoom (pinching, or ⌘
    /// with the wheel) the chosen layer, or the whole view. False when the viewer isn't showing.
    pub(crate) fn deck_viewer_wheel(&mut self, scroll: Vec2, zdelta: f32, hover: Option<Pos2>) -> bool {
        if !self.deck_viewer_on() {
            return false;
        }
        let Some((i, f, page, d)) = self.viewed() else { return true };
        if scroll == Vec2::ZERO && zdelta == 1.0 {
            return true;
        }
        let inv = self.viewer_xf(&f, d.aspect).inverse();
        let to_lienzo = |v: Vec2| {
            let a = inv * Point::ZERO;
            let b = inv * Point::new(v.x as f64, v.y as f64);
            (b.x - a.x, b.y - a.y)
        };
        let (mx, my) = to_lienzo(scroll);
        let pointer = hover.map(|h| inv * Point::new(h.x as f64, h.y as f64)).unwrap_or(Point::new(f.cx, f.cy));
        let z = zdelta as f64;
        match self.moved_layer() {
            Some(id) => {
                let shown = self.tab().and_then(|t| t.doc.pages.get(page)).and_then(|pg| pg.layers.iter().find(|l| l.id == id)).is_some_and(|l| l.visible);
                self.live_edit("Zoom de la capa en la vista", |t| {
                    if let Some(f) = t.doc.deck.as_deref_mut().and_then(|dk| dk.frames.get_mut(i)) {
                        let vl = f.layer_mut(id, shown);
                        vl.dx -= mx;
                        vl.dy -= my;
                        vl.zoom = (vl.zoom * z).clamp(1.0, 5000.0);
                    }
                });
            }
            None => {
                self.live_edit("Zoom de la vista", |t| {
                    if let Some(f) = t.doc.deck.as_deref_mut().and_then(|dk| dk.frames.get_mut(i)) {
                        f.cx -= mx;
                        f.cy -= my;
                        // Zooming keeps the point under the pointer where it is.
                        let w = (f.w / z.max(1e-3)).clamp(4.0, 1.0e6);
                        let k = w / f.w;
                        f.cx = pointer.x + (f.cx - pointer.x) * k;
                        f.cy = pointer.y + (f.cy - pointer.y) * k;
                        f.w = w;
                    }
                });
            }
        }
        true
    }

    /// «Capas» (the Vistas tool's options): the whole view's zoom, and each layer of its Lienzo with
    /// its zoom in this view and whether this view shows it (its eye). A row clicked is what the
    /// viewer moves and zooms.
    pub(crate) fn deck_layers_card(&mut self, ui: &mut egui::Ui, d: &mut Deck) {
        let pal = self.pal;
        let Some(i) = self.deck_sel.filter(|i| *i < d.frames.len()) else {
            crate::theme::empty_state(ui, &pal, "Ninguna vista elegida", "Elige o crea una vista para ver sus capas.");
            return;
        };
        let Some(tab) = self.tab() else { return };
        let page = d.frames[i].page.min(tab.doc.pages.len().saturating_sub(1));
        let Some(pg) = tab.doc.pages.get(page) else { return };
        let layers: Vec<(u64, String, bool)> = pg.layers.iter().rev().map(|l| (l.id, l.name.clone(), l.visible)).collect();
        let fit = fit_width(pg, d.aspect);
        let chosen = chosen_layer().filter(|id| layers.iter().any(|(l, ..)| l == id));
        if chosen.is_none() {
            choose_layer(None);
        }
        let field_w = 66.0;
        let eye_w = 22.0;
        // A row: its name (a click chooses it), its zoom and, for a layer, its eye.
        let row = |ui: &mut egui::Ui, name: &str, on: bool, zoom: &mut f64, eye: Option<&mut bool>| -> (bool, bool) {
            let mut picked = false;
            let mut changed = false;
            ui.horizontal(|ui| {
                let name_w = (ui.available_width() - field_w - eye_w - ui.spacing().item_spacing.x * 2.0).max(40.0);
                let (r, resp) = ui.allocate_exact_size(egui::vec2(name_w, 22.0), egui::Sense::click());
                if on {
                    ui.painter().rect_filled(r, 5.0, pal.sel);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 5.0, pal.hover);
                }
                let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), egui::FontId::proportional(12.5), pal.ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(name_w - 12.0);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(Pos2::new(r.left() + 6.0, r.center().y - g.size().y / 2.0), g, pal.ink);
                picked = resp.clicked();
                let f = crate::theme::fit_num(ui, field_w, |ui| ui.add(crate::units::Num::new(zoom).range(1.0..=5000.0).speed(1.0).max_decimals(0).suffix(" %")));
                changed |= f.changed();
                match eye {
                    Some(v) => {
                        let tip = if *v { "Se ve en esta vista" } else { "No se ve en esta vista" };
                        if crate::theme::icon_button(ui, &pal, if *v { "eye" } else { "eye-off" }, eye_w, false, tip).clicked() {
                            *v = !*v;
                            changed = true;
                        }
                    }
                    None => {
                        ui.allocate_exact_size(egui::vec2(eye_w, 22.0), egui::Sense::hover());
                    }
                }
            });
            (picked, changed)
        };
        let f = &mut d.frames[i];
        // The whole view: its zoom (100 % shows the whole Lienzo).
        let mut z = fit / f.w.max(1e-6) * 100.0;
        let (picked, changed) = row(ui, "Toda la vista", chosen.is_none(), &mut z, None);
        if picked {
            choose_layer(None);
        }
        if changed {
            f.w = (fit * 100.0 / z.max(1.0)).max(1.0);
        }
        for (id, name, shown) in &layers {
            let mut vl = f.layer(*id, *shown);
            // A layer that comes in with an effect says so after its name.
            let label = if vl.effect.is_none() { name.clone() } else { format!("{name}  ✦") };
            let (picked, changed) = row(ui, &label, chosen == Some(*id), &mut vl.zoom, Some(&mut vl.visible));
            if picked {
                choose_layer(if chosen == Some(*id) { None } else { Some(*id) });
            }
            if changed {
                *f.layer_mut(*id, *shown) = vl;
            }
        }
        // The chosen layer's own display effect: how it comes in when the view is shown, apart
        // from the view's transition (asked for on 2026-12-24).
        let now = chosen_layer().and_then(|id| layers.iter().find(|(l, ..)| *l == id).map(|(l, _, s)| (*l, *s)));
        ui.add_space(4.0);
        ui.add_enabled_ui(now.is_some(), |ui| {
            ui.horizontal(|ui| {
                crate::theme::fit_label(ui, 52.0, "Efecto");
                let cur = now.map(|(id, shown)| f.layer(id, shown).effect).unwrap_or_default();
                let mut picked = None;
                crate::theme::combo("deck-layer-fx").width((ui.available_width() - 4.0).max(110.0)).height(460.0).selected_text(cur.name()).show_ui(ui, |ui| {
                    for (k, fx) in crate::deck::LayerFx::LISTED.iter().enumerate() {
                        if k == 1 {
                            ui.separator();
                        }
                        if ui.selectable_label(cur == *fx, fx.name()).clicked() {
                            picked = Some(*fx);
                        }
                    }
                })
                .response
                .on_hover_text("Cómo entra la capa elegida al mostrarse la vista,\naparte de la transición de la vista");
                if let (Some(fx), Some((id, shown))) = (picked, now) {
                    f.layer_mut(id, shown).effect = fx;
                    // Chosen, the view's layers come in with their effects in the view (asked
                    // for on 2026-12-26).
                    if !fx.is_none() {
                        preview(i, ui.ctx().input(|x| x.time), false);
                        ui.ctx().request_repaint();
                    }
                }
            });
            // How long the chosen layer's effect lasts, right under it (asked for on 2026-12-26).
            let has_fx = now.is_some_and(|(id, shown)| !f.layer(id, shown).effect.is_none());
            ui.add_enabled_ui(has_fx, |ui| {
                let mut secs = now.map(|(id, shown)| f.layer(id, shown).effect_secs()).unwrap_or(0.8);
                let r = crate::theme::num_row(ui, "Duración", &mut secs, 0.1..=30.0, " s", 1).on_hover_text("Lo que tarda el efecto de la capa elegida");
                if r.changed() {
                    if let Some((id, shown)) = now {
                        f.layer_mut(id, shown).fx_secs = secs.clamp(0.1, 30.0);
                    }
                }
            });
        });
        if now.is_none() {
            crate::theme::note(ui, "Elige una capa en la lista para darle un efecto.");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Transitions that work on two pictures

/// A pseudo-random number in 0..1 from `n` (the same each time).
fn hash01(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// A bounce coming to rest (0 to 1).
pub fn bounce_out(t: f32) -> f32 {
    let (n1, d1) = (7.5625f32, 2.75f32);
    let t = t.clamp(0.0, 1.0);
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

/// The picture `tex` (it covers `screen`) filled into a shape of the screen (star-shaped round its
/// middle), where it lies.
fn shape_of(p: &egui::Painter, tex: &egui::TextureHandle, screen: Rect, pts: &[Pos2], color: Color32) {
    if pts.len() < 3 {
        return;
    }
    let uv = |q: Pos2| Pos2::new((q.x - screen.left()) / screen.width().max(1.0), (q.y - screen.top()) / screen.height().max(1.0));
    let n = pts.len() as f32;
    let c = Pos2::new(pts.iter().map(|q| q.x).sum::<f32>() / n, pts.iter().map(|q| q.y).sum::<f32>() / n);
    let mut mesh = egui::Mesh::with_texture(tex.id());
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: uv(c), color });
    for q in pts {
        mesh.vertices.push(egui::epaint::Vertex { pos: *q, uv: uv(*q), color });
    }
    let m = pts.len() as u32;
    for k in 0..m {
        mesh.indices.extend([0, 1 + k, 1 + (k + 1) % m]);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The picture `tex` drawn whole into the four corners given (moved, turned or scaled).
fn picture_at(p: &egui::Painter, tex: &egui::TextureHandle, corners: [Pos2; 4], color: Color32) {
    let mut mesh = egui::Mesh::with_texture(tex.id());
    for (q, uv) in corners.iter().zip([Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)]) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *q, uv, color });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(egui::Shape::mesh(mesh));
}

fn corners(r: Rect) -> [Pos2; 4] {
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// `screen` moved by `d`, scaled `s` round its middle and turned `a` radians.
fn placed(screen: Rect, d: Vec2, s: f32, a: f32) -> [Pos2; 4] {
    let c = screen.center();
    let (sin, cos) = a.sin_cos();
    corners(screen).map(|q| {
        let v = (q - c) * s;
        c + d + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
    })
}

fn circle(c: Pos2, r: f32, n: usize) -> Vec<Pos2> {
    (0..n).map(|k| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        c + Vec2::new(a.cos(), a.sin()) * r
    }).collect()
}

/// An ink blot: a circle whose edge wavers (`seed` gives its shape).
fn blot(c: Pos2, r: f32, seed: u64) -> Vec<Pos2> {
    let n = 48;
    let (p1, p2, p3) = (hash01(seed) * 6.3, hash01(seed + 1) * 6.3, hash01(seed + 2) * 6.3);
    (0..n).map(|k| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let w = 1.0 + 0.13 * (3.0 * a + p1).sin() + 0.08 * (5.0 * a + p2).sin() + 0.05 * (9.0 * a + p3).sin();
        c + Vec2::new(a.cos(), a.sin()) * r * w
    }).collect()
}

/// A transition that works on pictures: `from` leaving and `to` coming, both covering `screen`;
/// `k` how far it has gone (0 to 1) and `e` the same with its rhythm.
pub fn draw_transition(p: &egui::Painter, screen: Rect, kind: Transition, k: f32, e: f32, from: &egui::TextureHandle, to: &egui::TextureHandle) {
    let white = Color32::WHITE;
    let whole = |tex: &egui::TextureHandle, color: Color32| picture_at(p, tex, corners(screen), color);
    let (w, h) = (screen.width(), screen.height());
    match kind {
        Transition::Fade => {
            whole(from, white);
            whole(to, white.gamma_multiply(e));
        }
        Transition::FadeBlack => {
            if k < 0.5 {
                whole(from, white);
                p.rect_filled(screen, 0.0, Color32::BLACK.gamma_multiply((2.0 * k).min(1.0)));
            } else {
                whole(to, white);
                p.rect_filled(screen, 0.0, Color32::BLACK.gamma_multiply((2.0 - 2.0 * k).max(0.0)));
            }
        }
        Transition::Spin => {
            // The new view comes from the middle, a whole turn as it grows.
            whole(from, white);
            picture_at(p, to, placed(screen, Vec2::ZERO, e.max(0.001), (1.0 - e) * std::f32::consts::TAU), white.gamma_multiply((e * 2.0).min(1.0)));
        }
        Transition::Bounce => {
            // It falls from above and bounces to rest.
            whole(from, white);
            picture_at(p, to, placed(screen, Vec2::new(0.0, -(1.0 - bounce_out(k)) * h), 1.0, 0.0), white);
        }
        Transition::Shake => {
            // It shows quickly and the whole picture trembles, less and less.
            let amp = w.min(h) * 0.025 * (1.0 - k);
            let d = Vec2::new((k * 70.0).sin() * amp, (k * 53.0).cos() * amp * 0.7);
            let ext = screen.expand(amp + 2.0);
            picture_at(p, from, placed(ext, d, 1.0, 0.0), white);
            picture_at(p, to, placed(ext, d, 1.0, 0.0), white.gamma_multiply((k / 0.25).min(1.0)));
        }
        Transition::Ink => {
            // Ink blots spreading till they cover it, each from its place and a little later.
            whole(from, white);
            if e >= 0.995 {
                whole(to, white);
            } else {
                let reach = (w * w + h * h).sqrt();
                for b in 0..7u64 {
                    let c = Pos2::new(screen.left() + w * (0.12 + 0.76 * hash01(b * 7 + 11)), screen.top() + h * (0.12 + 0.76 * hash01(b * 7 + 13)));
                    let late = hash01(b * 7 + 17) * 0.3;
                    let t = ((e - late) / (1.0 - late)).clamp(0.0, 1.0);
                    if t > 0.0 {
                        shape_of(p, to, screen, &blot(c, reach * 0.72 * t * t.sqrt(), b + 3), white);
                    }
                }
            }
        }
        Transition::Halftone => {
            // A screen of dots growing from one corner to the other till they join.
            whole(from, white);
            if k >= 0.995 {
                whole(to, white);
            } else {
                let cell = (w.min(h) / 24.0).clamp(14.0, 40.0);
                let (cols, rows) = ((w / cell).ceil() as i32 + 1, (h / cell).ceil() as i32 + 1);
                for y in 0..rows {
                    for x in 0..cols {
                        let c = Pos2::new(screen.left() + x as f32 * cell, screen.top() + y as f32 * cell);
                        let delay = (x as f32 / cols as f32 + y as f32 / rows as f32) * 0.25;
                        let t = ((e - delay) / 0.5).clamp(0.0, 1.0);
                        if t > 0.0 {
                            shape_of(p, to, screen, &circle(c, cell * 0.75 * t, 14), white);
                        }
                    }
                }
            }
        }
        Transition::Wipe => {
            whole(from, white);
            let r = Rect::from_min_max(screen.min, Pos2::new(screen.left() + w * e, screen.bottom()));
            if r.width() > 0.5 {
                shape_of(p, to, screen, &corners(r), white);
            }
        }
        Transition::Iris => {
            whole(from, white);
            let r = (w * w + h * h).sqrt() / 2.0 * e;
            if r > 0.5 {
                shape_of(p, to, screen, &circle(screen.center(), r, 72), white);
            }
        }
        Transition::Blinds => {
            whole(from, white);
            let n = 9;
            let sh = h / n as f32;
            for i in 0..n {
                let top = screen.top() + i as f32 * sh;
                let r = Rect::from_min_max(Pos2::new(screen.left(), top), Pos2::new(screen.right(), top + sh * e));
                if r.height() > 0.3 {
                    shape_of(p, to, screen, &corners(r), white);
                }
            }
        }
        Transition::Push => {
            picture_at(p, from, placed(screen, Vec2::new(-w * e, 0.0), 1.0, 0.0), white);
            picture_at(p, to, placed(screen, Vec2::new(w * (1.0 - e), 0.0), 1.0, 0.0), white);
        }
        Transition::Cover => {
            whole(from, white);
            picture_at(p, to, placed(screen, Vec2::new(w * (1.0 - e), 0.0), 1.0, 0.0), white);
        }
        Transition::Zoom => {
            whole(from, white);
            picture_at(p, to, placed(screen, Vec2::ZERO, 0.35 + 0.65 * e, 0.0), white.gamma_multiply(e));
        }
        Transition::Dissolve => {
            // Squares appearing here and there.
            whole(from, white);
            if k >= 0.995 {
                whole(to, white);
            } else {
                let (cols, rows) = (40u64, 24u64);
                let (cw, ch) = (w / cols as f32, h / rows as f32);
                for y in 0..rows {
                    for x in 0..cols {
                        if hash01(y * cols + x + 101) < e {
                            let r = Rect::from_min_size(Pos2::new(screen.left() + x as f32 * cw, screen.top() + y as f32 * ch), Vec2::new(cw + 0.5, ch + 0.5));
                            shape_of(p, to, screen, &corners(r), white);
                        }
                    }
                }
            }
        }
        // The camera's own (drawn by flying) and a cut: the new view.
        Transition::Flight | Transition::Direct | Transition::Cut => whole(to, white),
    }
}
