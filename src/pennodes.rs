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

fn reverse(sub: &mut SubPath) {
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
    let (pa, mut pb) = (path.subs[a.0].clone(), path.subs[b.0].clone());
    let (b_first, b_last) = (b.1 == 0, b.1 + 1 == pb.nodes.len());
    // `x` ends at the join and `y` starts there.
    let (mut x, mut y) = if a.1 + 1 == pa.nodes.len() {
        if !b_first {
            reverse(&mut pb);
        }
        (pa, pb)
    } else {
        if !b_last {
            reverse(&mut pb);
        }
        (pb, pa)
    };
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

    /// «Unir nodos» on the two end nodes chosen, of one path or of two (the second one's parts
    /// move into the first, which keeps its look, and the second goes). True when they were joined.
    pub(crate) fn join_chosen(&mut self) -> bool {
        let Some((a, b)) = self.join_pair() else { return false };
        let mut joined = None;
        self.edit("Unir nodos", |t| {
            let placed = |t: &DocTab, id: u64| match t.doc.get(id).map(|n| &n.kind) {
                Some(Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. })) => Some((p.clone(), xf.a())),
                _ => None,
            };
            let (Some((mut pa, xa)), Some((pb, xb))) = (placed(t, a.0), placed(t, b.0)) else { return };
            let kb = if a.0 == b.0 {
                (b.1, b.2)
            } else {
                let off = pa.subs.len();
                pa.subs.extend(parts_into(&pb, xb, xa));
                (off + b.1, b.2)
            };
            let Some(k) = join_ends(&mut pa, (a.1, a.2), kb) else { return };
            if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = t.doc.get_mut(a.0) {
                *p = pa;
            }
            if a.0 != b.0 {
                t.doc.remove(b.0);
                t.sel.retain(|x| *x != b.0);
            }
            joined = Some(k);
        });
        self.node_sel = joined.map(|(s, i)| (a.0, s, i));
        self.node_more.clear();
        joined.is_some()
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
///   drawn round those ends, then «Unir nodos».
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
