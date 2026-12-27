//! The Pen's node types and its close cue, and two node operations of «Selección de nodos».
//! - While a node is dragged out with the Pen, the key held gives its type: ⇧ simétrico, ⌥
//!   cúspide (its handles apart), ⌘ or no key suavizado. A click without a drag is a corner.
//! - On the first node of the path being drawn, that node grows in the accent colour, the
//!   closing stretch shows as it will be and a small ring sits by the pointer: a click there
//!   closes the path, a drag also shapes that node's handles.
//! - «Unir nodos» joins two end nodes of open parts (of one path or of two) in one node, which
//!   keeps the incoming handle of one and the outgoing handle of the other: the curves or lines
//!   that met at each keep their shapes.
//! - A node deleted from a curve leaves one stretch fitted to the two that met there (least
//!   squares on points along them, keeping the ends and the directions at them).
//! - A double click on a stretch adds a node there: the curve is cut in two exactly (a straight
//!   stretch gets a corner node).
//! - «Unir» with one end node chosen that has another part's end lying on it joins those two;
//!   «Cerrar» with two ends of two parts chosen joins them with a straight stretch.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use kurbo::{Affine, CubicBez, ParamCurve, ParamCurveDeriv, ParamCurveNearest, Point};

/// A chosen node: (object, part, node).
pub type NodeKey = (u64, usize, usize);

/// The type a node dragged out with the Pen takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PenType {
    Cusp,
    Smooth,
    Symmetric,
}

/// The node type from the keys held while the Pen drags: ⌥ cúspide, ⌘ suavizado, ⇧ simétrico,
/// no key suavizado. They do nothing else during that drag (no angle steps, no snapping change).
pub fn pen_type(mods: egui::Modifiers) -> PenType {
    if mods.alt {
        PenType::Cusp
    } else if mods.command {
        PenType::Smooth
    } else if mods.shift {
        PenType::Symmetric
    } else {
        PenType::Smooth
    }
}

/// The node being dragged out with the Pen, the pointer at `h` (in the path's coordinates): its
/// outgoing handle follows the pointer and the incoming one mirrors it (suavizado, simétrico) or
/// stays where it was (cúspide: the handles apart, so ⌥ pressed during the drag breaks them).
/// `back`: the pointer is back on the node, which is a corner again.
pub fn pen_drag(nd: &mut PNode, h: [f64; 2], ty: PenType, back: bool) {
    nd.connector = false;
    if back {
        nd.cin = nd.p;
        nd.cout = nd.p;
        nd.smooth = false;
        nd.sym = false;
        return;
    }
    nd.cout = h;
    if ty == PenType::Cusp {
        nd.smooth = false;
        nd.sym = false;
    } else {
        nd.cin = [2.0 * nd.p[0] - h[0], 2.0 * nd.p[1] - h[1]];
        nd.smooth = true;
        nd.sym = ty == PenType::Symmetric;
    }
}

/// The first node while a drag on it closes the path (`orig`: as it was): the pointer `h` pulls
/// the handle the path leaves by and the closing stretch comes in along the opposite one;
/// cúspide changes only that one (the first stretch stays as it was) and suavizado keeps the
/// length of the first stretch's handle. Back on the node, it is as it was.
pub fn pen_close_drag(nd: &mut PNode, orig: &PNode, h: [f64; 2], ty: PenType, back: bool) {
    *nd = *orig;
    if back {
        return;
    }
    let p = orig.p;
    let d = [h[0] - p[0], h[1] - p[1]];
    let dl = d[0].hypot(d[1]);
    nd.cin = [p[0] - d[0], p[1] - d[1]];
    nd.connector = false;
    match ty {
        PenType::Cusp => {
            nd.smooth = false;
            nd.sym = false;
        }
        PenType::Symmetric => {
            nd.cout = h;
            nd.smooth = true;
            nd.sym = true;
        }
        PenType::Smooth => {
            let l = (orig.cout[0] - p[0]).hypot(orig.cout[1] - p[1]);
            nd.cout = if l > 1e-9 && dl > 1e-12 { [p[0] + d[0] / dl * l, p[1] + d[1] / dl * l] } else { h };
            nd.smooth = true;
            nd.sym = false;
        }
    }
}

/// How near the first node (screen points) the Pen closes the path.
pub const CLOSE_R: f32 = 8.0;

/// The path being drawn and its first node on the screen (and whether that node is smooth), when
/// the pointer at `pos` is on that node and a click there closes the path (it has two nodes or
/// more).
pub(crate) fn pen_close_target(tab: &DocTab, rect: Rect, pos: Pos2) -> Option<(u64, Pos2, bool)> {
    let id = tab.pen?;
    let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }), .. }) = tab.doc.get(id) else { return None };
    let sub = p.subs.last().filter(|s| !s.closed && s.nodes.len() >= 2)?;
    let first = sub.nodes[0];
    let at = crate::canvas::page_to_screen(tab, rect, tab.page_of(id)?, xf.a() * Point::new(first.p[0], first.p[1]));
    (at.distance(pos) <= CLOSE_R).then_some((id, at, first.smooth))
}

/// The close cue: the first node bigger, in the accent colour (round or square as its type),
/// and a small ring by the pointer, the closing mark.
pub(crate) fn paint_close_cue(painter: &egui::Painter, node: Pos2, smooth: bool, pointer: Pos2, accent: Color32) {
    let edge = Stroke::new(1.5, Color32::WHITE);
    if smooth {
        painter.circle_filled(node, 6.5, accent);
        painter.circle_stroke(node, 6.5, edge);
    } else {
        let r = Rect::from_center_size(node, Vec2::splat(12.0));
        painter.rect_filled(r, 1.0, accent);
        painter.rect_stroke(r, 1.0, edge, egui::StrokeKind::Inside);
    }
    let c = pointer + Vec2::new(10.0, 10.0);
    painter.circle_stroke(c, 3.8, Stroke::new(3.2, Color32::WHITE));
    painter.circle_stroke(c, 3.8, Stroke::new(1.4, Color32::from_gray(25)));
}

/// Whether node `i` of part `s` is an end of an open part.
pub fn is_end(path: &VPath, s: usize, i: usize) -> bool {
    path.subs.get(s).is_some_and(|sp| !sp.closed && i < sp.nodes.len() && (i == 0 || i + 1 == sp.nodes.len()))
}

/// A part run the other way round (its nodes as they are, each one's handles swapped).
pub(crate) fn reverse(sub: &mut SubPath) {
    sub.nodes.reverse();
    for nd in &mut sub.nodes {
        std::mem::swap(&mut nd.cin, &mut nd.cout);
    }
}

fn mid(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// Handle `h` of a node at `from` moved with it to `to`.
fn shifted(h: [f64; 2], from: [f64; 2], to: [f64; 2]) -> [f64; 2] {
    [h[0] + to[0] - from[0], h[1] + to[1] - from[1]]
}

/// A joined node's type from its handles: suavizado when they are in line, simétrico when they
/// are as long too, cúspide otherwise (so editing it later doesn't bend the curves).
fn type_from_handles(nd: &mut PNode) {
    let a = (nd.cin[0] - nd.p[0], nd.cin[1] - nd.p[1]);
    let b = (nd.cout[0] - nd.p[0], nd.cout[1] - nd.p[1]);
    let (la, lb) = (a.0.hypot(a.1), b.0.hypot(b.1));
    let in_line = la > 1e-9 && lb > 1e-9 && (a.0 * b.1 - a.1 * b.0).abs() <= 1e-3 * la * lb && a.0 * b.0 + a.1 * b.1 < 0.0;
    nd.smooth = in_line;
    nd.sym = in_line && (la - lb).abs() <= 1e-3 * la.max(lb);
    nd.connector = false;
}

/// Joins two end nodes of open parts of `path` ((part, node) each) in one node, halfway between
/// them (where they are when they lie on each other). The node keeps the incoming handle of one
/// and the outgoing handle of the other, so the stretches that met at each keep their shapes; the
/// first part keeps its direction. The two ends of one part close it. Returns the joined node.
pub fn join_ends(path: &mut VPath, a: (usize, usize), b: (usize, usize)) -> Option<(usize, usize)> {
    if a == b || !is_end(path, a.0, a.1) || !is_end(path, b.0, b.1) {
        return None;
    }
    if a.0 == b.0 {
        // The two ends of one part: it closes.
        let sub = &mut path.subs[a.0];
        let last = sub.nodes.pop()?;
        let first = sub.nodes[0];
        let m = mid(first.p, last.p);
        let nd = &mut sub.nodes[0];
        nd.p = m;
        nd.cout = shifted(first.cout, first.p, m);
        nd.cin = shifted(last.cin, last.p, m);
        type_from_handles(nd);
        sub.closed = true;
        return Some((a.0, 0));
    }
    // `x` ends at the join and `y` starts there.
    let (mut x, mut y, _) = ends_in_order(path, a, b);
    let xl = x.nodes.pop()?;
    let yf = *y.nodes.first()?;
    let m = mid(xl.p, yf.p);
    let nd = &mut y.nodes[0];
    nd.p = m;
    nd.cin = shifted(xl.cin, xl.p, m);
    nd.cout = shifted(yf.cout, yf.p, m);
    type_from_handles(nd);
    let at = x.nodes.len();
    x.nodes.extend(y.nodes);
    path.subs[a.0] = x;
    path.subs.remove(b.0);
    Some((if b.0 < a.0 { a.0 - 1 } else { a.0 }, at))
}

/// The two parts ending at `a` and `b` ((part, node), ends of open parts of `path`), as one
/// part that runs out of `a`'s and into `b`'s (or the other way round, so `a`'s part keeps its
/// direction): (the part ending at the join, the part starting there, whether `a` is the first
/// of the two nodes that meet).
fn ends_in_order(path: &VPath, a: (usize, usize), b: (usize, usize)) -> (SubPath, SubPath, bool) {
    let (pa, mut pb) = (path.subs[a.0].clone(), path.subs[b.0].clone());
    let (b_first, b_last) = (b.1 == 0, b.1 + 1 == pb.nodes.len());
    if a.1 + 1 == pa.nodes.len() {
        if !b_first {
            reverse(&mut pb);
        }
        (pa, pb, true)
    } else {
        if !b_last {
            reverse(&mut pb);
        }
        (pb, pa, false)
    }
}

/// Joins two end nodes of open parts of `path` ((part, node) each) with a straight stretch: the
/// two parts become one (the first one keeps its direction), or, the two ends of one part, it
/// closes. The nodes stay where they are and the stretches that met each keep their shapes; a
/// node whose outer handle (there was no stretch on that side) goes is a corner. Returns where
/// `a` and `b` are now.
pub fn connect_ends(path: &mut VPath, a: (usize, usize), b: (usize, usize)) -> Option<((usize, usize), (usize, usize))> {
    if a == b || !is_end(path, a.0, a.1) || !is_end(path, b.0, b.1) {
        return None;
    }
    // The handle on the side of the new straight stretch goes.
    let straight = |nd: &mut PNode, out: bool| {
        let h = if out { &mut nd.cout } else { &mut nd.cin };
        if *h != nd.p {
            *h = nd.p;
            nd.smooth = false;
            nd.sym = false;
            nd.connector = false;
        }
    };
    if a.0 == b.0 {
        let sub = &mut path.subs[a.0];
        let last = sub.nodes.len() - 1;
        straight(&mut sub.nodes[last], true);
        straight(&mut sub.nodes[0], false);
        sub.closed = true;
        return Some((a, b));
    }
    let (mut x, mut y, a_first) = ends_in_order(path, a, b);
    let at = x.nodes.len();
    if let Some(l) = x.nodes.last_mut() {
        straight(l, true);
    }
    straight(y.nodes.first_mut()?, false);
    x.nodes.extend(y.nodes);
    path.subs[a.0] = x;
    path.subs.remove(b.0);
    let s = if b.0 < a.0 { a.0 - 1 } else { a.0 };
    Some(if a_first { ((s, at - 1), (s, at)) } else { ((s, at), (s, at - 1)) })
}

/// Cuts the stretch from node `k` of part `s` of `p` at `t` along it (0 to 1) with a new node
/// there; the path keeps its shape exactly. A straight stretch gets a corner node; on a curve
/// the new node is smooth, its handles and its neighbours' cut the curve in two (a symmetric
/// neighbour whose handles now differ in length becomes smooth). Returns the new node's place.
pub fn split_at(p: &mut VPath, s: usize, k: usize, t: f64) -> Option<usize> {
    let sub = p.subs.get_mut(s)?;
    let n = sub.nodes.len();
    if n < 2 || k >= n || (!sub.closed && k + 1 >= n) {
        return None;
    }
    let t = t.clamp(1e-4, 1.0 - 1e-4);
    let j = (k + 1) % n;
    let (a, b) = (sub.nodes[k], sub.nodes[j]);
    let q = |v: [f64; 2]| Point::new(v[0], v[1]);
    let nd = if a.cout == a.p && b.cin == b.p {
        let m = q(a.p).lerp(q(b.p), t);
        PNode::corner(m.x, m.y)
    } else {
        let c = CubicBez::new(q(a.p), q(a.cout), q(b.cin), q(b.p));
        let (l, r) = (c.subsegment(0.0..t), c.subsegment(t..1.0));
        sub.nodes[k].cout = [l.p1.x, l.p1.y];
        sub.nodes[j].cin = [r.p2.x, r.p2.y];
        settle(&mut sub.nodes[k]);
        settle(&mut sub.nodes[j]);
        let m = c.eval(t);
        // Where the curve has a sharp point (a handle of no length there) it is a corner.
        let sharp = (l.p2 - m).hypot() < 1e-9 || (r.p1 - m).hypot() < 1e-9;
        PNode { p: [m.x, m.y], cin: [l.p2.x, l.p2.y], cout: [r.p1.x, r.p1.y], smooth: !sharp, sym: false, connector: false }
    };
    sub.nodes.insert(k + 1, nd);
    Some(k + 1)
}

/// The parts of a path placed by `from`, in the coordinates of one placed by `to`.
pub fn parts_into(p: &VPath, from: Affine, to: Affine) -> Vec<SubPath> {
    let m = to.inverse() * from;
    let mut subs = p.subs.clone();
    for s in &mut subs {
        for nd in &mut s.nodes {
            for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                let r = m * Point::new(q[0], q[1]);
                *q = [r.x, r.y];
            }
        }
    }
    subs
}

/// Deletes node `k` of `sub` when two or more stay. On a curve, the stretch that replaces the two
/// that met there follows them: it is fitted to points along them (least squares), keeping its
/// ends and the directions the old curve had there, so the handles of the nodes before and after
/// it stretch or shrink and turn only where they had no direction of their own. A symmetric
/// neighbour whose handles now differ in length becomes smooth. False when it can't go.
pub fn delete_node(sub: &mut SubPath, k: usize) -> bool {
    let n = sub.nodes.len();
    if n <= 2 || k >= n {
        return false;
    }
    if !sub.closed && (k == 0 || k + 1 == n) {
        sub.nodes.remove(k);
        return true;
    }
    let (i0, i2) = ((k + n - 1) % n, (k + 1) % n);
    let (a, m, b) = (sub.nodes[i0], sub.nodes[k], sub.nodes[i2]);
    let straight = a.cout == a.p && m.cin == m.p && m.cout == m.p && b.cin == b.p;
    if !straight {
        let q = |v: [f64; 2]| Point::new(v[0], v[1]);
        let s1 = CubicBez::new(q(a.p), q(a.cout), q(m.cin), q(m.p));
        let s2 = CubicBez::new(q(m.p), q(m.cout), q(b.cin), q(b.p));
        if let Some((c1, c2)) = refit(&a, &b, s1, s2) {
            sub.nodes[i0].cout = [c1.x, c1.y];
            sub.nodes[i2].cin = [c2.x, c2.y];
            settle(&mut sub.nodes[i0]);
            settle(&mut sub.nodes[i2]);
        }
    }
    sub.nodes.remove(k);
    true
}

/// A neighbour after the fit: a symmetric node whose handles differ in length now is smooth; a
/// connector whose hidden handle now shapes a curve is smooth too.
fn settle(nd: &mut PNode) {
    let lin = (nd.cin[0] - nd.p[0]).hypot(nd.cin[1] - nd.p[1]);
    let lout = (nd.cout[0] - nd.p[0]).hypot(nd.cout[1] - nd.p[1]);
    if nd.sym && (lin - lout).abs() > 1e-6 * lin.max(lout).max(1.0) {
        nd.sym = false;
    }
    if nd.connector && lin > 1e-9 && lout > 1e-9 {
        nd.connector = false;
    }
}

/// The direction a fitted stretch leaves a node by: its own handle; for a smooth node without
/// one, in line with its other handle; else the way the old curve went (`along`: its points from
/// the node on).
fn end_dir(own: kurbo::Vec2, other: kurbo::Vec2, smooth: bool, along: &[kurbo::Vec2], eps: f64) -> Option<kurbo::Vec2> {
    if own.hypot() > eps {
        Some(own.normalize())
    } else if smooth && other.hypot() > eps {
        Some((-other).normalize())
    } else {
        along.iter().find(|v| v.hypot() > eps).map(|v| v.normalize())
    }
}

/// Points along the old stretches for a fit.
const SAMPLES: usize = 32;

/// The handles (`a`'s outgoing, `b`'s incoming) of one cubic from `a` to `b` that follows `s1`
/// then `s2`: their directions kept, their lengths by least squares on points along the old
/// curve, the points' places on the new one refined a few times (Newton's method).
fn refit(a: &PNode, b: &PNode, s1: CubicBez, s2: CubicBez) -> Option<(Point, Point)> {
    let (p0, p3) = (s1.p0, s2.p3);
    let v = |x: [f64; 2], o: Point| kurbo::Vec2::new(x[0] - o.x, x[1] - o.y);
    let size = [s1.p1, s1.p2, s1.p3, s2.p1, s2.p2, s2.p3].iter().map(|q| (*q - p0).hypot()).fold(0.0, f64::max);
    let eps = 1e-9 * (1.0 + size);
    let t0 = end_dir(v(a.cout, p0), v(a.cin, p0), a.smooth, &[s1.p1 - p0, s1.p2 - p0, s1.p3 - p0, s2.p1 - p0, s2.p2 - p0, s2.p3 - p0], eps)?;
    let t3 = end_dir(v(b.cin, p3), v(b.cout, p3), b.smooth, &[s2.p2 - p3, s2.p1 - p3, s2.p0 - p3, s1.p2 - p3, s1.p1 - p3, s1.p0 - p3], eps)?;
    let mut pts = vec![];
    for (j, s) in [s1, s2].iter().enumerate() {
        for i in 0..=SAMPLES {
            if j == 1 && i == 0 {
                continue;
            }
            pts.push(s.eval(i as f64 / SAMPLES as f64));
        }
    }
    // Their places on the new curve, first by the distance along the old one.
    let mut u = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        u[i] = u[i - 1] + (pts[i] - pts[i - 1]).hypot();
    }
    let total = *u.last()?;
    if total < eps {
        return None;
    }
    for x in &mut u {
        *x /= total;
    }
    let mut best = None;
    for _ in 0..12 {
        let Some((al, be)) = lengths(&pts, &u, p0, p3, t0, t3) else { break };
        if !(al > 1e-6 * total && be > 1e-6 * total && al < 2.0 * total && be < 2.0 * total) {
            break;
        }
        best = Some((al, be));
        let c = CubicBez::new(p0, p0 + t0 * al, p3 + t3 * be, p3);
        reparameterize(&c, &pts, &mut u);
    }
    // When no fit holds (the curve turns back on itself), the usual third of the chord.
    let (al, be) = best.unwrap_or_else(|| {
        let l = ((p3 - p0).hypot() / 3.0).max(total / 6.0);
        (l, l)
    });
    Some((p0 + t0 * al, p3 + t3 * be))
}

/// The handle lengths along `t0` and `t3` of the cubic from `p0` to `p3` nearest (least squares)
/// to `pts` at the places `u`.
fn lengths(pts: &[Point], u: &[f64], p0: Point, p3: Point, t0: kurbo::Vec2, t3: kurbo::Vec2) -> Option<(f64, f64)> {
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (q, &t) in pts.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let (a0, a1) = (t0 * b1, t3 * b2);
        c00 += a0.dot(a0);
        c01 += a0.dot(a1);
        c11 += a1.dot(a1);
        let r = q.to_vec2() - p0.to_vec2() * (b0 + b1) - p3.to_vec2() * (b2 + b3);
        x0 += r.dot(a0);
        x1 += r.dot(a1);
    }
    let det = c00 * c11 - c01 * c01;
    if det.abs() <= 1e-12 * (c00 * c11) || det == 0.0 {
        return None;
    }
    let al = (x0 * c11 - x1 * c01) / det;
    let be = (c00 * x1 - c01 * x0) / det;
    (al.is_finite() && be.is_finite()).then_some((al, be))
}

/// One Newton step for each point's place on `c` (the nearest point of the curve).
fn reparameterize(c: &CubicBez, pts: &[Point], u: &mut [f64]) {
    let d1 = c.deriv();
    let d2 = d1.deriv();
    for (q, t) in pts.iter().zip(u.iter_mut()) {
        let diff = c.eval(*t) - *q;
        let v1 = d1.eval(*t).to_vec2();
        let v2 = d2.eval(*t).to_vec2();
        let den = v1.dot(v1) + diff.dot(v2);
        if den.abs() > 1e-12 {
            *t = (*t - diff.dot(v1) / den).clamp(0.0, 1.0);
        }
    }
}

/// The stretches of a path as cubics.
fn cubics(p: &VPath) -> Vec<CubicBez> {
    let q = |v: [f64; 2]| Point::new(v[0], v[1]);
    let mut out = vec![];
    for s in &p.subs {
        let n = s.nodes.len();
        let segs = if s.closed { n } else { n.saturating_sub(1) };
        for i in 0..segs {
            let (a, c) = (s.nodes[i], s.nodes[(i + 1) % n]);
            out.push(CubicBez::new(q(a.p), q(a.cout), q(c.cin), q(c.p)));
        }
    }
    out
}

/// The farthest the curves of `a` and `b` stray from each other: points along each, to the
/// nearest point of the other.
pub fn deviation(a: &VPath, b: &VPath) -> f64 {
    let far = |from: &[CubicBez], to: &[CubicBez]| {
        let mut worst = 0.0f64;
        for c in from {
            for i in 0..=64 {
                let q = c.eval(i as f64 / 64.0);
                let d = to.iter().map(|s| s.nearest(q, 1e-9).distance_sq).fold(f64::INFINITY, f64::min);
                worst = worst.max(d.sqrt());
            }
        }
        worst
    };
    let (ca, cb) = (cubics(a), cubics(b));
    far(&ca, &cb).max(far(&cb, &ca))
}

/// A row of buttons as wide as the room: all as wide when their names fit, else each as wide as
/// its name needs plus an equal share of what is left; names that don't fit at the usual size
/// get closer to the edges and smaller (not below 10 points). `items`: name, pop-up help and
/// whether it can act now (dimmed when not). Returns the one clicked.
pub(crate) fn button_row(ui: &mut egui::Ui, items: &[(&str, &str, bool)]) -> Option<usize> {
    const GAP: f32 = 4.0;
    const SIZE: f32 = 13.0;
    let n = items.len().max(1) as f32;
    let room = ui.available_width().floor() - 1.0;
    let names: Vec<f32> = items.iter().map(|(t, ..)| ui.painter().layout_no_wrap(t.to_string(), egui::FontId::proportional(SIZE), Color32::WHITE).size().x.ceil()).collect();
    let total: f32 = names.iter().sum();
    let widest = names.iter().copied().fold(0.0, f32::max);
    let fixed = |pad: f32| 2.0 * pad * n + GAP * (n - 1.0);
    let pad = if total + fixed(6.0) <= room { 6.0 } else { 3.0 };
    let even = widest * n + fixed(pad) <= room;
    let k = ((room - fixed(pad)) / total.max(1.0)).clamp(10.0 / SIZE, 1.0);
    let share = ((room - fixed(pad) - total * k) / n).max(0.0);
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().button_padding.x = pad;
        for (i, (name, tip, on)) in items.iter().enumerate() {
            let w = if even { (room - GAP * (n - 1.0)) / n } else { names[i] * k + 2.0 * pad + share };
            let b = egui::Button::new(egui::RichText::new(*name).size(SIZE * k)).min_size(Vec2::new(w.floor(), 22.0));
            if ui.add_enabled(*on, b).tip(*tip).clicked() {
                out = Some(i);
            }
        }
    });
    out
}

impl App {
    /// The nodes chosen in node editing, each once (the main one first).
    pub(crate) fn chosen_keys(&self) -> Vec<NodeKey> {
        let mut v: Vec<NodeKey> = vec![];
        for k in self.node_sel.iter().chain(self.node_more.iter()) {
            if !v.contains(k) {
                v.push(*k);
            }
        }
        v
    }

    /// The two end nodes «Unir nodos» joins: the two chosen, each an end of an open part of a
    /// chosen path (one path, or two on the same Lienzo); the main chosen node's first.
    pub(crate) fn join_pair(&self) -> Option<(NodeKey, NodeKey)> {
        let keys = self.chosen_keys();
        let [a, b] = keys.as_slice() else { return None };
        let tab = self.tab()?;
        let end = |k: &NodeKey| tab.sel.contains(&k.0) && matches!(tab.doc.get(k.0).map(|n| &n.kind), Some(Kind::Shape(ShapeData { geom: Geom::Path(p), .. })) if is_end(p, k.1, k.2));
        if !end(a) || !end(b) || (a.0 != b.0 && tab.page_of(a.0) != tab.page_of(b.0)) {
            return None;
        }
        Some((*a, *b))
    }

    /// The end node of a path being edited that lies on the one node chosen (an end of an open
    /// part too): the pair «Unir» joins when two nodes lie on each other and a click chose only
    /// the top one. The chosen node first.
    pub(crate) fn overlapping_end(&self) -> Option<(NodeKey, NodeKey)> {
        let keys = self.chosen_keys();
        let [a] = keys.as_slice() else { return None };
        overlapping_end_in(self.tab()?, *a).map(|b| (*a, b))
    }

    /// With ⇧, a press on chosen node `key` that has other nodes lying on it (of other parts or
    /// paths being edited): the first of those not chosen yet, so a ⇧ click there adds it.
    pub(crate) fn unchosen_beneath(&self, key: NodeKey) -> Option<NodeKey> {
        let chosen = self.chosen_keys();
        nodes_lying_on(self.tab()?, self.canvas_rect, key).into_iter().find(|k| !chosen.contains(k))
    }

    /// «Unir nodos» on the two end nodes chosen, of one path or of two (the second one's parts
    /// move into the first, which keeps its look, and the second goes); with one end node chosen,
    /// on it and the end lying on it. True when they were joined.
    pub(crate) fn join_chosen(&mut self) -> bool {
        let Some((a, b)) = self.join_pair().or_else(|| self.overlapping_end()) else { return false };
        let mut joined = None;
        self.edit("Unir nodos", |t| {
            let Some((mut pa, kb)) = pair_in_one(t, a, b) else { return };
            let Some(k) = join_ends(&mut pa, (a.1, a.2), kb) else { return };
            put_pair(t, a, b, pa);
            joined = Some(k);
        });
        self.node_sel = joined.map(|(s, i)| (a.0, s, i));
        self.node_more.clear();
        joined.is_some()
    }

    /// «Cerrar» on two end nodes chosen of two parts (of a compound path, or of two paths: the
    /// second one's parts move into the first): a straight stretch joins them; the two ends of
    /// one part close it. Both stay chosen. True when it was done.
    pub(crate) fn close_chosen(&mut self) -> bool {
        let Some((a, b)) = self.join_pair() else { return false };
        let mut done = None;
        self.edit("Cerrar", |t| {
            let Some((mut pa, kb)) = pair_in_one(t, a, b) else { return };
            let Some(k) = connect_ends(&mut pa, (a.1, a.2), kb) else { return };
            put_pair(t, a, b, pa);
            done = Some(k);
        });
        if let Some((ka, kb)) = done {
            self.node_sel = Some((a.0, ka.0, ka.1));
            self.node_more = vec![(a.0, kb.0, kb.1)];
        }
        done.is_some()
    }

    /// A double click with the Node tool on a stretch of a path being edited: a node there, the
    /// path's shape as it was, chosen alone. True when one was added.
    pub(crate) fn add_node_on_stretch(&mut self, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        let Some(tab) = self.tab() else { return false };
        let Some((id, s, k, t)) = segment_at(tab, rect, pos) else { return false };
        let Some(n) = tab.doc.get(id) else { return false };
        let Some((p, _)) = path_of(n) else { return false };
        let mut p = p.into_owned();
        let Some(at) = split_at(&mut p, s, k, t) else { return false };
        let m = with_path(n, p);
        self.edit("Añadir nodo", |t| crate::tools::replace_node(&mut t.doc, id, m));
        self.node_sel = Some((id, s, at));
        self.node_more.clear();
        self.node_box = None;
        true
    }
}

// ---------------------------------------------------------------------------------------------
// The Nodos buttons on several chosen nodes: Cúspide, Suavizado and Simétrico give each its type,
// Borrar nodo takes them all out, Añadir nodo, A línea and A curva act on the stretches between
// chosen neighbours (and on the one leaving a chosen node with no chosen neighbour, as with one
// node), Separar opens the path at each of them. «Unir» stays for two end nodes.

/// The stretches (by their first node) of `sub` a stretch button acts on, its chosen nodes being
/// `c`: each between two chosen neighbours and, from a chosen node with no chosen neighbour, the
/// one that leaves it. In order.
pub fn chosen_stretches(sub: &SubPath, c: &[usize]) -> Vec<usize> {
    let n = sub.nodes.len();
    let next = |k: usize| if k + 1 < n { Some(k + 1) } else if sub.closed && n > 1 { Some(0) } else { None };
    let prev = |k: usize| if k > 0 { Some(k - 1) } else if sub.closed && n > 1 { Some(n - 1) } else { None };
    let has = |k: Option<usize>| k.is_some_and(|k| c.contains(&k));
    let mut out: Vec<usize> = c.iter().copied().filter(|&k| k < n && (has(next(k)) || (!has(prev(k)) && next(k).is_some()))).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// A run of nodes cut at `cuts` (inside it, in order): each cut node ends one piece (no handle
/// out) and starts the next (no handle in).
fn split_run(nodes: &[PNode], cuts: &[usize]) -> Vec<SubPath> {
    let mut out = vec![];
    let mut from = 0;
    for &k in cuts {
        if k <= from || k + 1 >= nodes.len() {
            continue;
        }
        let mut piece = nodes[from..=k].to_vec();
        if let Some(l) = piece.last_mut() {
            l.cout = l.p;
        }
        if from > 0 {
            piece[0].cin = piece[0].p;
        }
        out.push(SubPath { nodes: piece, closed: false });
        from = k;
    }
    let mut last = nodes[from..].to_vec();
    if from > 0 {
        if let Some(f) = last.first_mut() {
            f.cin = f.p;
        }
    }
    out.push(SubPath { nodes: last, closed: false });
    out
}

/// A Nodos button on nodes `chosen` ((part, node)) of `p`, all at once. Returns the nodes chosen
/// after it: the same ones for the types and the stretches, the new ones for «Añadir nodo», the
/// nodes where the path was opened for «Separar», none for «Borrar nodo».
pub fn op_on_nodes(p: &mut VPath, chosen: &[(usize, usize)], op: crate::palettes::NodeOp) -> Vec<(usize, usize)> {
    use crate::palettes::{node_op, NodeOp};
    let mut parts: Vec<usize> = chosen.iter().map(|k| k.0).filter(|s| *s < p.subs.len()).collect();
    parts.sort_unstable();
    parts.dedup();
    let mut keep: Vec<(usize, usize)> = vec![];
    // From the last part back: a part opened in pieces leaves the ones before it where they are
    // (and those after it, already done, move along).
    for &s in parts.iter().rev() {
        let n = p.subs[s].nodes.len();
        let mut c: Vec<usize> = chosen.iter().filter(|k| k.0 == s && k.1 < n).map(|k| k.1).collect();
        c.sort_unstable();
        c.dedup();
        if c.is_empty() {
            continue;
        }
        match op {
            NodeOp::Cusp | NodeOp::Smooth | NodeOp::Symmetric => {
                for &k in &c {
                    node_op(p, s, Some(k), op);
                }
                keep.extend(c.iter().map(|&k| (s, k)));
            }
            NodeOp::ToLine | NodeOp::ToCurve => {
                let stretches = chosen_stretches(&p.subs[s], &c);
                for &k in &stretches {
                    node_op(p, s, Some(k), op);
                }
                // A node left between two straight stretches is a corner.
                let sub = &mut p.subs[s];
                for &k in &stretches {
                    for i in [k, (k + 1) % n] {
                        let nd = &mut sub.nodes[i];
                        if nd.cin == nd.p && nd.cout == nd.p {
                            nd.smooth = false;
                            nd.sym = false;
                            nd.connector = false;
                        }
                    }
                }
                keep.extend(c.iter().map(|&k| (s, k)));
            }
            NodeOp::Add => {
                let stretches = chosen_stretches(&p.subs[s], &c);
                for &k in stretches.iter().rev() {
                    node_op(p, s, Some(k), NodeOp::Add);
                }
                // Each new node after its stretch's first node, past those added before it.
                keep.extend(stretches.iter().enumerate().map(|(i, &k)| (s, k + 1 + i)));
            }
            NodeOp::Delete => {
                for &k in c.iter().rev() {
                    delete_node(&mut p.subs[s], k);
                }
            }
            NodeOp::Break => {
                let sub = p.subs[s].clone();
                let (pieces, starts): (Vec<SubPath>, Vec<usize>) = if sub.closed {
                    // The first chosen opens it (it starts and ends there); the others cut it.
                    let k0 = c[0];
                    let mut nodes = sub.nodes.clone();
                    nodes.rotate_left(k0);
                    let first = nodes[0];
                    nodes.push(PNode { cout: first.p, ..first });
                    nodes[0].cin = nodes[0].p;
                    let cuts: Vec<usize> = c[1..].iter().map(|k| (k + n - k0) % n).collect();
                    let pieces = split_run(&nodes, &cuts);
                    let starts = (0..pieces.len()).collect();
                    (pieces, starts)
                } else {
                    let cuts: Vec<usize> = c.iter().copied().filter(|&k| k > 0 && k + 1 < n).collect();
                    let pieces = split_run(&sub.nodes, &cuts);
                    let starts = (1..pieces.len()).collect();
                    (pieces, starts)
                };
                // (An open part's ends alone: nothing to open, they stay chosen.)
                if pieces.len() == 1 && !sub.closed {
                    keep.extend(c.iter().map(|&k| (s, k)));
                    continue;
                }
                let more = pieces.len().saturating_sub(1);
                for k in &mut keep {
                    if k.0 > s {
                        k.0 += more;
                    }
                }
                keep.extend(starts.into_iter().map(|i| (s + i, 0)));
                p.subs.splice(s..=s, pieces);
            }
            _ => {
                for &k in &c {
                    node_op(p, s, Some(k), op);
                }
            }
        }
    }
    keep.sort_unstable();
    keep
}

impl App {
    /// A Nodos button with two or more nodes chosen: the same change at every one of them, in
    /// each path being edited (src/palettes.rs). One step to undo. True when it was done.
    pub(crate) fn nodes_op(&mut self, op: crate::palettes::NodeOp) -> bool {
        use crate::palettes::NodeOp;
        let chosen = self.chosen_keys();
        if chosen.len() < 2 {
            return false;
        }
        let mut ids: Vec<u64> = chosen.iter().map(|k| k.0).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut keep: Vec<NodeKey> = vec![];
        self.edit("Editar nodos", |t| {
            for id in &ids {
                if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = t.doc.get_mut(*id) {
                    let mine: Vec<(usize, usize)> = chosen.iter().filter(|k| k.0 == *id).map(|k| (k.1, k.2)).collect();
                    keep.extend(op_on_nodes(p, &mine, op).into_iter().map(|(s, i)| (*id, s, i)));
                }
            }
        });
        // The types and the stretches leave the nodes as they were chosen.
        if !matches!(op, NodeOp::Cusp | NodeOp::Smooth | NodeOp::Symmetric | NodeOp::ToLine | NodeOp::ToCurve) {
            self.node_sel = keep.first().copied();
            self.node_more = keep.into_iter().skip(1).collect();
        }
        self.node_box = None;
        true
    }
}

/// The end nodes of object `id`'s path (ends of open parts) and where each is on the page.
fn ends_of(tab: &DocTab, id: u64) -> Vec<(NodeKey, Point)> {
    let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }), .. }) = tab.doc.get(id) else { return vec![] };
    let mut v = vec![];
    for (s, sub) in p.subs.iter().enumerate() {
        for i in 0..sub.nodes.len() {
            if is_end(p, s, i) {
                let nd = sub.nodes[i];
                v.push(((id, s, i), xf.a() * Point::new(nd.p[0], nd.p[1])));
            }
        }
    }
    v
}

/// The end node of a path being edited (on the same Lienzo) nearest to end node `a`, within
/// three screen points of it: the two lie on each other.
pub(crate) fn overlapping_end_in(tab: &DocTab, a: NodeKey) -> Option<NodeKey> {
    if !tab.sel.contains(&a.0) {
        return None;
    }
    let page = tab.page_of(a.0)?;
    let at = ends_of(tab, a.0).into_iter().find(|(k, _)| *k == a)?.1;
    let tol = 3.0 / tab.zoom.max(1e-9);
    let mut best: Option<(NodeKey, f64)> = None;
    for id in tab.sel.iter().filter(|id| tab.page_of(**id) == Some(page)) {
        for (k, q) in ends_of(tab, *id) {
            let d = q.distance(at);
            if k != a && d <= tol && best.is_none_or(|b| d < b.1) {
                best = Some((k, d));
            }
        }
    }
    best.map(|b| b.0)
}

/// The other nodes of the paths being edited lying on node `key` on the screen (within a point
/// and a half), in order.
pub(crate) fn nodes_lying_on(tab: &DocTab, rect: Rect, key: NodeKey) -> Vec<NodeKey> {
    let screen = |k: NodeKey| -> Option<Pos2> {
        let n = tab.doc.get(k.0)?;
        let (p, xf) = path_of(n)?;
        let nd = p.subs.get(k.1)?.nodes.get(k.2)?;
        Some(crate::canvas::page_to_screen(tab, rect, tab.page_of(k.0)?, xf * Point::new(nd.p[0], nd.p[1])))
    };
    let Some(at) = screen(key) else { return vec![] };
    let mut out = vec![];
    for id in &tab.sel {
        let Some((p, _)) = tab.doc.get(*id).and_then(path_of) else { continue };
        for (s, sub) in p.subs.iter().enumerate() {
            for i in 0..sub.nodes.len() {
                let k = (*id, s, i);
                if k != key && screen(k).is_some_and(|q| q.distance(at) <= 1.5) {
                    out.push(k);
                }
            }
        }
    }
    out
}

/// The path of node `a`'s object with node `b`'s (of another object, its parts brought into the
/// first's coordinates) and where `b` is in it.
fn pair_in_one(t: &DocTab, a: NodeKey, b: NodeKey) -> Option<(VPath, (usize, usize))> {
    let placed = |id: u64| match t.doc.get(id).map(|n| &n.kind) {
        Some(Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. })) => Some((p.clone(), xf.a())),
        _ => None,
    };
    let ((mut pa, xa), (pb, xb)) = (placed(a.0)?, placed(b.0)?);
    if a.0 == b.0 {
        return Some((pa, (b.1, b.2)));
    }
    let off = pa.subs.len();
    pa.subs.extend(parts_into(&pb, xb, xa));
    Some((pa, (off + b.1, b.2)))
}

/// Puts the path made of nodes `a`'s and `b`'s objects in `a`'s; `b`'s goes when it was another.
fn put_pair(t: &mut DocTab, a: NodeKey, b: NodeKey, p: VPath) {
    if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(q), .. }), .. }) = t.doc.get_mut(a.0) {
        *q = p;
    }
    if a.0 != b.0 {
        t.doc.remove(b.0);
        t.sel.retain(|x| *x != b.0);
    }
}

// ---------------------------------------------------------------------------------------------
// Node editing on the Lienzo: a box drawn from inside a filled path chooses its nodes (the path
// stays where it is), the arrow keys move the chosen nodes, a stretch between two nodes is dragged
// (a straight one moves parallel with its nodes, a curved one bends under the pointer), and the
// chosen nodes' own box (⌥ double click on them) scales and turns them about its centre point.

/// How far (screen points) the chosen nodes' box sits out from them: its handles leave the nodes
/// free, and nodes in a row still have a box.
const BOX_PAD: f64 = 10.0;

/// The chosen nodes' transform box: it acts on nodes `keys` while they are the ones chosen; they
/// turn (and, with ⌥, scale) about `pivot`, its centre point (page units, on page `page`).
#[derive(Clone, Debug, PartialEq)]
pub struct NodeBox {
    pub keys: Vec<NodeKey>,
    pub page: usize,
    pub pivot: Point,
}

/// What of the chosen nodes' box a drag holds: a handle (nw, n, ne, e, se, s, sw, w) scales the
/// nodes, beside a corner they turn, and the centre point moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxPart {
    Scale(usize),
    Rotate,
    Pivot,
}

/// Where a press with the Node tool lands, past the nodes and their handles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NodePress {
    /// A stretch between two nodes of a path being edited: (object, part, its first node, where
    /// along it from 0 to 1).
    Segment(u64, usize, usize, f64),
    /// Inside a path being edited (its fill: `on`) or off everything: a box chooses nodes.
    Marquee { on: bool },
    /// Another object: it's picked, as before.
    Other,
}

/// The nodes of a path being edited as node editing shows them (a path's own; another shape's,
/// those of its outline — but rectangles, polygons and stars keep handles of their own), and how
/// the object places them.
pub(crate) fn path_of(n: &Node) -> Option<(std::borrow::Cow<'_, VPath>, Affine)> {
    let Kind::Shape(s) = &n.kind else { return None };
    if crate::tools::has_shape_handles(&s.geom) {
        return None;
    }
    let p = match &s.geom {
        Geom::Path(p) => std::borrow::Cow::Borrowed(p),
        g => std::borrow::Cow::Owned(VPath::from_bez(&g.to_bez())),
    };
    Some((p, s.xf.a()))
}

/// Object `n` with nodes `p` (a shape that wasn't a path becomes one).
fn with_path(n: &Node, p: VPath) -> Node {
    let mut m = n.clone();
    if let Kind::Shape(s) = &mut m.kind {
        s.geom = Geom::Path(p);
    }
    m
}

/// Puts nodes `which` ((part, node)) of `p` through `m` (the path's own units), handles and all.
pub fn transform_nodes(p: &mut VPath, which: &[(usize, usize)], m: Affine) {
    for (s, i) in which {
        if let Some(nd) = p.subs.get_mut(*s).and_then(|sp| sp.nodes.get_mut(*i)) {
            for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                let r = m * Point::new(q[0], q[1]);
                *q = [r.x, r.y];
            }
        }
    }
}

/// The nodes of object `id` among `keys` ((part, node)).
fn keys_of(keys: &[NodeKey], id: u64) -> Vec<(usize, usize)> {
    keys.iter().filter(|k| k.0 == id).map(|k| (k.1, k.2)).collect()
}

/// The objects nodes `keys` belong to, each as it is with its nodes as a path (what a drag of
/// them starts from).
fn originals(tab: &DocTab, keys: &[NodeKey]) -> Vec<(u64, Node)> {
    let mut out: Vec<(u64, Node)> = vec![];
    for (id, ..) in keys {
        if out.iter().any(|(o, _)| o == id) {
            continue;
        }
        if let Some(n) = tab.doc.get(*id) {
            if let Some((p, _)) = path_of(n) {
                let m = with_path(n, p.into_owned());
                out.push((*id, m));
            }
        }
    }
    out
}

/// Nodes `keys` of the objects `orig` (as they were) put through `m` on the page, each in its own
/// object's units, handles and all.
pub(crate) fn transform_keys(t: &mut DocTab, orig: &[(u64, Node)], keys: &[NodeKey], m: Affine) {
    for (id, n) in orig {
        let mut c = n.clone();
        if let Kind::Shape(s) = &mut c.kind {
            let xf = s.xf.a();
            if let Geom::Path(p) = &mut s.geom {
                transform_nodes(p, &keys_of(keys, *id), xf.inverse() * m * xf);
            }
        }
        crate::tools::replace_node(&mut t.doc, *id, c);
    }
}

/// Nodes `keys` moved `d` on the page, handles and all (each in its own object's units).
pub(crate) fn nudge_keys(t: &mut DocTab, keys: &[NodeKey], d: kurbo::Vec2) {
    let orig = originals(t, keys);
    transform_keys(t, &orig, keys, Affine::translate(d));
}

/// The box round nodes `keys` on page `page` (their anchors, page units).
pub(crate) fn node_bounds(tab: &DocTab, keys: &[NodeKey], page: usize) -> Option<kurbo::Rect> {
    let mut r: Option<kurbo::Rect> = None;
    let mut seen: Vec<u64> = vec![];
    for (id, ..) in keys {
        if seen.contains(id) || tab.page_of(*id) != Some(page) {
            continue;
        }
        seen.push(*id);
        let Some((p, xf)) = tab.doc.get(*id).and_then(path_of) else { continue };
        for (s, i) in keys_of(keys, *id) {
            let Some(nd) = p.subs.get(s).and_then(|sp| sp.nodes.get(i)) else { continue };
            let q = xf * Point::new(nd.p[0], nd.p[1]);
            r = Some(r.map_or(kurbo::Rect::from_points(q, q), |r| r.union_pt(q)));
        }
    }
    r
}

/// Whether any shape is chosen: node editing has paths to edit.
pub(crate) fn editing_paths(tab: &DocTab) -> bool {
    tab.sel.iter().any(|id| matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Shape(_))))
}

/// Where something dragged with ⇧ from `start` towards `p` goes (page units): along the direction
/// from `start` nearest to `p`'s among those at multiples of `deg` degrees, as far along it as
/// `p` is.
pub fn in_steps_of(start: Point, p: Point, deg: f64) -> Point {
    let d = p - start;
    if d.hypot() < 1e-9 {
        return start;
    }
    let step = deg.to_radians();
    let a = (d.y.atan2(d.x) / step).round() * step;
    let u = kurbo::Vec2::new(a.cos(), a.sin());
    start + u * d.dot(u)
}

/// The same in steps of 5° (letters moved with ⇧).
pub fn in_steps_of_5(start: Point, p: Point) -> Point {
    in_steps_of(start, p, 5.0)
}

/// A node (or the nodes chosen with it) dragged with ⇧: across, down or at 45° only (asked for
/// on 2026-12-27; it was in steps of 5°).
pub fn in_steps_of_45(start: Point, p: Point) -> Point {
    in_steps_of(start, p, 45.0)
}

/// The nodes of the paths being edited on page `page` inside `r` (page units).
pub(crate) fn nodes_in_box(tab: &DocTab, r: kurbo::Rect, page: usize) -> Vec<NodeKey> {
    let mut found = vec![];
    for id in &tab.sel {
        if tab.page_of(*id) != Some(page) {
            continue;
        }
        let Some((p, xf)) = tab.doc.get(*id).and_then(path_of) else { continue };
        for (si, sub) in p.subs.iter().enumerate() {
            for (ni, nd) in sub.nodes.iter().enumerate() {
                if r.contains(xf * Point::new(nd.p[0], nd.p[1])) {
                    found.push((*id, si, ni));
                }
            }
        }
    }
    found
}

/// The stretch between two nodes of a path being edited under `pos` (screen): (object, part, its
/// first node, where along it); within 5 points of it, or anywhere on its line when that is wider.
pub(crate) fn segment_at(tab: &DocTab, rect: Rect, pos: Pos2) -> Option<(u64, usize, usize, f64)> {
    let at = Point::new(pos.x as f64, pos.y as f64);
    let mut best: Option<((u64, usize, usize, f64), f64)> = None;
    for id in &tab.sel {
        let Some(n) = tab.doc.get(*id) else { continue };
        let (Some((p, xf)), Some(page)) = (path_of(n), tab.page_of(*id)) else { continue };
        let a = crate::canvas::xf_to_screen(tab, rect, page) * xf;
        let line = match &n.kind {
            Kind::Shape(s) if s.stroke.visible() => (if s.stroke.lines.is_empty() { s.stroke.width } else { 2.0 * s.stroke.band_width() }) * a.determinant().abs().sqrt() / 2.0,
            _ => 0.0,
        };
        let reach = (line + 2.0).max(5.0);
        let q = |v: [f64; 2]| a * Point::new(v[0], v[1]);
        for (si, sub) in p.subs.iter().enumerate() {
            let count = sub.nodes.len();
            let segs = if sub.closed { count } else { count.saturating_sub(1) };
            for k in 0..segs {
                let (n0, n1) = (sub.nodes[k], sub.nodes[(k + 1) % count]);
                let near = CubicBez::new(q(n0.p), q(n0.cout), q(n1.cin), q(n1.p)).nearest(at, 1e-3);
                let d = near.distance_sq.sqrt();
                if d <= reach && best.is_none_or(|b| d < b.1) {
                    best = Some(((*id, si, k, near.t), d));
                }
            }
        }
    }
    best.map(|b| b.0)
}

/// Where a press with the Node tool at `pt` (page `page`; `pos` on the screen) lands, past the
/// nodes and their handles: on a stretch between two nodes; inside a path being edited (its fill)
/// or off everything, where a box chooses nodes; or on another object.
pub(crate) fn node_press(tab: &DocTab, rect: Rect, page: usize, pt: Point, pos: Pos2) -> NodePress {
    if let Some((id, s, k, t)) = segment_at(tab, rect, pos) {
        return NodePress::Segment(id, s, k, t);
    }
    let tol = 4.0 / tab.zoom;
    let hit = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, true));
    let editing = tab.sel.iter().any(|id| matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Shape(_))));
    let on = hit.is_some_and(|id| tab.sel.contains(&id) && tab.doc.get(id).and_then(path_of).is_some());
    if (hit.is_none() || on) && editing && tab.sel_page() == Some(page) {
        NodePress::Marquee { on }
    } else {
        NodePress::Other
    }
}

/// How much of a stretch's bend goes to its end's handle rather than its start's, held at `t`:
/// near the start its handle alone, near the end the end's alone, shared smoothly between.
fn bend_weight(t: f64) -> f64 {
    if t <= 1.0 / 6.0 {
        0.0
    } else if t <= 0.5 {
        ((6.0 * t - 1.0) / 2.0).powi(3) / 2.0
    } else if t <= 5.0 / 6.0 {
        (1.0 - ((6.0 * (1.0 - t) - 1.0) / 2.0).powi(3)) / 2.0 + 0.5
    } else {
        1.0
    }
}

/// After the handle on one side of `nd` moved (`out`: its outgoing one), a smooth node's other
/// handle turns to stay in line — as long as it was, a symmetric node's as long as the moved one —
/// where a stretch goes out on that side (`other_side`).
fn follow(nd: &mut PNode, out: bool, other_side: bool) {
    if !nd.smooth || nd.connector || !other_side {
        return;
    }
    let (mine, other) = if out { (nd.cout, nd.cin) } else { (nd.cin, nd.cout) };
    let v = (mine[0] - nd.p[0], mine[1] - nd.p[1]);
    let len = v.0.hypot(v.1);
    let olen = if nd.sym { len } else { (other[0] - nd.p[0]).hypot(other[1] - nd.p[1]) };
    if len < 1e-9 || olen < 1e-9 {
        return;
    }
    let o = [nd.p[0] - v.0 / len * olen, nd.p[1] - v.1 / len * olen];
    if out {
        nd.cin = o;
    } else {
        nd.cout = o;
    }
}

/// Drags the stretch from node `k` of part `s` of `p`, held at `t` along it, by `d` (the path's
/// own units). A straight one moves with its two nodes, parallel to itself; a curved one bends:
/// its handles move so the point held follows `d` exactly (the nodes stay). A smooth node at
/// either end keeps its other handle in line, a connector its handle along the line it meets.
pub fn drag_segment(p: &mut VPath, s: usize, k: usize, t: f64, d: kurbo::Vec2) {
    let Some(sub) = p.subs.get_mut(s) else { return };
    let n = sub.nodes.len();
    if n < 2 || k >= n || (!sub.closed && k + 1 >= n) {
        return;
    }
    let j = (k + 1) % n;
    let (a, b) = (sub.nodes[k], sub.nodes[j]);
    if a.cout == a.p && b.cin == b.p {
        for i in [k, j] {
            let nd = &mut sub.nodes[i];
            for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                q[0] += d.x;
                q[1] += d.y;
            }
        }
        return;
    }
    // The point at t moves by c0·o0 + c1·o1 when the handles move by o0 and o1.
    let t = t.clamp(0.04, 0.96);
    let (c0, c1) = (3.0 * (1.0 - t) * (1.0 - t) * t, 3.0 * (1.0 - t) * t * t);
    let w = bend_weight(t);
    // A connector's handle keeps its direction (the line's): only its length changes.
    let along = |nd: &PNode, h: [f64; 2]| {
        let v = kurbo::Vec2::new(h[0] - nd.p[0], h[1] - nd.p[1]);
        (nd.connector && v.hypot() > 1e-9).then(|| v.normalize())
    };
    let (o0, o1) = match (along(&a, a.cout), along(&b, b.cin)) {
        (None, None) => (d * ((1.0 - w) / c0), d * (w / c1)),
        (Some(u), None) => {
            let o0 = u * ((1.0 - w) * d.dot(u) / c0);
            (o0, (d - o0 * c0) / c1)
        }
        (None, Some(v)) => {
            let o1 = v * (w * d.dot(v) / c1);
            ((d - o1 * c1) / c0, o1)
        }
        (Some(u), Some(v)) => {
            // c0·o0 + c1·o1 = d with each along its line, or as near as two lines in one
            // direction allow.
            let det = u.cross(v);
            if det.abs() > 1e-6 {
                (u * (d.cross(v) / det / c0), v * (u.cross(d) / det / c1))
            } else {
                (u * ((1.0 - w) * d.dot(u) / c0), v * (w * d.dot(v) / c1))
            }
        }
    };
    let closed = sub.closed;
    let cout = &mut sub.nodes[k].cout;
    cout[0] += o0.x;
    cout[1] += o0.y;
    let cin = &mut sub.nodes[j].cin;
    cin[0] += o1.x;
    cin[1] += o1.y;
    follow(&mut sub.nodes[k], true, closed || k > 0);
    follow(&mut sub.nodes[j], false, closed || j + 1 < n);
}

/// The scaling that takes handle `handle` (nw, n, ne, e, se, s, sw, w) of box `b` to `p`: the
/// opposite side or corner stays (or `fixed`, the centre point, with ⌥); a corner with ⇧ (`keep`)
/// keeps the proportions. With its factors across and down.
pub fn box_scale(b: kurbo::Rect, handle: usize, p: Point, fixed: Option<Point>, keep: bool) -> (Affine, f64, f64) {
    let c = b.center();
    let hs = [Point::new(b.x0, b.y0), Point::new(c.x, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, c.y), Point::new(b.x1, b.y1), Point::new(c.x, b.y1), Point::new(b.x0, b.y1), Point::new(b.x0, c.y)];
    let h = hs[handle % 8];
    let f = fixed.unwrap_or(hs[(handle % 8 + 4) % 8]);
    let (across, down) = (!matches!(handle % 8, 1 | 5), !matches!(handle % 8, 3 | 7));
    let factor = |on: bool, to: f64, from: f64, at: f64| if on && (from - at).abs() > 1e-9 { (to - at) / (from - at) } else { 1.0 };
    let (mut sx, mut sy) = (factor(across, p.x, h.x, f.x), factor(down, p.y, h.y, f.y));
    if keep && across && down {
        let s = sx.abs().max(sy.abs());
        sx = s.copysign(sx);
        sy = s.copysign(sy);
    }
    (Affine::translate(f.to_vec2()) * Affine::scale_non_uniform(sx, sy) * Affine::translate(-f.to_vec2()), sx, sy)
}

/// The turn about `pivot` from where a drag began (`start`) to `p`, in steps of 15° with ⇧, and
/// its angle (degrees).
pub fn box_turn(pivot: Point, start: Point, p: Point, steps: bool) -> (Affine, f64) {
    use std::f64::consts::PI;
    let mut a = (p.y - pivot.y).atan2(p.x - pivot.x) - (start.y - pivot.y).atan2(start.x - pivot.x);
    a = (a + PI).rem_euclid(2.0 * PI) - PI;
    if steps {
        a = (a / (PI / 12.0)).round() * (PI / 12.0);
    }
    (Affine::translate(pivot.to_vec2()) * Affine::rotate(a) * Affine::translate(-pivot.to_vec2()), a.to_degrees())
}

/// What of the chosen nodes' box (its corners and centre point on the screen) is under `pos`.
fn box_zone(corners: &[Pos2; 4], pivot: Pos2, pos: Pos2) -> Option<BoxPart> {
    if pivot.distance(pos) <= 7.0 {
        return Some(BoxPart::Pivot);
    }
    match crate::tools::handle_zone(corners, pos)? {
        crate::tools::HandleZone::Scale(i) => Some(BoxPart::Scale(i)),
        crate::tools::HandleZone::Rotate(_) => Some(BoxPart::Rotate),
        crate::tools::HandleZone::Skew(_) => None,
    }
}

impl App {
    /// The chosen nodes' box while it is on: its page, the box round the nodes (page units) and
    /// its centre point. Only with the Node tool and while the nodes it was made for (two or
    /// more) are still the ones chosen.
    pub(crate) fn node_box_now(&self) -> Option<(usize, kurbo::Rect, Point)> {
        let nb = self.node_box.as_ref()?;
        if self.tool() != crate::tools::Tool::Node {
            return None;
        }
        let chosen = self.chosen_keys();
        if chosen.len() < 2 || chosen.len() != nb.keys.len() || !chosen.iter().all(|k| nb.keys.contains(k)) {
            return None;
        }
        let b = node_bounds(self.tab()?, &chosen, nb.page)?;
        Some((nb.page, b, nb.pivot))
    }

    /// The chosen nodes' box on the screen while it is on: its corners (a little out from the
    /// nodes), its centre point, its page and the box (page units, as far out).
    fn node_box_screen(&self, rect: Rect) -> Option<([Pos2; 4], Pos2, usize, kurbo::Rect)> {
        let (page, b, pivot) = self.node_box_now()?;
        let tab = self.tab()?;
        let pad = BOX_PAD / tab.zoom.max(1e-9);
        let bb = b.inflate(pad, pad);
        let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, rect, page), bb);
        Some((corners, crate::canvas::page_to_screen(tab, rect, page, pivot), page, bb))
    }

    /// Whether `pos` (screen) is on one of the chosen nodes.
    fn on_chosen_node(&self, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        let Some(tab) = self.tab() else { return false };
        self.chosen_keys().iter().any(|(id, s, i)| {
            let (Some(n), Some(page)) = (tab.doc.get(*id), tab.page_of(*id)) else { return false };
            let Some((p, xf)) = path_of(n) else { return false };
            p.subs.get(*s).and_then(|sp| sp.nodes.get(*i)).is_some_and(|nd| crate::canvas::page_to_screen(tab, rect, page, xf * Point::new(nd.p[0], nd.p[1])).distance(pos) <= 7.0)
        })
    }

    /// Whether `pos` (screen) is on a node or a handle of a path being edited.
    fn on_node_or_handle(&self, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        let Some(tab) = self.tab() else { return false };
        tab.sel.iter().any(|id| {
            let (Some(n), Some(page)) = (tab.doc.get(*id), tab.page_of(*id)) else { return false };
            let Some((p, xf)) = path_of(n) else { return false };
            let a = crate::canvas::xf_to_screen(tab, rect, page) * xf;
            p.subs.iter().flat_map(|s| s.nodes.iter()).any(|nd| [nd.p, nd.cin, nd.cout].iter().any(|q| crate::canvas::pt(a * Point::new(q[0], q[1])).distance(pos) <= 7.0))
        })
    }

    /// A press with the Node tool on the chosen nodes' box: its centre point or a handle starts
    /// their drag (true). A press anywhere else but on the chosen nodes ends the box.
    pub(crate) fn press_node_box(&mut self, pos: Pos2) -> bool {
        let Some((corners, pivot, page, bb)) = self.node_box_screen(self.canvas_rect) else {
            self.node_box = None;
            return false;
        };
        if let Some(part) = box_zone(&corners, pivot, pos) {
            let start = self.to_page(page, pos);
            let keys = self.chosen_keys();
            let Some(tab) = self.tab() else { return false };
            let orig = originals(tab, &keys);
            self.drag = crate::tools::Drag::NodeBox { page, part, b: bb, start, orig, moved: false };
            return true;
        }
        if !self.on_chosen_node(pos) {
            self.node_box = None;
        }
        false
    }

    /// A press with the Node tool on stretch `k` (from that node) of part `s` of `id`, at `t`
    /// along it: its two nodes are chosen (added to those chosen, with ⇧) and a drag reshapes it.
    pub(crate) fn press_segment(&mut self, id: u64, s: usize, k: usize, t: f64, pos: Pos2, mods: egui::Modifiers) {
        let Some(tab) = self.tab() else { return };
        let Some((n, page)) = tab.doc.get(id).zip(tab.page_of(id)) else { return };
        let Some((p, _)) = path_of(n) else { return };
        let count = p.subs.get(s).map_or(0, |sp| sp.nodes.len());
        if count < 2 {
            return;
        }
        let orig = with_path(n, p.into_owned());
        let start = self.to_page(page, pos);
        let ends = [(id, s, k), (id, s, (k + 1) % count)];
        let chosen = self.chosen_keys();
        if mods.shift {
            for key in ends {
                if !self.chosen_keys().contains(&key) {
                    if let Some(m) = self.node_sel {
                        self.node_more.push(m);
                    }
                    self.node_sel = Some(key);
                }
            }
        } else if !ends.iter().all(|e| chosen.contains(e)) {
            self.node_sel = Some(ends[0]);
            self.node_more = vec![ends[1]];
        }
        self.drag = crate::tools::Drag::NodeSeg { node: id, sub: s, k, t, start, orig, moved: false };
    }

    /// A double click with the Node tool, true when taken here: with ⌥ on the chosen nodes (two or
    /// more), their box with its handles and centre point; on that centre point, back to the
    /// middle of the box; on a stretch, a new node there; inside a path being edited, nothing.
    /// False on a node or a handle (its type changes) and outside the paths being edited (node
    /// editing ends there).
    pub(crate) fn node_double_click(&mut self, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        if let Some((_, pivot, ..)) = self.node_box_screen(rect) {
            if pivot.distance(pos) <= 7.0 {
                if let (Some((_, b, _)), Some(nb)) = (self.node_box_now(), self.node_box.as_mut()) {
                    nb.pivot = b.center();
                }
                return true;
            }
        }
        let keys: Vec<NodeKey> = self.chosen_keys();
        if self.mods_now.alt && keys.len() >= 2 {
            let Some(tab) = self.tab() else { return true };
            let page = tab.page_of(keys[0].0).unwrap_or(0);
            if let Some(b) = node_bounds(tab, &keys, page) {
                let pad = BOX_PAD / tab.zoom.max(1e-9);
                let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, rect, page), b.inflate(pad, pad));
                if self.on_chosen_node(pos) || crate::tools::in_quad(&corners, pos) {
                    self.node_box = Some(NodeBox { keys, page, pivot: b.center() });
                    return true;
                }
            }
        }
        if self.on_node_or_handle(pos) {
            return false;
        }
        if self.add_node_on_stretch(pos) {
            return true;
        }
        !self.outside_edited(pos)
    }

    /// Whether `pos` (screen) is outside every path being edited: off their nodes, handles and
    /// stretches, off their fills and strokes and off a live shape's own handles.
    pub(crate) fn outside_edited(&self, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        let Some(tab) = self.tab() else { return false };
        if self.on_node_or_handle(pos) || segment_at(tab, rect, pos).is_some() {
            return false;
        }
        let tol = 4.0 / tab.zoom.max(1e-9);
        !tab.sel.iter().any(|id| {
            let (Some(n), Some(page)) = (tab.doc.get(*id), tab.page_of(*id)) else { return false };
            let pt = crate::canvas::xf_to_screen(tab, rect, page).inverse() * Point::new(pos.x as f64, pos.y as f64);
            if crate::tools::node_hit(n, pt, tol) {
                return true;
            }
            let Kind::Shape(s) = &n.kind else { return false };
            let a = s.xf.a();
            let scale = a.determinant().abs().sqrt().max(1e-6) * tab.zoom;
            crate::tools::has_shape_handles(&s.geom) && crate::tools::shape_handles(s, 12.0 / scale).iter().any(|(_, lp)| crate::canvas::page_to_screen(tab, rect, page, a * *lp).distance(pos) <= 7.0)
        })
    }

    /// A double click with the Node tool outside the paths being edited: node editing ends, back
    /// to the selection with those paths still chosen. True when it ended.
    pub(crate) fn leave_node_editing_at(&mut self, pos: Pos2) -> bool {
        if self.tool() != crate::tools::Tool::Node || !self.outside_edited(pos) {
            return false;
        }
        self.node_sel = None;
        self.node_more.clear();
        self.node_box = None;
        self.set_tool(crate::tools::Tool::Move);
        true
    }

    /// A ⇧ click with the Node tool on another path (page `page`, at `pt`): its nodes are edited
    /// too (two ends of two paths can be joined). True when one was added.
    pub(crate) fn edit_path_too(&mut self, page: usize, pt: Point) -> bool {
        let Some(tab) = self.tab() else { return false };
        let tol = 4.0 / tab.zoom.max(1e-9);
        let hit = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, true));
        let Some(id) = hit.filter(|id| !tab.sel.contains(id) && matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Shape(_)))) else { return false };
        if let Some(t) = self.tab_mut() {
            t.sel.push(id);
        }
        true
    }

    /// The arrow keys with the Node tool and nodes chosen: those nodes move `dx`, `dy` on the page
    /// (handles and all), as objects do. True when there were nodes to move.
    pub(crate) fn nudge_nodes(&mut self, dx: f64, dy: f64) -> bool {
        if self.tool() != crate::tools::Tool::Node {
            return false;
        }
        let Some(tab) = self.tab() else { return false };
        let keys: Vec<NodeKey> = self.chosen_keys().into_iter().filter(|k| tab.sel.contains(&k.0)).collect();
        if keys.is_empty() {
            return false;
        }
        let d = kurbo::Vec2::new(dx, dy);
        self.edit("Mover nodos", |t| nudge_keys(t, &keys, d));
        if let Some(nb) = &mut self.node_box {
            nb.pivot += d;
        }
        true
    }

    /// Drags of node editing on the Lienzo (a stretch, the chosen nodes' box): true when it was
    /// one of them.
    pub(crate) fn node_drag_to(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        use crate::tools::Drag;
        // An artistic text's characters (src/charnodes.rs).
        if self.char_nodes_drag(pos, mods) {
            return true;
        }
        if !matches!(self.drag, Drag::NodeSeg { .. } | Drag::NodeBox { .. }) {
            return false;
        }
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        let ai = self.active;
        match &mut drag {
            Drag::NodeSeg { node, sub, k, t, start, orig, moved } => {
                if let Some(page) = self.docs[ai].page_of(*node) {
                    let p = self.to_page(page, pos);
                    if *moved || p != *start {
                        let mut n = orig.clone();
                        if let Kind::Shape(s) = &mut n.kind {
                            let inv = s.xf.a().inverse();
                            let d = inv * p - inv * *start;
                            if let Geom::Path(path) = &mut s.geom {
                                drag_segment(path, *sub, *k, *t, d);
                            }
                        }
                        let tab = &mut self.docs[ai];
                        if !*moved {
                            tab.snapshot("Editar tramo");
                            *moved = true;
                        }
                        crate::tools::replace_node(&mut tab.doc, *node, n);
                        tab.touch();
                    }
                }
            }
            Drag::NodeBox { page, part, b, start, orig, moved } => {
                let p = self.to_page(*page, pos);
                if *part == BoxPart::Pivot {
                    let q = self.snapped(*page, p, &[], mods);
                    if let Some(nb) = &mut self.node_box {
                        nb.pivot = q;
                    }
                } else if *moved || p != *start {
                    let pivot = self.node_box.as_ref().map_or(b.center(), |nb| nb.pivot);
                    let keys = self.node_box.as_ref().map(|nb| nb.keys.clone()).unwrap_or_default();
                    let (m, label, turn) = match *part {
                        BoxPart::Scale(h) => (box_scale(*b, h, p, mods.alt.then_some(pivot), mods.shift).0, "Escalar nodos", None),
                        _ => {
                            let (m, deg) = box_turn(pivot, *start, p, mods.shift);
                            (m, "Rotar nodos", Some(deg))
                        }
                    };
                    let tab = &mut self.docs[ai];
                    if !*moved {
                        tab.snapshot(label);
                        *moved = true;
                    }
                    transform_keys(tab, orig, &keys, m);
                    tab.touch();
                    self.hint = match turn {
                        Some(deg) => format!("Rotación {deg:.1}°"),
                        None => {
                            let k = tab.doc.unit.pts(tab.doc.dpi);
                            let r = node_bounds(tab, &keys, *page).unwrap_or_default();
                            format!("An {:.1}  Al {:.1} {}", r.width() / k, r.height() / k, tab.doc.unit.short())
                        }
                    };
                }
            }
            _ => {}
        }
        if matches!(self.drag, Drag::None) {
            self.drag = drag;
        }
        true
    }

    /// The end of a drag of node editing (a stretch, the chosen nodes' box): true when it was one.
    pub(crate) fn node_release(&mut self) -> bool {
        use crate::tools::Drag;
        if self.char_nodes_release() {
            return true;
        }
        if !matches!(self.drag, Drag::NodeSeg { .. } | Drag::NodeBox { .. }) {
            return false;
        }
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        self.hint.clear();
        self.show_snap(0, None);
        if matches!(drag, Drag::NodeSeg { moved: true, .. } | Drag::NodeBox { moved: true, .. }) {
            if let Some(t) = self.tab_mut() {
                t.touch();
            }
        }
        true
    }

    /// The chosen nodes' box (⌥ double click on them): a dashed outline a little out from them, a
    /// handle at each corner and side to scale them, a round one beside each corner to turn them,
    /// and the centre point they turn about; the pointer shows what each does.
    pub(crate) fn paint_node_box(&self, ui: &egui::Ui, painter: &egui::Painter, view: Rect) {
        // An artistic text's character nodes and box (src/charnodes.rs).
        self.paint_char_nodes(ui, painter, view);
        let Some((corners, pivot, ..)) = self.node_box_screen(view) else { return };
        let (sel_c, _, _) = crate::app::overlay_colors(&self.pal);
        for i in 0..4 {
            painter.extend(egui::Shape::dashed_line(&[corners[i], corners[(i + 1) % 4]], Stroke::new(1.0, sel_c), 4.0, 3.0));
        }
        let hs = crate::tools::quad_handles(&corners);
        let mid = crate::tools::quad_center(&corners);
        let out = |i: usize| {
            let d = hs[i] - mid;
            if d.length() > 1e-3 {
                d.normalized()
            } else {
                Vec2::new(0.0, -1.0)
            }
        };
        for i in [0, 2, 4, 6] {
            let at = hs[i] + out(i) * crate::tools::ZONE_OUT;
            painter.circle_filled(at, 4.0, Color32::WHITE);
            painter.circle_stroke(at, 4.0, Stroke::new(1.4, sel_c));
        }
        for h in hs {
            painter.rect_filled(Rect::from_center_size(h, Vec2::splat(7.0)), egui::CornerRadius::same(2), sel_c);
        }
        painter.circle_stroke(pivot, 5.0, Stroke::new(1.5, sel_c));
        painter.circle_filled(pivot, 1.6, sel_c);
        for d in [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)] {
            painter.line_segment([pivot - d * 9.5, pivot - d * 5.0], Stroke::new(1.2, sel_c));
            painter.line_segment([pivot + d * 5.0, pivot + d * 9.5], Stroke::new(1.2, sel_c));
        }
        let hover = ui.ctx().input(|i| i.pointer.hover_pos()).filter(|p| view.contains(*p));
        let zone = match &self.drag {
            crate::tools::Drag::NodeBox { part, .. } => Some(*part),
            crate::tools::Drag::None => hover.and_then(|p| box_zone(&corners, pivot, p)),
            _ => None,
        };
        match (zone, hover) {
            (Some(BoxPart::Scale(i)), Some(_)) => ui.ctx().set_cursor_icon(crate::tools::resize_cursor(out(i))),
            (Some(BoxPart::Rotate), Some(p)) => {
                let i = [0usize, 2, 4, 6].into_iter().min_by(|a, b| hs[*a].distance(p).total_cmp(&hs[*b].distance(p))).unwrap_or(0);
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                crate::canvas::rotate_glyph(painter, p, out(i), sel_c);
            }
            _ => {}
        }
    }
}

/// The checks of --selftest for the Pen's node types, its closing drag, «Unir nodos» and
/// deleting a node: (what, passed).
pub fn checks() -> Vec<(String, bool)> {
    use egui::Modifiers as M;
    let mut out: Vec<(String, bool)> = vec![];
    let node = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2], smooth: bool, sym: bool| PNode { p, cin, cout, smooth, sym, connector: false };
    // The Pen: the type of a node dragged out from the key held.
    {
        let start = PNode::corner(100.0, 100.0);
        let h = [140.0, 90.0];
        let mut ok = true;
        for (mods, smooth, sym) in [(M::NONE, true, false), (M::COMMAND, true, false), (M::SHIFT, true, true), (M::ALT, false, false), (M::COMMAND | M::SHIFT, true, false)] {
            let mut nd = start;
            pen_drag(&mut nd, h, pen_type(mods), false);
            ok &= nd.smooth == smooth && nd.sym == sym && nd.cout == h;
            ok &= if smooth { nd.cin == [60.0, 110.0] } else { nd.cin == start.cin };
        }
        // ⌥ pressed during the drag: the incoming handle stays where the drag left it.
        let mut nd = start;
        pen_drag(&mut nd, h, pen_type(M::NONE), false);
        pen_drag(&mut nd, [120.0, 160.0], pen_type(M::ALT), false);
        let apart = !nd.smooth && nd.cin == [60.0, 110.0] && nd.cout == [120.0, 160.0];
        // Back on the node (as a click): a corner.
        let mut c = nd;
        pen_drag(&mut c, [100.4, 100.0], pen_type(M::SHIFT), true);
        let corner = !c.smooth && c.cin == c.p && c.cout == c.p;
        out.push(("pluma: tipo de nodo según la tecla al arrastrar (sin tecla o ⌘ suavizado, ⇧ simétrico, ⌥ cúspide con los manejadores separados; clic, esquina)".into(), ok && apart && corner));
    }
    // The Pen closing the path with a drag on its first node.
    {
        let first = node([0.0, 0.0], [-20.0, 0.0], [30.0, 0.0], true, false);
        let h = [0.0, 40.0];
        let mut a = first;
        pen_close_drag(&mut a, &first, h, PenType::Cusp, false);
        let cusp = !a.smooth && a.cout == first.cout && a.cin == [0.0, -40.0];
        let mut b = first;
        pen_close_drag(&mut b, &first, h, PenType::Symmetric, false);
        let sym = b.smooth && b.sym && b.cout == h && b.cin == [0.0, -40.0];
        let mut c = first;
        pen_close_drag(&mut c, &first, h, PenType::Smooth, false);
        let smooth = c.smooth && !c.sym && c.cout[0].abs() < 1e-9 && (c.cout[1] - 30.0).abs() < 1e-9 && c.cin == [0.0, -40.0];
        let mut d = first;
        pen_close_drag(&mut d, &first, [0.3, 0.0], PenType::Smooth, true);
        out.push(("pluma: cerrar arrastrando en el primer nodo da forma a sus manejadores según la tecla".into(), cusp && sym && smooth && d == first));
    }
    // «Unir nodos»: two open parts whose ends lie on each other, every way round, of one path and
    // of two (the second placed elsewhere): one node fewer, the same curves.
    {
        let pa = SubPath { nodes: vec![node([0.0, 0.0], [0.0, 0.0], [20.0, -40.0], false, false), node([100.0, 0.0], [80.0, -40.0], [100.0, 0.0], false, false)], closed: false };
        let pb = SubPath { nodes: vec![node([100.0, 0.0], [100.0, 0.0], [130.0, 50.0], false, false), node([200.0, 0.0], [170.0, 60.0], [200.0, 0.0], false, false)], closed: false };
        let before = VPath { subs: vec![pa.clone(), pb.clone()] };
        let mut ok = true;
        let mut worst = 0.0f64;
        for (ra, rb) in [(false, false), (false, true), (true, false), (true, true)] {
            let (mut sa, mut sb) = (pa.clone(), pb.clone());
            if ra {
                reverse(&mut sa);
            }
            if rb {
                reverse(&mut sb);
            }
            let ka = (0, if ra { 0 } else { 1 });
            let kb = (1, if rb { 1 } else { 0 });
            // One path with both parts.
            let mut one = VPath { subs: vec![sa.clone(), sb.clone()] };
            let k = join_ends(&mut one, ka, kb);
            let joined = k.and_then(|(s, i)| one.subs.get(s).and_then(|sp| sp.nodes.get(i))).copied();
            ok &= one.subs.len() == 1 && one.subs[0].nodes.len() == 3 && joined.is_some_and(|nd| nd.p == [100.0, 0.0] && !nd.smooth);
            ok &= joined.is_some_and(|nd| [nd.cin, nd.cout].contains(&[80.0, -40.0]) && [nd.cin, nd.cout].contains(&[130.0, 50.0]));
            worst = worst.max(deviation(&before, &one));
            // Two paths, the second one moved 50 to the right and 10 down.
            let xb = Affine::translate((50.0, 10.0));
            let mut moved = VPath { subs: vec![sb.clone()] };
            moved.subs = parts_into(&moved, Affine::IDENTITY, xb);
            let mut two = VPath { subs: vec![sa.clone()] };
            two.subs.extend(parts_into(&moved, xb, Affine::IDENTITY));
            ok &= join_ends(&mut two, ka, kb).is_some() && two.subs.len() == 1;
            worst = worst.max(deviation(&before, &two));
        }
        // The two ends of one part close it.
        let mut loop_ = VPath { subs: vec![SubPath { nodes: vec![node([0.0, 0.0], [0.0, 0.0], [30.0, -30.0], false, false), node([100.0, 0.0], [100.0, -50.0], [100.0, 50.0], true, true), node([0.0, 0.0], [30.0, 30.0], [0.0, 0.0], false, false)], closed: false }] };
        let open = loop_.clone();
        ok &= join_ends(&mut loop_, (0, 0), (0, 2)) == Some((0, 0)) && loop_.subs[0].closed && loop_.subs[0].nodes.len() == 2;
        worst = worst.max(deviation(&open, &loop_));
        out.push((format!("nodos: unir dos extremos (partes de un trayecto o dos trayectos) conserva las curvas (desvío {worst:.6} pt)"), ok && worst < 1e-6));
    }
    // Deleting a node on a curve: the stretch left follows the old curve.
    {
        use crate::palettes::{node_op, NodeOp};
        // A curve split in two («Añadir nodo»), the new node deleted: the curve as it was.
        let mut vp = VPath { subs: vec![SubPath { nodes: vec![node([0.0, 0.0], [0.0, 0.0], [30.0, -80.0], false, false), node([200.0, 0.0], [150.0, 90.0], [200.0, 0.0], false, false)], closed: false }] };
        let old = vp.clone();
        node_op(&mut vp, 0, Some(0), NodeOp::Add);
        node_op(&mut vp, 0, Some(1), NodeOp::Delete);
        let e1 = deviation(&old, &vp);
        // Half a circle (radius 100) of two quarters: one curve, near it; the end handles still
        // upright; the symmetric node at the start becomes smooth (its handles differ now).
        let k = 0.552_284_75 * 100.0;
        let mut semi = VPath {
            subs: vec![SubPath {
                nodes: vec![
                    node([-100.0, 0.0], [-100.0, k], [-100.0, -k], true, true),
                    node([0.0, -100.0], [-k, -100.0], [k, -100.0], true, true),
                    node([100.0, 0.0], [100.0, -k], [100.0, 0.0], false, false),
                ],
                closed: false,
            }],
        };
        let half = semi.clone();
        let naive = {
            let mut v = semi.clone();
            v.subs[0].nodes.remove(1);
            deviation(&half, &v)
        };
        node_op(&mut semi, 0, Some(1), NodeOp::Delete);
        let e2 = deviation(&half, &semi);
        let s = &semi.subs[0].nodes;
        let upright = s.len() == 2 && (s[0].cout[0] + 100.0).abs() < 1e-9 && s[0].cout[1] < -100.0 && (s[1].cin[0] - 100.0).abs() < 1e-9 && s[1].cin[1] < -100.0;
        let smooth = s[0].smooth && !s[0].sym;
        // Between two straight stretches: a straight one.
        let mut corner = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(0.0, 0.0), PNode::corner(50.0, 50.0), PNode::corner(100.0, 0.0)], closed: false }] };
        node_op(&mut corner, 0, Some(1), NodeOp::Delete);
        let line = corner.subs[0].nodes.iter().all(|n| n.cin == n.p && n.cout == n.p);
        out.push((format!("nodos: borrar un nodo reajusta el tramo a la curva (dividida y borrada {e1:.5} pt; media circunferencia de radio 100: {e2:.2} pt, sin reajuste {naive:.0} pt)"), e1 < 0.01 && e2 < 2.5 && naive > 20.0 && upright && smooth && line));
    }
    out.extend(editing_checks());
    out.extend(request_checks());
    out.extend(many_nodes_checks());
    out
}

/// A document of one 400 × 300 Lienzo for the checks.
pub(crate) fn check_tab() -> DocTab {
    let nd = crate::sample::NewDoc {
        title: "Nodos".into(),
        kind: DocKind::Vector,
        w: 400.0,
        h: 300.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    };
    DocTab::new(crate::sample::new_document(&nd), None)
}

/// A path put on the checks' Lienzo.
pub(crate) fn add_shape(tab: &mut DocTab, name: &str, p: VPath, fill: Paint, stroke: StrokeStyle, xf: Xf) -> u64 {
    let id = tab.doc.new_id();
    tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(p), fill, stroke, xf, frame: false })));
    id
}

/// An object's nodes as node editing shows them, placed on the page.
fn placed(tab: &DocTab, id: u64) -> Option<VPath> {
    let (p, xf) = path_of(tab.doc.get(id)?)?;
    Some(VPath { subs: parts_into(&p, xf, Affine::IDENTITY) })
}

/// The checks' filled shape: six nodes (four symmetric, two corners), closed.
fn blob() -> VPath {
    let s = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2]| PNode { p, cin, cout, smooth: true, sym: true, connector: false };
    let nodes = vec![
        s([90.0, 150.0], [90.0, 190.0], [90.0, 110.0]),
        s([150.0, 70.0], [110.0, 70.0], [190.0, 70.0]),
        PNode::corner(260.0, 80.0),
        s([320.0, 150.0], [320.0, 110.0], [320.0, 190.0]),
        s([250.0, 230.0], [290.0, 230.0], [210.0, 230.0]),
        PNode::corner(150.0, 220.0),
    ];
    VPath { subs: vec![SubPath { nodes, closed: true }] }
}

/// The checks' open line: a straight stretch, a curve, a straight stretch.
fn tramo_path() -> VPath {
    let nd = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2]| PNode { p, cin, cout, smooth: false, sym: false, connector: false };
    let nodes = vec![PNode::corner(60.0, 220.0), nd([140.0, 120.0], [140.0, 120.0], [180.0, 60.0]), nd([260.0, 120.0], [220.0, 60.0], [260.0, 120.0]), PNode::corner(340.0, 220.0)];
    VPath { subs: vec![SubPath { nodes, closed: false }] }
}

/// The checks' arrowhead drawn as a shape: five nodes (cusps, a symmetric and a smooth one),
/// curves, its tip on the right.
fn arrow_shape() -> VPath {
    let nd = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2], smooth: bool, sym: bool| PNode { p, cin, cout, smooth, sym, connector: false };
    let nodes = vec![
        nd([320.0, 150.0], [270.0, 168.0], [270.0, 132.0], false, false),
        nd([170.0, 80.0], [215.0, 100.0], [170.0, 80.0], false, false),
        nd([205.0, 150.0], [195.0, 120.0], [215.0, 180.0], true, true),
        nd([170.0, 220.0], [170.0, 220.0], [215.0, 200.0], false, false),
        nd([262.0, 178.0], [240.0, 188.0], [295.0, 163.0], true, false),
    ];
    VPath { subs: vec![SubPath { nodes, closed: true }] }
}

/// How far path `b` is from `a` scaled and moved onto it by their boxes, node for node (each part
/// either way round), handles too; infinite when their parts, nodes or kinds of node differ.
fn scaled_gap(a: &VPath, b: &VPath) -> f64 {
    let (ba, bb) = (kurbo::Shape::bounding_box(&a.to_bez()), kurbo::Shape::bounding_box(&b.to_bez()));
    if a.subs.len() != b.subs.len() || ba.width() <= 1e-12 {
        return f64::INFINITY;
    }
    let s = bb.width() / ba.width();
    let map = |q: [f64; 2]| [(q[0] - ba.x0) * s + bb.x0, (q[1] - ba.y0) * s + bb.y0];
    let mut worst = 0.0f64;
    for (sa, sb) in a.subs.iter().zip(&b.subs) {
        if sa.nodes.len() != sb.nodes.len() || sa.closed != sb.closed {
            return f64::INFINITY;
        }
        let gap = |x: &SubPath| {
            x.nodes.iter().zip(&sb.nodes).fold(0.0f64, |w, (p, q)| {
                if p.smooth != q.smooth || p.sym != q.sym || p.connector != q.connector {
                    return f64::INFINITY;
                }
                [(p.p, q.p), (p.cin, q.cin), (p.cout, q.cout)].iter().fold(w, |w, (u, v)| {
                    let m = map(*u);
                    w.max((m[0] - v[0]).hypot(m[1] - v[1]))
                })
            })
        };
        let mut back = sa.clone();
        reverse(&mut back);
        worst = worst.max(gap(sa).min(gap(&back)));
    }
    worst
}

/// The checks of node editing on the Lienzo: a box from inside a filled path, the arrow keys, the
/// chosen nodes' box, a stretch dragged, the Nodos buttons' names, an arrowhead from objects.
fn editing_checks() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let fill = Paint::Solid(Rgba::hex(0xA9D2F5));
    let line = StrokeStyle::solid(Rgba::hex(0x1C3D6E), 2.0);
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9;
    let turned = Xf::from(Affine::translate((200.0, 150.0)) * Affine::rotate(0.3) * Affine::scale_non_uniform(1.2, 0.9) * Affine::translate((-200.0, -150.0)));
    // 1. A filled path being edited: a press inside it starts a box (on it), its edge is a
    // stretch, off everything a box too (off it); the box chooses the nodes it covers.
    {
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Forma", blob(), fill.clone(), line.clone(), Xf::default());
        tab.sel = vec![id];
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
        let press = |p: Point| node_press(&tab, rect, 0, p, crate::canvas::page_to_screen(&tab, rect, 0, p));
        let inside = press(Point::new(210.0, 160.0)) == NodePress::Marquee { on: true };
        let mid = CubicBez::new(Point::new(260.0, 80.0), Point::new(260.0, 80.0), Point::new(320.0, 110.0), Point::new(320.0, 150.0)).eval(0.5);
        let edge = matches!(press(mid), NodePress::Segment(i, 0, 2, t) if i == id && (t - 0.5).abs() < 0.01);
        let off = press(Point::new(20.0, 20.0)) == NodePress::Marquee { on: false };
        let found = nodes_in_box(&tab, kurbo::Rect::from_points(Point::new(210.0, 160.0), Point::new(340.0, 60.0)), 0);
        let kept = placed(&tab, id) == Some(blob());
        out.push(("nodos: en un objeto con relleno, arrastrar desde dentro traza un recuadro que elige los nodos que cubre (no toma ni mueve el objeto); su borde es un tramo".into(), inside && edge && off && found == vec![(id, 0, 2), (id, 0, 3)] && kept));
    }
    // 2. The arrow keys: the chosen nodes of a turned and stretched path move as far on the page,
    // handles and all; the others and the object's placing stay. A shape's node too (it becomes
    // a path).
    {
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Forma", blob(), fill.clone(), line.clone(), turned);
        let e = tab.doc.new_id();
        tab.insert(0, Node::new(e, "Elipse", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 100.0, h: 60.0 }, fill: fill.clone(), stroke: line.clone(), xf: Xf::translate(20.0, 30.0), frame: false })));
        tab.sel = vec![id, e];
        let (before, ell) = (placed(&tab, id), placed(&tab, e));
        let d = kurbo::Vec2::new(3.0, 20.0);
        nudge_keys(&mut tab, &[(id, 0, 2), (id, 0, 3), (e, 0, 0)], d);
        let (after, ell2) = (placed(&tab, id), placed(&tab, e));
        let mut ok = matches!(tab.doc.get(id).map(|n| &n.kind), Some(Kind::Shape(s)) if s.xf == turned);
        if let (Some(b), Some(a), Some(eb), Some(ea)) = (before, after, ell, ell2) {
            for (i, (nb, na)) in b.subs[0].nodes.iter().zip(&a.subs[0].nodes).enumerate() {
                let m = if i == 2 || i == 3 { d } else { kurbo::Vec2::ZERO };
                ok &= [(nb.p, na.p), (nb.cin, na.cin), (nb.cout, na.cout)].iter().all(|(u, v)| (u[0] + m.x - v[0]).abs() < 1e-9 && (u[1] + m.y - v[1]).abs() < 1e-9);
            }
            ok &= near([eb.subs[0].nodes[0].p[0] + d.x, eb.subs[0].nodes[0].p[1] + d.y], ea.subs[0].nodes[0].p) && near(eb.subs[0].nodes[1].p, ea.subs[0].nodes[1].p);
            ok &= matches!(tab.doc.get(e).map(|n| &n.kind), Some(Kind::Shape(s)) if matches!(s.geom, Geom::Path(_)));
        } else {
            ok = false;
        }
        out.push(("nodos: las flechas mueven los nodos elegidos (con sus manejadores) lo mismo que a un objeto; el objeto no se mueve".into(), ok));
    }
    // 3. The chosen nodes' box: a corner handle scales from the opposite corner (⇧ in proportion,
    // ⌥ from the centre point), beside a corner they turn about the centre point (⇧ by 15°); on a
    // turned path only the chosen nodes change, handles and all.
    {
        let b = kurbo::Rect::new(0.0, 0.0, 100.0, 50.0);
        let pn = |p: Point| [p.x, p.y];
        let (m, sx, sy) = box_scale(b, 4, Point::new(150.0, 100.0), None, false);
        let corner = near(pn(m * Point::new(100.0, 50.0)), [150.0, 100.0]) && near(pn(m * Point::ZERO), [0.0, 0.0]) && (sx - 1.5).abs() < 1e-12 && (sy - 2.0).abs() < 1e-12;
        let (_, kx, ky) = box_scale(b, 4, Point::new(150.0, 60.0), None, true);
        let keep = (kx - 1.5).abs() < 1e-12 && (ky - 1.5).abs() < 1e-12;
        let (m2, ..) = box_scale(b, 3, Point::new(150.0, 25.0), Some(Point::new(50.0, 25.0)), false);
        let from_pivot = near(pn(m2 * Point::new(0.0, 10.0)), [-50.0, 10.0]) && near(pn(m2 * Point::new(50.0, 25.0)), [50.0, 25.0]);
        let (r, deg) = box_turn(Point::ZERO, Point::new(10.0, 0.0), Point::new(0.0, 10.0), false);
        let turn = (deg - 90.0).abs() < 1e-9 && near(pn(r * Point::new(5.0, 0.0)), [0.0, 5.0]);
        let steps = (box_turn(Point::ZERO, Point::new(10.0, 0.0), Point::new(10.0, 3.0), true).1 - 15.0).abs() < 1e-9;
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Forma", blob(), fill.clone(), line.clone(), turned);
        tab.sel = vec![id];
        let keys = [(id, 0, 1), (id, 0, 2)];
        let before = placed(&tab, id);
        let orig = originals(&tab, &keys);
        let pivot = Point::new(200.0, 100.0);
        let (q, _) = box_turn(pivot, pivot + kurbo::Vec2::new(10.0, 0.0), pivot + kurbo::Vec2::new(0.0, 10.0), false);
        transform_keys(&mut tab, &orig, &keys, q);
        let after = placed(&tab, id);
        let mut doc_ok = before.is_some() && after.is_some();
        if let (Some(b), Some(a)) = (before, after) {
            for (i, (nb, na)) in b.subs[0].nodes.iter().zip(&a.subs[0].nodes).enumerate() {
                let to = |u: [f64; 2]| if i == 1 || i == 2 { pn(q * Point::new(u[0], u[1])) } else { u };
                doc_ok &= [(nb.p, na.p), (nb.cin, na.cin), (nb.cout, na.cout)].iter().all(|(u, v)| (to(*u)[0] - v[0]).abs() < 1e-9 && (to(*u)[1] - v[1]).abs() < 1e-9);
            }
        }
        out.push(("nodos: la caja de los nodos elegidos (⌥ doble clic) los escala (⇧ en proporción, ⌥ desde el centro) y los gira alrededor de su centro (⇧ de 15° en 15°), con sus manejadores".into(), corner && keep && from_pivot && turn && steps && doc_ok));
    }
    // 4. A stretch dragged: a straight one moves parallel with its two nodes; a curved one bends
    // so the point held follows the pointer exactly, its nodes still; a smooth node keeps its
    // handles in line, a connector its handle along the line.
    {
        let q = |v: [f64; 2]| Point::new(v[0], v[1]);
        let cb = |p: &VPath, k: usize| {
            let n = &p.subs[0].nodes;
            CubicBez::new(q(n[k].p), q(n[k].cout), q(n[k + 1].cin), q(n[k + 1].p))
        };
        let mut a = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(0.0, 0.0), PNode::corner(100.0, 0.0), PNode { p: [200.0, 50.0], cin: [150.0, 80.0], cout: [200.0, 50.0], smooth: false, sym: false, connector: false }], closed: false }] };
        let third = a.subs[0].nodes[2];
        drag_segment(&mut a, 0, 0, 0.5, kurbo::Vec2::new(10.0, 30.0));
        let s = &a.subs[0].nodes;
        let straight = s[0].p == [10.0, 30.0] && s[1].p == [110.0, 30.0] && s[1].cout == s[1].p && s[2] == third;
        let curve = |n1: PNode| VPath { subs: vec![SubPath { nodes: vec![PNode { p: [0.0, 0.0], cin: [0.0, 0.0], cout: [30.0, -60.0], smooth: false, sym: false, connector: false }, n1, PNode { p: [400.0, 0.0], cin: [370.0, 60.0], cout: [400.0, 0.0], smooth: false, sym: false, connector: false }], closed: false }] };
        let mut worst = 0.0f64;
        let mut ok = straight;
        for (n1, t, d) in [
            (PNode { p: [200.0, 0.0], cin: [170.0, -60.0], cout: [200.0, 0.0], smooth: false, sym: false, connector: false }, 0.3, kurbo::Vec2::new(5.0, -40.0)),
            (PNode { p: [200.0, 0.0], cin: [170.0, -60.0], cout: [230.0, 60.0], smooth: true, sym: true, connector: false }, 0.6, kurbo::Vec2::new(0.0, 20.0)),
            (PNode { p: [200.0, 0.0], cin: [150.0, 0.0], cout: [200.0, 0.0], smooth: true, sym: false, connector: true }, 0.5, kurbo::Vec2::new(0.0, -30.0)),
        ] {
            let mut c = curve(n1);
            let target = cb(&c, 0).eval(t) + d;
            drag_segment(&mut c, 0, 0, t, d);
            worst = worst.max((cb(&c, 0).eval(t) - target).hypot());
            let m = c.subs[0].nodes[1];
            ok &= c.subs[0].nodes[0].p == [0.0, 0.0] && m.p == [200.0, 0.0] && c.subs[0].nodes[2] == curve(n1).subs[0].nodes[2];
            let (vi, vo) = ((m.cin[0] - m.p[0], m.cin[1] - m.p[1]), (m.cout[0] - m.p[0], m.cout[1] - m.p[1]));
            if n1.smooth && !n1.connector {
                ok &= (vi.0 * vo.1 - vi.1 * vo.0).abs() < 1e-9 && vi.0 * vo.0 + vi.1 * vo.1 < 0.0 && (vi.0.hypot(vi.1) - vo.0.hypot(vo.1)).abs() < 1e-9;
            }
            if n1.connector {
                ok &= m.cin[1].abs() < 1e-9 && m.cin[0] < 200.0 && m.cout == m.p;
            }
        }
        out.push((format!("nodos: arrastrar un tramo (recto: se mueve paralelo con sus dos nodos; curvo: se dobla y pasa bajo el puntero, desvío {worst:.1e} pt) no mueve el objeto"), ok && worst < 1e-9));
    }
    // 5. The Nodos buttons' names (their help says what they do).
    {
        use crate::palettes::NodeOp;
        let named = |o: NodeOp, name: &str, says: &str| NodeOp::ALL.iter().any(|x| x.0 == o && x.1 == name && x.2.contains(says));
        let ok = named(NodeOp::Join, "Unir", "Une los dos extremos") && named(NodeOp::Break, "Separar", "Abre el trayecto") && named(NodeOp::Close, "Cerrar", "tramo recto");
        out.push(("nodos: los botones se llaman «Unir», «Separar» y «Cerrar» y su ayuda dice lo que hacen".into(), ok));
    }
    // 6. An arrowhead from objects keeps their own nodes: the same nodes and kinds, the shape only
    // scaled and placed (a turned, stretched shape); a ring's hole stays a hole; lines without
    // fill make an arrowhead drawn as a line.
    {
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Punta", arrow_shape(), Paint::Solid(Rgba::hex(0xE8590C)), StrokeStyle::default(), turned);
        tab.sel = vec![id];
        let m = crate::arrowedit::selection_marker(&tab, "Punta 1");
        let page = placed(&tab, id);
        let gap = match (&m, &page) {
            (Ok(m), Some(p)) => scaled_gap(p, &m.path),
            _ => f64::INFINITY,
        };
        let same = m.as_ref().is_ok_and(|m| m.path.subs.iter().map(|s| s.nodes.len()).sum::<usize>() == 5 && !m.outline);
        // A ring: two circles one way round in one path (filled even-odd, a hole in the middle).
        let circle = |r: f64| VPath::from_bez(&kurbo::Shape::to_path(&kurbo::Circle::new((200.0, 150.0), r), 0.1)).subs;
        let mut ring = VPath { subs: circle(80.0) };
        ring.subs.extend(circle(40.0));
        let count = ring.subs.iter().map(|s| s.nodes.len()).sum::<usize>();
        let rid = add_shape(&mut tab, "Anillo", ring, fill.clone(), StrokeStyle::default(), Xf::default());
        tab.sel = vec![rid];
        let rm = crate::arrowedit::selection_marker(&tab, "Punta 2");
        let hole = rm.as_ref().is_ok_and(|m| {
            let b = m.path.to_bez();
            let bb = kurbo::Shape::bounding_box(&b);
            let c = bb.center();
            m.path.subs.iter().map(|s| s.nodes.len()).sum::<usize>() == count && kurbo::Shape::winding(&b, c) == 0 && kurbo::Shape::winding(&b, c + kurbo::Vec2::new(bb.width() * 0.375, 0.0)) != 0
        });
        // An open line without fill: drawn as a line, with its three nodes.
        let v = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(0.0, 0.0), PNode::corner(40.0, 20.0), PNode::corner(0.0, 40.0)], closed: false }] };
        let lid = add_shape(&mut tab, "Línea", v, Paint::None, StrokeStyle::solid(Rgba::BLACK, 3.0), Xf::default());
        tab.sel = vec![lid];
        let lm = crate::arrowedit::selection_marker(&tab, "Punta 3");
        let lined = lm.as_ref().is_ok_and(|m| m.outline && m.path.subs.len() == 1 && m.path.subs[0].nodes.len() == 3);
        out.push((format!("puntas: crear una punta de flecha con la selección conserva los nodos del objeto (5 → {}, los mismos tipos; forma solo escalada, desvío {gap:.1e}); el hueco de un anillo sigue hueco; una línea sin relleno da una punta de línea", m.as_ref().map(|m| m.path.subs.iter().map(|s| s.nodes.len()).sum::<usize>()).unwrap_or(0)), same && gap < 1e-9 && hole && lined));
    }
    out
}

/// The compound path of the checks of «Unir» and «Cerrar»: two open parts, a curve and a line
/// with a curve, part B placed so that its first node lies `gap` from part A's last one.
fn two_parts(gap: f64) -> VPath {
    let nd = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2]| PNode { p, cin, cout, smooth: false, sym: false, connector: false };
    let a = SubPath { nodes: vec![nd([60.0, 220.0], [60.0, 220.0], [70.0, 120.0]), nd([200.0, 150.0], [150.0, 90.0], [200.0, 150.0])], closed: false };
    let b = SubPath { nodes: vec![nd([200.0 + gap, 150.0], [200.0 + gap, 150.0], [200.0 + gap, 150.0]), PNode::corner(280.0, 230.0), nd([350.0, 120.0], [330.0, 200.0], [350.0, 120.0])], closed: false };
    VPath { subs: vec![a, b] }
}

/// The checks of the node editing requests: a double click on a stretch adds a node there, «Unir»
/// on nodes lying on each other, «Cerrar» on two ends of two parts, the outline drawn smooth.
fn request_checks() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let line = StrokeStyle::solid(Rgba::hex(0x1C3D6E), 2.0);
    let q = |v: [f64; 2]| Point::new(v[0], v[1]);
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
    // 1. A double click on a stretch: the stretch under the pointer, cut there; the path's shape
    // as it was. A curve gets a smooth node on it, a straight stretch a corner on the line, a
    // closed path's last stretch a node at the end of the list.
    {
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Curva", tramo_path(), Paint::None, line.clone(), Xf::from(Affine::translate((10.0, -20.0)) * Affine::scale(1.1)));
        let blob_id = add_shape(&mut tab, "Forma", blob(), Paint::None, line.clone(), Xf::default());
        tab.sel = vec![id];
        let path = tramo_path();
        let n = &path.subs[0].nodes;
        let xf = Affine::translate((10.0, -20.0)) * Affine::scale(1.1);
        let at_page = |p: Point| crate::canvas::page_to_screen(&tab, rect, 0, xf * p);
        // On the curve, 37% along it.
        let curve = CubicBez::new(q(n[1].p), q(n[1].cout), q(n[2].cin), q(n[2].p));
        let found = segment_at(&tab, rect, at_page(curve.eval(0.37)));
        let mut p1 = path.clone();
        let k1 = found.and_then(|(_, s, k, t)| split_at(&mut p1, s, k, t));
        let new1 = k1.and_then(|k| p1.subs[0].nodes.get(k)).copied();
        let on_curve = found.is_some_and(|f| f.0 == id && f.2 == 1 && (f.3 - 0.37).abs() < 1e-3) && new1.is_some_and(|m| m.smooth && !m.sym && (q(m.p) - curve.eval(found.map_or(0.0, |f| f.3))).hypot() < 1e-9);
        let dev1 = deviation(&path, &p1);
        // On the first, straight stretch, halfway.
        let mut p2 = path.clone();
        let mid = q(n[0].p).midpoint(q(n[1].p));
        let found2 = segment_at(&tab, rect, at_page(mid));
        let k2 = found2.and_then(|(_, s, k, t)| split_at(&mut p2, s, k, t));
        let new2 = k2.and_then(|k| p2.subs[0].nodes.get(k)).copied();
        let corner = new2.is_some_and(|m| !m.smooth && m.cin == m.p && m.cout == m.p && (q(m.p) - mid).hypot() < 0.05) && p2.subs[0].nodes[0].cout == p2.subs[0].nodes[0].p;
        let dev2 = deviation(&path, &p2);
        // A closed shape's last stretch (from its last node back to the first).
        tab.sel = vec![blob_id];
        let b = blob();
        let bn = &b.subs[0].nodes;
        let last = CubicBez::new(q(bn[5].p), q(bn[5].cout), q(bn[0].cin), q(bn[0].p));
        let found3 = segment_at(&tab, rect, crate::canvas::page_to_screen(&tab, rect, 0, last.eval(0.5)));
        let mut p3 = b.clone();
        let k3 = found3.and_then(|(_, s, k, t)| split_at(&mut p3, s, k, t));
        let closing = found3.is_some_and(|f| f.2 == 5) && k3 == Some(6) && p3.subs[0].closed && p3.subs[0].nodes.len() == 7;
        let dev3 = deviation(&b, &p3);
        let ok = on_curve && corner && closing && k1 == Some(2) && k2 == Some(1) && dev1 < 1e-6 && dev2 < 1e-6 && dev3 < 1e-6;
        out.push((format!("nodos: doble clic en un tramo añade un nodo donde se hizo (curva: nodo suavizado sobre ella; recto: esquina sobre la línea; el tramo que cierra una forma), la forma igual (desvíos {dev1:.1e}, {dev2:.1e}, {dev3:.1e} pt)"), ok));
    }
    // 2. «Unir» on two end nodes lying on each other, of two parts of one path that don't meet
    // (every way round), when a click chose only one of them: the other is found and the two
    // join there, one node fewer, the curves and lines as they were.
    {
        let mut ok = true;
        let mut worst = 0.0f64;
        for (ra, rb) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut p = two_parts(0.0);
            if ra {
                reverse(&mut p.subs[0]);
            }
            if rb {
                reverse(&mut p.subs[1]);
            }
            let before = p.clone();
            let mut tab = check_tab();
            let id = add_shape(&mut tab, "Trazado compuesto", p.clone(), Paint::None, line.clone(), Xf::default());
            tab.sel = vec![id];
            let ka = (id, 0, if ra { 0 } else { 1 });
            let kb = (id, 1, if rb { 2 } else { 0 });
            let partner = overlapping_end_in(&tab, ka);
            let beneath = nodes_lying_on(&tab, rect, ka);
            ok &= partner == Some(kb) && beneath == vec![kb];
            let joined = partner.and_then(|b| join_ends(&mut p, (ka.1, ka.2), (b.1, b.2)));
            ok &= joined.is_some() && p.subs.len() == 1 && p.subs[0].nodes.len() == 4;
            ok &= joined.and_then(|(s, i)| p.subs.get(s).and_then(|sp| sp.nodes.get(i))).is_some_and(|nd| nd.p == [200.0, 150.0] && !nd.smooth);
            worst = worst.max(deviation(&before, &p));
        }
        // Nearly on each other (half a point apart at 100%): still the same node to the eye.
        let mut tab = check_tab();
        let id = add_shape(&mut tab, "Trazado compuesto", two_parts(0.5), Paint::None, line.clone(), Xf::default());
        tab.sel = vec![id];
        let near = overlapping_end_in(&tab, (id, 0, 1)) == Some((id, 1, 0));
        // Far apart: none.
        let id2 = add_shape(&mut tab, "Otro", two_parts(30.0), Paint::None, line.clone(), Xf::default());
        tab.sel = vec![id2];
        let far = overlapping_end_in(&tab, (id2, 0, 1)).is_none();
        out.push((format!("nodos: «Unir» en dos nodos superpuestos de partes que no se tocan (elegido uno con un clic, o los dos) los une ahí, un nodo menos, las curvas y rectas iguales (desvío {worst:.1e} pt)"), ok && near && far && worst < 1e-6));
    }
    // 3. «Cerrar» on two ends of two parts of a compound path (every way round, and of two
    // paths): a straight stretch joins exactly those two nodes; the parts' curves stay.
    {
        let mut ok = true;
        let mut worst = 0.0f64;
        for (ra, rb) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut p = two_parts(60.0);
            if ra {
                reverse(&mut p.subs[0]);
            }
            if rb {
                reverse(&mut p.subs[1]);
            }
            let before = p.clone();
            // Part A's node at (200, 150) and part B's at (260, 150).
            let ka = (0, if ra { 0 } else { 1 });
            let kb = (1, if rb { 2 } else { 0 });
            let (pa, pb) = (p.subs[ka.0].nodes[ka.1].p, p.subs[kb.0].nodes[kb.1].p);
            let done = connect_ends(&mut p, ka, kb);
            let Some((na, nb)) = done else {
                ok = false;
                continue;
            };
            let s = &p.subs[0].nodes;
            ok &= p.subs.len() == 1 && s.len() == 5 && na.0 == 0 && nb.0 == 0 && s[na.1].p == pa && s[nb.1].p == pb && (na.1 as i64 - nb.1 as i64).abs() == 1;
            // The stretch between them is straight.
            let (first, second) = if na.1 < nb.1 { (s[na.1], s[nb.1]) } else { (s[nb.1], s[na.1]) };
            ok &= first.cout == first.p && second.cin == second.p;
            // Part A runs the way it did.
            let at: Vec<Option<usize>> = before.subs[0].nodes.iter().map(|m| s.iter().position(|x| x.p == m.p)).collect();
            ok &= at.windows(2).all(|w| matches!((w[0], w[1]), (Some(i), Some(j)) if j == i + 1));
            let mut with_line = before.clone();
            with_line.subs.push(SubPath { nodes: vec![PNode::corner(pa[0], pa[1]), PNode::corner(pb[0], pb[1])], closed: false });
            worst = worst.max(deviation(&with_line, &p));
        }
        // The two ends of one part: it closes with a straight stretch.
        let mut one = two_parts(60.0);
        let open = one.subs[1].clone();
        let closes = connect_ends(&mut one, (1, 0), (1, 2)).is_some() && one.subs[1].closed && one.subs[1].nodes.len() == 3;
        let mut shut = open.clone();
        shut.closed = true;
        let same = deviation(&VPath { subs: vec![shut] }, &VPath { subs: vec![one.subs[1].clone()] }) < 1e-6;
        // Two paths: the second one's part comes into the first, placed as it was.
        let mut tab = check_tab();
        let parts = two_parts(60.0);
        let a = add_shape(&mut tab, "A", VPath { subs: vec![parts.subs[0].clone()] }, Paint::None, line.clone(), Xf::default());
        let moved = Affine::translate((40.0, 10.0));
        let b_path = VPath { subs: parts_into(&VPath { subs: vec![parts.subs[1].clone()] }, Affine::IDENTITY, moved) };
        let b = add_shape(&mut tab, "B", b_path, Paint::None, line.clone(), Xf::from(moved));
        tab.sel = vec![a, b];
        let two = pair_in_one(&tab, (a, 0, 1), (b, 0, 0)).and_then(|(mut p, kb)| connect_ends(&mut p, (0, 1), kb).map(|k| (p, k)));
        let two_ok = two.as_ref().is_some_and(|(p, _)| p.subs.len() == 1 && p.subs[0].nodes.len() == 5 && p.subs[0].nodes[2].p == [260.0, 150.0]);
        out.push((format!("nodos: «Cerrar» con dos extremos de partes distintas de un trazado compuesto (o de dos trazados) los une con un tramo recto entre esos dos nodos; las curvas iguales (desvío {worst:.1e} pt); los dos extremos de una parte la cierran"), ok && worst < 1e-6 && closes && same && two_ok));
    }
    // 4. The outline of a path being edited follows its curves at any zoom: drawn flattened on
    // the screen (a tenth of a point from the curve), not as pieces flattened in the page's units
    // and then enlarged.
    {
        let circle = kurbo::Shape::to_path(&kurbo::Circle::new((50.0, 50.0), 40.0), 1e-5);
        let mut worst = 0.0f64;
        let mut before = 0.0f64;
        for zoom in [1.0, 4.0, 16.0, 64.0] {
            let a = Affine::translate((30.0, 20.0)) * Affine::scale(zoom);
            let c = a * Point::new(50.0, 50.0);
            let r = 40.0 * zoom;
            let far = |pts: &[Pos2]| {
                // The farthest the polyline strays from the circle, at the middle of each piece.
                pts.windows(2).map(|w| ((Point::new(((w[0].x + w[1].x) / 2.0) as f64, ((w[0].y + w[1].y) / 2.0) as f64) - c).hypot() - r).abs()).fold(0.0, f64::max)
            };
            for l in crate::canvas::bez_to_screen(a, &circle) {
                worst = worst.max(far(&l));
            }
            // As it was drawn before: flattened a quarter of a point from the curve on the page.
            let mut old: Vec<Pos2> = vec![];
            kurbo::flatten(circle.iter(), 0.25, |el| {
                if let kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) = el {
                    let s = a * p;
                    old.push(Pos2::new(s.x as f32, s.y as f32));
                }
            });
            before = before.max(far(&old));
        }
        out.push((format!("nodos: el contorno en edición de nodos sigue la curva a cualquier zoom (hasta 6400 %: desvío {worst:.2} pt de pantalla; antes {before:.1} pt)"), worst < 0.2 && before > 5.0));
    }
    out
}

/// The checks of ⇧ (0°, 45° and 90°) and of the Nodos buttons on several chosen nodes at once.
fn many_nodes_checks() -> Vec<(String, bool)> {
    use crate::palettes::NodeOp;
    let mut out: Vec<(String, bool)> = vec![];
    // 1. ⇧: every direction goes to the nearest multiple of 45° (across, down or diagonal), as
    // far along it as the pointer (2026-12-27).
    {
        let start = Point::new(120.0, 80.0);
        let mut worst = 0.0f64;
        let mut ok = true;
        for i in 0..100 {
            let a = (i as f64 * 7.3 + 0.4).to_radians();
            let p = start + kurbo::Vec2::new(a.cos(), a.sin()) * (40.0 + i as f64);
            let q = in_steps_of_45(start, p) - start;
            let deg = q.y.atan2(q.x).to_degrees();
            let off = (deg / 45.0 - (deg / 45.0).round()).abs() * 45.0;
            let turn = ((deg - a.to_degrees()).rem_euclid(360.0) + 180.0).rem_euclid(360.0) - 180.0;
            worst = worst.max(off);
            ok &= turn.abs() <= 22.5 + 1e-9 && (q.hypot() - (40.0 + i as f64) * turn.to_radians().cos()).abs() < 1e-9;
        }
        let d = in_steps_of_45(start, start + kurbo::Vec2::new(100.0, 58.0)) - start;
        let diagonal = (d.y.atan2(d.x).to_degrees() - 45.0).abs() < 1e-9;
        let d = in_steps_of_45(start, start + kurbo::Vec2::new(100.0, 12.0)) - start;
        let across = d.y.abs() < 1e-9 && (d.x - 100.0).abs() < 1e-9;
        out.push((format!("nodos: con ⇧ el nodo (o los elegidos) va a 0°, 45° o 90° (desvío {worst:.1e}°; 30° → 45°, 7° → 0°)"), ok && worst < 1e-9 && diagonal && across && in_steps_of_45(start, start) == start));
    }
    // 2. Three nodes of a closed shape chosen (1, 2 and 4): each button acts on all three.
    {
        let b = blob();
        let chosen = [(0, 1), (0, 2), (0, 4)];
        let run = |op: NodeOp| {
            let mut p = b.clone();
            let keep = op_on_nodes(&mut p, &chosen, op);
            (p, keep)
        };
        let others_same = |p: &VPath| [0, 3, 5].iter().all(|k| p.subs[0].nodes[*k] == b.subs[0].nodes[*k]);
        let (cusp, _) = run(NodeOp::Cusp);
        let (smooth, _) = run(NodeOp::Smooth);
        let (sym, _) = run(NodeOp::Symmetric);
        let types = chosen.iter().all(|k| !cusp.subs[0].nodes[k.1].smooth && smooth.subs[0].nodes[k.1].smooth && sym.subs[0].nodes[k.1].sym) && [&cusp, &smooth, &sym].iter().all(|p| others_same(p));
        // Añadir nodo: on the stretch between the chosen 1 and 2, and on the one leaving 4.
        let (added, new) = run(NodeOp::Add);
        let add = added.subs[0].nodes.len() == 8 && new == vec![(0, 2), (0, 6)] && deviation(&b, &added) < 1e-6;
        let (deleted, left) = run(NodeOp::Delete);
        let del = deleted.subs[0].nodes.len() == 3 && left.is_empty() && [0, 3, 5].iter().enumerate().all(|(i, k)| deleted.subs[0].nodes[i].p == b.subs[0].nodes[*k].p);
        let (line, _) = run(NodeOp::ToLine);
        let n = &line.subs[0].nodes;
        let straight = n[1].cout == n[1].p && n[2].cin == n[2].p && n[4].cout == n[4].p && n[5].cin == n[5].p && n[0].cout == b.subs[0].nodes[0].cout && n[2].cout == b.subs[0].nodes[2].cout;
        let mut poly = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(60.0, 60.0), PNode::corner(200.0, 40.0), PNode::corner(300.0, 150.0), PNode::corner(80.0, 240.0)], closed: true }] };
        op_on_nodes(&mut poly, &[(0, 0), (0, 1), (0, 2)], NodeOp::ToCurve);
        let pn = &poly.subs[0].nodes;
        let curved = pn[0].cout != pn[0].p && pn[1].cin != pn[1].p && pn[1].cout != pn[1].p && pn[2].cin != pn[2].p && pn[2].cout == pn[2].p && pn[3].cin == pn[3].p;
        // Separar: the closed shape opens at 1 and is cut at 2 and 4: three open parts, the same
        // outline; the nodes where it was opened stay chosen.
        let (cut, starts) = run(NodeOp::Break);
        let sep = cut.subs.len() == 3 && cut.subs.iter().all(|s| !s.closed) && cut.subs.iter().map(|s| s.nodes.len()).collect::<Vec<_>>() == vec![2, 3, 4] && starts == vec![(0, 0), (1, 0), (2, 0)] && deviation(&b, &cut) < 1e-9;
        // An open line cut at its two middle nodes: three parts.
        let mut open = tramo_path();
        let s2 = op_on_nodes(&mut open, &[(0, 1), (0, 2)], NodeOp::Break);
        let sep2 = open.subs.len() == 3 && s2 == vec![(1, 0), (2, 0)] && deviation(&tramo_path(), &open) < 1e-9;
        out.push((format!("nodos: con varios nodos elegidos, Cúspide, Suavizado, Simétrico, Añadir nodo, Borrar nodo, A línea, A curva y Separar actúan en todos (tipos {}, añadir {}, borrar {}, a línea {}, a curva {}, separar {} y {})", types, add, del, straight, curved, sep, sep2), types && add && del && straight && curved && sep && sep2));
    }
    out
}

/// The window checks of the Pen and the node operations, YADESIGN_TEST=pluma:…:
/// - `pluma:keys`: six nodes drawn with the Pen (a click, a drag, one with ⇧, one with ⌥ pressed
///   during the drag, one with ⌘, a click), the path closed on its first node, then shown in node
///   editing; the nodes' types are printed.
/// - `pluma:close`: the same nodes, the pointer then resting on the first node (the close cue).
/// - `pluma:closedrag`: the same nodes, then a drag with ⇧ on the first node (it closes, the
///   first node symmetric).
/// - `pluma:nodes`: a path in node editing with a node chosen (the «Nodos» section); whatever of
///   it runs past the options bar is printed.
/// - `pluma:join`: two open paths whose ends lie on each other, both in node editing, a box
///   drawn round those ends, then «Unir».
/// - `pluma:recuadro`: a filled shape in node editing: a box dragged from inside it chooses two
///   nodes, a click inside lets them go, the box again, then one with ⇧ held for the picture.
/// - `pluma:flechas`: two nodes of a turned shape chosen, → three times and ⇧↓ twice.
/// - `pluma:caja`: three nodes chosen, ⌥ double click on one (their box), its centre point
///   dragged, its right handle dragged out, a turn of 30° from beside a corner, the pointer then
///   beside another corner. `pluma:cajafin`: the box, Esc, the box again, a click inside.
/// - `pluma:tramo`: a line's straight stretch dragged down, then its curve dragged up.
/// - `pluma:punta`: an arrowhead made from a shape of five nodes, on a line's end, its editor open.
/// Each prints what it found (PLUMA_…).
fn test() -> String {
    std::env::var("YADESIGN_TEST").ok().filter(|t| t.starts_with("pluma:")).unwrap_or_default()
}

/// The six nodes the Pen draws in the checks (the page's points): where each starts, where its
/// drag goes (halfway, then the end) and the keys held during the drag.
fn pen_plan() -> [(u64, (f64, f64), Option<((f64, f64), (f64, f64))>, M2); 6] {
    use egui::Modifiers as M;
    [
        (40, (60.0, 200.0), None, (M::NONE, M::NONE)),
        (60, (140.0, 90.0), Some(((170.0, 90.0), (200.0, 90.0))), (M::NONE, M::NONE)),
        (85, (240.0, 200.0), Some(((265.0, 200.0), (290.0, 200.0))), (M::SHIFT, M::SHIFT)),
        (110, (330.0, 110.0), Some(((370.0, 110.0), (320.0, 40.0))), (M::NONE, M::ALT)),
        (135, (260.0, 255.0), Some(((235.0, 262.0), (210.0, 270.0))), (M::COMMAND, M::COMMAND)),
        (160, (110.0, 250.0), None, (M::NONE, M::NONE)),
    ]
}
type M2 = (egui::Modifiers, egui::Modifiers);

impl App {
    /// The checks' pointer and keys, frame by frame (a sixtieth of a second each).
    pub(crate) fn pen_test_input(&mut self, raw: &mut egui::RawInput) {
        if self.node_test_input(raw) || self.request_test_input(raw) || self.many_test_input(raw) || self.char_test_input(raw) {
            return;
        }
        let test = test();
        if !matches!(test.as_str(), "pluma:keys" | "pluma:close" | "pluma:closedrag" | "pluma:join") {
            return;
        }
        raw.time = Some(self.frame_no as f64 / 60.0);
        let Some(tab) = self.tab() else { return };
        let rect = self.canvas_rect;
        let at = |p: (f64, f64)| crate::canvas::page_to_screen(tab, rect, 0, Point::new(p.0, p.1));
        let f = self.frame_no;
        let mut ev: Vec<egui::Event> = vec![];
        let mut mods = egui::Modifiers::NONE;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        // A drag from `a` through `m` to `b` starting at frame f0, the keys `k` held from its
        // third frame (first half) and from its middle on (second half).
        let drag = |f0: u64, a: Pos2, m: Pos2, b: Pos2, k: M2, ev: &mut Vec<egui::Event>, mods: &mut egui::Modifiers| {
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 {
                ev.push(button(a, true));
            } else if f > f0 + 1 && f <= f0 + 11 {
                let t = (f - f0 - 1) as f32 / 5.0;
                ev.push(egui::Event::PointerMoved(if t <= 1.0 { a + (m - a) * t } else { m + (b - m) * (t - 1.0) }));
            } else if f == f0 + 12 {
                ev.push(egui::Event::PointerMoved(b));
                ev.push(button(b, false));
            }
            if f >= f0 + 3 && f <= f0 + 6 {
                *mods = k.0;
            } else if f > f0 + 6 && f <= f0 + 12 {
                *mods = k.1;
            }
        };
        if test == "pluma:join" {
            // A box from above right of the ends to below left of them.
            drag(60, at((235.0, 120.0)), at((205.0, 148.0)), at((175.0, 175.0)), (egui::Modifiers::NONE, egui::Modifiers::NONE), &mut ev, &mut mods);
        } else {
            for (f0, p, d, k) in pen_plan() {
                match d {
                    Some((m, e)) => drag(f0, at(p), at(m), at(e), k, &mut ev, &mut mods),
                    None => {
                        if f == f0 {
                            ev.push(egui::Event::PointerMoved(at(p)));
                        } else if f == f0 + 1 {
                            ev.push(button(at(p), true));
                        } else if f == f0 + 2 {
                            ev.push(button(at(p), false));
                        }
                    }
                }
            }
            // Then on the first node: resting there, a click or a drag with ⇧.
            let first = at((60.0, 200.0));
            match test.as_str() {
                "pluma:close" if f >= 185 && f % 3 == 0 => ev.push(egui::Event::PointerMoved(first + Vec2::new(3.0, 2.0))),
                "pluma:keys" if f == 185 => ev.push(egui::Event::PointerMoved(first)),
                "pluma:keys" if f == 186 => ev.push(button(first, true)),
                "pluma:keys" if f == 187 => ev.push(button(first, false)),
                "pluma:closedrag" => {
                    let e = first + Vec2::new(60.0, 40.0);
                    drag(185, first, first + (e - first) * 0.5, e, (egui::Modifiers::SHIFT, egui::Modifiers::SHIFT), &mut ev, &mut mods);
                }
                _ => {}
            }
        }
        for e in &mut ev {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                *modifiers = mods;
            }
        }
        raw.events.push(egui::Event::ModifiersChanged(mods));
        raw.events.extend(ev);
    }

    /// The checks' documents, tools and reports.
    pub(crate) fn pen_test_step(&mut self) {
        if self.node_test_step() || self.request_test_step() || self.many_test_step() || self.char_test_step() {
            return;
        }
        let test = test();
        if test.is_empty() {
            return;
        }
        let f = self.frame_no;
        if f == 20 {
            let nd = crate::sample::NewDoc {
                title: "Pluma".into(),
                kind: DocKind::Vector,
                w: 400.0,
                h: 300.0,
                pages: 1,
                facing: false,
                margins: 0.0,
                columns: 1,
                gutter: 0.0,
                bleed: 0.0,
                dpi: 300.0,
                unit: Unit::Pt,
                color: ColorMode::Rgb,
                profile: None,
                transparent: false,
            };
            let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
            let q = |p: [f64; 2], cin: [f64; 2], cout: [f64; 2]| PNode { p, cin, cout, smooth: false, sym: false, connector: false };
            let curve = |tab: &mut DocTab, nodes: Vec<PNode>, xf: Xf| {
                let id = tab.doc.new_id();
                let stroke = StrokeStyle::solid(Rgba::BLACK, 2.0);
                tab.insert(0, Node::new(id, "Curva", Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: vec![SubPath { nodes, closed: false }] }), fill: Paint::None, stroke, xf, frame: false })));
                id
            };
            let mut node_sel = None;
            match test.as_str() {
                "pluma:nodes" => {
                    let id = curve(&mut tab, vec![q([50.0, 220.0], [50.0, 220.0], [80.0, 80.0]), q([180.0, 120.0], [130.0, 150.0], [230.0, 90.0]), q([280.0, 200.0], [250.0, 160.0], [310.0, 240.0]), q([360.0, 90.0], [340.0, 140.0], [360.0, 90.0])], Xf::default());
                    tab.sel = vec![id];
                    node_sel = Some((id, 0, 1));
                    if let Ok(mut at) = crate::theme::OVERFLOW_AT.lock() {
                        *at = "pluma:nodes".into();
                    }
                }
                "pluma:join" => {
                    // The second path is placed 100 right and 50 down: its first node lies on the
                    // first path's last one, at (200, 150).
                    let a = curve(&mut tab, vec![q([60.0, 200.0], [60.0, 200.0], [80.0, 100.0]), q([200.0, 150.0], [140.0, 80.0], [200.0, 150.0])], Xf::default());
                    let b = curve(&mut tab, vec![q([100.0, 100.0], [100.0, 100.0], [140.0, 160.0]), q([240.0, 50.0], [220.0, 140.0], [240.0, 50.0])], Xf::translate(100.0, 50.0));
                    tab.sel = vec![a, b];
                }
                _ => tab.sel.clear(),
            }
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            let tool = if matches!(test.as_str(), "pluma:nodes" | "pluma:join") { crate::tools::Tool::Node } else { crate::tools::Tool::Pen };
            self.set_tool(tool);
            self.node_sel = node_sel;
            self.node_more.clear();
        }
        match (test.as_str(), f) {
            ("pluma:keys" | "pluma:closedrag", 215) => {
                // The closed path in node editing, its nodes' types in view.
                self.set_tool(crate::tools::Tool::Node);
            }
            ("pluma:keys" | "pluma:closedrag", 230) => {
                let tab = self.tab();
                let path = tab.and_then(|t| t.sel.first().and_then(|id| t.doc.get(*id))).and_then(|n| if let Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) = &n.kind { Some(p.clone()) } else { None });
                if let Some(p) = path {
                    let name = |n: &PNode| {
                        if !n.smooth && n.cin == n.p && n.cout == n.p {
                            "esquina"
                        } else if !n.smooth {
                            "cúspide"
                        } else if n.sym {
                            "simétrico"
                        } else {
                            "suavizado"
                        }
                    };
                    let sub = &p.subs[0];
                    let names: Vec<&str> = sub.nodes.iter().map(name).collect();
                    println!("PLUMA_NODOS: {} · cerrada: {}", names.join(", "), if sub.closed { "sí" } else { "no" });
                    if let Some(n) = sub.nodes.first() {
                        println!("PLUMA_PRIMERO: {} entrada ({:.1}, {:.1}) salida ({:.1}, {:.1})", name(n), n.cin[0], n.cin[1], n.cout[0], n.cout[1]);
                    }
                } else {
                    println!("PLUMA_NODOS: sin trayecto");
                }
            }
            ("pluma:join", 100) => {
                let tab = self.tab();
                let placed = |id: u64| -> Option<VPath> {
                    match &tab?.doc.get(id)?.kind {
                        Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }) => Some(VPath { subs: parts_into(p, xf.a(), Affine::IDENTITY) }),
                        _ => None,
                    }
                };
                let ids: Vec<u64> = tab.map(|t| t.sel.clone()).unwrap_or_default();
                let mut before = VPath::default();
                for id in &ids {
                    if let Some(p) = placed(*id) {
                        before.subs.extend(p.subs);
                    }
                }
                let chosen = self.chosen_keys().len();
                let ok = self.join_chosen();
                let after = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                let tab = self.tab();
                let placed = |id: u64| -> Option<VPath> {
                    match &tab?.doc.get(id)?.kind {
                        Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }) => Some(VPath { subs: parts_into(p, xf.a(), Affine::IDENTITY) }),
                        _ => None,
                    }
                };
                let joined = after.first().and_then(|id| placed(*id));
                let (parts, nodes) = joined.as_ref().map(|p| (p.subs.len(), p.subs.iter().map(|s| s.nodes.len()).sum::<usize>())).unwrap_or((0, 0));
                let dev = joined.as_ref().map(|p| deviation(&before, p)).unwrap_or(f64::INFINITY);
                println!("PLUMA_UNIR: elegidos {chosen}, unidos {ok}, trayectos {} → {}, partes {parts}, nodos {nodes}, desvío {dev:.6} pt", ids.len(), after.len());
            }
            ("pluma:nodes", 200) => {
                let over: Vec<String> = crate::theme::OVERFLOWS.lock().map(|v| v.iter().filter(|(a, ..)| a == "pluma:nodes").map(|(_, w, o)| format!("{w} +{o:.1}")).collect()).unwrap_or_default();
                println!("PLUMA_NODOS_DESBORDE: {}", if over.is_empty() { "ninguno".to_string() } else { over.join(", ") });
            }
            _ => {}
        }
    }
}

/// The node editing checks run in the window (YADESIGN_TEST=pluma:recuadro, …; see test()).
const NODE_TESTS: [&str; 6] = ["pluma:recuadro", "pluma:flechas", "pluma:caja", "pluma:cajafin", "pluma:tramo", "pluma:punta"];

/// What the node editing checks keep between frames: the nodes before a step (page units), where
/// along a stretch it was held, and the two points of a drag planned on the chosen nodes' box
/// (with the frame it begins).
static KEEP: std::sync::Mutex<Option<VPath>> = std::sync::Mutex::new(None);
static HELD: std::sync::Mutex<Option<f64>> = std::sync::Mutex::new(None);
static PLAN: std::sync::Mutex<Option<(u64, Pos2, Pos2)>> = std::sync::Mutex::new(None);

/// The turned shapes' placing in the window checks.
fn turned_xf() -> Xf {
    Xf::from(Affine::translate((200.0, 150.0)) * Affine::rotate(0.26) * Affine::scale(0.9) * Affine::translate((-200.0, -150.0)))
}

impl App {
    /// The pointer and keys of the node editing checks, frame by frame (a sixtieth of a second
    /// each). True when the test is one of them.
    fn node_test_input(&mut self, raw: &mut egui::RawInput) -> bool {
        use egui::Modifiers as M;
        let test = test();
        if !NODE_TESTS.contains(&test.as_str()) {
            return false;
        }
        raw.time = Some(self.frame_no as f64 / 60.0);
        let Some(tab) = self.tab() else { return true };
        let rect = self.canvas_rect;
        let at = |p: (f64, f64)| crate::canvas::page_to_screen(tab, rect, 0, Point::new(p.0, p.1));
        let f = self.frame_no;
        let mut ev: Vec<egui::Event> = vec![];
        let mut mods = M::NONE;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: M::NONE };
        // A drag from `a` to `b` from frame f0, keys `k` held; let go at f0 + 12 unless `hold`.
        let drag = |f0: u64, a: Pos2, b: Pos2, k: M, hold: bool, ev: &mut Vec<egui::Event>, mods: &mut M| {
            if f >= f0 && (hold || f <= f0 + 12) {
                *mods = k;
            }
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 {
                ev.push(button(a, true));
            } else if f > f0 + 1 && f <= f0 + 11 {
                ev.push(egui::Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / 10.0)));
            } else if f == f0 + 12 {
                ev.push(egui::Event::PointerMoved(b));
                if !hold {
                    ev.push(button(b, false));
                }
            }
        };
        // A click at `a` from frame f0, keys `k` held (`double`: another one three frames later).
        let click = |f0: u64, a: Pos2, k: M, double: bool, ev: &mut Vec<egui::Event>, mods: &mut M| {
            if f >= f0 && f <= f0 + 6 {
                *mods = k;
            }
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 || (double && f == f0 + 4) {
                ev.push(button(a, true));
            } else if f == f0 + 2 || (double && f == f0 + 5) {
                ev.push(button(a, false));
            }
        };
        let key = |f0: u64, k: egui::Key, m: M, ev: &mut Vec<egui::Event>, mods: &mut M| {
            if f == f0 || f == f0 + 1 {
                *mods = m;
                ev.push(egui::Event::Key { key: k, physical_key: None, pressed: f == f0, repeat: false, modifiers: m });
            }
        };
        // The chosen nodes' box on the screen now: its handles, centre point and middle.
        let bx = self.node_box_screen(rect).map(|(c, pivot, ..)| (crate::tools::quad_handles(&c), pivot, crate::tools::quad_center(&c)));
        // A drag's two points taken from the box when it begins (frame f0), kept to its end.
        let planned = |f0: u64, make: Option<(Pos2, Pos2)>| -> Option<(Pos2, Pos2)> {
            let mut keep = PLAN.lock().ok()?;
            if f == f0 {
                *keep = make.map(|(a, b)| (f0, a, b));
            }
            let k = *keep;
            k.filter(|k| k.0 == f0 && f >= f0 && f <= f0 + 12).map(|k| (k.1, k.2))
        };
        match test.as_str() {
            "pluma:recuadro" => {
                drag(40, at((210.0, 160.0)), at((340.0, 60.0)), M::NONE, false, &mut ev, &mut mods);
                click(90, at((205.0, 140.0)), M::NONE, false, &mut ev, &mut mods);
                drag(120, at((210.0, 160.0)), at((340.0, 60.0)), M::NONE, false, &mut ev, &mut mods);
                drag(200, at((185.0, 175.0)), at((80.0, 245.0)), M::SHIFT, true, &mut ev, &mut mods);
            }
            "pluma:flechas" => {
                for f0 in [40, 43, 46] {
                    key(f0, egui::Key::ArrowRight, M::NONE, &mut ev, &mut mods);
                }
                for f0 in [52, 55] {
                    key(f0, egui::Key::ArrowDown, M::SHIFT, &mut ev, &mut mods);
                }
            }
            "pluma:caja" | "pluma:cajafin" => {
                let n2 = at((260.0, 80.0));
                click(40, n2, M::ALT, true, &mut ev, &mut mods);
                if test == "pluma:caja" {
                    // The centre point dragged; the right side's handle dragged out 40 points;
                    // from beside the top right corner, a turn of 30°.
                    let pivot_to = at((230.0, 170.0));
                    let turn = |(hs, p, mid): ([Pos2; 8], Pos2, Pos2)| {
                        let a = hs[2] + (hs[2] - mid).normalized() * crate::tools::ZONE_OUT;
                        let (r, (s, c)) = (a - p, 30f32.to_radians().sin_cos());
                        (a, p + Vec2::new(r.x * c - r.y * s, r.x * s + r.y * c))
                    };
                    let steps = [(70, bx.map(|(_, p, _)| (p, pivot_to))), (100, bx.map(|(hs, ..)| (hs[3], hs[3] + Vec2::new(40.0, 0.0)))), (130, bx.map(turn))];
                    for (f0, make) in steps {
                        if let Some((a, b)) = planned(f0, make) {
                            drag(f0, a, b, M::NONE, false, &mut ev, &mut mods);
                        }
                    }
                    // Then resting beside the top left corner (the turning pointer).
                    if f >= 200 && f % 4 == 0 {
                        if let Some((hs, _, mid)) = bx {
                            ev.push(egui::Event::PointerMoved(hs[0] + (hs[0] - mid).normalized() * 18.0));
                        }
                    }
                } else {
                    key(70, egui::Key::Escape, M::NONE, &mut ev, &mut mods);
                    click(90, n2, M::ALT, true, &mut ev, &mut mods);
                    click(120, at((205.0, 140.0)), M::NONE, false, &mut ev, &mut mods);
                }
            }
            "pluma:tramo" => {
                // The straight stretch's middle down 40; then the curve's middle (where it is
                // after that) up 55.
                drag(40, at((100.0, 170.0)), at((100.0, 210.0)), M::NONE, false, &mut ev, &mut mods);
                drag(80, at((200.0, 95.0)), at((200.0, 40.0)), M::NONE, false, &mut ev, &mut mods);
            }
            _ => {}
        }
        for e in &mut ev {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                *modifiers = mods;
            }
        }
        raw.events.push(egui::Event::ModifiersChanged(mods));
        raw.events.extend(ev);
        true
    }

    /// The node editing checks' documents and reports (PLUMA_…). True when the test is one of
    /// them.
    fn node_test_step(&mut self) -> bool {
        use crate::tools::Tool;
        let test = test();
        if !NODE_TESTS.contains(&test.as_str()) {
            return false;
        }
        let f = self.frame_no;
        let yes = |b: bool| if b { "sí" } else { "no" };
        if f == 20 {
            let mut tab = check_tab();
            let fill = Paint::Solid(Rgba::hex(0xA9D2F5));
            let line = StrokeStyle::solid(Rgba::hex(0x1C3D6E), 2.0);
            let (id, chosen, tool): (u64, &[(usize, usize)], Tool) = match test.as_str() {
                "pluma:tramo" => (add_shape(&mut tab, "Curva", tramo_path(), Paint::None, StrokeStyle::solid(Rgba::hex(0x1C3D6E), 3.0), Xf::default()), &[], Tool::Node),
                "pluma:punta" => (add_shape(&mut tab, "Punta", arrow_shape(), Paint::Solid(Rgba::hex(0xE8590C)), StrokeStyle::default(), Xf::from(Affine::translate((-100.0, -50.0)) * Affine::scale(0.8))), &[], Tool::Move),
                "pluma:flechas" => (add_shape(&mut tab, "Forma", blob(), fill, line, turned_xf()), &[(0, 2), (0, 3)], Tool::Node),
                "pluma:caja" | "pluma:cajafin" => (add_shape(&mut tab, "Forma", blob(), fill, line, Xf::default()), &[(0, 1), (0, 2), (0, 3)], Tool::Node),
                _ => (add_shape(&mut tab, "Forma", blob(), fill, line, Xf::default()), &[], Tool::Node),
            };
            tab.sel = vec![id];
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(tool);
            let keys: Vec<NodeKey> = chosen.iter().map(|(s, i)| (id, *s, *i)).collect();
            self.node_sel = keys.last().copied();
            self.node_more = keys[..keys.len().saturating_sub(1)].to_vec();
            self.node_box = None;
            return true;
        }
        let Some(tab) = self.tab() else { return true };
        let Some(id) = tab.sel.first().copied() else { return true };
        let now = placed(tab, id);
        let xf = match tab.doc.get(id).map(|n| &n.kind) {
            Some(Kind::Shape(s)) => Some(s.xf),
            _ => None,
        };
        let zoom = tab.zoom;
        let keep = |p: &Option<VPath>| {
            if let Ok(mut k) = KEEP.lock() {
                *k = p.clone();
            }
        };
        let before = || KEEP.lock().ok().and_then(|k| k.clone());
        let picked = || {
            let mut v: Vec<usize> = self.chosen_keys().iter().filter(|k| k.0 == id).map(|k| k.2).collect();
            v.sort();
            v
        };
        // How far node `i` moved between two states (anchor, incoming and outgoing handle).
        let moved = |b: &VPath, a: &VPath, i: usize| {
            let (x, y) = (b.subs[0].nodes[i], a.subs[0].nodes[i]);
            [(x.p, y.p), (x.cin, y.cin), (x.cout, y.cout)].map(|(u, v)| kurbo::Vec2::new(v[0] - u[0], v[1] - u[1]))
        };
        match (test.as_str(), f) {
            ("pluma:recuadro", 80 | 110 | 150) => {
                let what = match f {
                    80 => "recuadro arrastrado desde dentro",
                    110 => "clic dentro",
                    _ => "otra vez el recuadro",
                };
                println!("PLUMA_RECUADRO: {what}: nodos elegidos {:?}, objeto en su sitio {}, sigue elegido {}, edición de nodos {}", picked(), yes(now == Some(blob()) && xf == Some(Xf::default())), yes(tab.sel == vec![id]), yes(self.tool() == Tool::Node));
            }
            ("pluma:flechas" | "pluma:tramo", 30) | ("pluma:caja", 95 | 125) | ("pluma:tramo", 75) => keep(&now),
            ("pluma:flechas", 70) => {
                if let (Some(b), Some(a)) = (before(), now) {
                    let d = moved(&b, &a, 2)[0];
                    let together = [2, 3].iter().all(|i| moved(&b, &a, *i).iter().all(|m| (*m - d).hypot() < 1e-6));
                    let others = [0, 1, 4, 5].iter().all(|i| moved(&b, &a, *i).iter().all(|m| m.hypot() < 1e-9));
                    println!("PLUMA_FLECHAS: → ×3 y ⇧↓ ×2: nodos {:?} movidos ({:.3}, {:.3}) con sus manejadores {}; los demás quietos {}; objeto en su sitio {}", picked(), d.x, d.y, yes(together), yes(others), yes(xf == Some(turned_xf())));
                }
            }
            ("pluma:caja" | "pluma:cajafin", 60) | ("pluma:cajafin", 110) => {
                let b = self.node_box_now();
                println!("PLUMA_CAJA: ⌥ doble clic en un nodo elegido: caja {}, nodos {:?}, centro {}", yes(b.is_some()), picked(), b.map(|(_, _, c)| format!("({:.1}, {:.1})", c.x, c.y)).unwrap_or_default());
            }
            ("pluma:caja", 90) => {
                let c = self.node_box_now().map(|(_, _, c)| c);
                println!("PLUMA_CAJA: centro arrastrado a {}", c.map(|c| format!("({:.1}, {:.1})", c.x, c.y)).unwrap_or("—".into()));
            }
            ("pluma:caja", 120) => {
                if let (Some(b), Some(a)) = (before(), now) {
                    // The left side stays: each chosen node as many times as far from it.
                    let xs: Vec<f64> = [1, 2, 3].iter().map(|i| b.subs[0].nodes[*i].p[0]).collect();
                    let fx = xs.iter().copied().fold(f64::INFINITY, f64::min) - BOX_PAD / zoom;
                    let w = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + BOX_PAD / zoom - fx;
                    let k: Vec<f64> = [1, 2, 3].iter().map(|i| (a.subs[0].nodes[*i].p[0] - fx) / (b.subs[0].nodes[*i].p[0] - fx)).collect();
                    let flat = [1, 2, 3].iter().all(|i| (a.subs[0].nodes[*i].p[1] - b.subs[0].nodes[*i].p[1]).abs() < 1e-9);
                    let others = [0, 4, 5].iter().all(|i| moved(&b, &a, *i).iter().all(|m| m.hypot() < 1e-9));
                    println!("PLUMA_CAJA: asa derecha 40 puntos afuera: factores {:.4}, {:.4}, {:.4} (se esperaba {:.4}), alto igual {}, los demás quietos {}", k[0], k[1], k[2], (w + 40.0 / zoom) / w, yes(flat), yes(others));
                }
            }
            ("pluma:caja", 160) => {
                let c = self.node_box.as_ref().map(|nb| nb.pivot);
                if let (Some(b), Some(a), Some(c)) = (before(), now, c) {
                    let ang = |q: [f64; 2]| (q[1] - c.y).atan2(q[0] - c.x);
                    let turns: Vec<String> = [1, 2, 3].iter().map(|i| format!("{:.1}°", ((ang(a.subs[0].nodes[*i].p) - ang(b.subs[0].nodes[*i].p)).to_degrees() + 540.0).rem_euclid(360.0) - 180.0)).collect();
                    let far = [1, 2, 3].iter().all(|i| {
                        let (x, y) = (b.subs[0].nodes[*i].p, a.subs[0].nodes[*i].p);
                        ((x[0] - c.x).hypot(x[1] - c.y) - (y[0] - c.x).hypot(y[1] - c.y)).abs() < 1e-6
                    });
                    let others = [0, 4, 5].iter().all(|i| moved(&b, &a, *i).iter().all(|m| m.hypot() < 1e-9));
                    println!("PLUMA_CAJA: giro desde junto a una esquina: los nodos giraron {} alrededor del centro ({:.1}, {:.1}), a la misma distancia {}, los demás quietos {}", turns.join(", "), c.x, c.y, yes(far), yes(others));
                }
            }
            ("pluma:cajafin", 80 | 140) => {
                let what = if f == 80 { "Esc" } else { "clic dentro, fuera de los nodos" };
                println!("PLUMA_CAJA: {what}: caja {}, nodos elegidos {:?}, edición de nodos {}", yes(self.node_box_now().is_some()), picked(), yes(self.tool() == Tool::Node));
            }
            ("pluma:tramo", 70) => {
                if let (Some(b), Some(a)) = (before(), now) {
                    let (d0, d1) = (moved(&b, &a, 0)[0], moved(&b, &a, 1)[0]);
                    let dir = |p: &VPath| kurbo::Vec2::new(p.subs[0].nodes[1].p[0] - p.subs[0].nodes[0].p[0], p.subs[0].nodes[1].p[1] - p.subs[0].nodes[0].p[1]);
                    let parallel = (dir(&b) - dir(&a)).hypot() < 1e-9;
                    let others = [2, 3].iter().all(|i| moved(&b, &a, *i).iter().all(|m| m.hypot() < 1e-9));
                    println!("PLUMA_TRAMO: tramo recto arrastrado: sus nodos movidos ({:.2}, {:.2}) y ({:.2}, {:.2}), paralelo {}, los demás quietos {}, objeto en su sitio {}", d0.x, d0.y, d1.x, d1.y, yes(parallel), yes(others), yes(xf == Some(Xf::default())));
                }
            }
            ("pluma:tramo", 85) => {
                if let crate::tools::Drag::NodeSeg { t, .. } = &self.drag {
                    if let Ok(mut h) = HELD.lock() {
                        *h = Some(*t);
                    }
                }
            }
            ("pluma:tramo", 110) => {
                let t = HELD.lock().ok().and_then(|h| *h);
                if let (Some(b), Some(a), Some(t)) = (before(), now, t) {
                    let q = |v: [f64; 2]| Point::new(v[0], v[1]);
                    let n = &a.subs[0].nodes;
                    let p = CubicBez::new(q(n[1].p), q(n[1].cout), q(n[2].cin), q(n[2].p)).eval(t);
                    let anchors = (0..4).all(|i| moved(&b, &a, i)[0].hypot() < 1e-9);
                    println!("PLUMA_TRAMO: curva arrastrada: el punto tomado (t {t:.2}) queda a {:.3} pt del puntero, los nodos quietos {}, objeto en su sitio {}", (p - Point::new(200.0, 40.0)).hypot(), yes(anchors), yes(xf == Some(Xf::default())));
                }
            }
            ("pluma:punta", 40) => {
                let Some(shape) = now else { return true };
                self.arrow_from_selection(0.0);
                let m = self.tab().and_then(|t| t.doc.library.arrows.last().cloned());
                let count = |p: &VPath| p.subs.iter().map(|s| s.nodes.len()).sum::<usize>();
                if let Some(m) = m {
                    let gap = scaled_gap(&shape, &m.path);
                    println!("PLUMA_PUNTA: «{}»: nodos {} → {}, mismos tipos de nodo {}, forma solo escalada y colocada (desvío {:.6} pt)", m.name, count(&shape), count(&m.path), yes(gap.is_finite()), gap);
                } else {
                    println!("PLUMA_PUNTA: sin punta");
                }
            }
            ("pluma:punta", 45) => {
                // A line with it at its end, and the editor open on that end.
                let m = tab.doc.library.arrows.last().cloned();
                let mut st = StrokeStyle::solid(Rgba::hex(0x1C3D6E), 4.0);
                st.end_marker = m;
                let path = VPath::from_bez(&kurbo::BezPath::from_svg("M30 278 C120 238 220 298 300 262").unwrap_or_default());
                if let Some(t) = self.tab_mut() {
                    let l = add_shape(t, "Línea", path, Paint::None, st, Xf::default());
                    t.sel = vec![l];
                    t.touch();
                }
                self.open_arrow_editor(1);
            }
            _ => {}
        }
        true
    }
}

// ---------------------------------------------------------------------------------------------
// The window checks of the node editing requests and of snapping (YADESIGN_TEST=pluma:…):
// - `pluma:dobleclic`: a line in node editing; a double click on its curve, then on a straight
//   stretch: a node at each place, the line's shape as it was.
// - `pluma:unirsuper`: a compound path whose two parts end on each other, in node editing: a
//   click there chooses one node, then «Unir»; `pluma:unirsuper2`: a ⇧ click there too (both
//   chosen), then «Unir».
// - `pluma:cerrardos`: a compound path of two parts apart: a click on an end of one, a ⇧ click on
//   an end of the other, then «Cerrar».
// - `pluma:guia`: a filled shape in node editing and three guides: one beside it, one above it
//   and one across it (taken from inside the shape), each dragged.
// - `pluma:curvazoom`: a shape in node editing at 800 %: its outline along its curves.
// - `pluma:ajusteguia`: the Pen, a first node, the pointer resting by a guide (where the next
//   node would go shows), a click there, then resting by the guide again.
// - `pluma:ajustecentro`: the Line, the pointer resting by a rectangle's centre, then a drag from
//   there to a circle's top node, held.
// - `pluma:ajustelapiz`: the Pencil from a circle's outline to a rectangle's corner, then a
//   second line held by a guide.
// - `pluma:ajustenodo`: a node of a shape in node editing dragged by a guide, held.
// - `pluma:ajustecruce`: the Pen resting where a guide crosses a circle.
// - `pluma:ajusteforma`: the Rectangle resting by a guide, then a drag from there to by a
//   circle's centre, held.
// - `pluma:ajustemover`: a rectangle moved with the selection till its edge comes by a guide, held.
// Each prints what it found (PLUMA_…).
const REQUEST_TESTS: [&str; 13] = ["pluma:dobleclic", "pluma:unirsuper", "pluma:unirsuper2", "pluma:cerrardos", "pluma:guia", "pluma:curvazoom", "pluma:ajusteguia", "pluma:ajustecentro", "pluma:ajustelapiz", "pluma:ajustenodo", "pluma:ajustecruce", "pluma:ajusteforma", "pluma:ajustemover"];

/// The path the request checks keep from before a step (page units).
static BEFORE: std::sync::Mutex<Option<VPath>> = std::sync::Mutex::new(None);

/// Where the double clicks of `pluma:dobleclic` go on the line (page units): 40 % along its curve.
fn curve_spot() -> Point {
    CubicBez::new(Point::new(140.0, 120.0), Point::new(180.0, 60.0), Point::new(220.0, 60.0), Point::new(260.0, 120.0)).eval(0.4)
}

impl App {
    /// The request checks' pointer and keys, frame by frame. True when the test is one of them.
    fn request_test_input(&mut self, raw: &mut egui::RawInput) -> bool {
        use egui::Modifiers as M;
        let test = test();
        if !REQUEST_TESTS.contains(&test.as_str()) {
            return false;
        }
        raw.time = Some(self.frame_no as f64 / 60.0);
        let Some(tab) = self.tab() else { return true };
        let rect = self.canvas_rect;
        let at = |p: (f64, f64)| crate::canvas::page_to_screen(tab, rect, 0, Point::new(p.0, p.1));
        let f = self.frame_no;
        let mut ev: Vec<egui::Event> = vec![];
        let mut mods = M::NONE;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: M::NONE };
        // A drag from `a` to `b` from frame f0, keys `k` held; let go at f0 + 12 unless `hold`.
        let drag = |f0: u64, a: Pos2, b: Pos2, k: M, hold: bool, ev: &mut Vec<egui::Event>, mods: &mut M| {
            if f >= f0 && (hold || f <= f0 + 12) {
                *mods = k;
            }
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 {
                ev.push(button(a, true));
            } else if f > f0 + 1 && f <= f0 + 11 {
                ev.push(egui::Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / 10.0)));
            } else if f == f0 + 12 {
                ev.push(egui::Event::PointerMoved(b));
                if !hold {
                    ev.push(button(b, false));
                }
            }
        };
        // A click at `a` from frame f0, keys `k` held (`double`: another one three frames later).
        let click = |f0: u64, a: Pos2, k: M, double: bool, ev: &mut Vec<egui::Event>, mods: &mut M| {
            if f >= f0 && f <= f0 + 6 {
                *mods = k;
            }
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 || (double && f == f0 + 4) {
                ev.push(button(a, true));
            } else if f == f0 + 2 || (double && f == f0 + 5) {
                ev.push(button(a, false));
            }
        };
        // The pointer resting at `a` from frame f0 to f1.
        let rest = |f0: u64, f1: u64, a: Pos2, ev: &mut Vec<egui::Event>| {
            if f >= f0 && f < f1 && (f - f0) % 4 == 0 {
                ev.push(egui::Event::PointerMoved(a));
            }
        };
        let c = curve_spot();
        match test.as_str() {
            "pluma:dobleclic" => {
                click(40, at((c.x, c.y)), M::NONE, true, &mut ev, &mut mods);
                click(80, at((100.0, 170.0)), M::NONE, true, &mut ev, &mut mods);
            }
            // The second click well after the first (not a double click).
            "pluma:unirsuper" | "pluma:unirsuper2" => {
                click(40, at((200.0, 150.0)), M::NONE, false, &mut ev, &mut mods);
                if test == "pluma:unirsuper2" {
                    click(75, at((200.0, 150.0)), M::SHIFT, false, &mut ev, &mut mods);
                }
            }
            "pluma:cerrardos" => {
                click(40, at((200.0, 150.0)), M::NONE, false, &mut ev, &mut mods);
                click(75, at((260.0, 150.0)), M::SHIFT, false, &mut ev, &mut mods);
            }
            "pluma:guia" => {
                drag(40, at((360.0, 260.0)), at((380.0, 260.0)), M::NONE, false, &mut ev, &mut mods);
                drag(70, at((60.0, 40.0)), at((60.0, 28.0)), M::NONE, false, &mut ev, &mut mods);
                drag(100, at((200.0, 150.0)), at((215.0, 150.0)), M::NONE, false, &mut ev, &mut mods);
            }
            "pluma:ajusteguia" => {
                click(40, at((80.0, 220.0)), M::NONE, false, &mut ev, &mut mods);
                rest(60, 110, at((231.0, 60.0)), &mut ev);
                click(110, at((231.0, 60.0)), M::NONE, false, &mut ev, &mut mods);
                rest(150, 400, at((231.2, 140.0)), &mut ev);
            }
            "pluma:ajustecentro" => {
                rest(40, 100, at((151.0, 131.0)), &mut ev);
                drag(100, at((151.0, 131.0)), at((301.0, 181.0)), M::NONE, true, &mut ev, &mut mods);
            }
            "pluma:ajustelapiz" => {
                // To the rectangle's corner node (nearer it than its box's corner, which takes in
                // the stroke); then (the Pencil chosen again) a line held by the guide.
                let on = Point::new(300.0, 220.0) + kurbo::Vec2::new(1.0, -1.0).normalize() * 41.2;
                drag(40, at((on.x, on.y)), at((201.0, 159.4)), M::NONE, false, &mut ev, &mut mods);
                drag(130, at((262.0, 30.0)), at((251.0, 60.0)), M::NONE, true, &mut ev, &mut mods);
            }
            "pluma:ajustenodo" => {
                drag(40, at((320.0, 150.0)), at((361.0, 150.5)), M::NONE, true, &mut ev, &mut mods);
            }
            "pluma:ajustecruce" => rest(40, 400, at((281.0, 186.5)), &mut ev),
            "pluma:ajusteforma" => {
                rest(40, 100, at((231.0, 250.0)), &mut ev);
                drag(100, at((231.0, 250.0)), at((299.5, 219.0)), M::NONE, true, &mut ev, &mut mods);
            }
            // Taken inside, off its centre point and off the «+» of the stroke's width (those
            // are dragged on their own).
            "pluma:ajustemover" => drag(40, at((130.0, 125.0)), at((161.2, 125.0)), M::NONE, true, &mut ev, &mut mods),
            _ => {}
        }
        for e in &mut ev {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                *modifiers = mods;
            }
        }
        raw.events.push(egui::Event::ModifiersChanged(mods));
        raw.events.extend(ev);
        true
    }

    /// The request checks' documents and reports (PLUMA_…). True when the test is one of them.
    fn request_test_step(&mut self) -> bool {
        use crate::tools::Tool;
        let test = test();
        if !REQUEST_TESTS.contains(&test.as_str()) {
            return false;
        }
        let f = self.frame_no;
        let yes = |b: bool| if b { "sí" } else { "no" };
        let fill = Paint::Solid(Rgba::hex(0xA9D2F5));
        let line = StrokeStyle::solid(Rgba::hex(0x1C3D6E), 2.0);
        if f == 20 {
            let mut tab = check_tab();
            let shape = |tab: &mut DocTab, name: &str, geom: Geom, xf: Xf| -> u64 {
                let id = tab.doc.new_id();
                tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0xD6E9F8)), stroke: StrokeStyle::solid(Rgba::hex(0x1C3D6E), 1.5), xf, frame: false })));
                id
            };
            let (tool, sel): (Tool, Vec<u64>) = match test.as_str() {
                "pluma:dobleclic" => (Tool::Node, vec![add_shape(&mut tab, "Curva", tramo_path(), Paint::None, StrokeStyle::solid(Rgba::hex(0x1C3D6E), 3.0), Xf::default())]),
                "pluma:unirsuper" | "pluma:unirsuper2" => (Tool::Node, vec![add_shape(&mut tab, "Trazado compuesto", two_parts(0.0), Paint::None, line.clone(), Xf::default())]),
                "pluma:cerrardos" => (Tool::Node, vec![add_shape(&mut tab, "Trazado compuesto", two_parts(60.0), Paint::None, line.clone(), Xf::default())]),
                "pluma:guia" | "pluma:curvazoom" | "pluma:ajustenodo" => {
                    let pg = &mut tab.doc.pages[0];
                    if test == "pluma:guia" {
                        pg.guides.extend([crate::model::Guide::new(true, 360.0), crate::model::Guide::new(false, 40.0), crate::model::Guide::new(true, 200.0)]);
                    } else if test == "pluma:ajustenodo" {
                        pg.guides.push(crate::model::Guide::new(true, 360.0));
                    }
                    (Tool::Node, vec![add_shape(&mut tab, "Forma", blob(), fill.clone(), line.clone(), Xf::default())])
                }
                _ => {
                    // The snapping checks: a rectangle, a circle, a guide down at 230 (at 250 for
                    // the Pencil, at 280 by the circle); the rectangle chosen to move it.
                    let rect = shape(&mut tab, "Rectángulo", Geom::Rect { w: 100.0, h: 60.0, r: 0.0, rc: None, ck: None }, Xf::translate(100.0, 100.0));
                    shape(&mut tab, "Círculo", Geom::Ellipse { w: 80.0, h: 80.0 }, Xf::translate(260.0, 180.0));
                    let x = match test.as_str() {
                        "pluma:ajustelapiz" => 250.0,
                        "pluma:ajustecruce" => 280.0,
                        _ => 230.0,
                    };
                    tab.doc.pages[0].guides.push(crate::model::Guide::new(true, x));
                    let tool = match test.as_str() {
                        "pluma:ajustecentro" => Tool::Line,
                        "pluma:ajustelapiz" => Tool::Pencil,
                        "pluma:ajusteforma" => Tool::Rect,
                        "pluma:ajustemover" => Tool::Move,
                        _ => Tool::Pen,
                    };
                    (tool, if test == "pluma:ajustemover" { vec![rect] } else { vec![] })
                }
            };
            tab.sel = sel;
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(tool);
            self.node_sel = None;
            self.node_more.clear();
            self.node_box = None;
            // Snapping as it comes, shown; the guides shown.
            self.settings.snap = true;
            self.settings.snap_to = crate::tools::SnapOpts::default();
            self.settings.guides = true;
            return true;
        }
        let Some(tab) = self.tab() else { return true };
        let id = tab.sel.first().copied();
        let now = id.and_then(|id| placed(tab, id));
        let keep = |p: &Option<VPath>| {
            if let Ok(mut k) = BEFORE.lock() {
                *k = p.clone();
            }
        };
        let before = || BEFORE.lock().ok().and_then(|k| k.clone());
        let count = |p: &VPath| p.subs.iter().map(|s| s.nodes.len()).sum::<usize>();
        let shown = || crate::snapping::SHOWN.lock().ok().and_then(|s| s.as_ref().map(|s| s.0.clone())).unwrap_or_else(|| "nada".into());
        let chosen = self.chosen_keys();
        match (test.as_str(), f) {
            (_, 30) if test == "pluma:curvazoom" => {
                // At 800 %, the curve from the first node to the second in the middle.
                let rect = self.canvas_rect;
                if let Some(t) = self.tab_mut() {
                    t.need_fit = false;
                    t.zoom = 8.0;
                    let o = t.origins().first().copied().unwrap_or(Point::ZERO);
                    let c = Point::new(o.x + 118.0, o.y + 104.0);
                    t.pan = egui::vec2(rect.width() / 2.0 - (c.x * t.zoom) as f32, rect.height() / 2.0 - (c.y * t.zoom) as f32);
                }
            }
            (_, 30) => keep(&now),
            ("pluma:dobleclic", 70 | 110) => {
                if let (Some(b), Some(a)) = (before(), now.clone()) {
                    let new = chosen.first().and_then(|k| a.subs.get(k.1).and_then(|s| s.nodes.get(k.2))).copied();
                    let kind = new.map(|n| if n.smooth { "suavizado" } else if n.cin == n.p && n.cout == n.p { "esquina" } else { "cúspide" }).unwrap_or("—");
                    let spot = if f == 70 { curve_spot() } else { Point::new(100.0, 170.0) };
                    let off = new.map_or(f64::INFINITY, |n| (Point::new(n.p[0], n.p[1]) - spot).hypot());
                    println!("PLUMA_DOBLECLIC: {}: nodos {} → {}, nodo nuevo elegido {} ({kind}, a {off:.3} pt del doble clic), forma igual {} (desvío {:.1e} pt), deshacer: «{}»", if f == 70 { "en la curva" } else { "en el tramo recto" }, count(&b), count(&a), yes(chosen.len() == 1), yes(deviation(&b, &a) < 1e-6), deviation(&b, &a), tab.undo.last().map(|u| u.0.as_str()).unwrap_or(""));
                }
                keep(&now);
            }
            ("pluma:unirsuper" | "pluma:unirsuper2", 92) | ("pluma:cerrardos", 92) => {
                // Measured from the path as it was at the start (the clicks change nothing).
                let Some(b) = before().or(now.clone()) else { return true };
                println!("PLUMA_CLICS: los clics dejaron el trazado igual {}", yes(now.as_ref() == Some(&b)));
                let keys: Vec<String> = chosen.iter().map(|k| format!("parte {} nodo {}", k.1, k.2)).collect();
                // What the button did before with the node chosen: on its own part alone.
                let main = chosen.first().copied();
                let mut old = b.clone();
                let op = if test == "pluma:cerrardos" { crate::palettes::NodeOp::Close } else { crate::palettes::NodeOp::Join };
                if let Some(k) = main {
                    crate::palettes::node_op(&mut old, k.1, Some(k.2), op);
                }
                let closed_before = old.subs.iter().filter(|s| s.closed).count();
                let done = if test == "pluma:cerrardos" { self.close_chosen() } else { self.join_chosen() };
                let Some(a) = self.tab().and_then(|t| t.sel.first().and_then(|id| placed(t, *id))) else { return true };
                let what = if test == "pluma:cerrardos" { "CERRAR" } else { "UNIR" };
                println!("PLUMA_{what}: elegidos {} ({}); hecho {}: partes {} → {}, nodos {} → {}, cerradas {}; antes el botón daba partes {}, cerradas {closed_before}", chosen.len(), keys.join(", "), yes(done), b.subs.len(), a.subs.len(), count(&b), count(&a), a.subs.iter().filter(|s| s.closed).count(), old.subs.len());
                if test == "pluma:cerrardos" {
                    let s = &a.subs[0].nodes;
                    let i = s.iter().position(|n| n.p == [200.0, 150.0]);
                    let straight = i.is_some_and(|i| s.get(i + 1).is_some_and(|m| m.p == [260.0, 150.0] && m.cin == m.p) && s[i].cout == s[i].p);
                    let mut with_line = b.clone();
                    with_line.subs.push(SubPath { nodes: vec![PNode::corner(200.0, 150.0), PNode::corner(260.0, 150.0)], closed: false });
                    println!("PLUMA_CERRAR: tramo recto de (200, 150) a (260, 150) {}, lo demás igual (desvío {:.1e} pt)", yes(straight), deviation(&with_line, &a));
                } else {
                    let joined = self.node_sel.and_then(|k| a.subs.get(k.1).and_then(|s| s.nodes.get(k.2))).map(|n| format!("({:.1}, {:.1})", n.p[0], n.p[1])).unwrap_or_default();
                    println!("PLUMA_UNIR: nodo unido {joined}, curvas y rectas iguales (desvío {:.1e} pt)", deviation(&b, &a));
                }
            }
            ("pluma:guia", 39 | 55 | 85 | 115) => {
                let gs: Vec<String> = tab.pages().first().map(|p| p.guides.iter().map(|g| format!("{} {:.1}", if g.vertical { "x" } else { "y" }, g.pos)).collect()).unwrap_or_default();
                let same = before().zip(now.clone()).is_some_and(|(b, a)| b == a);
                println!("PLUMA_GUIA: {}: guías [{}], edición de nodos {}, el objeto igual {}", match f { 39 => "al empezar", 55 => "la de al lado arrastrada", 85 => "la de arriba arrastrada", _ => "la que cruza la forma, tomada dentro de ella" }, gs.join(", "), yes(self.tool() == Tool::Node && tab.sel == id.into_iter().collect::<Vec<_>>()), yes(same));
            }
            ("pluma:curvazoom", 60) => println!("PLUMA_CURVA: zoom {:.0} %", tab.zoom * 100.0),
            ("pluma:ajusteguia", 100) | ("pluma:ajustecentro", 90) | ("pluma:ajustecruce", 100) | ("pluma:ajusteforma", 90) => {
                let hit = self.cursor_pt.and_then(|(page, pt)| {
                    let from = crate::snapping::pen_last(tab).filter(|_| self.tool() == Tool::Pen).map(|l| l.1);
                    self.snap_hit(page, pt, from, &[], egui::Modifiers::NONE)
                });
                println!("PLUMA_AJUSTE: puntero en reposo con {}: se muestra «{}»; el punto iría a {}", crate::tools::info(self.tool()).name, shown(), hit.map(|h| format!("({:.3}, {:.3})", h.at.x, h.at.y)).unwrap_or_default());
            }
            ("pluma:ajusteguia", 130) => {
                let last = tab.pen.and_then(|id| match tab.doc.get(id).map(|n| &n.kind) {
                    Some(Kind::Shape(ShapeData { geom: Geom::Path(p), .. })) => p.subs.last().and_then(|s| s.nodes.last()).copied(),
                    _ => None,
                });
                println!("PLUMA_AJUSTE: clic junto a la guía (x 230): el nodo quedó en {}", last.map(|n| format!("({:.3}, {:.3})", n.p[0], n.p[1])).unwrap_or_default());
            }
            ("pluma:ajusteguia" | "pluma:ajustecruce" | "pluma:ajustenodo" | "pluma:ajustecentro" | "pluma:ajustelapiz" | "pluma:ajusteforma" | "pluma:ajustemover", 240) => {
                println!("PLUMA_AJUSTE: al final se muestra «{}»", shown());
                // The rectangle drawn (its corners), or the one moved (its box: the right edge).
                let rects: Vec<&Node> = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).filter(|n| matches!(&n.kind, Kind::Shape(s) if matches!(s.geom, Geom::Rect { .. }))).collect();
                if test == "pluma:ajusteforma" {
                    let made = rects.iter().max_by_key(|n| n.id).and_then(|n| match &n.kind {
                        Kind::Shape(ShapeData { geom: Geom::Rect { w, h, .. }, xf, .. }) if rects.len() == 2 => Some((xf.a() * Point::ZERO, xf.a() * Point::new(*w, *h))),
                        _ => None,
                    });
                    println!("PLUMA_AJUSTE: el rectángulo va {}", made.map(|(a, b)| format!("de ({:.3}, {:.3}) a ({:.3}, {:.3})", a.x, a.y, b.x, b.y)).unwrap_or_else(|| "sin dibujar".into()));
                }
                if test == "pluma:ajustemover" {
                    let b = id.and_then(|id| tab.doc.get(id)).and_then(|n| n.page_bounds());
                    println!("PLUMA_AJUSTE: el rectángulo movido: su caja de x {} (la guía en x 230)", b.map(|b| format!("{:.3} a {:.3}", b.x0, b.x1)).unwrap_or_default());
                }
                if test == "pluma:ajustenodo" {
                    let n3 = now.as_ref().and_then(|p| p.subs[0].nodes.get(3)).map(|n| format!("({:.3}, {:.3})", n.p[0], n.p[1])).unwrap_or_default();
                    println!("PLUMA_AJUSTE: nodo arrastrado junto a la guía (x 360): está en {n3}");
                }
                if test == "pluma:ajustecentro" {
                    let line = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Línea").and_then(|n| match &n.kind {
                        Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) => Some(p.subs[0].nodes.iter().map(|m| format!("({:.3}, {:.3})", m.p[0], m.p[1])).collect::<Vec<_>>().join(" → ")),
                        _ => None,
                    });
                    println!("PLUMA_AJUSTE: la línea va {}", line.unwrap_or_default());
                }
            }
            // A line drawn, the selection comes back: the Pencil again for the second one.
            ("pluma:ajustelapiz", 120) => self.set_tool(Tool::Pencil),
            ("pluma:ajustelapiz", 100) => {
                let ends = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Curva a mano alzada").and_then(|n| match &n.kind {
                    Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }) => {
                        let s = &p.subs[0].nodes;
                        let (a, b) = (xf.a() * Point::new(s[0].p[0], s[0].p[1]), xf.a() * Point::new(s[s.len() - 1].p[0], s[s.len() - 1].p[1]));
                        Some(format!("empieza en ({:.3}, {:.3}) (a {:.4} pt del centro del círculo: radio 40) y acaba en ({:.3}, {:.3})", a.x, a.y, (a - Point::new(300.0, 220.0)).hypot(), b.x, b.y))
                    }
                    _ => None,
                });
                println!("PLUMA_AJUSTE: el lápiz {}", ends.unwrap_or_else(|| "no dibujó".into()));
            }
            _ => {}
        }
        true
    }
}

// The window checks of ⇧ in steps of 5° and of node editing's double clicks, YADESIGN_TEST=…:
// - `pluma:paso5`: two nodes of a filled shape chosen, one dragged with ⇧ towards 30,1°, held.
// - `pluma:fuera`: a filled shape in node editing, a rectangle over it and an ellipse under it: a
//   box from the rectangle (outside the shape) and one from the ellipse choose its nodes; a click
//   outside, a double click outside, a double click on the shape; then a box held.
// - `pluma:varios`: three nodes of a filled shape chosen: «A línea», undone, again, then «Añadir
//   nodo» (the new nodes chosen).
const MANY_TESTS: [&str; 3] = ["pluma:paso5", "pluma:fuera", "pluma:varios"];

impl App {
    /// The pointer and keys of `pluma:paso5` and `pluma:fuera`. True when the test is one of them.
    fn many_test_input(&mut self, raw: &mut egui::RawInput) -> bool {
        use egui::Modifiers as M;
        let test = test();
        if !MANY_TESTS.contains(&test.as_str()) {
            return false;
        }
        raw.time = Some(self.frame_no as f64 / 60.0);
        let Some(tab) = self.tab() else { return true };
        let rect = self.canvas_rect;
        let at = |p: (f64, f64)| crate::canvas::page_to_screen(tab, rect, 0, Point::new(p.0, p.1));
        let f = self.frame_no;
        let mut ev: Vec<egui::Event> = vec![];
        let mut mods = M::NONE;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: M::NONE };
        // A drag from `a` to `b` from frame f0 with keys `k`, let go at f0 + 12 unless `hold`; a
        // click (`double`: two) at `a` from frame f0.
        let mut drag = |f0: u64, a: Pos2, b: Pos2, k: M, hold: bool, ev: &mut Vec<egui::Event>| {
            if f >= f0 && (hold || f <= f0 + 12) {
                mods = k;
            }
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 {
                ev.push(button(a, true));
            } else if f > f0 + 1 && f <= f0 + 11 {
                ev.push(egui::Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / 10.0)));
            } else if f == f0 + 12 {
                ev.push(egui::Event::PointerMoved(b));
                if !hold {
                    ev.push(button(b, false));
                }
            }
        };
        let click = |f0: u64, a: Pos2, double: bool, ev: &mut Vec<egui::Event>| {
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 || (double && f == f0 + 4) {
                ev.push(button(a, true));
            } else if f == f0 + 2 || (double && f == f0 + 5) {
                ev.push(button(a, false));
            }
        };
        if test == "pluma:paso5" {
            drag(40, at((150.0, 70.0)), at((250.0, 128.0)), M::SHIFT, true, &mut ev);
        } else if test == "pluma:fuera" {
            drag(40, at((380.0, 30.0)), at((240.0, 170.0)), M::NONE, false, &mut ev);
            drag(70, at((22.0, 268.0)), at((160.0, 140.0)), M::NONE, false, &mut ev);
            click(100, at((380.0, 285.0)), false, &mut ev);
            click(120, at((380.0, 285.0)), true, &mut ev);
            click(150, at((200.0, 150.0)), true, &mut ev);
            drag(180, at((380.0, 30.0)), at((240.0, 170.0)), M::NONE, true, &mut ev);
        }
        for e in &mut ev {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                *modifiers = mods;
            }
        }
        raw.events.push(egui::Event::ModifiersChanged(mods));
        raw.events.extend(ev);
        true
    }

    /// The documents and reports (PLUMA_…) of `pluma:paso5` and `pluma:fuera`.
    fn many_test_step(&mut self) -> bool {
        use crate::tools::Tool;
        let test = test();
        if !MANY_TESTS.contains(&test.as_str()) {
            return false;
        }
        let f = self.frame_no;
        let yes = |b: bool| if b { "sí" } else { "no" };
        if f == 20 {
            let mut tab = check_tab();
            let id = add_shape(&mut tab, "Forma", blob(), Paint::Solid(Rgba::hex(0xA9D2F5)), StrokeStyle::solid(Rgba::hex(0x1C3D6E), 2.0), Xf::default());
            if test == "pluma:fuera" {
                // An ellipse under the shape (first in the layer) and a rectangle over it.
                let under = tab.doc.new_id();
                let geom = Geom::Ellipse { w: 110.0, h: 90.0 };
                tab.insert(0, Node::new(under, "Elipse", Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0xF5D9A9)), stroke: StrokeStyle::solid(Rgba::hex(0x8A5A1C), 1.5), xf: Xf::translate(10.0, 195.0), frame: false })));
                for l in &mut tab.doc.pages[0].layers {
                    if let Some(k) = l.children.iter().position(|n| n.id == under) {
                        let n = l.children.remove(k);
                        l.children.insert(0, n);
                    }
                }
                let over = tab.doc.new_id();
                let geom = Geom::Rect { w: 160.0, h: 100.0, r: 0.0, rc: None, ck: None };
                tab.insert(0, Node::new(over, "Rectángulo", Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0xC9E8C0)), stroke: StrokeStyle::solid(Rgba::hex(0x2E6B1F), 1.5), xf: Xf::translate(230.0, 15.0), frame: false })));
            }
            tab.sel = vec![id];
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(Tool::Node);
            self.node_sel = if test != "pluma:fuera" { Some((id, 0, 1)) } else { None };
            self.node_more = match test.as_str() {
                "pluma:paso5" => vec![(id, 0, 3)],
                "pluma:varios" => vec![(id, 0, 2), (id, 0, 4)],
                _ => vec![],
            };
            self.node_box = None;
            self.settings.snap = true;
            return true;
        }
        let Some(tab) = self.tab() else { return true };
        let shape = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Forma").map(|n| n.id);
        let now = shape.and_then(|id| placed(tab, id));
        match (test.as_str(), f) {
            ("pluma:paso5", 70) => {
                let b = blob();
                let moved = |k: usize| now.as_ref().and_then(|p| p.subs[0].nodes.get(k)).map(|n| Point::new(n.p[0], n.p[1]) - Point::new(b.subs[0].nodes[k].p[0], b.subs[0].nodes[k].p[1]));
                let (d1, d3) = (moved(1).unwrap_or_default(), moved(3).unwrap_or_default());
                let still = [0, 2, 4, 5].iter().all(|k| now.as_ref().is_some_and(|p| p.subs[0].nodes[*k] == b.subs[0].nodes[*k]));
                println!("PLUMA_PASO5: puntero hacia 30,1°: los dos nodos elegidos se movieron {:.3} pt a {:.4}° y {:.3} pt a {:.4}°, los demás quietos {}", d1.hypot(), d1.y.atan2(d1.x).to_degrees(), d3.hypot(), d3.y.atan2(d3.x).to_degrees(), yes(still));
            }
            ("pluma:fuera", 60 | 90 | 112 | 135 | 165) => {
                let what = match f {
                    60 => "recuadro desde el rectángulo de encima",
                    90 => "recuadro desde la elipse de debajo",
                    112 => "clic fuera",
                    135 => "doble clic fuera",
                    _ => "doble clic en la forma",
                };
                let keys: Vec<String> = self.chosen_keys().iter().map(|k| k.2.to_string()).collect();
                let names: Vec<String> = tab.sel.iter().filter_map(|id| tab.doc.get(*id)).map(|n| n.name.clone()).collect();
                println!("PLUMA_FUERA: {what}: herramienta {}, objetos elegidos [{}], nodos elegidos [{}], forma igual {}", crate::tools::info(self.tool()).name, names.join(", "), keys.join(", "), yes(now == Some(blob())));
            }
            ("pluma:varios", 40 | 60 | 80 | 100) => {
                use crate::palettes::NodeOp;
                match f {
                    40 | 80 => {
                        self.nodes_op(NodeOp::ToLine);
                    }
                    60 => {
                        if let Some(t) = self.tab_mut() {
                            t.undo();
                        }
                    }
                    _ => {
                        self.nodes_op(NodeOp::Add);
                    }
                }
            }
            ("pluma:varios", 41 | 61 | 81 | 101) => {
                let what = match f {
                    41 => "A línea",
                    61 => "deshacer",
                    81 => "A línea otra vez",
                    _ => "Añadir nodo",
                };
                let Some(p) = now else { return true };
                let n = &p.subs[0].nodes;
                // A stretch is straight when both its handles lie on the line between its nodes.
                let on_line = |a: [f64; 2], b: [f64; 2], h: [f64; 2]| ((b[0] - a[0]) * (h[1] - a[1]) - (b[1] - a[1]) * (h[0] - a[0])).abs() < 1e-6;
                let straight: Vec<String> = (0..n.len()).filter(|&k| { let j = (k + 1) % n.len(); on_line(n[k].p, n[j].p, n[k].cout) && on_line(n[k].p, n[j].p, n[j].cin) }).map(|k| format!("{k}→{}", (k + 1) % n.len())).collect();
                let keys: Vec<String> = self.chosen_keys().iter().map(|k| k.2.to_string()).collect();
                println!("PLUMA_VARIOS: {what}: {} nodos, tramos rectos [{}], nodos elegidos [{}], forma igual a la de antes {}", n.len(), straight.join(", "), keys.join(", "), yes(p == blob()));
            }
            _ => {}
        }
        true
    }
}
