//! Graph's timelines and swimlane diagrams, and what finishes every diagram's lines: corners
//! rounded and lines that would cross a node taken round it. Laid out by YA! Design's own engine,
//! like the rest of Graph (this file is a child module of graph.rs, as graphkinds.rs is).

use super::kinds::Extra;
use super::*;
use kurbo::PathEl;

fn seg(a: Point, b: Point) -> BezPath {
    let mut p = BezPath::new();
    p.move_to(a);
    p.line_to(b);
    p
}

fn poly(pts: &[Point]) -> BezPath {
    let mut b = BezPath::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            b.move_to(*p);
        } else {
            b.line_to(*p);
        }
    }
    b.close_path();
    b
}

/// What hangs from a node, depth first (hidden branches stay out).
fn descendants(w: &Work, id: u32) -> Vec<u32> {
    let mut out = vec![];
    let mut stack: Vec<u32> = w.kids_of(id).iter().rev().copied().collect();
    while let Some(k) = stack.pop() {
        out.push(k);
        for c in w.kids_of(k).iter().rev() {
            stack.push(*c);
        }
    }
    out
}

/// The colour of the branch a node is in: its main branch's own (set by hand) or the theme's.
fn branch_colour(w: &Work, theme: &Theme, id: u32) -> Rgba {
    let mut cur = id;
    for _ in 0..64 {
        if w.depth.get(&cur).copied().unwrap_or(0) <= 1 {
            break;
        }
        match w.d.node(cur).and_then(|n| n.parent) {
            Some(p) => cur = p,
            None => break,
        }
    }
    let own = w.d.node(cur).and_then(|n| n.paint.as_ref().and_then(|p| p.main_color()).or(n.fill));
    own.unwrap_or_else(|| hex(theme.colors[w.branch.get(&cur).copied().unwrap_or(0) % 6]))
}

// ---------------------------------------------------------------------------------------------
// Timelines

/// The title at the start of an axis, the events (the title's children) along it, one above and
/// the next below, each joined to the axis by a marker and a stem; what hangs from an event
/// stacks away from the axis under it. Grows the way the diagram's direction says (to the
/// right, down, left or up).
pub(super) fn timeline(w: &Work, theme: &Theme, rects: &mut HashMap<u32, Rect>, edges: &mut Vec<LEdge>, outs: &mut HashMap<u32, Vec2>, ex: &mut Extra) {
    let d = w.d;
    let Some(&root) = w.roots.first() else { return };
    let dir = d.dir;
    let horizontal = matches!(dir, Dir::Right | Dir::Left);
    // A box's size along the axis and across it.
    let sz = |id: u32| -> (f64, f64) {
        let (bw, bh) = w.size.get(&id).copied().unwrap_or((40.0, 20.0));
        if horizontal {
            (bw, bh)
        } else {
            (bh, bw)
        }
    };
    let at = |c: f64, m: f64| map_pt(dir, c, m);
    let way = |c: f64, m: f64| map_pt(dir, c, m) - map_pt(dir, 0.0, 0.0);
    let events: Vec<u32> = w.kids_of(root).to_vec();
    let under: Vec<Vec<u32>> = events.iter().map(|e| descendants(w, *e)).collect();
    let gap = d.gap.clamp(2.0, 60.0);
    let lw = d.link_width.max(0.5);
    let aw = (lw * 2.0).max(2.5);
    let marker = (aw * 1.9).max(5.0);
    // Each event's column along the axis: as wide as the widest of it and what hangs from it.
    let col_w: Vec<f64> = events.iter().enumerate().map(|(i, e)| under[i].iter().map(|k| sz(*k).0).fold(sz(*e).0, f64::max)).collect();
    let step = (d.level_gap * 0.6).max(d.size * 2.4).max(marker * 3.0);
    // Evenly spaced: two on the same side (every other one) keep clear of each other.
    let need = (2..events.len()).map(|i| (col_w[i - 2] + col_w[i]) / 2.0 + gap).fold(0.0, f64::max);
    let pitch = step.max(need / 2.0);
    let pos: Vec<f64> = (0..events.len()).map(|i| i as f64 * pitch).collect();
    let (ta, tc) = sz(root);
    let near = d.level_gap.max(tc / 2.0 + gap).max(marker * 2.5);
    let first = pos.first().copied().unwrap_or(0.0);
    let last = pos.last().copied().unwrap_or(first);
    // The title ends where the first marker begins.
    let title_mid = first - marker - gap - ta / 2.0;
    rects.insert(root, map_rect(dir, -tc / 2.0, title_mid - ta / 2.0, tc / 2.0, title_mid + ta / 2.0));
    outs.insert(root, way(0.0, 1.0));
    // The axis, with its arrowhead.
    let axis_col = darker(hex(theme.line), 0.15);
    let axis_end = last + (pitch * 0.8).clamp(40.0, 120.0);
    ex.decor.push(Decor::line(seg(at(0.0, title_mid), at(0.0, axis_end)), axis_col, aw));
    let (hl, hw) = (aw * 2.8, aw * 1.9);
    ex.decor.push(Decor::fill(poly(&[at(0.0, axis_end + hl), at(hw, axis_end - 1.0), at(-hw, axis_end - 1.0)]), axis_col));
    for (i, e) in events.iter().enumerate() {
        let s = if i % 2 == 0 { -1.0 } else { 1.0 };
        let colour = branch_colour(w, theme, *e);
        let (ca, cc) = sz(*e);
        let (c0, c1) = if s < 0.0 { (-(near + cc), -near) } else { (near, near + cc) };
        rects.insert(*e, map_rect(dir, c0, pos[i] - ca / 2.0, c1, pos[i] + ca / 2.0));
        outs.insert(*e, way(s, 0.0));
        // Its marker on the axis (it picks the event when clicked), and its stem to the card.
        ex.decor.push(Decor { path: kurbo::Circle::new(at(0.0, pos[i]), marker).to_path(0.1), fill: Some(colour), stroke: Some((Rgba::WHITE, 2.0)), dash: vec![], node: Some(*e) });
        let mut stem = LEdge::new(root, *e, seg(at(s * marker, pos[i]), at(s * near, pos[i])), lw * 1.2, colour);
        if d.arrows {
            stem.arrow = arrival(&stem.path);
        }
        edges.push(stem);
        // What hangs from it, stacked away from the axis.
        let mut far = near + cc;
        for k in &under[i] {
            let (ka, kc) = sz(*k);
            let d0 = far + gap * 0.9;
            let (c0, c1) = if s < 0.0 { (-(d0 + kc), -d0) } else { (d0, d0 + kc) };
            rects.insert(*k, map_rect(dir, c0, pos[i] - ka / 2.0, c1, pos[i] + ka / 2.0));
            outs.insert(*k, way(s, 0.0));
            let parent = d.node(*k).and_then(|n| n.parent).filter(|p| rects.contains_key(p)).unwrap_or(*e);
            edges.push(LEdge::new(parent, *k, seg(at(s * far, pos[i]), at(s * d0, pos[i])), lw, colour));
            far = d0 + kc;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Swimlanes

/// Each step's column: after what comes before it in its lane and after what leads to it; a
/// line that closes a loop doesn't count.
fn columns(all: &[u32], edges: &[(u32, u32)]) -> HashMap<u32, usize> {
    let mut succ: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut has_in: HashSet<u32> = HashSet::new();
    for (a, b) in edges {
        succ.entry(*a).or_default().push(*b);
        has_in.insert(*b);
    }
    // Depth first from the steps nothing leads to (in the order they were written), then from
    // any left (loops with no way in): a line to a step still being visited closes a loop.
    fn visit(u: u32, succ: &HashMap<u32, Vec<u32>>, state: &mut HashMap<u32, u8>, back: &mut HashSet<(u32, u32)>, post: &mut Vec<u32>) {
        state.insert(u, 1);
        if let Some(vs) = succ.get(&u) {
            for v in vs {
                match state.get(v).copied().unwrap_or(0) {
                    1 => {
                        back.insert((u, *v));
                    }
                    0 => visit(*v, succ, state, back, post),
                    _ => {}
                }
            }
        }
        state.insert(u, 2);
        post.push(u);
    }
    let mut state: HashMap<u32, u8> = HashMap::new();
    let mut back: HashSet<(u32, u32)> = HashSet::new();
    let mut post: Vec<u32> = vec![];
    for id in all.iter().filter(|i| !has_in.contains(i)).chain(all.iter()) {
        if state.get(id).copied().unwrap_or(0) == 0 {
            visit(*id, &succ, &mut state, &mut back, &mut post);
        }
    }
    let mut col: HashMap<u32, usize> = HashMap::new();
    for u in post.iter().rev() {
        let c = col.get(u).copied().unwrap_or(0);
        col.insert(*u, c);
        if let Some(vs) = succ.get(u) {
            for v in vs {
                if !back.contains(&(*u, *v)) {
                    let e = col.entry(*v).or_insert(0);
                    *e = (*e).max(c + 1);
                }
            }
        }
    }
    col
}

/// One line between two steps: out of the side facing the other, at right angles (or a curve, or
/// straight, as the diagram says).
fn lane_route(ra: Rect, rb: Rect, style: LinkStyle, gutter: f64) -> BezPath {
    let (ca, cb) = (ra.center(), rb.center());
    let ahead = rb.x0 >= ra.x1 + 6.0;
    let same_row = (ca.y - cb.y).abs() < 1.0;
    let down = cb.y >= ca.y;
    let mut p = BezPath::new();
    match style {
        LinkStyle::Straight => {
            p.move_to(boundary(ra, NodeShape::Rect, cb));
            p.line_to(boundary(rb, NodeShape::Rect, ca));
        }
        LinkStyle::Curved | LinkStyle::Auto if ahead => return route(LinkStyle::Curved, Point::new(ra.x1, ca.y), Point::new(rb.x0, cb.y), Vec2::new(1.0, 0.0), None),
        LinkStyle::Curved | LinkStyle::Auto => {
            let (a, b) = (Point::new(ca.x, if down { ra.y1 } else { ra.y0 }), Point::new(cb.x, if down { rb.y0 } else { rb.y1 }));
            return route(LinkStyle::Curved, a, b, Vec2::new(0.0, if down { 1.0 } else { -1.0 }), None);
        }
        LinkStyle::Elbow => {
            if ahead && same_row {
                p.move_to((ra.x1, ca.y));
                p.line_to((rb.x0, cb.y));
            } else if ahead {
                // Along its own row to the gutter before the other's column, across to the other's
                // row, and in.
                let xm = (rb.x0 - gutter / 2.0).max(ra.x1 + 3.0);
                p.move_to((ra.x1, ca.y));
                p.line_to((xm, ca.y));
                p.line_to((xm, cb.y));
                p.line_to((rb.x0, cb.y));
            } else if ra.x1 > rb.x0 && rb.x1 > ra.x0 && !same_row {
                // The same column: straight up or down between them.
                let (ya, yb) = if down { (ra.y1, rb.y0) } else { (ra.y0, rb.y1) };
                let ym = (ya + yb) / 2.0;
                p.move_to((ca.x, ya));
                p.line_to((ca.x, ym));
                p.line_to((cb.x, ym));
                p.line_to((cb.x, yb));
            } else if same_row {
                // Back along its own lane: under both and round.
                let y = ra.y1.max(rb.y1) + gutter * 0.4;
                p.move_to((ca.x, ra.y1));
                p.line_to((ca.x, y));
                p.line_to((cb.x, y));
                p.line_to((cb.x, rb.y1));
            } else {
                // Back to a step in another lane: down (or up) to its row and in from its right.
                p.move_to((ca.x, if down { ra.y1 } else { ra.y0 }));
                p.line_to((ca.x, cb.y));
                p.line_to((rb.x1, cb.y));
            }
        }
    }
    p
}

/// The root's children are the lanes (one band each, its name at the left), what hangs from a
/// lane its steps, in the order they're written; each step sits in the first column after what
/// leads to it. The root's text is the title above. Lines between steps are the diagram's links
/// (and, when asked, each step to the next in its lane).
pub(super) fn swimlane(w: &Work, theme: &Theme, style: LinkStyle, rects: &mut HashMap<u32, Rect>, edges: &mut Vec<LEdge>, outs: &mut HashMap<u32, Vec2>, ex: &mut Extra) {
    let d = w.d;
    let Some(&root) = w.roots.first() else { return };
    let size = |id: u32| w.size.get(&id).copied().unwrap_or((60.0, 28.0));
    let lanes: Vec<u32> = w.kids_of(root).to_vec();
    let steps: Vec<Vec<u32>> = lanes.iter().map(|l| descendants(w, *l)).collect();
    let lane_of: HashMap<u32, usize> = steps.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |id| (*id, i))).collect();
    let all: Vec<u32> = steps.iter().flatten().copied().collect();
    // What decides the columns: the order in each lane, and the links between steps.
    let mut order: Vec<(u32, u32)> = vec![];
    for s in &steps {
        order.extend(s.windows(2).map(|p| (p[0], p[1])));
    }
    for l in &d.links {
        if l.from != l.to && lane_of.contains_key(&l.from) && lane_of.contains_key(&l.to) && !order.contains(&(l.from, l.to)) {
            order.push((l.from, l.to));
        }
    }
    let col = columns(&all, &order);
    let ncols = col.values().copied().max().map(|m| m + 1).unwrap_or(0);
    let mut colw = vec![0.0f64; ncols];
    for id in &all {
        let c = col.get(id).copied().unwrap_or(0);
        colw[c] = colw[c].max(size(*id).0);
    }
    let pad = d.gap.clamp(4.0, 60.0);
    let gx = d.level_gap.clamp(14.0, 200.0);
    let head_w = lanes.iter().map(|l| size(*l).0).fold(d.size * 5.0, f64::max);
    let mut xs = vec![0.0f64; ncols];
    let mut x = head_w + gx;
    for c in 0..ncols {
        xs[c] = x;
        x += colw[c] + gx;
    }
    let x_end = x.max(head_w + gx * 2.0);
    // The title above the lanes.
    let (tw, th) = size(root);
    rects.insert(root, Rect::new(0.0, -th - pad * 1.5, tw, -pad * 1.5));
    outs.insert(root, Vec2::new(0.0, 1.0));
    let line = Rgba::hex(0xC7C7CC);
    let mut y = 0.0;
    for (i, lane) in lanes.iter().enumerate() {
        let (_, hh) = size(*lane);
        let tallest = steps[i].iter().map(|s| size(*s).1).fold(0.0, f64::max);
        let h = (tallest + 2.0 * pad).max(hh).max(d.size * 4.0);
        let colour = branch_colour(w, theme, *lane);
        rects.insert(*lane, Rect::new(0.0, y, head_w, y + h));
        outs.insert(*lane, Vec2::new(1.0, 0.0));
        // Its band, with a line round it.
        let band = Rect::new(head_w, y, x_end, y + h);
        ex.decor.push(Decor { path: band.to_path(0.1), fill: Some(mix(colour, Rgba::WHITE, if i % 2 == 0 { 0.9 } else { 0.95 })), stroke: None, dash: vec![], node: Some(*lane) });
        ex.decor.push(Decor { path: band.to_path(0.1), fill: None, stroke: Some((line, 0.8)), dash: vec![], node: Some(*lane) });
        for s in &steps[i] {
            let (sw, sh) = size(*s);
            let c = col.get(s).copied().unwrap_or(0);
            let cx = xs[c] + colw[c] / 2.0;
            rects.insert(*s, Rect::from_center_size((cx, y + h / 2.0), (sw, sh)));
            outs.insert(*s, Vec2::new(1.0, 0.0));
        }
        y += h;
    }
    // The lines: the links between steps, and (when asked) each step to the next in its lane.
    let ink = darker(hex(theme.line), 0.2);
    let mut push = |from: u32, to: u32, link: Option<usize>, label: &str| {
        let (Some(ra), Some(rb)) = (rects.get(&from).copied(), rects.get(&to).copied()) else { return };
        let mut e = LEdge::new(from, to, lane_route(ra, rb, style, gx), d.link_width, ink);
        if d.arrows {
            e.arrow = arrival(&e.path);
        }
        e.link = link;
        e.label = label.to_string();
        e.label_at = halfway(&e.path);
        edges.push(e);
    };
    if d.chain {
        for s in &steps {
            for p in s.windows(2) {
                if !d.links.iter().any(|l| l.from == p[0] && l.to == p[1]) {
                    push(p[0], p[1], None, "");
                }
            }
        }
    }
    for (i, l) in d.links.iter().enumerate() {
        if lane_of.contains_key(&l.from) && lane_of.contains_key(&l.to) {
            push(l.from, l.to, Some(i), &l.label);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The lines' finishing touches

/// A path's points when it is only straight lines.
fn polyline(p: &BezPath) -> Option<Vec<Point>> {
    let mut pts: Vec<Point> = vec![];
    for el in p.elements() {
        match el {
            PathEl::MoveTo(q) | PathEl::LineTo(q) => pts.push(*q),
            _ => return None,
        }
    }
    pts.dedup_by(|a, b| a.distance(*b) < 1e-6);
    (pts.len() >= 2).then_some(pts)
}

fn from_points(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (i, q) in pts.iter().enumerate() {
        if i == 0 {
            p.move_to(*q);
        } else {
            p.line_to(*q);
        }
    }
    p
}

/// A line's corners rounded by curves up to `r` wide (never more than half of the side they
/// turn off). Paths with curves are left as they are.
pub(super) fn round_corners(path: &BezPath, r: f64) -> BezPath {
    let Some(pts) = polyline(path) else { return path.clone() };
    if pts.len() < 3 || r <= 0.0 {
        return path.clone();
    }
    let mut out = BezPath::new();
    out.move_to(pts[0]);
    for i in 1..pts.len() - 1 {
        let (p0, p1, p2) = (pts[i - 1], pts[i], pts[i + 1]);
        let (v0, v1) = (p0 - p1, p2 - p1);
        let (l0, l1) = (v0.hypot(), v1.hypot());
        let rr = r.min(l0 / 2.0).min(l1 / 2.0);
        // Straight on, or too short to turn: the corner stays.
        if rr < 0.5 || (v0.cross(v1) / (l0 * l1)).abs() < 1e-3 {
            out.line_to(p1);
            continue;
        }
        out.line_to(p1 + v0 / l0 * rr);
        out.quad_to(p1, p1 + v1 / l1 * rr);
    }
    out.line_to(pts[pts.len() - 1]);
    out
}

/// Whether a segment goes through the inside of a box (touching its edge doesn't count).
fn hits(a: Point, b: Point, r: Rect) -> bool {
    let (x0, y0, x1, y1) = (r.x0 + 0.5, r.y0 + 0.5, r.x1 - 0.5, r.y1 - 0.5);
    if x0 >= x1 || y0 >= y1 {
        return false;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x - x0), (dx, x1 - a.x), (-dy, a.y - y0), (dy, y1 - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return false;
                }
                t0 = t0.max(t);
            } else {
                if t < t0 {
                    return false;
                }
                t1 = t1.min(t);
            }
        }
    }
    t0 < t1
}

/// The index of `v` in the sorted `xs` (they hold it exactly).
fn index_of(xs: &[f64], v: f64) -> Option<usize> {
    let i = xs.partition_point(|x| *x < v - 1e-6);
    (i < xs.len() && (xs[i] - v).abs() < 1e-6).then_some(i)
}

/// A route at right angles from `a` (leaving along `da`) to `b` (arriving against `db`, the way
/// out of `b`) that keeps `m` clear of every box: the shortest on the grid the boxes' sides and
/// the two ends make, a bend costing like some extra length.
fn orthogonal(a: Point, da: Vec2, b: Point, db: Vec2, boxes: &[Rect], m: f64) -> Option<BezPath> {
    let (s, t) = (a + da * m, b + db * m);
    let infl: Vec<Rect> = boxes.iter().map(|r| r.inflate(m, m)).collect();
    let mut xs = vec![s.x, t.x];
    let mut ys = vec![s.y, t.y];
    for r in &infl {
        xs.extend([r.x0, r.x1]);
        ys.extend([r.y0, r.y1]);
    }
    let tidy = |v: &mut Vec<f64>| {
        v.sort_by(|p, q| p.total_cmp(q));
        v.dedup_by(|p, q| (*p - *q).abs() < 1e-6);
        // A line in the middle of every wide gap, to pass between boxes.
        let mid: Vec<f64> = v.windows(2).filter(|p| p[1] - p[0] > 6.0).map(|p| (p[0] + p[1]) / 2.0).collect();
        v.extend(mid);
        v.sort_by(|p, q| p.total_cmp(q));
    };
    tidy(&mut xs);
    tidy(&mut ys);
    let (nx, ny) = (xs.len(), ys.len());
    if nx * ny > 160_000 {
        return None;
    }
    // Which grid segments run through a (kept-clear) box.
    let mut hblock = vec![false; ny * nx];
    let mut vblock = vec![false; ny * nx];
    for r in &infl {
        let (Some(ix0), Some(ix1), Some(iy0), Some(iy1)) = (index_of(&xs, r.x0), index_of(&xs, r.x1), index_of(&ys, r.y0), index_of(&ys, r.y1)) else { continue };
        for j in iy0 + 1..iy1 {
            for i in ix0..ix1 {
                hblock[j * nx + i] = true;
            }
        }
        for i in ix0 + 1..ix1 {
            for j in iy0..iy1 {
                vblock[j * nx + i] = true;
            }
        }
    }
    let (Some(si), Some(sj), Some(ti), Some(tj)) = (index_of(&xs, s.x), index_of(&ys, s.y), index_of(&xs, t.x), index_of(&ys, t.y)) else { return None };
    // Directions: 0 right, 1 left, 2 down, 3 up.
    let dir_of = |v: Vec2| if v.x > 0.5 { 0usize } else if v.x < -0.5 { 1 } else if v.y > 0.5 { 2 } else { 3 };
    let (d0, d_end) = (dir_of(da), dir_of(-db));
    let state = |i: usize, j: usize, d: usize| (j * nx + i) * 4 + d;
    let mut dist = vec![f64::INFINITY; nx * ny * 4];
    let mut from = vec![usize::MAX; nx * ny * 4];
    let bend = 30.0;
    let heur = |i: usize, j: usize| (xs[i] - t.x).abs() + (ys[j] - t.y).abs();
    let mut heap = std::collections::BinaryHeap::new();
    let key = |f: f64| std::cmp::Reverse((f * 100.0) as i64);
    let st0 = state(si, sj, d0);
    dist[st0] = 0.0;
    heap.push((key(heur(si, sj)), st0));
    let mut goal = None;
    let mut closed = vec![false; nx * ny * 4];
    while let Some((_, cur)) = heap.pop() {
        if closed[cur] {
            continue;
        }
        closed[cur] = true;
        let (d, cell) = (cur % 4, cur / 4);
        let (i, j) = (cell % nx, cell / nx);
        let g = dist[cur];
        if (i, j) == (ti, tj) {
            // Arriving, then the turn into the last stub when it isn't along it.
            let end_cost = if d == d_end { 0.0 } else { bend };
            goal = Some((cur, g + end_cost));
            break;
        }
        for nd in 0..4usize {
            // No turning back on itself.
            if (d, nd) == (0, 1) || (d, nd) == (1, 0) || (d, nd) == (2, 3) || (d, nd) == (3, 2) {
                continue;
            }
            let (ni, nj) = match nd {
                0 if i + 1 < nx && !hblock[j * nx + i] => (i + 1, j),
                1 if i > 0 && !hblock[j * nx + i - 1] => (i - 1, j),
                2 if j + 1 < ny && !vblock[j * nx + i] => (i, j + 1),
                3 if j > 0 && !vblock[(j - 1) * nx + i] => (i, j - 1),
                _ => continue,
            };
            let step = (xs[ni] - xs[i]).abs() + (ys[nj] - ys[j]).abs();
            let cost = g + step + if nd != d { bend } else { 0.0 };
            let ns = state(ni, nj, nd);
            if cost < dist[ns] {
                dist[ns] = cost;
                from[ns] = cur;
                heap.push((key(cost + heur(ni, nj)), ns));
            }
        }
    }
    let (end, _) = goal?;
    let mut pts = vec![t];
    let mut cur = end;
    while cur != usize::MAX {
        let cell = cur / 4;
        pts.push(Point::new(xs[cell % nx], ys[cell / nx]));
        cur = from[cur];
    }
    pts.push(a);
    pts.reverse();
    // The last stub in to `b`, then every point that isn't a turn dropped.
    pts.push(b);
    pts.dedup_by(|p, q| p.distance(*q) < 1e-6);
    let mut keep: Vec<Point> = vec![pts[0]];
    for k in 1..pts.len() - 1 {
        let (p0, p1, p2) = (*keep.last()?, pts[k], pts[k + 1]);
        if (p1 - p0).cross(p2 - p1).abs() > 1e-6 {
            keep.push(p1);
        }
    }
    keep.push(*pts.last()?);
    Some(from_points(&keep))
}

/// A line at right angles that goes through a box that isn't one of its ends, taken round the
/// boxes instead (None: it crosses nothing, or no way round was found).
fn detour(path: &BezPath, from: u32, to: u32, boxes: &[(u32, Rect)]) -> Option<BezPath> {
    let pts = polyline(path)?;
    let others: Vec<Rect> = boxes.iter().filter(|(i, _)| *i != from && *i != to).map(|(_, r)| *r).collect();
    if !pts.windows(2).any(|s| others.iter().any(|r| hits(s[0], s[1], *r))) {
        return None;
    }
    let (a, b) = (pts[0], *pts.last()?);
    // Only the right-angled ones: each end leaves its box square on.
    let unit = |v: Vec2| {
        let l = v.hypot();
        (l > 1e-6 && (v.x.abs() < 1e-6 || v.y.abs() < 1e-6)).then(|| v / l)
    };
    let (da, db) = (unit(pts[1] - a)?, unit(pts[pts.len() - 2] - b)?);
    // Near the line's ends, in a corridor round it (what is far away can't matter).
    let reach = (b - a).hypot().max(120.0);
    let zone = Rect::from_points(a, b).inflate(reach, reach);
    let all: Vec<Rect> = boxes.iter().map(|x| x.1).filter(|r| r.intersect(zone).area() > 0.0).collect();
    for m in [10.0, 6.0, 3.0] {
        if let Some(p) = orthogonal(a, da, b, db, &all, m) {
            return Some(p);
        }
    }
    None
}

/// The lines of a laid-out diagram, finished: those at right angles that would cross a node go
/// round it (when `d.avoid`), and every corner is rounded (by `d.round`).
pub(super) fn finish_lines(d: &Diagram, style: LinkStyle, rects: &HashMap<u32, Rect>, edges: &mut [LEdge]) {
    if !d.avoid && d.round <= 0.0 {
        return;
    }
    let by_nodes = matches!(
        d.kind,
        DiagramKind::Flow | DiagramKind::Blocks | DiagramKind::Dfd | DiagramKind::Er | DiagramKind::Uml | DiagramKind::Network | DiagramKind::OrgChart | DiagramKind::Tree | DiagramKind::Swimlane
    );
    let mut boxes: Vec<(u32, Rect)> = rects.iter().map(|(i, r)| (*i, *r)).collect();
    boxes.sort_by_key(|b| b.0);
    for e in edges.iter_mut() {
        if d.avoid && by_nodes && e.from != e.to && boxes.len() <= 150 {
            let own = match e.link {
                Some(i) => d.links.get(i).and_then(|l| l.look.route),
                None => d.node(e.to).and_then(|n| n.look.route),
            };
            if own.unwrap_or(style) == LinkStyle::Elbow {
                if let Some(p) = detour(&e.path, e.from, e.to, &boxes) {
                    e.path = p;
                    e.label_at = halfway(&e.path);
                }
            }
        }
        if d.round > 0.0 {
            e.path = round_corners(&e.path, d.round);
        }
        if e.mid.is_some() {
            e.mid = midway(&e.path);
        }
    }
}
