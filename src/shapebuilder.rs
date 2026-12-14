//! «Generador de formas» (in the Dibujo group, after Línea): with shapes chosen, the separate
//! regions their outlines make — open lines cut them too, and with «Cerrar huecos» the small gaps
//! at a line's ends close — show under the pointer. A click on one, or a drag across several,
//! joins them into one new shape (with the fill and stroke of the topmost shape where the gesture
//! begins, or the current ones); with ⌥ they are taken away. The shapes they come out of lose
//! that area and keep everything else; untouched shapes stay as they are. What is made keeps its
//! curves with few nodes (worked out on outlines flattened finely, then fitted back as Geometría
//! fits its results: booleans.rs, curvefit.rs).

use crate::app::{App, DocTab};
use crate::model::*;
use eframe::egui;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::float::slice::FloatSlice;
use kurbo::{BezPath, Point, Rect};
use std::cell::RefCell;
use std::rc::Rc;

type Contour = Vec<[f64; 2]>;

/// How finely outlines are flattened to find the regions (points): a tenth of what the results
/// are fitted to, as Geometría works.
const FLAT: f64 = crate::booleans::FIT_TOL / 10.0;
/// Regions smaller than this (square points) are specks where outlines nearly meet: left out.
const MIN_AREA: f64 = 1e-3;

/// The builder's options (in the tool's options, on the left).
#[derive(Clone, Debug, PartialEq)]
pub struct BuilderOpts {
    /// A joined shape takes the fill and stroke of the topmost shape where the gesture begins
    /// (false: the current ones, Relleno's and Trazado's).
    pub from_object: bool,
    /// Gaps up to `gap` points at an open line's ends close.
    pub close_gaps: bool,
    pub gap: f64,
    /// What is left and what is made stay together in one group.
    pub group: bool,
}

impl Default for BuilderOpts {
    fn default() -> Self {
        BuilderOpts { from_object: true, close_gaps: false, gap: 3.0, group: false }
    }
}

/// A chosen shape as the builder sees it (page units).
#[derive(Clone, Debug)]
pub struct Piece {
    pub id: u64,
    /// Its closed outlines (it fills them even-odd); none for an open line.
    pub area: Vec<Contour>,
    /// Its open lines: they cut the regions.
    pub lines: Vec<Contour>,
}

/// One of the separate areas the outlines make (page units).
#[derive(Clone, Debug)]
pub struct Region {
    /// Its outline and its holes, as polygons.
    pub contours: Vec<Contour>,
    pub bbox: Rect,
    /// The chosen shapes it lies in, the bottom one first.
    pub inside: Vec<u64>,
}

impl Region {
    /// The topmost chosen shape covering it.
    pub fn top(&self) -> Option<u64> {
        self.inside.last().copied()
    }
    pub fn contains(&self, p: Point) -> bool {
        self.bbox.contains(p) && even_odd(&self.contours, p)
    }
    pub fn area(&self) -> f64 {
        self.contours.iter().map(|c| signed_area(c)).sum::<f64>().abs()
    }
}

/// The regions of the shapes chosen on a page and what they were worked out from.
pub struct Cache {
    key: (usize, u64, Vec<u64>, usize, bool, u64),
    pub pieces: Vec<Piece>,
    pub regions: Vec<Region>,
}

/// The builder's state in the app: its options and the regions last worked out.
#[derive(Default)]
pub struct Builder {
    pub opts: BuilderOpts,
    cache: RefCell<Option<Rc<Cache>>>,
}

/// Whether a figure can be built with (tables, charts, diagrams, packages, codes, formulas and
/// dimensions have their own insides).
fn usable(g: &Geom) -> bool {
    matches!(g, Geom::Rect { .. } | Geom::Ellipse { .. } | Geom::Polygon { .. } | Geom::Preset { .. } | Geom::Path(_))
}

/// A path as polylines within `tol`, each with whether it is closed.
fn flatten(path: &BezPath, tol: f64) -> Vec<(Contour, bool)> {
    let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    let mut out: Vec<(Contour, bool)> = vec![];
    let mut cur: Contour = vec![];
    kurbo::flatten(path.iter(), tol, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            if cur.len() >= 2 {
                out.push((std::mem::take(&mut cur), false));
            }
            cur.clear();
            cur.push([p.x, p.y]);
        }
        kurbo::PathEl::LineTo(p) => {
            if cur.last().is_none_or(|q| !same(*q, [p.x, p.y])) {
                cur.push([p.x, p.y]);
            }
        }
        kurbo::PathEl::ClosePath => {
            if cur.len() >= 2 && same(cur[0], cur[cur.len() - 1]) {
                cur.pop();
            }
            if cur.len() >= 3 {
                out.push((std::mem::take(&mut cur), true));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() >= 2 {
        out.push((cur, false));
    }
    out
}

/// The chosen shapes (and the shapes inside chosen groups) in their stacking order, bottom
/// first.
pub fn pieces_of(tab: &DocTab, ids: &[u64]) -> Vec<Piece> {
    fn collect(n: &Node, out: &mut Vec<Piece>) {
        if !n.visible || n.locked {
            return;
        }
        match &n.kind {
            Kind::Group => {
                for c in &n.children {
                    collect(c, out);
                }
            }
            Kind::Shape(s) if usable(&s.geom) => {
                let mut path = s.geom.to_bez();
                path.apply_affine(s.xf.a());
                let (mut area, mut lines) = (vec![], vec![]);
                for (pts, closed) in flatten(&path, FLAT) {
                    if closed {
                        area.push(pts);
                    } else {
                        lines.push(pts);
                    }
                }
                if !area.is_empty() || !lines.is_empty() {
                    out.push(Piece { id: n.id, area, lines });
                }
            }
            _ => {}
        }
    }
    let mut order: Vec<(NodePath, u64)> = ids.iter().filter_map(|id| tab.doc.find(*id).map(|p| (p, *id))).collect();
    order.sort_by(|a, b| (a.0.master, a.0.page, a.0.idx.clone()).cmp(&(b.0.master, b.0.page, b.0.idx.clone())));
    let mut out = vec![];
    for (_, id) in order {
        if let Some(n) = tab.doc.get(id) {
            collect(n, &mut out);
        }
    }
    out
}

fn signed_area(c: &[[f64; 2]]) -> f64 {
    let n = c.len();
    (0..n).map(|i| c[i][0] * c[(i + 1) % n][1] - c[(i + 1) % n][0] * c[i][1]).sum::<f64>() / 2.0
}

fn even_odd(cs: &[Contour], p: Point) -> bool {
    let mut inside = false;
    for c in cs {
        let n = c.len();
        if n < 3 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (a, b) = (c[i], c[j]);
            if (a[1] > p.y) != (b[1] > p.y) && p.x < (b[0] - a[0]) * (p.y - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

fn bbox_of(c: &[[f64; 2]]) -> Rect {
    let mut r = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in c {
        r.x0 = r.x0.min(p[0]);
        r.y0 = r.y0.min(p[1]);
        r.x1 = r.x1.max(p[0]);
        r.y1 = r.y1.max(p[1]);
    }
    r
}

/// A polygon without repeated points and without the slits a line ending inside a region
/// leaves (out along the line and back the same way).
fn clean(mut c: Contour) -> Contour {
    let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-7 && (a[1] - b[1]).abs() < 1e-7;
    loop {
        let n = c.len();
        if n < 3 {
            return c;
        }
        let mut out: Contour = Vec::with_capacity(n);
        for &p in &c {
            if out.last().is_some_and(|q| same(*q, p)) {
                continue;
            }
            if out.len() >= 2 && same(out[out.len() - 2], p) {
                out.pop();
                continue;
            }
            out.push(p);
        }
        while out.len() >= 2 && same(out[0], out[out.len() - 1]) {
            out.pop();
        }
        while out.len() >= 3 && same(out[1], out[out.len() - 1]) {
            out.remove(0);
            out.pop();
        }
        while out.len() >= 3 && same(out[0], out[out.len() - 2]) {
            out.pop();
        }
        if out.len() == n {
            return out;
        }
        c = out;
    }
}

/// A point well inside a region (the middle of its widest span along a few lines across it).
fn interior(cs: &[Contour]) -> Point {
    let b = bbox_of(&cs[0]);
    let mut best: Option<(f64, Point)> = None;
    for vertical in [false, true] {
        for k in 1..16 {
            let t = k as f64 / 16.0;
            let at = if vertical { b.x0 + b.width() * t } else { b.y0 + b.height() * t };
            let mut xs: Vec<f64> = vec![];
            for c in cs {
                let n = c.len();
                for i in 0..n {
                    let (p, q) = (c[i], c[(i + 1) % n]);
                    let (pa, qa, pb, qb) = if vertical { (p[0], q[0], p[1], q[1]) } else { (p[1], q[1], p[0], q[0]) };
                    if (pa > at) != (qa > at) {
                        xs.push(pb + (at - pa) / (qa - pa) * (qb - pb));
                    }
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.chunks(2) {
                if let [a, z] = pair {
                    let w = z - a;
                    if best.is_none_or(|(bw, _)| w > bw) {
                        let m = (a + z) / 2.0;
                        best = Some((w, if vertical { Point::new(at, m) } else { Point::new(m, at) }));
                    }
                }
            }
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| b.center())
}

fn nearest_on(p: Point, a: [f64; 2], b: [f64; 2]) -> Point {
    let (a, b) = (Point::new(a[0], a[1]), Point::new(b[0], b[1]));
    let d = b - a;
    let l2 = d.hypot2();
    if l2 < 1e-18 {
        return a;
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    a + d * t
}

/// «Cerrar huecos»: each open line's end that stops within `gap` of another outline (or of its
/// own line further on) is carried on to it, a hair past, so the area it nearly closes becomes a
/// region. An end whose nearest outline is a gap already closed stays as it is.
fn close_gaps(lines: &mut [Contour], closed: &[Contour], gap: f64) {
    let mut bridges: Vec<([f64; 2], [f64; 2])> = vec![];
    for li in 0..lines.len() {
        for start in [true, false] {
            let l = &lines[li];
            let n = l.len();
            if n < 2 {
                continue;
            }
            let e = if start { l[0] } else { l[n - 1] };
            let ep = Point::new(e[0], e[1]);
            // How far along its own line each of its points is from this end.
            let mut along = vec![0.0; n];
            for i in 1..n {
                along[i] = along[i - 1] + (l[i][0] - l[i - 1][0]).hypot(l[i][1] - l[i - 1][1]);
            }
            let total = along[n - 1];
            let from_end = |i: usize| if start { along[i] } else { total - along[i] };
            let mut best: Option<(f64, Point, bool)> = None;
            let mut consider = |q: Point, bridge: bool| {
                let d = ep.distance(q);
                if d <= gap && best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, q, bridge));
                }
            };
            for c in closed {
                for i in 0..c.len().saturating_sub(1) {
                    consider(nearest_on(ep, c[i], c[i + 1]), false);
                }
            }
            for (oi, o) in lines.iter().enumerate() {
                for i in 0..o.len().saturating_sub(1) {
                    // Its own line right by this end doesn't count.
                    if oi == li && from_end(i).min(from_end(i + 1)) < gap * 2.0 {
                        continue;
                    }
                    consider(nearest_on(ep, o[i], o[i + 1]), false);
                }
            }
            for (a, b) in &bridges {
                consider(nearest_on(ep, *a, *b), true);
            }
            let Some((d, q, bridge)) = best else { continue };
            if bridge || d < 1e-6 {
                continue;
            }
            let tip = q + (q - ep) / d * (gap * 0.1).min(0.01);
            let t = [tip.x, tip.y];
            bridges.push((e, t));
            let l = &mut lines[li];
            if start {
                l.insert(0, t);
            } else {
                l.push(t);
            }
        }
    }
}

/// The separate regions the pieces' outlines make: a box round them all is cut along every
/// outline and line, and what touches the box's edge (the outside) is left out. Each region
/// knows which pieces cover it.
pub fn regions(pieces: &[Piece], gap: Option<f64>) -> Vec<Region> {
    let mut bounds = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut strings: Vec<Contour> = vec![];
    for pc in pieces {
        for c in pc.area.iter().chain(pc.lines.iter()) {
            bounds = bounds.union(bbox_of(c));
        }
        for c in &pc.area {
            let mut s = c.clone();
            s.push(c[0]);
            strings.push(s);
        }
    }
    if !(bounds.x0 <= bounds.x1 && bounds.y0 <= bounds.y1) {
        return vec![];
    }
    let mut lines: Vec<Contour> = pieces.iter().flat_map(|p| p.lines.iter().cloned()).collect();
    if let Some(g) = gap.filter(|g| *g > 0.0) {
        close_gaps(&mut lines, &strings, g);
    }
    strings.extend(lines);
    let m = 10.0 + gap.unwrap_or(0.0);
    let frame = bounds.inflate(m, m);
    let subject: Vec<Contour> = vec![vec![[frame.x0, frame.y0], [frame.x0, frame.y1], [frame.x1, frame.y1], [frame.x1, frame.y0]]];
    let shapes = subject.slice_by(&strings, FillRule::NonZero);
    let eps = 1e-6 * (1.0 + frame.width().max(frame.height()));
    let edge = |p: &[f64; 2]| (p[0] - frame.x0).abs() < eps || (p[0] - frame.x1).abs() < eps || (p[1] - frame.y0).abs() < eps || (p[1] - frame.y1).abs() < eps;
    let mut out = vec![];
    for shape in shapes {
        let mut it = shape.into_iter();
        let Some(outer) = it.next() else { continue };
        if outer.iter().any(edge) {
            continue;
        }
        let outer = clean(outer);
        if outer.len() < 3 || signed_area(&outer).abs() <= MIN_AREA {
            continue;
        }
        let mut contours = vec![outer];
        contours.extend(it.map(clean).filter(|c| c.len() >= 3 && signed_area(c).abs() > MIN_AREA));
        let p = interior(&contours);
        let inside = pieces.iter().filter(|pc| !pc.area.is_empty() && even_odd(&pc.area, p)).map(|pc| pc.id).collect();
        let bbox = bbox_of(&contours[0]);
        out.push(Region { contours, bbox, inside });
    }
    out
}

/// The region under `p`.
pub fn region_at(regions: &[Region], p: Point) -> Option<usize> {
    regions.iter().position(|r| r.contains(p))
}

/// A drag of the builder carried on to `q` (page units, `zoom` screen points to one): every
/// region the pointer crosses on the way is taken, in order.
pub fn drag_to(pts: &mut Vec<Point>, picked: &mut Vec<usize>, regions: &[Region], q: Point, zoom: f64) {
    let Some(last) = pts.last().copied() else {
        pts.push(q);
        return;
    };
    let d = last.distance(q);
    if d * zoom < 1.0 {
        return;
    }
    // In steps of about a screen point, so a quick drag misses nothing.
    let steps = (d * zoom).ceil().clamp(1.0, 4000.0) as usize;
    for k in 1..=steps {
        let p = last + (q - last) * (k as f64 / steps as f64);
        if let Some(i) = region_at(regions, p) {
            if !picked.contains(&i) {
                picked.push(i);
            }
        }
    }
    pts.push(q);
}

/// Regions as one outline (they share their edges exactly, so they join cleanly), fitted to few
/// cubic curves.
fn joined(regions: &[&Region]) -> BezPath {
    let all: Vec<Contour> = regions.iter().flat_map(|r| r.contours.iter().cloned()).collect();
    let empty: Vec<Contour> = vec![];
    let merged: Vec<Contour> = all.overlay(&empty, OverlayRule::Union, FillRule::NonZero).into_iter().flatten().collect();
    crate::booleans::fit_contours(merged, FLAT)
}

/// Joins (or with `remove` takes away) the regions `picked` of `cache` (worked out for the
/// chosen shapes of `tab`): the shapes they lie in lose them, and joined they make one new shape
/// above the topmost of them, with its fill and stroke (`fill` and `stroke` when the options
/// say so, or when no shape covers them). One undo step; false when nothing changed.
pub fn build(tab: &mut DocTab, cache: &Cache, picked: &[usize], remove: bool, opts: &BuilderOpts, fill: &Paint, stroke: &StrokeStyle) -> bool {
    let regions = &cache.regions;
    let mut chosen: Vec<usize> = vec![];
    for i in picked {
        if *i < regions.len() && !chosen.contains(i) {
            chosen.push(*i);
        }
    }
    if chosen.is_empty() {
        return false;
    }
    // Each shape that loses area, and what is left of it (None: nothing).
    let mut changes: Vec<(u64, Option<BezPath>)> = vec![];
    for pc in cache.pieces.iter().filter(|p| !p.area.is_empty()) {
        let own: Vec<usize> = (0..regions.len()).filter(|i| regions[*i].inside.contains(&pc.id)).collect();
        if !own.iter().any(|i| chosen.contains(i)) {
            continue;
        }
        let left: Vec<&Region> = own.iter().filter(|i| !chosen.contains(i)).map(|i| &regions[*i]).collect();
        let rest = if left.is_empty() { None } else { Some(joined(&left)) };
        changes.push((pc.id, rest.filter(|b| !b.elements().is_empty())));
    }
    if remove && changes.is_empty() {
        return false;
    }
    let made = (!remove).then(|| {
        let src = if opts.from_object { chosen.iter().find_map(|i| regions[*i].top()) } else { None };
        (joined(&chosen.iter().map(|i| &regions[*i]).collect::<Vec<_>>()), src)
    });
    if made.as_ref().is_some_and(|(b, _)| b.elements().is_empty()) && changes.is_empty() {
        return false;
    }
    tab.snapshot(if remove { "Quitar regiones" } else { "Unir regiones" });
    let before = tab.sel.clone();
    let mut made_id = None;
    if let Some((bez, src)) = made.filter(|(b, _)| !b.elements().is_empty()) {
        let id = tab.doc.new_id();
        let geom = Geom::Path(VPath::from_bez(&bez));
        let node = match src.and_then(|s| tab.doc.get(s)).cloned() {
            // The look of the shape it takes it from: its fill, stroke, opacity, effects...
            Some(mut n) => {
                n.id = id;
                n.children.clear();
                n.repeat = None;
                n.symbol = None;
                if let Kind::Shape(s) = &mut n.kind {
                    s.geom = geom;
                    s.xf = Xf::default();
                    s.frame = false;
                }
                n
            }
            None => Node::new(id, "Forma", Kind::Shape(ShapeData { geom, fill: fill.clone(), stroke: stroke.clone(), xf: Xf::default(), frame: false })),
        };
        // Above the shape whose look it takes, else above the topmost one that gave it area.
        let anchor = src.or_else(|| {
            let mut ids: Vec<(NodePath, u64)> = changes.iter().filter_map(|c| tab.doc.find(c.0).map(|p| (p, c.0))).collect();
            ids.sort_by(|a, b| (a.0.master, a.0.page, a.0.idx.clone()).cmp(&(b.0.master, b.0.page, b.0.idx.clone())));
            ids.last().map(|x| x.1)
        });
        let placed = anchor.and_then(|a| tab.doc.find(a)).and_then(|p| tab.doc.siblings_mut(&p)).map(|(list, i)| list.insert((i + 1).min(list.len()), node.clone())).is_some();
        if !placed {
            let page = tab.page;
            tab.insert(page, node);
        }
        made_id = Some(id);
    }
    for (id, rest) in &changes {
        if let (Some(b), Some(Node { kind: Kind::Shape(s), .. })) = (rest, tab.doc.get_mut(*id)) {
            s.geom = Geom::Path(VPath::from_bez(b));
            s.xf = Xf::default();
        }
    }
    let gone: Vec<u64> = changes.iter().filter(|c| c.1.is_none()).map(|c| c.0).collect();
    crate::ops::remove_nodes(&mut tab.doc, &gone);
    // Still chosen: what was chosen and is left, and what was made (unless it went into a
    // chosen group).
    tab.sel = before.into_iter().filter(|id| tab.doc.find(*id).is_some()).collect();
    if let Some(id) = made_id {
        if !crate::cutting::within_chosen(tab, id) {
            tab.sel.push(id);
        }
    }
    // «Agrupar el resultado»: what's left and what's made, together in one group.
    if opts.group && tab.sel.len() >= 2 {
        let mut order: Vec<(NodePath, u64)> = tab.sel.iter().filter_map(|id| tab.doc.find(*id).map(|p| (p, *id))).collect();
        order.sort_by(|a, b| (a.0.master, a.0.page, a.0.idx.clone()).cmp(&(b.0.master, b.0.page, b.0.idx.clone())));
        if let Some(first) = order.first().map(|x| x.0.clone()) {
            let ids: Vec<u64> = order.iter().map(|x| x.1).collect();
            let nodes = crate::ops::remove_nodes(&mut tab.doc, &ids);
            let gid = tab.doc.new_id();
            let mut g = Node::new(gid, "Grupo", Kind::Group);
            g.children = nodes;
            match tab.doc.siblings_mut(&first) {
                Some((list, i)) => list.insert(i.min(list.len()), g),
                None => {
                    if let Some(p) = tab.doc.page_list_mut(first.master).get_mut(first.page) {
                        p.layers.push(g);
                    }
                }
            }
            tab.sel = vec![gid];
        }
    }
    tab.touch();
    true
}

/// Fills a polygon (holes included, even-odd) on the screen, line by line: egui fills only
/// convex shapes.
fn fill_screen(painter: &egui::Painter, polys: &[Vec<egui::Pos2>], color: egui::Color32) {
    let clip = painter.clip_rect();
    let (mut y0, mut y1) = (f32::MAX, f32::MIN);
    for p in polys {
        for q in p {
            y0 = y0.min(q.y);
            y1 = y1.max(q.y);
        }
    }
    let (y0, y1) = (y0.max(clip.top()).floor(), y1.min(clip.bottom()).ceil());
    if y1 <= y0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let mut xs: Vec<f32> = vec![];
    let mut y = y0;
    while y < y1 {
        let yc = y + 0.5;
        xs.clear();
        for p in polys {
            let n = p.len();
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                if (a.y > yc) != (b.y > yc) {
                    xs.push(a.x + (yc - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks(2) {
            if let [a, z] = pair {
                let (a, z) = (a.max(clip.left()), z.min(clip.right()));
                if z > a {
                    mesh.add_colored_rect(egui::Rect::from_min_max(egui::pos2(a, y), egui::pos2(z, y + 1.0)), color);
                }
            }
        }
        y += 1.0;
    }
    painter.add(mesh);
}

impl App {
    /// The regions of the shapes chosen on `page` (worked out again only when something
    /// changed).
    pub(crate) fn builder_regions(&self, page: usize) -> Option<Rc<Cache>> {
        let tab = self.tab()?;
        let ids = crate::cutting::chosen_on(tab, page);
        if ids.is_empty() {
            return None;
        }
        let o = &self.builder.opts;
        let key = (self.active, tab.rev, ids.clone(), page, o.close_gaps, o.gap.to_bits());
        if let Some(c) = self.builder.cache.borrow().as_ref().filter(|c| c.key == key) {
            return Some(c.clone());
        }
        let pieces = pieces_of(tab, &ids);
        let regions = regions(&pieces, o.close_gaps.then_some(o.gap));
        let c = Rc::new(Cache { key, pieces, regions });
        *self.builder.cache.borrow_mut() = Some(c.clone());
        Some(c)
    }

    /// A press with the builder: the region under it is the first one taken (⌥: taken away).
    pub(crate) fn builder_press(&mut self, page: usize, p: Point, mods: egui::Modifiers, now: f64) -> bool {
        let Some(cache) = self.builder_regions(page).filter(|c| !c.pieces.is_empty()) else {
            self.notify("Elige primero las formas que quieras unir o recortar.", now);
            return true;
        };
        let picked: Vec<usize> = region_at(&cache.regions, p).into_iter().collect();
        self.drag = crate::tools::Drag::Build { page, pts: vec![p], picked, remove: mods.alt, cache };
        true
    }

    /// The builder let go: the regions taken are joined (or taken away).
    pub(crate) fn builder_release(&mut self, picked: &[usize], remove: bool, cache: &Cache) {
        if picked.is_empty() {
            return;
        }
        let (fill, stroke) = (self.fill.clone(), if self.stroke.visible() { self.stroke.clone() } else { StrokeStyle::default() });
        let opts = self.builder.opts.clone();
        let Some(tab) = self.tab_mut() else { return };
        build(tab, cache, picked, remove, &opts, &fill, &stroke);
    }

    /// The regions on the Lienzo: every one's outline faintly, the one under the pointer (and
    /// those a drag has crossed) filled — in the accent colour to join, in red to take away.
    pub(crate) fn paint_shape_builder(&self, painter: &egui::Painter) {
        if self.tool() != crate::tools::Tool::ShapeBuilder {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let alt = painter.ctx().input(|i| i.modifiers.alt);
        let (page, cache, marked, remove, trail): (usize, Rc<Cache>, Vec<usize>, bool, Vec<Point>) = match &self.drag {
            crate::tools::Drag::Build { page, pts, picked, remove, cache } => (*page, cache.clone(), picked.clone(), *remove, pts.clone()),
            _ => {
                let Some((page, p)) = self.cursor_pt else { return };
                let Some(cache) = self.builder_regions(page) else { return };
                let under: Vec<usize> = region_at(&cache.regions, p).into_iter().collect();
                (page, cache, under, alt, vec![])
            }
        };
        let accent = self.pal.accent;
        let tint = if remove { egui::Color32::from_rgb(255, 69, 58) } else { accent };
        let to_screen = |c: &Contour| -> Vec<egui::Pos2> {
            // Points closer than half a screen point to the last one kept add nothing here.
            let mut v: Vec<egui::Pos2> = Vec::with_capacity(c.len());
            for p in c {
                let q = crate::canvas::page_to_screen(tab, self.canvas_rect, page, Point::new(p[0], p[1]));
                if v.last().is_none_or(|l: &egui::Pos2| l.distance(q) >= 0.5) {
                    v.push(q);
                }
            }
            v
        };
        let faint = egui::Stroke::new(1.0, accent.gamma_multiply(0.45));
        for r in &cache.regions {
            for c in &r.contours {
                let pts = to_screen(c);
                if pts.len() >= 3 {
                    painter.add(egui::Shape::closed_line(pts, faint));
                }
            }
        }
        for i in marked {
            let Some(r) = cache.regions.get(i) else { continue };
            let polys: Vec<Vec<egui::Pos2>> = r.contours.iter().map(|c| to_screen(c)).filter(|p| p.len() >= 3).collect();
            // Lightened, then tinted, its edge on a light line: it shows on any colour (the
            // accent's own too).
            fill_screen(painter, &polys, egui::Color32::from_white_alpha(100));
            fill_screen(painter, &polys, tint.gamma_multiply(0.22));
            for p in polys {
                painter.add(egui::Shape::closed_line(p.clone(), egui::Stroke::new(3.0, egui::Color32::WHITE)));
                painter.add(egui::Shape::closed_line(p, egui::Stroke::new(1.5, tint)));
            }
        }
        if trail.len() >= 2 {
            let line: Vec<egui::Pos2> = trail.iter().map(|p| crate::canvas::page_to_screen(tab, self.canvas_rect, page, *p)).collect();
            painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(3.0, egui::Color32::WHITE)));
            painter.add(egui::Shape::line(line, egui::Stroke::new(1.5, tint)));
        }
    }

    /// The builder's options: where a joined shape's colours come from, closing small gaps and
    /// keeping the results together.
    pub(crate) fn shape_builder_options(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{num_field, section, segmented, Tip};
        let pal = self.pal;
        section(ui, &pal, "Generador de formas", None, |ui| {
            let o = &mut self.builder.opts;
            ui.label(egui::RichText::new("Color al unir").size(11.5).color(pal.muted)).tip("El relleno y el trazado de la forma nueva");
            let w = ui.available_width();
            segmented(ui, &pal, &mut o.from_object, &[(true, "De la forma"), (false, "Los actuales")], w);
            ui.add_space(4.0);
            crate::theme::checkbox(ui, &mut o.close_gaps, "Cerrar huecos").tip("Los extremos de una línea abierta que quedan cerca de otro contorno lo tocan");
            ui.add_enabled_ui(o.close_gaps, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Hueco");
                    num_field!(ui, &mut o.gap, 0.1..=100.0, ui.add(crate::units::Num::new(&mut o.gap).range(0.1..=100.0).speed(0.1).max_decimals(1).suffix(" pt"))).tip("La distancia más grande que se cierra");
                });
            });
            crate::theme::checkbox(ui, &mut o.group, "Agrupar el resultado").tip("Lo que queda y la forma nueva siguen juntos en un grupo");
            crate::theme::note(ui, "Clic en una región o arrastra por varias para unirlas; con ⌥, para quitarlas.");
        });
    }

    /// YADESIGN_TEST=generador: three overlapping circles, and a rectangle with a line across it,
    /// all chosen, the pointer resting where the circles meet (that region shows);
    /// =generadorarrastre: a drag across the top two circles, held (the regions taken show);
    /// =generadorunir: that drag let go, the shape made shown with its nodes (Nodo);
    /// =generadorquitar: the regions where the circles meet and the rectangle's upper part taken
    /// away (as with ⌥), what's left shown with its nodes. The node counts are printed
    /// (YADESIGN_GENERADOR).
    pub(crate) fn builder_test(&mut self) {
        use crate::tools::Tool;
        let test = std::env::var("YADESIGN_TEST").unwrap_or_default();
        if !test.starts_with("generador") {
            return;
        }
        let f = self.frame_no;
        if f == 20 {
            let nd = crate::sample::NewDoc { title: "Generador".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
            let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
            let shape = |tab: &mut DocTab, name: &str, geom: Geom, at: (f64, f64), fill: Paint, stroke: StrokeStyle| -> u64 {
                let id = tab.doc.new_id();
                tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf: Xf::translate(at.0, at.1), frame: false })));
                id
            };
            let ink = StrokeStyle::solid(Rgba::hex(0x1D1D1F), 2.0);
            let mut sel = vec![
                shape(&mut tab, "A", Geom::Ellipse { w: 220.0, h: 220.0 }, (90.0, 90.0), Paint::Solid(Rgba::hex(0xFF9F0A)), ink.clone()),
                shape(&mut tab, "B", Geom::Ellipse { w: 220.0, h: 220.0 }, (230.0, 90.0), Paint::Solid(Rgba::hex(0x0A84FF)), ink.clone()),
                shape(&mut tab, "C", Geom::Ellipse { w: 200.0, h: 200.0 }, (170.0, 220.0), Paint::Solid(Rgba::hex(0x30D158)), ink.clone()),
                shape(&mut tab, "R", Geom::Rect { w: 320.0, h: 150.0, r: 0.0, rc: None, ck: None }, (110.0, 480.0), Paint::Solid(Rgba::hex(0xBF5AF2)), ink.clone()),
            ];
            let line = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(0.0, 120.0), PNode::corner(380.0, 0.0)], closed: false }] };
            sel.push(shape(&mut tab, "Línea", Geom::Path(line), (80.0, 500.0), Paint::None, StrokeStyle::solid(Rgba::hex(0x1D1D1F), 2.0)));
            tab.sel = sel;
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(Tool::ShapeBuilder);
        }
        let Some(tab) = self.tab() else { return };
        let at = |p: (f64, f64)| crate::canvas::page_to_screen(tab, self.canvas_rect, 0, Point::new(p.0, p.1));
        let (a, z) = (at((130.0, 190.0)), at((410.0, 190.0)));
        let mut ev: Vec<egui::Event> = vec![];
        let press = |e: &mut Vec<egui::Event>, pos: egui::Pos2, pressed: bool| {
            e.push(egui::Event::PointerMoved(pos));
            e.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        };
        let printed = |app: &App| -> String {
            let Some(tab) = app.tab() else { return String::new() };
            tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).map(|n| format!("{} {}", n.name, crate::booleans::node_outline(n).map(|p| crate::curvefit::node_count(&p)).unwrap_or(0))).collect::<Vec<_>>().join(", ")
        };
        match (test.as_str(), f) {
            ("generador", 40..=45) => ev.push(egui::Event::PointerMoved(at((270.0, 240.0)))),
            ("generadorarrastre" | "generadorunir", 40) => ev.push(egui::Event::PointerMoved(a)),
            ("generadorarrastre" | "generadorunir", 42) => press(&mut ev, a, true),
            ("generadorarrastre" | "generadorunir", 43..=69) => ev.push(egui::Event::PointerMoved(a + (z - a) * ((f - 42) as f32 / 27.0))),
            ("generadorunir", 70) => press(&mut ev, z, false),
            ("generadorunir", 90) => {
                println!("YADESIGN_GENERADOR: unir, nodos [{}]", printed(self));
                self.set_tool(Tool::Node);
            }
            ("generadorquitar", 40) => {
                let Some(cache) = self.builder_regions(0) else { return };
                let picked: Vec<usize> = [(270.0, 240.0), (300.0, 520.0)].iter().filter_map(|p| region_at(&cache.regions, Point::new(p.0, p.1))).collect();
                self.builder_release(&picked, true, &cache);
                println!("YADESIGN_GENERADOR: quitar {} regiones de {}, nodos [{}]", picked.len(), cache.regions.len(), printed(self));
                self.set_tool(Tool::Node);
            }
            _ => {}
        }
        self.pending_events.extend(ev);
    }
}

/// The checks of `--selftest`: regions of two overlapping circles and a rectangle, a line that
/// cuts one, a gap closed; joining keeps few nodes and the exact outline; taking a region away
/// leaves the rest; the untouched rectangle stays a rectangle; undo puts everything back.
pub fn self_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    let nd = crate::sample::NewDoc { title: "Generador".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
    let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
    let shape = |tab: &mut DocTab, geom: Geom, x: f64, y: f64, c: u32, name: &str| {
        let id = tab.doc.new_id();
        tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(c)), stroke: StrokeStyle::solid(Rgba::hex(0x1D1D1F), 1.0), xf: Xf::translate(x, y), frame: false })))
    };
    let a = shape(&mut tab, Geom::Ellipse { w: 100.0, h: 100.0 }, 100.0, 100.0, 0xFF9F0A, "A");
    let b = shape(&mut tab, Geom::Ellipse { w: 100.0, h: 100.0 }, 160.0, 100.0, 0x0A84FF, "B");
    let r = shape(&mut tab, Geom::Rect { w: 60.0, h: 40.0, r: 0.0, rc: None, ck: None }, 400.0, 100.0, 0x30D158, "R");
    tab.sel = vec![a, b, r];
    let opts = BuilderOpts::default();
    let make = |tab: &DocTab, gap: Option<f64>| {
        let pieces = pieces_of(tab, &tab.sel);
        let regions = regions(&pieces, gap);
        Cache { key: (0, 0, vec![], 0, false, 0), pieces, regions }
    };
    // The circles' own outlines (as drawn), what they cover together and what they share,
    // worked out finely.
    let outline = |tab: &DocTab, id: u64| tab.doc.get(id).and_then(crate::booleans::node_outline).unwrap_or_default();
    let (oa, ob) = (outline(&tab, a), outline(&tab, b));
    let fine = [crate::booleans::flatten_tol(&oa, 0.001), crate::booleans::flatten_tol(&ob, 0.001)];
    let union = crate::booleans::run_polygons(crate::booleans::BoolOp::Add, &fine).into_iter().next().unwrap_or_default();
    let lens = crate::booleans::run_polygons(crate::booleans::BoolOp::Intersect, &fine).into_iter().next().unwrap_or_default();
    let area = |p: &BezPath| kurbo::Shape::area(p).abs();
    let c0 = make(&tab, None);
    // Two circles: their lens and the two crescents; the rectangle on its own.
    let lens_at = region_at(&c0.regions, Point::new(180.0, 150.0));
    let left_at = region_at(&c0.regions, Point::new(120.0, 150.0));
    let right_at = region_at(&c0.regions, Point::new(240.0, 150.0));
    let rect_at = region_at(&c0.regions, Point::new(430.0, 120.0));
    let lens_area = lens_at.map(|i| c0.regions[i].area()).unwrap_or(0.0);
    let lens_ok = lens_at.is_some_and(|i| c0.regions[i].inside == vec![a, b]) && (lens_area - area(&lens)).abs() < 0.5;
    out.push((
        format!("generador de formas: {} regiones (lente de {lens_area:.1} pt², debe ser {:.1}, arriba B; medias lunas; rectángulo)", c0.regions.len(), area(&lens)),
        c0.regions.len() == 4 && lens_ok && left_at.is_some() && right_at.is_some() && rect_at.is_some(),
    ));
    // Joining the three regions of the circles: one shape, the union's outline, few nodes.
    let picked: Vec<usize> = [left_at, lens_at, right_at].into_iter().flatten().collect();
    let done = build(&mut tab, &c0, &picked, false, &opts, &Paint::None, &StrokeStyle::default());
    let made: Vec<&Node> = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).filter(|n| n.id != r).collect();
    let made_outline = made.first().and_then(|n| crate::booleans::node_outline(n)).unwrap_or_default();
    let nodes = crate::curvefit::node_count(&made_outline);
    let off = crate::curvefit::stray(&made_outline, &union, 0.002).max(crate::curvefit::stray(&union, &made_outline, 0.002));
    let curves = made_outline.elements().iter().any(|e| matches!(e, kurbo::PathEl::CurveTo(..)));
    let colour = made.first().is_some_and(|n| matches!(&n.kind, Kind::Shape(s) if s.fill == Paint::Solid(Rgba::hex(0xFF9F0A))));
    let rect_kept = tab.doc.get(r).is_some_and(|n| matches!(&n.kind, Kind::Shape(s) if matches!(s.geom, Geom::Rect { .. })));
    out.push((
        format!("generador de formas: unir las regiones de dos círculos da una forma de {nodes} nodos a {off:.3} pt de su contorno, con el color de la forma de arriba; el rectángulo intacto"),
        done && made.len() == 1 && nodes <= 12 && off <= 0.1 && curves && colour && rect_kept && tab.doc.get(a).is_none() && tab.doc.get(b).is_none(),
    ));
    // Undo, then take the lens away: the two crescents stay (each its own colour), nothing new.
    tab.undo();
    let back = tab.doc.get(a).is_some() && tab.doc.get(b).is_some();
    tab.sel = vec![a, b, r];
    let c1 = make(&tab, None);
    let lens_i = region_at(&c1.regions, Point::new(180.0, 150.0)).into_iter().collect::<Vec<_>>();
    let removed = build(&mut tab, &c1, &lens_i, true, &opts, &Paint::None, &StrokeStyle::default());
    let left_area = tab.doc.get(a).and_then(crate::booleans::node_outline).map(|p| area(&p)).unwrap_or(0.0);
    let right_area = tab.doc.get(b).and_then(crate::booleans::node_outline).map(|p| area(&p)).unwrap_or(0.0);
    let want = area(&oa) - area(&lens);
    let count = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).count();
    let a_nodes = tab.doc.get(a).and_then(crate::booleans::node_outline).map(|p| crate::curvefit::node_count(&p)).unwrap_or(99);
    out.push((
        format!("generador de formas: ⌥ quita la lente; quedan dos medias lunas de {left_area:.1} y {right_area:.1} pt² (deben ser {want:.1}), {a_nodes} nodos"),
        back && removed && count == 3 && (left_area - want).abs() < 1.0 && (right_area - want).abs() < 1.0 && a_nodes <= 10,
    ));
    // A line across the rectangle cuts it in two regions; a line stopping 2 pt short of its edge
    // does only with «Cerrar huecos».
    tab.undo();
    let line = |tab: &mut DocTab, x0: f64, x1: f64| {
        let id = tab.doc.new_id();
        let path = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(x0, 120.0), PNode::corner(x1, 120.0)], closed: false }] };
        tab.insert(0, Node::new(id, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(path), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 1.0), xf: Xf::default(), frame: false })))
    };
    let across = line(&mut tab, 380.0, 480.0);
    tab.sel = vec![r, across];
    let cut = make(&tab, None).regions.len();
    tab.doc.remove(across);
    let short = line(&mut tab, 380.0, 458.0);
    tab.sel = vec![r, short];
    let open = make(&tab, None).regions.len();
    let closed = make(&tab, Some(3.0)).regions.len();
    out.push((format!("generador de formas: una línea parte el rectángulo ({cut} regiones); a 2 pt del borde, {open} sin cerrar huecos y {closed} cerrándolos"), cut == 2 && open == 1 && closed == 2));
    out
}
