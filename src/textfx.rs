//! Text with the live effects that change its letters: an extrusion (its sides shaded by the
//! light, as a shape's are, src/vfx.rs) behind or in front of its letters, and the letters' own
//! fills (gradients, mesh, pattern, texture, dots, procedural) kept on them when an envelope, a
//! perspective or a warp bends them. Also «Crear contornos» of an extrusion (a shape's or a
//! text's): its faces as paths, back to front as they're drawn, with the object's own outlines.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::text::FrameLayout;
use kurbo::{Affine, BezPath, Rect, Shape as _};
use tiny_skia::{Mask, Pixmap};

/// A text's letters as one outline in its frame's own units, bent by its envelope, perspective
/// or warp as they're drawn.
pub fn letters(fl: &FrameLayout, n: &Node, rect: Rect) -> BezPath {
    let l = crate::render::glyph_outline(fl);
    if n.vfx.warps() {
        n.vfx.warp_path(&l, rect)
    } else {
        l
    }
}

/// The outline a text's extrusion follows (its frame's units): its letters and, round those that
/// have a stroke, the stroke's outer edge (src/vfx.rs `extrusion_outline`), bent as drawn. Just
/// its letters when none has a stroke.
pub fn extruded_letters(fl: &FrameLayout, n: &Node, rect: Rect, tol: f64) -> BezPath {
    let stroked = |g: &crate::compose::LGlyph| g.stroke.as_ref().filter(|s| s.style.visible() && s.mix.opacity > 0.001).map(|s| s.style.clone());
    if !fl.glyphs.iter().any(|g| stroked(g).is_some()) {
        return letters(fl, n, rect);
    }
    let mut out = BezPath::new();
    for g in &fl.glyphs {
        let Some(p) = g.font.glyph_path(g.gid) else { continue };
        let mut b = crate::strokes::skia_to_bez(&p);
        b.apply_affine(crate::text::glyph_affine(Affine::IDENTITY, g));
        let b = if n.vfx.warps() { n.vfx.warp_path(&b, rect) } else { b };
        // Each letter made simple (its outlines one way round, its counters the other), so that
        // where letters and their strokes overlap they join.
        for (poly, _) in crate::vfx::extrusion_outline(&b, stroked(g).as_ref(), false, tol) {
            for (i, q) in poly.iter().enumerate() {
                if i == 0 {
                    out.move_to(*q);
                } else {
                    out.line_to(*q);
                }
            }
            out.close_path();
        }
    }
    out
}

/// The fills added over a text's letters (its «Relleno de las letras» and the others), the
/// topmost last.
fn letter_fills(n: &Node) -> Vec<&Paint> {
    // «Relleno texto 1» when it's a paint of its own, under those added over it.
    let own = match &n.kind {
        Kind::Text(t) => t.opts.letters_paint.as_ref(),
        _ => None,
    };
    own.into_iter().chain(n.appearance.iter().filter_map(|a| if let Appearance::Fill(p) = a { Some(p) } else { None })).collect()
}

/// The letters' colour (their fill's, when they have one) and whether they hide what's behind
/// them.
pub fn letter_colour(n: &Node, fl: &FrameLayout) -> (Option<Rgba>, bool) {
    let fills = letter_fills(n);
    let colour = fills.last().and_then(|p| p.main_color()).or_else(|| fl.glyphs.first().map(|g| g.color));
    let opaque = fl.glyphs.iter().all(|g| g.color.a >= 0.999) || fills.iter().any(|p| crate::vfx::paint_opaque(p));
    (colour, opaque)
}

/// Before a text's letters: its extrusion when it goes behind them.
pub fn draw_behind(target: &mut Pixmap, n: &Node, fl: &FrameLayout, rect: Rect, fx: Affine, clip: Option<&Mask>) {
    let Some(e) = n.vfx.extrude.as_ref().filter(|e| !e.front) else { return };
    let scale = fx.determinant().abs().sqrt().max(1e-6);
    let l = extruded_letters(fl, n, rect, (0.4 / scale).max(0.01));
    let (colour, opaque) = letter_colour(n, fl);
    crate::vfx::draw_extrusion_with(target, &l, None, false, colour, opaque, e, fx, clip);
}

/// After a text's letters: its extrusion when it goes in front of them (closed by the letters
/// again at its far face, unless that's left open), and its bevel round them.
pub fn draw_front(target: &mut Pixmap, n: &Node, fl: &FrameLayout, rect: Rect, fx: Affine, clip: Option<&Mask>) {
    let Some(e) = n.vfx.extrude.as_ref() else { return };
    let l = letters(fl, n, rect);
    let (colour, opaque) = letter_colour(n, fl);
    if e.front {
        let scale = fx.determinant().abs().sqrt().max(1e-6);
        let tol = (0.4 / scale).max(0.01);
        let ex = extruded_letters(fl, n, rect, tol);
        crate::vfx::draw_extrusion_with(target, &ex, None, false, colour, opaque, e, fx, clip);
        if let Some(f) = crate::vfx::extrusion_far(&ex, None, e, tol) {
            draw_letters(target, n, fl, rect, fx * f, clip);
        }
    }
    crate::vfx::draw_bevel(target, &l, false, colour, e, fx, clip);
}

/// The letters as they're drawn (bent when the text is), with their own fills over them.
fn draw_letters(target: &mut Pixmap, n: &Node, fl: &FrameLayout, rect: Rect, fx: Affine, clip: Option<&Mask>) {
    draw_text_letters(target, n, fl, rect, fx, clip);
}

/// A text's letters as drawn, bent when the text is: «Relleno texto 1» (their own colours, or
/// the paint that takes their place, `FrameOpts::letters_paint`) with its opacity and blend mode,
/// their own strokes and underlines, then the fills and strokes added over them, each with its
/// own opacity and blend mode.
pub fn draw_text_letters(target: &mut Pixmap, n: &Node, fl: &FrameLayout, rect: Rect, fx: Affine, clip: Option<&Mask>) {
    let (paint, mix) = match &n.kind {
        Kind::Text(t) => (t.opts.letters_paint.as_ref(), t.opts.letters_mix),
        _ => (None, Mix::default()),
    };
    let bend = |l: &BezPath| n.vfx.warp_path(l, rect);
    let warp: Option<&dyn Fn(&BezPath) -> BezPath> = if n.vfx.warps() { Some(&bend) } else { None };
    crate::render::draw_glyphs_as(target, fl, fx, clip, paint, mix, warp);
    if !n.appearance.is_empty() {
        let l = letters(fl, n, rect);
        let lb = if l.elements().is_empty() { rect } else { l.bounding_box() };
        crate::render::draw_appearance_of(target, n, &l, lb, fx, clip);
    }
}


/// A text's letters as objects (its frame's units, `xf` puts them on the page): bent as drawn,
/// in their fill (one object for each fill added over them) or, without one, in their colours.
fn text_face(n: &Node, fl: &FrameLayout, l: &BezPath, xf: Affine, rect: Rect) -> Node {
    let shape = |name: &str, path: &BezPath, fill: Paint| Node::new(0, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(path)), fill, stroke: StrokeStyle::default(), xf: Xf::from(xf), frame: false }));
    let fills = letter_fills(n);
    let mut parts: Vec<Node> = if fills.is_empty() {
        // One outline for each colour the letters have.
        let mut by_colour: Vec<(Rgba, BezPath)> = vec![];
        for g in &fl.glyphs {
            let Some(p) = g.font.glyph_path(g.gid) else { continue };
            let mut b = crate::strokes::skia_to_bez(&p);
            b.apply_affine(crate::text::glyph_affine(Affine::IDENTITY, g));
            let b = if n.vfx.warps() { n.vfx.warp_path(&b, rect) } else { b };
            match by_colour.iter_mut().find(|x| x.0 == g.color) {
                Some(x) => x.1.extend(b.elements().iter().copied()),
                None => by_colour.push((g.color, b)),
            }
        }
        by_colour.iter().map(|(c, p)| shape("Contornos de texto", p, Paint::Solid(*c))).collect()
    } else {
        fills.into_iter().map(|p| shape("Contornos de texto", l, p.clone())).collect()
    };
    if parts.len() == 1 {
        return parts.remove(0);
    }
    let mut g = Node::new(0, "Contornos de texto", Kind::Group);
    g.expanded = false;
    g.children = parts;
    g
}

/// «Crear contornos» of an object with an extrusion: a group (named as the object) of paths —
/// the extrusion's faces in the colours they're drawn in (a shaded face as a gradient), each
/// sealed with a hairline of its own paint so no seam shows, back to front, and `own` (the
/// object's own outlines; a text's letters with their fill) where the object is drawn among
/// them. An extrusion in front of the object ends in the object again at its far face; a bevel's
/// faces go over it. No live extrusion is left. None when it has no extrusion.
pub fn extrusion_outlined(tab: &DocTab, n: &Node, own: Node) -> Option<Node> {
    let e = n.vfx.extrude.as_ref()?;
    // The outline it's extruded from (its own units), the one its bevel goes round, where those
    // units go on the page, its stroke, its colour and whether it hides what's behind it (a
    // shape is filled even-odd, letters non-zero; letters' strokes are in their outline).
    let (local, bevelled, a, stroke, colour, opaque, own) = match &n.kind {
        Kind::Shape(s) => {
            let raw = s.geom.to_bez();
            let local = if n.vfx.warps() { n.vfx.warp_path(&raw, s.local_bounds()) } else { raw };
            (local.clone(), local, s.xf.a(), Some(s.stroke.clone()), s.fill.main_color(), crate::vfx::paint_opaque(&s.fill) && n.fill_opacity >= 0.999, own)
        }
        Kind::Text(t) => {
            let fl = tab.layouts.get(&t.story).and_then(|l| l.frame(n.id))?;
            let rect = Rect::new(0.0, 0.0, t.w, t.h);
            let l = letters(fl, n, rect);
            let (colour, opaque) = letter_colour(n, fl);
            // (A text with a contour keeps the contour's group as its own outlines.)
            let own = if own.is_group() { own } else { text_face(n, fl, &l, t.xf.a(), rect) };
            let ex = extruded_letters(fl, n, rect, (0.1 / t.xf.a().determinant().abs().sqrt().max(1e-6)).max(0.01));
            (ex, l, t.xf.a(), None, colour, opaque, own)
        }
        _ => return None,
    };
    let scale = a.determinant().abs().sqrt().max(1e-6);
    let tol = (0.1 / scale).max(0.01);
    // The object's own outlines: its opacity, blend mode and effects go to the whole group.
    let mut own = own;
    own.opacity = 1.0;
    own.blend = Blend::Normal;
    own.effects = Effects::default();
    own.vfx.extrude = None;
    // A hairline a quarter of a point wide on the page.
    let hair = 0.25 / scale;
    let piece = |name: String, path: &BezPath, paint: Paint, sealed: bool| {
        let stroke = if sealed { StrokeStyle { paint: paint.clone(), width: hair, join: Join::Round, ..StrokeStyle::default() } } else { StrokeStyle::default() };
        Node::new(0, &name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(path)), fill: paint, stroke, xf: Xf::from(a), frame: false }))
    };
    let even_odd = matches!(n.kind, Kind::Shape(_));
    let mut faces: Vec<Node> = vec![];
    let mut k = 0;
    for f in crate::vfx::extrusion_faces(&local, stroke.as_ref(), even_odd, colour, opaque, e, tol) {
        if f.cap {
            faces.push(piece("Fondo".into(), &f.path, Paint::Solid(f.color), false));
            continue;
        }
        k += 1;
        let paint = match f.shaded {
            // Shaded from the object's end to the far one, across the face's own box.
            Some((p0, p1, c1)) if f.path.elements().len() > 1 => {
                let bx = f.path.bounding_box();
                let (w, h) = (bx.width().max(1e-9), bx.height().max(1e-9));
                let uv = |q: kurbo::Point| [(q.x - bx.x0) / w, (q.y - bx.y0) / h];
                Paint::Linear(Gradient { stops: vec![(0.0, f.color), (1.0, c1)], start: uv(p0), end: uv(p1), mids: vec![] })
            }
            _ => Paint::Solid(f.color),
        };
        faces.push(piece(format!("Cara {k}"), &f.path, paint, true));
    }
    let mut kids: Vec<Node> = vec![];
    if e.front {
        kids.push(own.clone());
        kids.extend(faces);
        // The object again where the extrusion ends (its far face), with ids of its own.
        if let Some(f) = crate::vfx::extrusion_far(&local, stroke.as_ref(), e, tol) {
            let mut far = own.clone();
            far.transform_by(a * f * a.inverse());
            far.walk_mut(&mut |x| x.id = 0);
            far.name = format!("{} (fondo)", own.name);
            kids.push(far);
        }
    } else {
        kids.extend(faces);
        kids.push(own);
    }
    for (i, (p, c)) in crate::vfx::bevel_faces(&bevelled, even_odd, colour, e, tol).into_iter().enumerate() {
        kids.push(piece(format!("Bisel {}", i + 1), &p, Paint::Solid(c), false));
    }
    let mut g = Node::new(0, &n.name, Kind::Group);
    g.expanded = false;
    g.opacity = n.opacity;
    g.blend = n.blend;
    g.effects = n.effects.clone();
    g.children = kids;
    Some(g)
}

impl App {
    /// Whether what's chosen holds text in any of its forms (artistic, on a path, in a frame, or
    /// inside a group or a shape), or text is being typed: the Carácter and Párrafo sections
    /// show only then.
    pub(crate) fn texts_chosen(&self) -> bool {
        // Also a chart's, a diagram's, a table's or a formula's text (src/unify.rs).
        self.tab().is_some_and(|t| t.text.is_some()) || !self.target_paras().is_empty() || self.text_host().is_some()
    }
}
