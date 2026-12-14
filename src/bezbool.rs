//! Booleans that keep the curves (Objeto › Geometría, the Cuchilla and the Borrador): the
//! outlines are flattened finely, each point knowing the curve it lies on and where on it, the
//! areas are combined as polygons, and each outline of the result is drawn again with the
//! original curves between the places where the outlines cross (split there). Straight edges
//! stay lines, curves stay the same curves, and the only new nodes are the crossings; what can't
//! be traced back to the originals (rare) is fitted with few cubic curves as before.

use crate::booleans::BoolOp;
use kurbo::{BezPath, CubicBez, Line, ParamCurve, PathEl, PathSeg, Point, Vec2};
use std::collections::HashMap;

type Contours = Vec<Vec<[f64; 2]>>;

/// A curve or line of the outlines combined, and the ones before and after it on its outline.
#[derive(Clone, Copy)]
struct Seg {
    seg: PathSeg,
    prev: usize,
    next: usize,
}

/// One straight piece of the flattened outlines: from `a` to `b`, the stretch `t0..t1` of the
/// segment `g`.
#[derive(Clone, Copy)]
struct Edge {
    a: Point,
    b: Point,
    g: u32,
    t0: f64,
    t1: f64,
}

/// The outlines to combine, flattened, with what each flattened piece came from.
pub struct Source {
    segs: Vec<Seg>,
    edges: Vec<Edge>,
    grid: HashMap<(i64, i64), Vec<u32>>,
    cell: f64,
    /// How far a point of the combined polygons may be from the piece it lies on.
    eps: f64,
    ft: f64,
    /// Each outline as polygons (within `ft` of it).
    pub polys: Vec<Contours>,
}

/// A path's outlines as lists of lines and cubic curves (quadratic ones raised to cubic, each
/// outline closed by a line back to its start when it doesn't end there).
fn outlines(path: &BezPath) -> Vec<Vec<PathSeg>> {
    let mut out = vec![];
    let mut cur: Vec<PathSeg> = vec![];
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    let flush = |cur: &mut Vec<PathSeg>, start: Point, last: Point, out: &mut Vec<Vec<PathSeg>>| {
        if cur.is_empty() {
            return;
        }
        if last.distance(start) > 1e-9 {
            cur.push(PathSeg::Line(Line::new(last, start)));
        }
        out.push(std::mem::take(cur));
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                flush(&mut cur, start, last, &mut out);
                start = p;
                last = p;
            }
            PathEl::LineTo(p) => {
                if p.distance(last) > 1e-9 {
                    cur.push(PathSeg::Line(Line::new(last, p)));
                    last = p;
                }
            }
            PathEl::QuadTo(c, p) => {
                if p.distance(last) > 1e-9 || c.distance(last) > 1e-9 {
                    cur.push(PathSeg::Cubic(kurbo::QuadBez::new(last, c, p).raise()));
                    last = p;
                }
            }
            PathEl::CurveTo(a, b, p) => {
                if p.distance(last) > 1e-9 || a.distance(last) > 1e-9 || b.distance(last) > 1e-9 {
                    cur.push(PathSeg::Cubic(CubicBez::new(last, a, b, p)));
                    last = p;
                }
            }
            PathEl::ClosePath => {
                flush(&mut cur, start, last, &mut out);
                last = start;
            }
        }
    }
    flush(&mut cur, start, last, &mut out);
    out
}

/// Where a segment is cut to flatten it within `ft` (0 and 1 included).
fn params(s: &PathSeg, ft: f64) -> Vec<f64> {
    match s {
        PathSeg::Cubic(c) => {
            let a = (c.p0.to_vec2() - c.p1.to_vec2() * 2.0 + c.p2.to_vec2()).hypot();
            let b = (c.p1.to_vec2() - c.p2.to_vec2() * 2.0 + c.p3.to_vec2()).hypot();
            let n = ((0.75 * a.max(b) / ft.max(1e-9)).sqrt().ceil() as usize).clamp(1, 4096);
            (0..=n).map(|i| i as f64 / n as f64).collect()
        }
        _ => vec![0.0, 1.0],
    }
}

/// A segment's direction (its derivative) at `t`.
fn deriv(s: &PathSeg, t: f64) -> Vec2 {
    match s {
        PathSeg::Line(l) => l.p1 - l.p0,
        PathSeg::Quad(q) => (q.p1 - q.p0) * (2.0 * (1.0 - t)) + (q.p2 - q.p1) * (2.0 * t),
        PathSeg::Cubic(c) => {
            let mt = 1.0 - t;
            (c.p1 - c.p0) * (3.0 * mt * mt) + (c.p2 - c.p1) * (6.0 * mt * t) + (c.p3 - c.p2) * (3.0 * t * t)
        }
    }
}

/// Where two segments cross near `s0` on `a` and `u0` on `b` (Newton's method): both places and
/// the point; None when they only touch there or don't meet nearby.
fn cross_at(a: &PathSeg, b: &PathSeg, s0: f64, u0: f64) -> Option<(f64, f64, Point)> {
    let (mut s, mut u) = (s0, u0);
    for _ in 0..20 {
        let f = a.eval(s) - b.eval(u);
        if f.hypot() < 1e-12 {
            break;
        }
        let (da, db) = (deriv(a, s), deriv(b, u));
        let det = db.x * da.y - da.x * db.y;
        let scale = da.hypot() * db.hypot();
        if scale <= 1e-18 || det.abs() < 1e-7 * scale {
            return None;
        }
        let r = -f;
        s += (db.x * r.y - r.x * db.y) / det;
        u += (da.x * r.y - r.x * da.y) / det;
        if !(-0.25..=1.25).contains(&s) || !(-0.25..=1.25).contains(&u) {
            return None;
        }
    }
    let (pa, pb) = (a.eval(s), b.eval(u));
    (pa.distance(pb) < 1e-6 && (s - s0).abs() < 0.2 && (u - u0).abs() < 0.2).then(|| (s.clamp(0.0, 1.0), u.clamp(0.0, 1.0), pa.midpoint(pb)))
}

/// The place on `s` nearest `p`, starting from `t` (a few Gauss-Newton steps).
fn nearest_t(s: &PathSeg, p: Point, mut t: f64) -> f64 {
    for _ in 0..6 {
        let d = deriv(s, t);
        let den = d.hypot2();
        if den < 1e-18 {
            break;
        }
        t = (t - (s.eval(t) - p).dot(d) / den).clamp(0.0, 1.0);
    }
    t
}

/// How far `p` is from the polyline `pts`.
fn polyline_distance(p: Point, pts: &[Point]) -> f64 {
    let mut best = f64::INFINITY;
    for w in pts.windows(2) {
        let d = w[1] - w[0];
        let l2 = d.hypot2();
        let u = if l2 > 1e-24 { ((p - w[0]).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min((w[0] + d * u).distance(p));
    }
    best
}

/// A run of a result outline: a stretch of one original segment, or straight pieces that come
/// from no segment.
#[derive(Clone)]
enum Run {
    Curve(u32, f64, f64),
    Free(Vec<Point>),
}

/// A piece of a rebuilt outline, from `.0` to its end.
#[derive(Clone, Copy)]
enum Piece {
    Line(Point, Point),
    Cubic(Point, Point, Point, Point),
}

impl Piece {
    fn start(&self) -> Point {
        match self {
            Piece::Line(a, _) | Piece::Cubic(a, ..) => *a,
        }
    }
    fn end(&self) -> Point {
        match self {
            Piece::Line(_, b) | Piece::Cubic(_, _, _, b) => *b,
        }
    }
    fn tiny(&self) -> bool {
        match self {
            Piece::Line(a, b) => a.distance(*b) < 1e-7,
            Piece::Cubic(a, b, c, d) => a.distance(*d) < 1e-7 && a.distance(*b) < 1e-7 && a.distance(*c) < 1e-7,
        }
    }
}

impl Source {
    /// The outlines `items` (page units) flattened within `ft`.
    pub fn new(items: &[BezPath], ft: f64) -> Source {
        let mut segs: Vec<Seg> = vec![];
        let mut edges: Vec<Edge> = vec![];
        let mut polys: Vec<Contours> = vec![];
        for item in items {
            let mut contours: Contours = vec![];
            for outline in outlines(item) {
                let first = segs.len();
                let n = outline.len();
                let mut poly: Vec<[f64; 2]> = vec![];
                for (k, s) in outline.iter().enumerate() {
                    let g = segs.len();
                    segs.push(Seg { seg: *s, prev: first + (k + n - 1) % n, next: first + (k + 1) % n });
                    let ts = params(s, ft);
                    let mut last = s.start();
                    for w in ts.windows(2) {
                        let p = if w[1] >= 1.0 { s.end() } else { s.eval(w[1]) };
                        edges.push(Edge { a: last, b: p, g: g as u32, t0: w[0], t1: w[1] });
                        poly.push([p.x, p.y]);
                        last = p;
                    }
                }
                if poly.len() >= 3 {
                    contours.push(poly);
                }
            }
            polys.push(contours);
        }
        // The overlay works on a grid of about 2^-28 of the outlines' size: the points it gives
        // are within a few of its steps of the pieces they lie on.
        let mut bb = kurbo::Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for e in &edges {
            bb = bb.union_pt(e.a).union_pt(e.b);
        }
        let extent = if edges.is_empty() { 1.0 } else { bb.width().max(bb.height()).max(1e-6) };
        let reach = bb.x0.abs().max(bb.x1.abs()).max(bb.y0.abs()).max(bb.y1.abs()).max(extent);
        let eps = (reach * 4e-7).max(1e-9);
        let cell = (extent / 400.0).max(ft * 16.0).max(1e-4);
        let mut src = Source { segs, edges, grid: HashMap::new(), cell, eps, ft, polys };
        for (k, e) in src.edges.iter().enumerate() {
            let r = kurbo::Rect::from_points(e.a, e.b).inflate(eps, eps);
            let (c0, c1) = (src.key(Point::new(r.x0, r.y0)), src.key(Point::new(r.x1, r.y1)));
            for x in c0.0..=c1.0 {
                for y in c0.1..=c1.1 {
                    src.grid.entry((x, y)).or_default().push(k as u32);
                }
            }
        }
        src
    }

    fn key(&self, p: Point) -> (i64, i64) {
        ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64)
    }

    /// The segments `p` lies on, and where on each.
    fn at(&self, p: Point) -> Vec<(u32, f64)> {
        let mut out: Vec<(u32, f64)> = vec![];
        let Some(list) = self.grid.get(&self.key(p)) else { return out };
        for &k in list {
            let e = &self.edges[k as usize];
            let d = e.b - e.a;
            let l2 = d.hypot2();
            let u = if l2 > 1e-24 { ((p - e.a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
            if (e.a + d * u).distance(p) <= self.eps {
                let t = e.t0 + (e.t1 - e.t0) * u;
                if !out.iter().any(|(g, s)| *g == e.g && (s - t).abs() < 1e-9) {
                    out.push((e.g, t));
                }
            }
        }
        out
    }

    /// `p` on the original node it is at (within the overlay's rounding), or as it is.
    fn snap(&self, p: Point) -> Point {
        self.at(p)
            .into_iter()
            .flat_map(|(g, _)| {
                let s = &self.segs[g as usize].seg;
                [s.start(), s.end()]
            })
            .filter(|q| q.distance(p) <= self.eps)
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap_or(p)
    }

    /// The result's polygons drawn with the original curves (specks left out).
    pub fn rebuild(&self, c: &Contours) -> BezPath {
        let mut out = BezPath::new();
        let min = self.ft * self.ft;
        for poly in c.iter().filter(|p| p.len() >= 3 && crate::booleans::poly_area(p).abs() > min) {
            self.outline(poly, &mut out);
        }
        out
    }

    /// One polygon of the result drawn again: its runs along original segments as those
    /// segments (split where they cross), the rest as it is; fitted as before when it can't be
    /// traced back.
    fn outline(&self, poly: &[[f64; 2]], out: &mut BezPath) {
        let pts: Vec<Point> = poly.iter().map(|p| Point::new(p[0], p[1])).collect();
        let n = pts.len();
        let fallback = |out: &mut BezPath| {
            let fitted = crate::curvefit::fit_polygons(&[poly.to_vec()], crate::booleans::FIT_TOL.max(self.ft * 10.0), self.ft);
            out.extend(fitted.elements().iter().copied());
        };
        let cands: Vec<Vec<(u32, f64)>> = pts.iter().map(|p| self.at(*p)).collect();
        // Each straight piece's segment and stretch of it (the one before preferred, so a run
        // along two outlines lying on each other stays on one of them).
        let mut tags: Vec<Option<(u32, f64, f64)>> = vec![None; n];
        let mut prev: Option<u32> = None;
        for i in 0..n {
            let j = (i + 1) % n;
            let m = pts[i].midpoint(pts[j]);
            let mut found: Vec<(u32, f64, f64)> = vec![];
            for (g, tm) in self.at(m) {
                let pick = |c: &[(u32, f64)]| c.iter().filter(|x| x.0 == g).map(|x| x.1).min_by(|a, b| (a - tm).abs().total_cmp(&(b - tm).abs()));
                let (Some(ta), Some(tb)) = (pick(&cands[i]), pick(&cands[j])) else { continue };
                if (tm - ta) * (tb - tm) < -1e-12 || (ta - tb).abs() < 1e-12 {
                    continue;
                }
                found.push((g, ta, tb));
            }
            let best = found.iter().find(|f| Some(f.0) == prev).or(found.first()).copied();
            tags[i] = best;
            prev = best.map(|b| b.0);
        }
        let free = tags.iter().filter(|t| t.is_none()).count();
        if free > 2 && free * 4 > n {
            fallback(out);
            return;
        }
        // Runs of pieces along one segment (or along none): one goes on from the other where they
        // meet on it (to within the overlay's rounding, which moves a point a little along it).
        let meets = |g: u32, s: f64, t: f64| {
            let seg = &self.segs[g as usize].seg;
            (s - t).abs() < 1e-9 || seg.eval(s).distance(seg.eval(t)) <= self.eps
        };
        let same = |x: &Option<(u32, f64, f64)>, y: &Option<(u32, f64, f64)>| match (x, y) {
            (None, None) => true,
            (Some(a), Some(b)) => a.0 == b.0 && meets(a.0, a.2, b.1) && (a.2 - a.1) * (b.2 - b.1) > 0.0,
            _ => false,
        };
        let first = (0..n).find(|&i| !same(&tags[(i + n - 1) % n], &tags[i])).unwrap_or(0);
        let mut runs: Vec<Run> = vec![];
        let mut starts: Vec<usize> = vec![];
        for k in 0..n {
            let i = (first + k) % n;
            let j = (i + 1) % n;
            let joins = k > 0 && same(&tags[(i + n - 1) % n], &tags[i]);
            match (tags[i], joins, runs.last_mut()) {
                (Some((_, _, tb)), true, Some(Run::Curve(_, _, t1))) => *t1 = tb,
                (None, true, Some(Run::Free(v))) => v.push(pts[j]),
                (Some((g, ta, tb)), _, _) => {
                    runs.push(Run::Curve(g, ta, tb));
                    starts.push(i);
                }
                (None, _, _) => {
                    runs.push(Run::Free(vec![pts[i], pts[j]]));
                    starts.push(i);
                }
            }
        }
        let nr = runs.len();
        if nr == 0 {
            return;
        }
        // Each run's piece of the polygon, to check what it becomes against.
        let span = |r: usize| -> Vec<Point> {
            let (a, b) = (starts[r], starts[(r + 1) % nr]);
            let mut v = vec![pts[a]];
            let mut i = a;
            loop {
                i = (i + 1) % n;
                v.push(pts[i]);
                if i == b || v.len() > n + 1 {
                    break;
                }
            }
            v
        };
        // Where each run starts: an original node, the place two segments cross (worked out on
        // the segments themselves), or the polygon's point.
        let mut joint: Vec<Point> = vec![Point::ZERO; nr];
        for r in 0..nr {
            let q = (r + nr - 1) % nr;
            let v = pts[starts[r]];
            let (before, after) = (runs[q].clone(), runs[r].clone());
            match (before, after) {
                (Run::Curve(ga, a0, ta), Run::Curve(gb, tb, b1)) => {
                    let (sa, sb) = (&self.segs[ga as usize], &self.segs[gb as usize]);
                    let (na, nb, p) = if ga == gb {
                        (ta, tb, v)
                    } else if sa.next == gb as usize && ((ta > 1.0 - 1e-6 && tb < 1e-6) || sa.seg.end().distance(v) <= self.eps) {
                        (1.0, 0.0, sa.seg.end())
                    } else if sa.prev == gb as usize && ((ta < 1e-6 && tb > 1.0 - 1e-6) || sa.seg.start().distance(v) <= self.eps) {
                        (0.0, 1.0, sa.seg.start())
                    } else {
                        cross_at(&sa.seg, &sb.seg, ta, tb).unwrap_or((ta, tb, v))
                    };
                    joint[r] = p;
                    if q == r {
                        runs[r] = Run::Curve(ga, nb, na);
                    } else {
                        runs[q] = Run::Curve(ga, a0, na);
                        runs[r] = Run::Curve(gb, nb, b1);
                    }
                }
                (Run::Curve(ga, a0, ta), Run::Free(_)) => {
                    let s = &self.segs[ga as usize].seg;
                    let t = nearest_t(s, v, ta);
                    joint[r] = s.eval(t);
                    runs[q] = Run::Curve(ga, a0, t);
                }
                (Run::Free(_), Run::Curve(gb, tb, b1)) => {
                    let s = &self.segs[gb as usize].seg;
                    let t = nearest_t(s, v, tb);
                    joint[r] = s.eval(t);
                    runs[r] = Run::Curve(gb, t, b1);
                }
                (Run::Free(_), Run::Free(_)) => joint[r] = v,
            }
        }
        // Where they meet at an original node, exactly on it.
        for j in joint.iter_mut() {
            *j = self.snap(*j);
        }
        // The pieces, each checked against the polygon it replaces.
        let tol = self.ft * 4.0 + self.eps * 4.0;
        let mut pieces: Vec<Piece> = vec![];
        for r in 0..nr {
            let (p0, p1) = (joint[r], joint[(r + 1) % nr]);
            match &runs[r] {
                Run::Curve(g, t0, t1) => {
                    let piece = match self.segs[*g as usize].seg {
                        PathSeg::Cubic(c) => {
                            let s = c.subsegment(*t0..*t1);
                            Piece::Cubic(p0, s.p1 + (p0 - s.p0), s.p2 + (p1 - s.p3), p1)
                        }
                        _ => Piece::Line(p0, p1),
                    };
                    if let Piece::Cubic(a, b, c, d) = piece {
                        let cb = CubicBez::new(a, b, c, d);
                        let poly = span(r);
                        if [0.25, 0.5, 0.75].iter().any(|t| polyline_distance(cb.eval(*t), &poly) > tol) {
                            fallback(out);
                            return;
                        }
                    }
                    pieces.push(piece);
                }
                Run::Free(v) => {
                    let mut from = p0;
                    for p in &v[1..v.len() - 1] {
                        let p = self.snap(*p);
                        pieces.push(Piece::Line(from, p));
                        from = p;
                    }
                    pieces.push(Piece::Line(from, p1));
                }
            }
        }
        // No specks, and straight pieces in a line made one.
        pieces.retain(|p| !p.tiny());
        let collinear = |a: &Piece, b: &Piece| match (a, b) {
            (Piece::Line(p, q), Piece::Line(_, r)) => {
                let (u, w) = (*q - *p, *r - *q);
                let base = (*r - *p).hypot();
                base > 1e-9 && u.dot(w) > 0.0 && (u.cross(w) / base).abs() < 1e-6
            }
            _ => false,
        };
        let mut changed = true;
        while changed && pieces.len() > 2 {
            changed = false;
            let len = pieces.len();
            for i in 0..len {
                let j = (i + 1) % len;
                if collinear(&pieces[i], &pieces[j]) {
                    pieces[i] = Piece::Line(pieces[i].start(), pieces[j].end());
                    pieces.remove(j);
                    changed = true;
                    break;
                }
            }
        }
        if pieces.is_empty() || (pieces.len() == 1 && matches!(pieces[0], Piece::Line(..))) {
            return;
        }
        out.move_to(pieces[0].start());
        for p in &pieces {
            match *p {
                Piece::Line(_, b) => out.line_to(b),
                Piece::Cubic(_, b, c, d) => out.curve_to(b, c, d),
            }
        }
        out.close_path();
    }
}

/// `booleans::run_fit` keeping the curves: `kind` on the outlines `items` (page units, bottom
/// first), each result drawn with the original curves split where they cross.
pub fn run(kind: BoolOp, items: &[BezPath]) -> Vec<BezPath> {
    let ft = crate::booleans::FIT_TOL / 10.0;
    let src = Source::new(items, ft);
    crate::booleans::run_with(kind, &src.polys, &|c| src.rebuild(&c))
}

/// An open line's original curves cut where they cross the edge of an area (`inside` says which
/// points are in it; looked at every `step` points along each curve, then exactly by halving):
/// its pieces outside and inside the area, each curve as it was, only split.
pub fn split_line(path: &BezPath, inside: &dyn Fn(Point) -> bool, step: f64) -> [BezPath; 2] {
    let mut out = [BezPath::new(), BezPath::new()];
    let mut ends: [Option<Point>; 2] = [None, None];
    let push = |out: &mut [BezPath; 2], ends: &mut [Option<Point>; 2], piece: PathSeg, side: usize| {
        if ends[side].is_none_or(|e| e.distance(piece.start()) > 1e-9) {
            out[side].move_to(piece.start());
        }
        match piece {
            PathSeg::Line(l) => out[side].line_to(l.p1),
            PathSeg::Quad(q) => out[side].quad_to(q.p1, q.p2),
            PathSeg::Cubic(c) => out[side].curve_to(c.p1, c.p2, c.p3),
        }
        ends[side] = Some(piece.end());
    };
    for seg in path.segments() {
        let reach = match seg {
            PathSeg::Line(l) => l.p0.distance(l.p1),
            PathSeg::Quad(q) => q.p0.distance(q.p1) + q.p1.distance(q.p2),
            PathSeg::Cubic(c) => c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3),
        };
        let n = ((reach / step.max(1e-3)).ceil() as usize).clamp(1, 100_000);
        let mut cuts: Vec<f64> = vec![0.0];
        let mut was = inside(seg.start());
        for k in 1..=n {
            let t = k as f64 / n as f64;
            let now = inside(seg.eval(t));
            if now != was {
                let (mut lo, mut hi) = ((k - 1) as f64 / n as f64, t);
                for _ in 0..40 {
                    let mid = (lo + hi) / 2.0;
                    if inside(seg.eval(mid)) == was {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                cuts.push((lo + hi) / 2.0);
                was = now;
            }
        }
        cuts.push(1.0);
        for w in cuts.windows(2) {
            if w[1] - w[0] < 1e-12 {
                continue;
            }
            let piece = seg.subsegment(w[0]..w[1]);
            let side = usize::from(inside(seg.eval((w[0] + w[1]) / 2.0)));
            push(&mut out, &mut ends, piece, side);
        }
    }
    out
}
