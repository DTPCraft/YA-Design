//! The selection's box as the person sees the object, and what works with that box:
//! - a stroke's outer edge, exactly as it's drawn: inside, centred or outside a closed outline,
//!   mitred corners as far as their limit lets them (bevelled past it), round and bevelled
//!   corners, butt, round and square ends, arrowheads and markers; a turned object's box on the
//!   page round its outline, not round its turned box;
//! - artistic text's box round the letters actually written (the tallest letter, the deepest
//!   descender), kept with the text each time it is laid out;
//! - objects left on the pasteboard, outside every Lienzo, found under the pointer like any other;
//! - «Bloquear aspecto» beside An and Al in «Posición y tamaño»;
//! - the Distribuir options of «Alinear y distribuir» (edges and equal space);
//! - artistic text moved onto a guide (its box's edges and its baseline snap and are named), and
//!   guides dragged onto artistic text (its box's edges and its baseline).

use crate::app::{App, DocTab};
use crate::model::*;
use crate::snapping::{SnapHit, SnapKind};
use eframe::egui;
use kurbo::{Affine, BezPath, CubicBez, Line, ParamCurve, ParamCurveDeriv, ParamCurveExtrema, PathEl, PathSeg, Point, QuadBez, Rect, Vec2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

// ---------------------------------------------------------------------------------------------
// A stroke's outer edge

fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.hypot();
    (l > 1e-12 && l.is_finite()).then(|| v / l)
}

fn perp(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

const AXES: [Vec2; 4] = [Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)];

/// The way a stretch leaves its start and reaches its end (None for a stretch of no length).
fn start_dir(s: &PathSeg) -> Option<Vec2> {
    match s {
        PathSeg::Line(l) => unit(l.p1 - l.p0),
        PathSeg::Quad(q) => unit(q.p1 - q.p0).or_else(|| unit(q.p2 - q.p0)),
        PathSeg::Cubic(c) => unit(c.p1 - c.p0).or_else(|| unit(c.p2 - c.p0)).or_else(|| unit(c.p3 - c.p0)),
    }
}

fn end_dir(s: &PathSeg) -> Option<Vec2> {
    match s {
        PathSeg::Line(l) => unit(l.p1 - l.p0),
        PathSeg::Quad(q) => unit(q.p2 - q.p1).or_else(|| unit(q.p2 - q.p0)),
        PathSeg::Cubic(c) => unit(c.p3 - c.p2).or_else(|| unit(c.p3 - c.p1)).or_else(|| unit(c.p3 - c.p0)),
    }
}

/// A path's parts: their stretches, and whether each part is closed.
fn parts(path: &BezPath) -> Vec<(Vec<PathSeg>, bool)> {
    let mut out: Vec<(Vec<PathSeg>, bool)> = vec![];
    let mut cur: Vec<PathSeg> = vec![];
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), false));
                }
                (start, last) = (p, p);
            }
            PathEl::LineTo(p) => {
                cur.push(PathSeg::Line(Line::new(last, p)));
                last = p;
            }
            PathEl::QuadTo(a, p) => {
                cur.push(PathSeg::Quad(QuadBez::new(last, a, p)));
                last = p;
            }
            PathEl::CurveTo(a, b, p) => {
                cur.push(PathSeg::Cubic(CubicBez::new(last, a, b, p)));
                last = p;
            }
            PathEl::ClosePath => {
                if last.distance(start) > 1e-12 {
                    cur.push(PathSeg::Line(Line::new(last, start)));
                }
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), true));
                }
                last = start;
            }
        }
    }
    if !cur.is_empty() {
        out.push((cur, false));
    }
    out
}

/// The box of a line `reach` wide on each side of `path` (every part), with its corners joined
/// as `join` says (a mitre within `miter`) and the ends of its open parts as `cap` says: the
/// offset stretches' ends and the places where they run straight across or down (an offset
/// curve's only turning points), the corners' tips and arcs and the ends' caps.
pub fn line_box(path: &BezPath, reach: f64, join: Join, miter: f64, cap: Cap) -> Option<Rect> {
    let mut b: Option<Rect> = None;
    let mut add = |p: Point| {
        if p.x.is_finite() && p.y.is_finite() {
            b = Some(b.map_or(Rect::from_points(p, p), |r| r.union_pt(p)));
        }
    };
    for (segs, closed) in parts(path) {
        // The stretches that go somewhere (their ways in and out).
        let live: Vec<(PathSeg, Vec2, Vec2)> = segs.iter().filter_map(|s| Some((*s, start_dir(s)?, end_dir(s)?))).collect();
        if live.is_empty() {
            // A dot: round and square ends show it.
            if cap != Cap::Butt {
                if let Some(s) = segs.first() {
                    let p = s.start();
                    add(p + Vec2::new(-reach, -reach));
                    add(p + Vec2::new(reach, reach));
                }
            }
            continue;
        }
        for (s, d0, d1) in &live {
            let (p0, p1) = (s.start(), s.end());
            for k in [-1.0, 1.0] {
                add(p0 + perp(*d0) * reach * k);
                add(p1 + perp(*d1) * reach * k);
            }
            // Where the stretch runs straight across or down.
            if !matches!(s, PathSeg::Line(_)) {
                let c = s.to_cubic();
                let dc = c.deriv();
                for t in s.extrema() {
                    if t <= 0.0 || t >= 1.0 {
                        continue;
                    }
                    let Some(d) = unit(dc.eval(t).to_vec2()) else { continue };
                    let q = s.eval(t);
                    for k in [-1.0, 1.0] {
                        add(q + perp(d) * reach * k);
                    }
                }
            }
        }
        // The corners: between each stretch and the next (round a closed part, also where it
        // closes).
        let n = live.len();
        let corners = if closed { n } else { n - 1 };
        for i in 0..corners {
            let (a, z) = (&live[i], &live[(i + 1) % n]);
            let (v, din, dout) = (a.0.end(), a.2, z.1);
            if din.dot(dout) > 1.0 - 1e-9 {
                continue;
            }
            let Some(bis) = unit(din - dout) else { continue };
            match join {
                Join::Miter => {
                    let cos = (-din).dot(dout).clamp(-1.0, 1.0);
                    let s = (cos.acos() / 2.0).sin();
                    if s > 1e-9 && 1.0 / s <= miter.max(1.0) {
                        add(v + bis * (reach / s));
                    }
                }
                Join::Round => {
                    let n1 = if perp(din).dot(bis) >= 0.0 { perp(din) } else { -perp(din) };
                    let lim = n1.dot(bis);
                    for u in AXES {
                        if u.dot(bis) >= lim - 1e-12 {
                            add(v + u * reach);
                        }
                    }
                }
                Join::Bevel => {}
            }
        }
        // The open part's ends.
        if !closed {
            let ends = [(live[0].0.start(), -live[0].1), (live[n - 1].0.end(), live[n - 1].2)];
            for (p, d) in ends {
                match cap {
                    Cap::Butt => {}
                    Cap::Square => {
                        for k in [-1.0, 1.0] {
                            add(p + d * reach + perp(d) * reach * k);
                        }
                    }
                    Cap::Round => {
                        for u in AXES {
                            if u.dot(d) >= -1e-12 {
                                add(p + u * reach);
                            }
                        }
                    }
                }
            }
        }
    }
    b
}

/// How far a stroke reaches out from a closed outline (`closed`) or from each side of an open
/// line: half its width centred, all of it outside, none inside; a stroke of several lines as far
/// as its outermost one.
fn reach_of(st: &StrokeStyle, closed: bool) -> f64 {
    if st.lines.is_empty() {
        return match (closed, st.align) {
            (true, StrokeAlign::Inside) => 0.0,
            (true, StrokeAlign::Outside) => st.width,
            _ => st.width / 2.0,
        };
    }
    if !closed {
        return st.band_width() / 2.0;
    }
    let w0 = st.width;
    match st.align {
        StrokeAlign::Center => w0 / 2.0,
        StrokeAlign::Inside => 0.0,
        StrokeAlign::Outside => w0,
    }
}

/// Whether the stroke is drawn by the stroker as a plain line (or lines side by side): not a
/// pattern, a variable width, a calligraphic nib, a rough edge or motifs.
fn plain(st: &StrokeStyle) -> bool {
    st.pattern == LinePattern::None && st.widths.is_empty() && st.profile.is_none() && st.nib.is_none() && st.rough <= 0.0 && st.motif.is_none()
}

thread_local! {
    /// The boxes of the areas of lines drawn as outlines (variable width, nibs, rough edges,
    /// patterns), by what they were made from.
    static AREAS: RefCell<HashMap<u64, Rect>> = RefCell::new(HashMap::new());
}

fn hash_path(h: &mut impl Hasher, path: &BezPath) {
    for el in path.elements() {
        let pts: &[Point] = match el {
            PathEl::MoveTo(p) => {
                0u8.hash(h);
                std::slice::from_ref(p)
            }
            PathEl::LineTo(p) => {
                1u8.hash(h);
                std::slice::from_ref(p)
            }
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => {
                2u8.hash(h);
                &[]
            }
            PathEl::ClosePath => {
                3u8.hash(h);
                &[]
            }
        };
        for p in pts {
            p.x.to_bits().hash(h);
            p.y.to_bits().hash(h);
        }
        match *el {
            PathEl::QuadTo(a, p) => [a, p].iter().for_each(|q| (q.x.to_bits(), q.y.to_bits()).hash(h)),
            PathEl::CurveTo(a, b, p) => [a, b, p].iter().for_each(|q| (q.x.to_bits(), q.y.to_bits()).hash(h)),
            _ => {}
        }
    }
}

/// The box of the area a line drawn as an outline covers (kept: it takes a while to make).
fn area_box(path: &BezPath, st: &StrokeStyle, closed: bool) -> Option<Rect> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash_path(&mut h, path);
    for v in [st.width, st.miter, st.rough, st.spacing, st.pattern_height] {
        v.to_bits().hash(&mut h);
    }
    std::mem::discriminant(&st.cap).hash(&mut h);
    std::mem::discriminant(&st.join).hash(&mut h);
    st.pattern.hash(&mut h);
    closed.hash(&mut h);
    for d in &st.dash {
        d.to_bits().hash(&mut h);
    }
    for w in &st.widths {
        (w.t.to_bits(), w.w.to_bits()).hash(&mut h);
    }
    st.profile.map(|p| p.map(f64::to_bits)).hash(&mut h);
    st.nib.map(|n| (n.angle.to_bits(), n.thin.to_bits())).hash(&mut h);
    let key = h.finish();
    if let Some(r) = AREAS.with(|a| a.borrow().get(&key).copied()) {
        return Some(r);
    }
    let r = crate::strokes::stroke_area(path, st, 4.0, closed).filter(|a| !a.elements().is_empty()).map(|a| kurbo::Shape::bounding_box(&a))?;
    AREAS.with(|a| {
        let mut a = a.borrow_mut();
        if a.len() > 4000 {
            a.clear();
        }
        a.insert(key, r);
    });
    Some(r)
}

/// What motifs along a line draw, kept with the line they were made for (making it takes a
/// while): the line's path hashed, its stroke, what's drawn as one path in the line's units, and
/// how far the copies' own lines reach past that.
type MotifDrawn = (u64, StrokeStyle, std::rc::Rc<BezPath>, f64);

thread_local! {
    static MOTIF_DRAWN: RefCell<Vec<MotifDrawn>> = const { RefCell::new(Vec::new()) };
}

/// What motifs along `path` draw, as one path in the line's units — each copy's shapes (a
/// picture's box), each bent piece and area, the line under them when it shows, the arrowheads and
/// markers — and how far the copies' own lines reach past it (half the widest, as placed). Where
/// «Crear contornos» puts them (asked for on 2026-12-29: a scattered motif's box reached far
/// past its copies). None when they draw nothing.
pub fn motif_drawn(path: &BezPath, st: &StrokeStyle) -> Option<(std::rc::Rc<BezPath>, f64)> {
    let m = st.motif.as_ref()?;
    if path.elements().is_empty() {
        return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash_path(&mut h, path);
    let key = h.finish();
    if let Some((p, e)) = MOTIF_DRAWN.with(|c| c.borrow().iter().find(|x| x.0 == key && x.1 == *st).map(|x| (x.2.clone(), x.3))) {
        return Some((p, e));
    }
    let g = kurbo::Shape::bounding_box(path);
    let tol = (g.width().max(g.height()) * 0.0005).clamp(0.005, 0.25);
    let closed = matches!(path.elements().last(), Some(PathEl::ClosePath));
    let mut out = BezPath::new();
    let mut reach: f64 = 0.0;
    for piece in crate::motifbend::motif_pieces(path, st, m, tol) {
        match piece {
            crate::motifbend::MotifPiece::Copy(xf) => {
                if m.image.is_some() || m.shapes.is_empty() {
                    out.extend(xf * kurbo::Shape::to_path(&Rect::new(0.0, 0.0, m.w, m.h), 0.1));
                    continue;
                }
                let k = xf.determinant().abs().sqrt();
                for sh in &m.shapes {
                    out.extend(xf * sh.path.to_bez());
                    if let Some((p, w)) = &sh.stroke {
                        if !p.is_none() {
                            reach = reach.max(w * k / 2.0);
                        }
                    }
                }
            }
            crate::motifbend::MotifPiece::Bent(b, _, _) | crate::motifbend::MotifPiece::Area(b, _, _) => out.extend(b),
        }
    }
    // The line itself, under the copies, when it shows.
    if m.keep_line {
        let mut plain = st.clone();
        plain.motif = None;
        match crate::strokes::stroke_area(path, &plain, 4.0, closed).filter(|a| !a.elements().is_empty()) {
            Some(a) => out.extend(a),
            None => {
                out.extend(path.clone());
                reach = reach.max(plain.width / 2.0);
            }
        }
    }
    for (head, _) in crate::strokes::marker_shapes(path, st, closed) {
        out.extend(head);
    }
    if out.elements().is_empty() {
        return None;
    }
    let drawn = std::rc::Rc::new(out);
    MOTIF_DRAWN.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 96 {
            c.remove(0);
        }
        c.push((key, st.clone(), drawn.clone(), reach));
    });
    Some((drawn, reach))
}

/// The box a stroke covers along `path` (its own units), exactly as it is drawn: out to its
/// outer edge, its corners and ends as they are, with its arrowheads and markers, round the path
/// itself too; motifs along a line, where their copies and pieces are drawn (`motif_drawn`, not
/// round the path itself: it isn't drawn unless the motif keeps the line).
pub fn stroke_box(path: &BezPath, st: &StrokeStyle) -> Option<Rect> {
    if path.elements().is_empty() {
        return None;
    }
    if st.motif.is_some() {
        let (drawn, reach) = motif_drawn(path, st)?;
        return Some(kurbo::Shape::bounding_box(drawn.as_ref()).inflate(reach, reach));
    }
    let g = kurbo::Shape::bounding_box(path);
    let closed = matches!(path.elements().last(), Some(PathEl::ClosePath));
    let mut b = g;
    if !(closed && st.align == StrokeAlign::Inside) {
        let line = if plain(st) { line_box(path, reach_of(st, closed), st.join, st.miter, st.cap) } else { area_box(path, st, closed) };
        if let Some(r) = line {
            b = b.union(r);
        }
    }
    for (head, _) in crate::strokes::marker_shapes(path, st, closed) {
        if !head.elements().is_empty() {
            b = b.union(kurbo::Shape::bounding_box(&head));
        }
    }
    Some(b)
}

/// The box a stroke covers along `path` (its own units): exactly as drawn (`stroke_box`), or as
/// far as motifs along the line say they reach.
pub fn outline_box(path: &BezPath, st: &StrokeStyle) -> Rect {
    stroke_box(path, st).unwrap_or_else(|| crate::strokes::stroke_bounds(path, st))
}

/// Whether a shape's outline is the kind of geometry whose box is where its outline goes: a
/// rectangle, ellipse, polygon or star, ready-made shape or path (a table, chart, diagram, code or
/// package keeps the box it's laid out in).
fn outline_shaped(g: &Geom) -> bool {
    matches!(g, Geom::Rect { .. } | Geom::Ellipse { .. } | Geom::Polygon { .. } | Geom::Preset { .. } | Geom::Path(_))
}

/// A shape's outline in its own units as it's drawn: bent by its envelope, perspective or warp
/// (with the box they bend, as the Lienzo does), else as it is.
pub fn shape_drawn_path(n: &Node, s: &ShapeData) -> BezPath {
    let raw = s.geom.to_bez();
    if n.vfx.warps() {
        n.vfx.warp_path(&raw, s.local_bounds())
    } else {
        raw
    }
}

/// A shape's geometry box (its units, bent with it), where its outline really goes: a
/// five-pointed star's lower points stop short of the box it was drawn in, and a warp bends the
/// outline, not its box (asked for on 2026-12-29).
pub fn shape_geom_box(n: &Node, s: &ShapeData) -> Rect {
    if !outline_shaped(&s.geom) {
        return n.vfx.warped_box(s.local_bounds());
    }
    let p = shape_drawn_path(n, s);
    if p.elements().is_empty() {
        return n.vfx.warped_box(s.local_bounds());
    }
    kurbo::Shape::bounding_box(&p)
}

/// A shape's box as if «Crear contornos» had made outlines of it (its units, bent with it): its
/// geometry where it's filled (or has nothing else to show), each of its lines out to its outer
/// edge — motifs where their copies go — with arrowheads, and the lines added in Appearance.
pub fn shape_outline(n: &Node, s: &ShapeData) -> Rect {
    if matches!(s.geom, Geom::Table(_)) {
        return n.vfx.warped_box(s.local_bounds());
    }
    let path = shape_drawn_path(n, s);
    let strokes: Vec<&StrokeStyle> = std::iter::once(&s.stroke).chain(n.appearance.iter().filter_map(|a| if let Appearance::Stroke(st) = a { Some(st) } else { None })).filter(|st| st.visible()).collect();
    let filled = !s.fill.is_none() || n.appearance.iter().any(|a| matches!(a, Appearance::Fill(_))) || !n.children.is_empty();
    // A line that draws only motifs (not the line under them) leaves the outline itself undrawn.
    let only_motifs = !strokes.is_empty() && strokes.iter().all(|st| st.motif.as_ref().is_some_and(|m| !m.keep_line));
    let mut b: Option<Rect> = (filled || !only_motifs).then(|| shape_geom_box(n, s));
    for st in strokes {
        let r = outline_box(&path, st);
        b = Some(b.map_or(r, |x| x.union(r)));
    }
    b.unwrap_or_else(|| shape_geom_box(n, s))
}

impl Node {
    /// Its geometry's own box (its units, bent with it): what a change of size fits into the
    /// new box less the outline. Artistic text: round its letters and their strokes (it scales
    /// whole, its strokes with it). A shape: where its outline really goes (`shape_geom_box`).
    pub fn geom_box(&self) -> Option<Rect> {
        if let Some(r) = text_outline(self) {
            return Some(r);
        }
        if let Kind::Shape(s) = &self.kind {
            let g = shape_geom_box(self, s);
            // An outside contour (Silueta) grows and shrinks with the object (tools.rs,
            // `resize_node`): a change of size fits it into the new box too.
            return Some(match self.vfx.contour.as_ref().filter(|c| c.dir == 0) {
                Some(c) => crate::contour::outer_box(self, c).map_or(g, |r| g.union(r)),
                None => g,
            });
        }
        let lb = self.local_bounds()?;
        Some(self.vfx.warped_box(lb))
    }
}

// ---------------------------------------------------------------------------------------------
// The box's handles

/// Box `b` (its own units) with handle `handle` (nw, n, ne, e, se, s, sw, w) taken to `pt`: the
/// opposite corner or side stays; with `keep` the sides keep their proportion (by a corner as far
/// as the pointer went the most, by a side the other two sides follow, centred where they were);
/// with ⌥ (`centred`) the box grows or shrinks round its centre instead. A side pulled over the
/// other one flips it (x1 < x0 or y1 < y0).
pub fn scaled_box(b: Rect, handle: usize, pt: Point, keep: bool, centred: bool) -> Rect {
    let c = b.center();
    // The handle's place and what stays where it is.
    let (hx, hy) = match handle {
        0 => (b.x0, b.y0),
        1 => (c.x, b.y0),
        2 => (b.x1, b.y0),
        3 => (b.x1, c.y),
        4 => (b.x1, b.y1),
        5 => (c.x, b.y1),
        6 => (b.x0, b.y1),
        _ => (b.x0, c.y),
    };
    let (ax, ay) = if centred { (c.x, c.y) } else { (b.x0 + b.x1 - hx, b.y0 + b.y1 - hy) };
    let ratio = |p: f64, h: f64, a: f64| if (h - a).abs() < 1e-9 { 1.0 } else { (p - a) / (h - a) };
    let (moves_x, moves_y) = (!matches!(handle, 1 | 5), !matches!(handle, 3 | 7));
    let mut rx = if moves_x { ratio(pt.x, hx, ax) } else { 1.0 };
    let mut ry = if moves_y { ratio(pt.y, hy, ay) } else { 1.0 };
    if keep {
        if moves_x && moves_y {
            let s = rx.abs().max(ry.abs());
            rx = s * if rx < 0.0 { -1.0 } else { 1.0 };
            ry = s * if ry < 0.0 { -1.0 } else { 1.0 };
        } else if moves_x {
            ry = rx.abs();
        } else {
            rx = ry.abs();
        }
    }
    Rect { x0: ax + (b.x0 - ax) * rx, y0: ay + (b.y0 - ay) * ry, x1: ax + (b.x1 - ax) * rx, y1: ay + (b.y1 - ay) * ry }
}

// ---------------------------------------------------------------------------------------------
// Boxes on the page

/// Whether `a` keeps the page's axes (no turn or slant: its box on the page is its own box).
pub fn upright(a: Affine) -> bool {
    let c = a.as_coeffs();
    c[1].abs() < 1e-12 && c[2].abs() < 1e-12
}

/// The scale of `a` when it only turns, scales evenly and maybe reflects (its outline stays the
/// same shape), else None.
fn even_scale(a: Affine) -> Option<f64> {
    let c = a.as_coeffs();
    let s = a.determinant().abs().sqrt();
    let tol = 1e-9 * s.max(1.0);
    (((c[0] - c[3]).abs() < tol && (c[1] + c[2]).abs() < tol) || ((c[0] + c[3]).abs() < tol && (c[1] - c[2]).abs() < tol)).then_some(s).filter(|s| *s > 1e-12)
}

/// A turned shape's box on the page, round its outline and strokes turned (`a` puts its units on
/// the page): None when that can't be told exactly (slanted or unevenly scaled, bent, with a
/// contour, strokes with motifs or markers), and the turned box is used.
fn turned_box(n: &Node, a: Affine, with_strokes: bool) -> Option<Rect> {
    let Kind::Shape(s) = &n.kind else { return None };
    if n.vfx.warps() || n.vfx.contour.is_some() {
        return None;
    }
    let k = even_scale(a)?;
    let local = s.geom.to_bez();
    let path = a * local.clone();
    let geom = kurbo::Shape::bounding_box(&path);
    if !with_strokes || matches!(s.geom, Geom::Table(_)) {
        return Some(geom);
    }
    let strokes: Vec<&StrokeStyle> = std::iter::once(&s.stroke).chain(n.appearance.iter().filter_map(|x| if let Appearance::Stroke(st) = x { Some(st) } else { None })).filter(|st| st.visible()).collect();
    let closed = matches!(local.elements().last(), Some(PathEl::ClosePath));
    // As `shape_outline`: the outline itself counts where it's filled or its line shows.
    let filled = !s.fill.is_none() || n.appearance.iter().any(|x| matches!(x, Appearance::Fill(_))) || !n.children.is_empty();
    let only_motifs = !strokes.is_empty() && strokes.iter().all(|st| st.motif.as_ref().is_some_and(|m| !m.keep_line));
    let mut b: Option<Rect> = (filled || !only_motifs).then_some(geom);
    for st in strokes {
        // Motifs: where their copies and pieces go, turned with the object.
        if st.motif.is_some() {
            let (drawn, reach) = motif_drawn(&local, st)?;
            let r = kurbo::Shape::bounding_box(&(a * drawn.as_ref().clone())).inflate(reach * k, reach * k);
            b = Some(b.map_or(r, |x| x.union(r)));
            continue;
        }
        let marked = st.start_marker.is_some() || st.end_marker.is_some() || st.mid_marker.is_some() || st.start_arrow != ArrowHead::None || st.end_arrow != ArrowHead::None;
        if !plain(st) || (marked && !closed) || st.mid_marker.is_some() {
            return None;
        }
        if closed && st.align == StrokeAlign::Inside {
            continue;
        }
        if let Some(r) = line_box(&path, reach_of(st, closed) * k, st.join, st.miter, st.cap) {
            b = Some(b.map_or(r, |x| x.union(r)));
        }
    }
    Some(b.unwrap_or(geom))
}

/// Object `n`'s box on the page when its own box (`r`, out to its outline) is in the units `a`
/// puts on the page: that box itself while it stays upright; turned, round the outline turned
/// when that can be told exactly, else round the turned box.
pub fn page_box(n: &Node, a: Affine, r: Rect) -> Rect {
    if upright(a) {
        return a.transform_rect_bbox(r);
    }
    turned_box(n, a, true).unwrap_or_else(|| a.transform_rect_bbox(r))
}

/// The page box of object `n`'s geometry alone (`r` its own box, no outline), as `page_box`.
pub fn geom_page_box(n: &Node, a: Affine, r: Rect) -> Rect {
    if upright(a) {
        return a.transform_rect_bbox(r);
    }
    turned_box(n, a, false).unwrap_or_else(|| a.transform_rect_bbox(r))
}

// ---------------------------------------------------------------------------------------------
// Artistic text's ink

/// Where artistic text's letters are drawn, kept with the text each time it is laid out (its
/// own units): the letters alone, then with their strokes and the strokes added over them. Never
/// saved, and never what makes two texts differ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ink(pub Option<[f64; 8]>);

impl PartialEq for Ink {
    fn eq(&self, _: &Ink) -> bool {
        true
    }
}

impl Ink {
    /// The letters' box with their strokes and the strokes added over them.
    pub fn outer(&self) -> Option<Rect> {
        self.0.map(|v| Rect::new(v[4], v[5], v[6], v[7]))
    }
}

/// Whether text `t` (of node `n`) has its box round its letters: artistic text in lines (not on
/// a path), not bent by an envelope, a perspective or a warp (those bend its whole frame).
pub fn inked(n: &Node, t: &TextData) -> bool {
    t.kind == TextKind::Artistic && t.opts.path.is_none() && !n.vfx.warps()
}

/// The ink of a laid-out frame of artistic text (its own units): None when it shows nothing.
pub fn frame_ink(fl: &crate::text::FrameLayout, appearance: &[Appearance]) -> Option<[f64; 8]> {
    let mut b: Option<Rect> = None;
    let mut add = |r: Rect| {
        if r.x0.is_finite() && r.y0.is_finite() && r.x1.is_finite() && r.y1.is_finite() {
            b = Some(b.map_or(r, |x| x.union(r)));
        }
    };
    for g in &fl.glyphs {
        let Some(p) = g.font.glyph_path(g.gid) else { continue };
        let a = crate::text::glyph_affine(Affine::IDENTITY, g);
        if g.skew == 0.0 && g.turn == crate::compose::NO_TURN {
            let r = p.bounds();
            add(a.transform_rect_bbox(Rect::new(r.left() as f64, r.top() as f64, r.right() as f64, r.bottom() as f64)));
        } else {
            let mut bz = crate::strokes::skia_to_bez(&p);
            bz.apply_affine(a);
            if !bz.elements().is_empty() {
                add(kurbo::Shape::bounding_box(&bz));
            }
        }
    }
    for d in &fl.decos {
        add(Rect::new(d.x0, d.y - d.thick / 2.0, d.x1, d.y + d.thick / 2.0));
    }
    for f in &fl.fills {
        add(f.rect);
    }
    let letters = b?;
    let mut outer = letters;
    for (ts, ls) in crate::textstroke::outlines(fl) {
        for l in &ls {
            outer = outer.union(crate::strokes::stroke_bounds(l, &ts.style));
        }
    }
    let added: Vec<&StrokeStyle> = appearance.iter().filter_map(|x| if let Appearance::Stroke(st) = x { st.visible().then_some(st) } else { None }).collect();
    if !added.is_empty() {
        let all = crate::render::glyph_outline(fl);
        if !all.elements().is_empty() {
            for st in added {
                outer = outer.union(crate::strokes::stroke_bounds(&all, st));
            }
        }
    }
    Some([letters.x0, letters.y0, letters.x1, letters.y1, outer.x0, outer.y0, outer.x1, outer.y1])
}

/// Gives each artistic text laid out in `layouts` its ink (after the layout: src/app.rs).
pub fn set_ink(doc: &mut Document, layouts: &HashMap<u64, crate::text::StoryLayout>) {
    let mut found: Vec<(u64, Option<[f64; 8]>)> = vec![];
    for l in layouts.values() {
        for f in &l.frames {
            let Some(n) = doc.get(f.node) else { continue };
            let Kind::Text(t) = &n.kind else { continue };
            if t.kind != TextKind::Artistic {
                continue;
            }
            found.push((f.node, if inked(n, t) { frame_ink(f, &n.appearance) } else { None }));
        }
    }
    for (id, ink) in found {
        if let Some(Node { kind: Kind::Text(t), .. }) = doc.get_mut(id) {
            t.opts.ink = Ink(ink);
        }
    }
}

/// Artistic text's box out to its letters' strokes and what its frame shows (its background and
/// its frame's stroke), when it has its box round its letters.
pub fn text_outer(n: &Node, t: &TextData) -> Option<Rect> {
    if !inked(n, t) {
        return None;
    }
    let mut b = t.opts.ink.outer()?;
    let frame = Rect::new(0.0, 0.0, t.w, t.h);
    if !t.fill.is_none() {
        b = b.union(frame);
    }
    if t.stroke.visible() {
        b = b.union(crate::strokes::stroke_bounds(&kurbo::Shape::to_path(&frame, 0.1), &t.stroke));
    }
    Some(b)
}

/// `text_outer` for a node (None unless it is artistic text with its box round its letters).
pub fn text_outline(n: &Node) -> Option<Rect> {
    match &n.kind {
        Kind::Text(t) => text_outer(n, t),
        _ => None,
    }
}

/// Where a text is taken by the pointer (its units): its frame, and its letters where they reach
/// out of it.
pub fn text_hit_box(n: &Node, t: &TextData) -> Rect {
    let frame = Rect::new(0.0, 0.0, t.w, t.h);
    text_outer(n, t).map_or(frame, |o| o.union(frame))
}

// ---------------------------------------------------------------------------------------------
// The pasteboard

/// What the pointer works on at a point of the pasteboard outside every Lienzo (`b`, board
/// units): the Lienzo of the chosen objects when it is on their box or near enough for its
/// handles and turning zones, else the Lienzo of the object under it (those drawn last first),
/// with the point in that Lienzo's units. None inside a Lienzo, or with nothing there.
pub fn pasteboard_page(tab: &DocTab, b: Point) -> Option<(usize, Point)> {
    let origins = tab.origins();
    let pages = tab.pages();
    let at = |i: usize| origins.get(i).map(|o| Point::new(b.x - o.x, b.y - o.y));
    if pages.iter().enumerate().any(|(i, p)| at(i).is_some_and(|q| p.rect().contains(q))) {
        return None;
    }
    let zoom = tab.zoom.max(1e-6);
    if let (Some((f, r)), Some(sp)) = (tab.sel_box(), tab.sel_page()) {
        let reach = 30.0 / zoom;
        if let Some(q) = at(sp).filter(|q| f.transform_rect_bbox(r).inflate(reach, reach).contains(*q)) {
            return Some((sp, q));
        }
    }
    (0..pages.len()).rev().find_map(|i| {
        let q = at(i)?;
        crate::tools::hit_test(&pages[i], q, 4.0 / zoom, true).map(|_| (i, q))
    })
}

/// A marquee drawn on the pasteboard over another Lienzo's objects (left outside it): that
/// Lienzo and its objects under the marquee. `r` is in Lienzo `page`'s units. None when no other
/// Lienzo has anything there.
pub fn marquee_elsewhere(tab: &DocTab, page: usize, r: Rect) -> Option<(usize, Vec<u64>)> {
    let origins = tab.origins();
    let o = *origins.get(page)?;
    let pages = tab.pages();
    (0..pages.len()).filter(|j| *j != page).find_map(|j| {
        let oj = origins.get(j)?;
        let rj = r + Vec2::new(o.x - oj.x, o.y - oj.y);
        let mut found = vec![];
        for layer in pages[j].layers.iter().filter(|l| l.visible && !l.locked) {
            let items: Vec<&Node> = if layer.is_group() { layer.children.iter().collect() } else { vec![layer] };
            for c in items.into_iter().filter(|c| c.visible && !c.locked) {
                if c.page_bounds().is_some_and(|b| rj.intersect(b).area() > 0.0) {
                    found.push(c.id);
                }
            }
        }
        (!found.is_empty()).then_some((j, found))
    })
}

thread_local! {
    /// How far each Lienzo's objects reach (its units), for one document at one version.
    static REACH: RefCell<(usize, u64, Vec<Option<Option<Rect>>>)> = const { RefCell::new((0, u64::MAX, vec![])) };
}

/// Whether Lienzo `i`'s objects reach into `part` of the view `view` (screen points): a Lienzo
/// out of view still draws what it left on the pasteboard there. Worked out again when the
/// document changes, but not while something is dragged (the Lienzo of what is chosen draws then).
pub fn reaches(tab: &DocTab, view: egui::Rect, i: usize, part: egui::Rect, dragging: bool) -> bool {
    if dragging && tab.sel_page() == Some(i) {
        return true;
    }
    let key = tab as *const DocTab as usize;
    let n = tab.pages().len();
    let r = REACH.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != key || c.2.len() != n || (c.1 != tab.rev && !dragging) {
            *c = (key, tab.rev, vec![None; n]);
        }
        *c.2[i].get_or_insert_with(|| {
            let p = tab.pages().get(i)?;
            let mut out: Option<Rect> = None;
            for layer in p.layers.iter().filter(|l| l.visible) {
                let items: Vec<&Node> = if layer.is_group() { layer.children.iter().collect() } else { vec![layer] };
                for b in items.iter().filter(|c| c.visible).filter_map(|c| c.page_bounds()) {
                    out = Some(out.map_or(b, |o| o.union(b)));
                }
            }
            out
        })
    });
    r.is_some_and(|r| crate::canvas::page_rect_to_screen(tab, view, i, r).expand(48.0).intersects(part))
}

// ---------------------------------------------------------------------------------------------
// «Bloquear aspecto»

/// Where «Bloquear aspecto» is kept (the app's memory of the interface).
const LOCK_ID: &str = "sel-bloquear-aspecto";

/// The box fields `now` (X, Y, An, Al) after a change from `was`, kept in proportion when
/// `locked`: the side typed sets the other one.
pub fn keep_aspect(was: [f64; 4], mut now: [f64; 4], locked: bool) -> [f64; 4] {
    if !locked || was[2] <= 1e-9 || was[3] <= 1e-9 {
        return now;
    }
    let (dw, dh) = ((now[2] - was[2]).abs() > 1e-12, (now[3] - was[3]).abs() > 1e-12);
    if dw && !dh {
        now[3] = was[3] * now[2] / was[2];
    } else if dh && !dw {
        now[2] = was[2] * now[3] / was[3];
    }
    now
}

thread_local! {
    /// Where the padlock and the An field were last drawn (the window checks press them).
    pub(crate) static LOCK_AT: RefCell<Option<(egui::Rect, egui::Rect)>> = const { RefCell::new(None) };
}

/// «Bloquear aspecto»'s padlock (2026-12-26: much easier to see): a button `w` wide with a large
/// padlock, closed and white on the accent colour when on, open and outlined when off.
fn aspect_lock_button(ui: &mut egui::Ui, pal: &crate::theme::Pal, w: f32, locked: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 22.0), egui::Sense::click());
    // No box round it: the panel's own colour behind it, and the padlock itself in the accent
    // (the blue of the modes' buttons) while it's closed (asked for on 2026-12-27).
    let pressed = resp.is_pointer_button_down_on();
    let colour = if locked {
        if pressed {
            pal.accent.gamma_multiply(0.75)
        } else {
            pal.accent
        }
    } else if pressed || resp.hovered() {
        pal.ink
    } else {
        pal.muted
    };
    let icon = egui::Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0));
    crate::icons::paint(ui, if locked { "lock-solid" } else { "lock-open-solid" }, icon, colour);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, locked, "Bloquear aspecto"));
    resp
}

impl App {
    /// Whether «Bloquear aspecto» is on.
    pub(crate) fn aspect_locked(ctx: &egui::Context) -> bool {
        ctx.data_mut(|d| *d.get_persisted_mut_or_default::<bool>(egui::Id::unique(LOCK_ID)))
    }

    /// «Bloquear aspecto» on or off.
    pub(crate) fn set_aspect_lock(ctx: &egui::Context, on: bool) {
        ctx.data_mut(|d| d.insert_persisted(egui::Id::unique(LOCK_ID), on));
    }

    /// X, Y, An and Al of the selection (`was`) in «Posición y tamaño», with the padlock of
    /// «Bloquear aspecto» between An and Al (open: free; closed: a new width or height keeps the
    /// proportion). The new fields when one changed.
    pub(crate) fn box_grid(&mut self, ui: &mut egui::Ui, was: [f64; 4]) -> Option<[f64; 4]> {
        let pal = self.pal;
        let u = format!(" {}", self.tab()?.doc.unit.short());
        let ctx = ui.ctx().clone();
        let mut locked = App::aspect_locked(&ctx);
        let mut v = was;
        let mut changed = false;
        // The four fields share the card's width (the labels in narrow columns), so the card never
        // grows past the sidebar; the padlock has a column of its own, centred between «An» and
        // «Al» (asked for on 2026-12-26: much easier to see).
        let kw = 26.0;
        let gap = if ui.available_width() < 210.0 { 4.0 } else { 6.0 };
        let text_w = |ui: &egui::Ui, s: &[&str]| s.iter().map(|s| crate::theme::text_w(ui, s, 13.0)).fold(0.0f32, f32::max).ceil() + 1.0;
        let lw = text_w(ui, &["X", "An"]);
        let lw2 = text_w(ui, &["Y", "Al"]);
        let fw = ((ui.available_width() - lw - kw - lw2 - 4.0 * gap) / 2.0).max(50.0);
        let mut at = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        egui::Grid::new("xf").num_columns(5).spacing([gap, 6.0]).min_col_width(0.0).show(ui, |ui| {
            for row in 0..2usize {
                let (a, b) = if row == 0 { ("X", "Y") } else { ("An", "Al") };
                ui.add_sized([lw, 22.0], egui::Label::new(a));
                // Each field exactly as wide as its share (a long value in smaller type).
                let r = crate::theme::fit_num(ui, fw, |ui| ui.add(crate::units::Num::new(&mut v[row * 2]).speed(0.5).max_decimals(2).suffix(u.clone())));
                changed |= r.changed();
                if row == 1 {
                    at.1 = r.rect;
                    let tip = if locked { "Aspecto bloqueado\nEl ancho y el alto cambian juntos" } else { "Bloquear aspecto\nCerrado, el ancho y el alto cambian juntos" };
                    let k = {
                        use crate::theme::Tip as _;
                        aspect_lock_button(ui, &pal, kw, locked).tip(tip)
                    };
                    at.0 = k.rect;
                    if k.clicked() {
                        locked = !locked;
                        App::set_aspect_lock(&ctx, locked);
                    }
                } else {
                    ui.allocate_exact_size(egui::vec2(kw, 22.0), egui::Sense::hover());
                }
                ui.add_sized([lw2, 22.0], egui::Label::new(b));
                changed |= crate::theme::fit_num(ui, fw, |ui| ui.add(crate::units::Num::new(&mut v[row * 2 + 1]).speed(0.5).max_decimals(2).suffix(u.clone()))).changed();
                ui.end_row();
            }
        });
        LOCK_AT.with(|l| *l.borrow_mut() = Some(at));
        changed.then(|| keep_aspect(was, v, locked))
    }
}

// ---------------------------------------------------------------------------------------------
// Distribuir

/// What «Distribuir» spreads evenly: the left, right, top or bottom edges, or the space between
/// the objects (across or down).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    Left,
    Right,
    Top,
    Bottom,
    SpaceH,
    SpaceV,
}

/// The moves that spread `items` (their boxes on the page) as `how` says, in their order along
/// the way they spread: between the first and the last (which stay), or over `lienzo` (the first
/// at its start, the last at its end). Fewer than three objects (two over a Lienzo) don't move.
pub fn spread_moves(items: &[(u64, Rect)], how: Spread, lienzo: Option<Rect>) -> Vec<(u64, Vec2)> {
    if items.len() < if lienzo.is_some() { 2 } else { 3 } {
        return vec![];
    }
    let across = matches!(how, Spread::Left | Spread::Right | Spread::SpaceH);
    let lo = |r: &Rect| if across { r.x0 } else { r.y0 };
    let hi = |r: &Rect| if across { r.x1 } else { r.y1 };
    let size = |r: &Rect| hi(r) - lo(r);
    let key = |r: &Rect| match how {
        Spread::Left | Spread::Top => lo(r),
        Spread::Right | Spread::Bottom => hi(r),
        _ => (lo(r) + hi(r)) / 2.0,
    };
    let mut v: Vec<(u64, Rect)> = items.to_vec();
    v.sort_by(|a, b| key(&a.1).total_cmp(&key(&b.1)));
    let n = v.len();
    let (first, last) = (v[0].1, v[n - 1].1);
    let (start, end) = match lienzo {
        Some(l) => (lo(&l), hi(&l)),
        None => (lo(&first), hi(&last)),
    };
    let step = |a: f64, z: f64, k: usize| a + (z - a) * k as f64 / (n - 1) as f64;
    let mv = |r: &Rect, to: f64| if across { Vec2::new(to - r.x0, 0.0) } else { Vec2::new(0.0, to - r.y0) };
    let mut out = vec![];
    match how {
        Spread::SpaceH | Spread::SpaceV => {
            let gap = (end - start - v.iter().map(|(_, r)| size(r)).sum::<f64>()) / (n - 1) as f64;
            let mut at = start;
            for (id, r) in &v {
                out.push((*id, mv(r, at)));
                at += size(r) + gap;
            }
        }
        Spread::Left | Spread::Top => {
            let (a, z) = (start, end - size(&last));
            for (k, (id, r)) in v.iter().enumerate() {
                out.push((*id, mv(r, step(a, z, k))));
            }
        }
        Spread::Right | Spread::Bottom => {
            let (a, z) = (start + size(&first), end);
            for (k, (id, r)) in v.iter().enumerate() {
                out.push((*id, mv(r, step(a, z, k) - size(r))));
            }
        }
    }
    out
}

thread_local! {
    /// Where each Distribuir button was last drawn (the window checks press them).
    pub(crate) static SPREAD_AT: RefCell<Vec<(Spread, egui::Rect)>> = const { RefCell::new(vec![]) };
}

/// The rows of «Distribuir» in «Alinear y distribuir», as the alignment buttons look: across
/// (left edges, centres, right edges, space) and down (top edges, centres, bottom edges, space).
/// The centres are the distributions they always were (`centres`); the others are returned.
pub fn spread_rows(ui: &mut egui::Ui, pal: &crate::theme::Pal, centres: &mut Option<crate::menus::AlignTo>) -> Option<Spread> {
    use crate::menus::AlignTo;
    use crate::theme::icon_button;
    let mut out = None;
    let mut at = vec![];
    let rows: [[(&str, &str, Result<Spread, AlignTo>); 4]; 2] = [
        [
            ("align-horizontal-distribute-start", "Distribuir a la izquierda horizontalmente\nLos bordes izquierdos a la misma distancia", Ok(Spread::Left)),
            ("align-horizontal-distribute-center", "Distribuir horizontalmente\nLos centros a la misma distancia", Err(AlignTo::DistH)),
            ("align-horizontal-distribute-end", "Distribuir a la derecha horizontalmente\nLos bordes derechos a la misma distancia", Ok(Spread::Right)),
            ("align-horizontal-space-between", "Distribuir espacio horizontalmente\nEl mismo espacio entre los objetos", Ok(Spread::SpaceH)),
        ],
        [
            ("align-vertical-distribute-start", "Distribuir arriba verticalmente\nLos bordes de arriba a la misma distancia", Ok(Spread::Top)),
            ("align-vertical-distribute-center", "Distribuir verticalmente\nLos centros a la misma distancia", Err(AlignTo::DistV)),
            ("align-vertical-distribute-end", "Distribuir abajo verticalmente\nLos bordes de abajo a la misma distancia", Ok(Spread::Bottom)),
            ("align-vertical-space-between", "Distribuir espacio verticalmente\nEl mismo espacio entre los objetos", Ok(Spread::SpaceV)),
        ],
    ];
    for (k, row) in rows.iter().enumerate() {
        ui.horizontal(|ui| {
            for (icon, tip, what) in row {
                let r = icon_button(ui, pal, icon, 28.0, false, tip);
                if let Ok(s) = what {
                    at.push((*s, r.rect));
                }
                if r.clicked() {
                    match what {
                        Ok(s) => out = Some(*s),
                        Err(a) => *centres = Some(*a),
                    }
                }
            }
            if k == 0 {
                ui.label(egui::RichText::new("Distribuir").size(11.0).color(pal.muted));
            }
        });
    }
    SPREAD_AT.with(|s| *s.borrow_mut() = at);
    out
}

impl App {
    /// «Distribuir» by edges or by equal space (Alinear y distribuir): over the Lienzo with «Con
    /// relación a: Lienzo», else between the first and the last object. One step to undo.
    pub(crate) fn spread_objects(&mut self, how: Spread) {
        let Some(tab) = self.tab() else { return };
        let items: Vec<(u64, Rect)> = tab.selected().iter().filter_map(|n| n.page_bounds().map(|b| (n.id, b))).collect();
        let lienzo = if self.settings.align_to == 0 { tab.sel_page().and_then(|p| tab.pages().get(p)).map(|p| p.rect()) } else { None };
        let moves = spread_moves(&items, how, lienzo);
        if moves.iter().all(|(_, d)| d.hypot() < 1e-9) {
            return;
        }
        self.edit("Distribuir", |t| {
            for (id, d) in &moves {
                if let Some(n) = t.doc.get_mut(*id) {
                    n.transform_by(Affine::translate(*d));
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------------------------
// Artistic text and guides

/// The artistic texts with their box round their letters in `n` (itself, or inside its groups).
fn texts_in<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    match &n.kind {
        Kind::Text(t) if inked(n, t) => out.push(n),
        Kind::Group => n.children.iter().filter(|c| c.visible).for_each(|c| texts_in(c, out)),
        _ => {}
    }
}

/// The page's straight guides (its master's too) that run down (`vertical`) or across.
fn guide_lines(tab: &DocTab, page: usize, vertical: bool) -> Vec<f64> {
    let Some(p) = tab.pages().get(page) else { return vec![] };
    let master = if tab.masters_view { None } else { p.master.and_then(|m| tab.doc.masters.get(m)) };
    p.guides.iter().chain(master.map(|m| m.guides.iter()).into_iter().flatten()).filter(|g| !g.inclined() && g.vertical == vertical).map(|g| g.pos).collect()
}

/// Where the lines of artistic text `n` sit on the page (their baselines' heights); none when it
/// is turned or slanted.
pub fn baselines(tab: &DocTab, n: &Node) -> Vec<f64> {
    let Kind::Text(t) = &n.kind else { return vec![] };
    let a = t.xf.a();
    if !inked(n, t) || !upright(a) {
        return vec![];
    }
    let Some(fl) = tab.layouts.get(&t.story).and_then(|l| l.frame(n.id)) else { return vec![] };
    fl.lines.iter().map(|l| (a * Point::new(0.0, l.baseline)).y).collect()
}

/// Artistic text moved by `d` (the objects as they were, `orig`, their box `bounds`), snapped by
/// the other snapping to (`snapped`): its baselines snap onto the guides across when nearer than
/// what its box went to, shown as «Línea base · Guía»; its box's edges or middle on a guide are
/// named «Borde · Guía» or «Centro · Guía».
pub fn text_onto_guides(tab: &DocTab, page: usize, orig: &[(u64, Node)], bounds: Rect, d: Vec2, snapped: (Vec2, SnapHit), tol: f64) -> (Vec2, SnapHit) {
    let (mut out, mut hit) = snapped;
    let mut texts = vec![];
    for (_, n) in orig {
        texts_in(n, &mut texts);
    }
    let distance = hit.kind == Some(SnapKind::Distance) || hit.kind2 == Some(SnapKind::Distance);
    // (A corner or the middle that landed on a point stays there.)
    if texts.is_empty() || (hit.node.is_some() && hit.lines.is_empty() && !distance) {
        return (out, hit);
    }
    let across = guide_lines(tab, page, false);
    let mut best: Option<(f64, f64)> = None;
    for b in texts.iter().flat_map(|n| baselines(tab, n)) {
        for g in &across {
            let c = g - (b + d.y);
            if c.abs() <= tol && best.is_none_or(|x| c.abs() < x.0.abs()) {
                best = Some((c, *g));
            }
        }
    }
    let y_line = hit.lines.iter().any(|l| !l.0);
    // Nearer than what the box went to, or where it went but for a hair (round letters reach a
    // little under the baseline): the baseline is the one meant.
    let other = out.y - d.y;
    if let Some((c, g)) = best.filter(|(c, _)| !y_line || c.abs() < other.abs() - 1e-9 || (c - other).abs() <= tol / 2.0) {
        out.y = d.y + c;
        hit.lines.retain(|l| l.0);
        hit.lines.push((false, g));
        hit.node = None;
        hit.kind = Some(SnapKind::Baseline);
        hit.kind2 = Some(SnapKind::Guide);
        return (out, hit);
    }
    // The box's edges (or its middle) on a guide, named.
    let m = bounds + out;
    let down = guide_lines(tab, page, true);
    for &(vertical, c) in &hit.lines {
        if !(if vertical { &down } else { &across }).iter().any(|g| (g - c).abs() < 1e-9) {
            continue;
        }
        let (lo, hi) = if vertical { (m.x0, m.x1) } else { (m.y0, m.y1) };
        hit.kind = Some(if (c - lo).abs() < 1e-6 || (c - hi).abs() < 1e-6 { SnapKind::Edge } else { SnapKind::Center });
        hit.kind2 = Some(SnapKind::Guide);
        break;
    }
    (out, hit)
}

/// A guide dragged down (`vertical`) or across to `raw` (page units), where the other snapping
/// put it (`pos`): onto artistic text's box edges and baselines when they are as near or nearer
/// (within `tol`), with what it landed on to show.
pub fn guide_onto_text(tab: &DocTab, page: usize, vertical: bool, raw: f64, pos: f64, tol: f64) -> (f64, Option<SnapHit>) {
    let Some(p) = tab.pages().get(page) else { return (pos, None) };
    let mut texts = vec![];
    for layer in p.layers.iter().filter(|l| l.visible) {
        if layer.is_group() {
            layer.children.iter().filter(|c| c.visible).for_each(|c| texts_in(c, &mut texts));
        } else {
            texts_in(layer, &mut texts);
        }
    }
    let mut cands: Vec<(f64, SnapKind)> = vec![];
    for n in texts {
        if let Some(b) = n.page_bounds() {
            let (lo, hi) = if vertical { (b.x0, b.x1) } else { (b.y0, b.y1) };
            cands.extend([(lo, SnapKind::Edge), (hi, SnapKind::Edge)]);
        }
        if !vertical {
            cands.extend(baselines(tab, n).into_iter().map(|y| (y, SnapKind::Baseline)));
        }
    }
    let off = |c: f64| (c - raw).abs();
    cands.retain(|(c, _)| off(*c) <= tol);
    let nearest = |v: &[(f64, SnapKind)]| v.iter().copied().min_by(|a, b| off(a.0).total_cmp(&off(b.0)));
    // A baseline where the nearest is but for a hair (round letters reach a little under it):
    // the baseline is the one meant.
    let best = nearest(&cands).map(|n| {
        let bases: Vec<(f64, SnapKind)> = cands.iter().copied().filter(|(c, k)| *k == SnapKind::Baseline && (c - n.0).abs() <= tol / 2.0).collect();
        nearest(&bases).unwrap_or(n)
    });
    let other = (pos - raw).abs() > 1e-12;
    match best {
        Some((c, k)) if !other || off(c) <= (pos - raw).abs() + 1e-9 || (k == SnapKind::Baseline && (pos - c).abs() <= tol / 2.0) => (c, Some(SnapHit { at: Point::ZERO, lines: vec![(vertical, c)], node: None, kind: Some(k), kind2: None })),
        _ => (pos, None),
    }
}

thread_local! {
    /// What a guide dragged out of a ruler landed on (its Lienzo), while it is dragged.
    static RULER: RefCell<Option<(usize, SnapHit)>> = const { RefCell::new(None) };
}

/// A guide dragged out of a ruler (src/canvas.rs) to `raw` (page units), put at `pos` by the other
/// snapping: `guide_onto_text`, and what it landed on kept to show (`ruler_snap`).
pub fn ruler_guide(tab: &DocTab, page: usize, vertical: bool, raw: Point, pos: f64, tol: f64) -> f64 {
    let (p, hit) = guide_onto_text(tab, page, vertical, if vertical { raw.x } else { raw.y }, pos, tol);
    RULER.with(|r| {
        *r.borrow_mut() = hit.map(|mut h| {
            h.at = if vertical { Point::new(p, raw.y) } else { Point::new(raw.x, p) };
            (page, h)
        })
    });
    p
}

/// What a guide dragged out of a ruler landed on, to show while it is dragged (`dragging`).
pub fn ruler_snap(dragging: bool) -> Option<(usize, SnapHit)> {
    RULER.with(|r| {
        if !dragging {
            *r.borrow_mut() = None;
        }
        r.borrow().clone()
    })
}
