//! Stitch: embroidery, as embroidery digitizing programs make it, in
//! YA! Design's look. Any object of the Lienzo can be embroidered — a logo, a text, a drawing,
//! a picture digitized on its own: each one carries how it's stitched (Node::stitch) — running
//! stitch along its lines, satin columns or tatami fill, with its density, angle, underlay, pull
//! compensation and lock stitches — and the design is every embroidered object of the page, in
//! order. The stitches are shown as real thread, simulated stitch by stitch, and written for
//! embroidery machines: DST (Tajima), PES and PEC (Brother), JEF (Janome) and EXP (Melco), which
//! are read back too.

use crate::model::*;
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Points per millimetre.
pub const MM: f64 = 72.0 / 25.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum StitchKind {
    /// Tatami fill: rows across the shape.
    #[default]
    Fill,
    /// Satin: a column of zigzag stitches along a line (or round an outline).
    Satin,
    /// Running stitch along the lines.
    Run,
    /// The needle goes exactly through the path's nodes (stitches read from a file).
    Manual,
    /// Motifs from the library in rows across the shape (motif fill).
    Motif,
    /// A motif repeated along the lines, turning with them (motif run).
    MotifRun,
    /// Program split: satin-like rows whose needle points draw a pattern in the thread's sheen
    /// (or a tatami fill with one drawing pressed into it: the carving stamp).
    Split,
    /// Appliqué: placement line, fabric, tack-down, trim, satin over the edge.
    Applique,
    /// Cross stitch: crosses over a shape's area, or along a line.
    Cross,
    /// Blanket stitch: spikes along a line (a shape's edge).
    Blanket,
}

impl StitchKind {
    /// The kinds a person picks (Manual is also what a design read from a file is made of: the
    /// needle goes through each node of a drawn path).
    pub const PICK: [StitchKind; 10] = [StitchKind::Fill, StitchKind::Satin, StitchKind::Run, StitchKind::Cross, StitchKind::Blanket, StitchKind::Motif, StitchKind::MotifRun, StitchKind::Split, StitchKind::Applique, StitchKind::Manual];
    pub fn name(self) -> &'static str {
        match self {
            StitchKind::Fill => "Relleno",
            StitchKind::Satin => "Satén",
            StitchKind::Run => "Corrido",
            StitchKind::Manual => "A mano (nodo a nodo)",
            StitchKind::Motif => "Relleno de motivos",
            StitchKind::MotifRun => "Corrido de motivos",
            StitchKind::Split => "Relleno con dibujo",
            StitchKind::Applique => "Aplicación",
            StitchKind::Cross => "Punto de cruz",
            StitchKind::Blanket => "Puntada de manta",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            StitchKind::Fill => "stitch-fill",
            StitchKind::Satin => "stitch-satin",
            StitchKind::Run => "stitch-run",
            StitchKind::Manual => "stitch-manual",
            StitchKind::Motif => "stitch-motif",
            StitchKind::MotifRun => "stitch-motifrun",
            StitchKind::Split => "stitch-split",
            StitchKind::Applique => "stitch-applique",
            StitchKind::Cross => "stitch-cross",
            StitchKind::Blanket => "stitch-blanket",
        }
    }
}

/// Satin split in pieces: older documents didn't (their satin stays as it was).
fn no_split() -> f64 {
    0.0
}

/// How an object is embroidered (lengths in millimetres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StitchSpec {
    pub kind: StitchKind,
    /// The thread; None: the object's own colour (its fill, or its line).
    pub color: Option<Rgba>,
    /// Running stitch: each stitch's length and how many times it's sewn (3: triple).
    pub run_len: f64,
    pub repeats: u32,
    /// Satin and fill: the space between stitches (rows), and a satin's width when the object
    /// has no line to take it from.
    pub density: f64,
    pub width: f64,
    /// Pull compensation: stitches made this much longer (the fabric pulls them in).
    pub pull: f64,
    /// Fill: the rows' angle (degrees) and each stitch's length.
    pub angle: f64,
    pub fill_len: f64,
    /// Stitches under the top ones that hold the fabric (underlay).
    pub underlay: bool,
    /// Lock stitches where it starts and ends.
    pub lock: bool,
    /// Its line too (running stitch, or satin when it's wide), after its fill.
    pub outline: bool,
    /// Motif fill and motif run: the motif, its size and the space between motifs (mm), every
    /// other row's shift (0..1 of a cell) and whether closed motifs are sewn solid.
    pub motif: crate::stitchmore::Motif,
    pub motif_size: f64,
    pub motif_gap: f64,
    pub motif_shift: f64,
    pub solid: bool,
    /// Program split: the pattern (or the stamp) and its size (mm).
    pub pattern: crate::stitchmore::SplitPattern,
    pub pattern_size: f64,
    /// Text: the angle its letters sweep round an arc (degrees; 180 a half circle whatever the
    /// word, negative arching down for the bottom of a ring; 0 straight).
    pub arc: f64,
    /// Underlay: its kind, and the gap of its zigzag or rows (mm; 0: by itself).
    pub underlay_kind: crate::stitchpro::UnderlayKind,
    pub underlay_gap: f64,
    /// Satin: a stitch longer than this is split in pieces (mm; 0: never, as in older
    /// documents), and the stitches on the inside of a tight curve stop short.
    #[serde(default = "no_split")]
    pub split_len: f64,
    #[serde(default)]
    pub short_curves: bool,
    /// Fill: how it's sewn, how each row's needle points are shifted from the row before, and,
    /// when it isn't 0, the density (mm between rows) the fill ends at: it changes across.
    pub fill_style: crate::stitchpro::FillStyle,
    pub stagger: crate::stitchpro::Stagger,
    pub density_end: f64,
    /// Cross stitch: the cross's size; blanket stitch: the spike's length and the gap between
    /// spikes (mm), and whether they point out of the shape.
    pub cell: f64,
    pub gap: f64,
    pub outward: bool,
    /// The lock stitches' length (mm).
    pub lock_len: f64,
    /// Fill: no thread where a fill above it covers it (see src/stitchknock.rs).
    pub knockout: bool,
}

impl Default for StitchSpec {
    fn default() -> Self {
        StitchSpec {
            kind: StitchKind::Fill,
            color: None,
            run_len: 2.5,
            repeats: 1,
            density: 0.4,
            width: 3.0,
            pull: 0.2,
            angle: 45.0,
            fill_len: 3.5,
            underlay: true,
            lock: true,
            outline: false,
            motif: crate::stitchmore::Motif::Heart,
            motif_size: 6.0,
            motif_gap: 1.5,
            motif_shift: 0.5,
            solid: false,
            pattern: crate::stitchmore::SplitPattern::Bricks,
            pattern_size: 6.0,
            arc: 0.0,
            underlay_kind: crate::stitchpro::UnderlayKind::Auto,
            underlay_gap: 0.0,
            split_len: 7.0,
            short_curves: true,
            fill_style: crate::stitchpro::FillStyle::Tatami,
            stagger: crate::stitchpro::Stagger::Third,
            density_end: 0.0,
            cell: 2.5,
            gap: 2.0,
            outward: false,
            lock_len: 0.4,
            knockout: false,
        }
    }
}

/// What a node would be stitched as when it's made embroidery: filled shapes get a fill (and
/// their line), lines a running stitch or, when wide, satin; text a fill.
pub fn auto_spec(n: &Node) -> Option<StitchSpec> {
    match &n.kind {
        Kind::Shape(s) => {
            if matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_)) {
                return None;
            }
            let closed = matches!(s.geom.to_bez().elements().last(), Some(PathEl::ClosePath));
            let k = s.xf.a().determinant().abs().sqrt();
            let line_mm = if s.stroke.visible() { s.stroke.width * k / MM } else { 0.0 };
            if closed && !s.fill.is_none() {
                Some(StitchSpec { kind: StitchKind::Fill, outline: s.stroke.visible(), ..StitchSpec::default() })
            } else if line_mm >= 1.2 {
                Some(StitchSpec { kind: StitchKind::Satin, width: line_mm, ..StitchSpec::default() })
            } else {
                Some(StitchSpec { kind: StitchKind::Run, ..StitchSpec::default() })
            }
        }
        Kind::Text(_) => Some(StitchSpec { kind: StitchKind::Fill, density: 0.35, fill_len: 2.5, angle: 0.0, ..StitchSpec::default() }),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Stitches

/// One object's stitches: its thread and the needle points (page units); a point marked true is
/// reached by a jump, not a stitch.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub color: Rgba,
    pub pts: Vec<(Point, bool)>,
    /// The machine stops before it (appliqué: to lay or trim the fabric), even in the same thread.
    pub stop: bool,
}

impl Block {
    /// The needle points, counted as the machine files count stitches (a point reached by a jump
    /// only moves the frame).
    pub fn stitches(&self) -> usize {
        self.pts.iter().filter(|p| !p.1).count()
    }
    /// The stitches the thread makes: from needle point to needle point, jumps not counted (what
    /// the simulation sews one at a time).
    pub fn segments(&self) -> usize {
        self.pts.iter().skip(1).filter(|p| !p.1).count()
    }
}

fn flat_subpaths(path: &BezPath, tol: f64) -> Vec<(Vec<Point>, bool)> {
    let mut out: Vec<(Vec<Point>, bool)> = vec![];
    let mut cur: Vec<Point> = vec![];
    kurbo::flatten(path.elements().iter().cloned(), tol, |el| match el {
        PathEl::MoveTo(p) => {
            if cur.len() > 1 {
                out.push((std::mem::take(&mut cur), false));
            }
            cur.clear();
            cur.push(p);
        }
        PathEl::LineTo(p) => {
            if cur.last().is_none_or(|q| q.distance(p) > 1e-6) {
                cur.push(p);
            }
        }
        PathEl::ClosePath => {
            if cur.len() > 1 {
                if cur[0].distance(*cur.last().unwrap()) > 1e-6 {
                    let first = cur[0];
                    cur.push(first);
                }
                out.push((std::mem::take(&mut cur), true));
            }
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// Running stitch along a polyline: every `len`, and at its corners.
pub(crate) fn run_line(pts: &[Point], len: f64) -> Vec<Point> {
    let mut out = vec![];
    let Some(&first) = pts.first() else { return out };
    out.push(first);
    let mut acc = 0.0;
    for i in 1..pts.len() {
        let (mut a, b) = (pts[i - 1], pts[i]);
        let mut d = a.distance(b);
        while acc + d >= len && d > 1e-9 {
            let t = (len - acc) / d;
            let p = a + (b - a) * t;
            out.push(p);
            a = p;
            d = a.distance(b);
            acc = 0.0;
        }
        acc += d;
        // Corners stay where they are.
        if i + 1 < pts.len() {
            let (u, v) = ((b - pts[i - 1]).normalize(), (pts[i + 1] - b).normalize());
            if u.dot(v) < 0.9 && acc > len * 0.25 {
                out.push(b);
                acc = 0.0;
            }
        }
    }
    let last = *pts.last().unwrap();
    if out.last().is_none_or(|p| p.distance(last) > len * 0.2) {
        out.push(last);
    } else if let Some(p) = out.last_mut() {
        *p = last;
    }
    out
}

/// Running stitch along a polyline (for the other kinds of stitch).
pub fn run_points(pts: &[Point], len: f64) -> Vec<Point> {
    run_line(pts, len.max(0.3 * MM))
}

/// A polygon pushed in (negative) or out by `d`.
pub fn offset_poly(pts: &[Point], d: f64) -> Vec<Point> {
    offset(pts, d)
}

/// A satin column `width` wide along a polyline, stitches `density` apart (fanned round its corners).
pub fn satin_points(pts: &[Point], width: f64, density: f64) -> Vec<Point> {
    crate::stitchpro::simple_satin(pts, width, density, 0.0)
}

/// Rows across the polygons `spacing` apart, sewn end to end (a satin-like fill, no splits).
pub fn fill_rows(polys: &[Vec<Point>], angle: f64, spacing: f64, pull: f64, from: Option<Point>) -> Vec<Point> {
    fill_polys_with(polys, angle, spacing, pull, from, &|a, b, _y| vec![a, b]).into_iter().map(|p| p.0).collect()
}

fn tripled(pts: Vec<Point>, repeats: u32) -> Vec<Point> {
    if repeats < 3 || pts.len() < 2 {
        return pts;
    }
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        out.push(w[1]);
        out.push(w[0]);
        out.push(w[1]);
    }
    out
}

pub(crate) fn rot(p: Point, a: f64) -> Point {
    let (s, c) = a.sin_cos();
    Point::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// A polygon pushed in (negative) or out by `d`.
fn offset(pts: &[Point], d: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut area = 0.0;
    for i in 0..n {
        let (u, v) = (pts[i], pts[(i + 1) % n]);
        area += u.x * v.y - v.x * u.y;
    }
    let s = if area >= 0.0 { 1.0 } else { -1.0 };
    let normal = |a: Point, b: Point| {
        let v = (b - a).normalize();
        Vec2::new(v.y, -v.x) * s
    };
    (0..n)
        .map(|i| {
            let (p0, p1, p2) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let m = normal(p0, p1) + normal(p1, p2);
            let len = m.hypot();
            if len < 1e-9 {
                return p1;
            }
            let m = m / len;
            let k = (d / m.dot(normal(p1, p2)).max(0.34)).clamp(-d.abs() * 3.0, d.abs() * 3.0);
            p1 + m * k
        })
        .collect()
}

/// Tatami fill of the polygons (even-odd), rows `spacing` apart at `angle` (radians), stitches
/// `len` long staggered row by row; each section of rows sewn in turn (a jump between them).
fn fill_polys(polys: &[Vec<Point>], angle: f64, spacing: f64, len: f64, pull: f64, from: Option<Point>) -> Vec<(Point, bool)> {
    let stagger = [0.0, 1.0 / 3.0, 2.0 / 3.0];
    fill_polys_with(polys, angle, spacing, pull, from, &|a, b, y| {
        let off = stagger[((y / spacing).round() as i64).rem_euclid(3) as usize] * len;
        let mut xs = vec![a];
        let mut x = ((a - off) / len).floor() * len + off;
        while x < b - len * 0.3 {
            if x > a + len * 0.3 {
                xs.push(x);
            }
            x += len;
        }
        xs.push(b);
        xs
    })
}

/// The same, each span's needle points (left to right, its ends included) from `points` (its
/// ends and the row's y, in the rows' frame).
pub fn fill_polys_with(polys: &[Vec<Point>], angle: f64, spacing: f64, pull: f64, from: Option<Point>, points: &dyn Fn(f64, f64, f64) -> Vec<f64>) -> Vec<(Point, bool)> {
    let rp: Vec<Vec<Point>> = polys.iter().map(|p| p.iter().map(|q| rot(*q, -angle)).collect()).collect();
    let (mut y0, mut y1) = (f64::MAX, f64::MIN);
    for p in &rp {
        for q in p {
            y0 = y0.min(q.y);
            y1 = y1.max(q.y);
        }
    }
    if y1 <= y0 || spacing <= 0.0 {
        return vec![];
    }
    // Each row's spans.
    let mut rows: Vec<(f64, Vec<(f64, f64)>)> = vec![];
    let mut y = y0 + spacing / 2.0;
    while y < y1 {
        let mut xs = vec![];
        for p in &rp {
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                    xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let spans: Vec<(f64, f64)> = xs.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0] - pull, c[1] + pull)).filter(|(a, b)| b - a > spacing * 0.5).collect();
        rows.push((y, spans));
        y += spacing;
    }
    // Sections: spans joined row to row while they follow on one from another.
    struct Section {
        rows: Vec<(f64, f64, f64)>,
        last_row: usize,
    }
    let mut done: Vec<Section> = vec![];
    let mut open: Vec<Section> = vec![];
    for (ri, (y, spans)) in rows.iter().enumerate() {
        let mut next: Vec<Section> = vec![];
        let mut used = vec![false; open.len()];
        for &(a, b) in spans {
            let overlapping: Vec<usize> = open.iter().enumerate().filter(|(k, s)| !used[*k] && s.last_row + 1 == ri && {
                let (_, pa, pb) = *s.rows.last().unwrap();
                pa < b && a < pb
            }).map(|(k, _)| k).collect();
            let single = overlapping.len() == 1 && {
                let (_, pa, pb) = *open[overlapping[0]].rows.last().unwrap();
                spans.iter().filter(|(c, d)| pa < *d && *c < pb).count() == 1
            };
            if single {
                let k = overlapping[0];
                used[k] = true;
                let mut s = std::mem::replace(&mut open[k], Section { rows: vec![], last_row: 0 });
                s.rows.push((*y, a, b));
                s.last_row = ri;
                next.push(s);
            } else {
                next.push(Section { rows: vec![(*y, a, b)], last_row: ri });
            }
        }
        for (k, s) in open.into_iter().enumerate() {
            if !used[k] && !s.rows.is_empty() {
                done.push(s);
            }
        }
        open = next;
    }
    done.extend(open.into_iter().filter(|s| !s.rows.is_empty()));
    // Sewn nearest first.
    let mut out: Vec<(Point, bool)> = vec![];
    let mut at = from.map(|p| rot(p, -angle));
    while !done.is_empty() {
        let k = match at {
            Some(p) => (0..done.len()).min_by(|&i, &j| {
                let di = Point::new(done[i].rows[0].1, done[i].rows[0].0).distance(p);
                let dj = Point::new(done[j].rows[0].1, done[j].rows[0].0).distance(p);
                di.partial_cmp(&dj).unwrap_or(std::cmp::Ordering::Equal)
            }).unwrap_or(0),
            None => 0,
        };
        let s = done.remove(k);
        let mut first = true;
        for (ri, (y, a, b)) in s.rows.iter().enumerate() {
            let ltr = ri % 2 == 0;
            let mut xs = points(*a, *b, *y);
            if !ltr {
                xs.reverse();
            }
            for (j, x) in xs.iter().enumerate() {
                let p = rot(Point::new(*x, *y), angle);
                out.push((p, first && j == 0));
            }
            first = false;
        }
        at = out.last().map(|p| rot(p.0, -angle));
    }
    out
}

/// Whether polygon `i` is a hole: inside an odd number of the others.
pub(crate) fn is_hole(polys: &[Vec<Point>], i: usize, p: &[Point]) -> bool {
    let Some(&q) = p.first() else { return false };
    let inside = |poly: &[Point]| {
        let mut c = false;
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                c = !c;
            }
        }
        c
    };
    polys.iter().enumerate().filter(|(k, o)| *k != i && inside(o)).count() % 2 == 1
}

/// A text node's letters, as outlines on the page.
fn text_outline(n: &Node, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Option<BezPath> {
    let Kind::Text(t) = &n.kind else { return None };
    let fl = layouts.get(&t.story).and_then(|l| l.frame(n.id))?;
    let mut b = crate::render::glyph_outline(fl);
    b.apply_affine(t.xf.a());
    Some(b)
}

fn text_color(n: &Node, doc: &Document) -> Rgba {
    let Kind::Text(t) = &n.kind else { return Rgba::BLACK };
    doc.story(t.story).and_then(|s| s.paras.first()).and_then(|p| p.runs.first()).map(|r| r.fmt.color).unwrap_or(Rgba::BLACK)
}

/// The thread an object is sewn in when it doesn't choose one: its fill, else its line; a text's
/// colour.
pub fn own_color(n: &Node, doc: &Document) -> Option<Rgba> {
    match &n.kind {
        Kind::Shape(s) => s.fill.main_color().or(s.stroke.paint.main_color().filter(|_| s.stroke.visible())),
        Kind::Text(_) => Some(text_color(n, doc)),
        _ => None,
    }
}

fn lock_at(out: &mut Vec<(Point, bool)>, p: Point, toward: Point, len: f64) {
    let u = (toward - p).normalize();
    if !u.x.is_finite() {
        return;
    }
    let q = p + u * (len.clamp(0.2, 3.0) * MM);
    out.push((q, false));
    out.push((p, false));
    out.push((q, false));
    out.push((p, false));
}

/// The closed shapes of a node in page units: what a fill of it covers.
pub(crate) fn node_closed_polys(n: &Node, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Vec<Vec<Point>> {
    let path = match &n.kind {
        Kind::Shape(s) => {
            let mut b = s.geom.to_bez();
            b.apply_affine(s.xf.a());
            b
        }
        Kind::Text(_) => match text_outline(n, layouts) {
            Some(b) => b,
            None => return vec![],
        },
        _ => return vec![],
    };
    flat_subpaths(&path, 0.15).iter().filter(|(s, closed)| *closed && s.len() > 3).map(|(s, _)| s[..s.len() - 1].to_vec()).collect()
}

/// A node's stitches, in page units (its outline and fill as it is now).
pub fn node_blocks(n: &Node, doc: &Document, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Vec<Block> {
    node_blocks_cut(n, doc, layouts, &[])
}

/// The same with what the fills above it (`covers`) cover cut out of its fill.
pub(crate) fn node_blocks_cut(n: &Node, doc: &Document, layouts: &HashMap<u64, crate::text::StoryLayout>, covers: &[Arc<Vec<Vec<Point>>>]) -> Vec<Block> {
    let Some(spec) = &n.stitch else { return vec![] };
    let mut blocks = vec![];
    let (path, own_color, line, line_w, has_fill) = match &n.kind {
        Kind::Shape(s) => {
            let mut b = s.geom.to_bez();
            b.apply_affine(s.xf.a());
            let k = s.xf.a().determinant().abs().sqrt();
            let fill = s.fill.main_color();
            let stroke = s.stroke.paint.main_color().filter(|_| s.stroke.visible());
            (b, fill.or(stroke).unwrap_or(Rgba::BLACK), stroke, s.stroke.width * k, !s.fill.is_none())
        }
        Kind::Text(_) => match text_outline(n, layouts) {
            Some(b) => (b, text_color(n, doc), None, 0.0, true),
            None => return vec![],
        },
        _ => return vec![],
    };
    let color = spec.color.unwrap_or(own_color);
    let subs = flat_subpaths(&path, 0.15);
    // Turning the object turns its stitches' direction with it.
    let turn = match &n.kind {
        Kind::Shape(s) => {
            let c = s.xf.a().as_coeffs();
            c[1].atan2(c[0])
        }
        Kind::Text(t) => {
            let c = t.xf.a().as_coeffs();
            c[1].atan2(c[0])
        }
        _ => 0.0,
    };
    let closed_polys = || -> Vec<Vec<Point>> { subs.iter().filter(|(s, closed)| *closed && s.len() > 3).map(|(s, _)| s[..s.len() - 1].to_vec()).collect() };
    let mut pts: Vec<(Point, bool)> = vec![];
    match spec.kind {
        StitchKind::Manual => {
            for (sub, _) in &subs {
                for (j, p) in sub.iter().enumerate() {
                    pts.push((*p, j == 0 && !pts.is_empty()));
                }
            }
        }
        StitchKind::Run => {
            // Its lines in the order that travels least between them (2026-12-28).
            for (sub, _) in &crate::stitchmore::near_order(&subs, true) {
                let line = tripled(run_line(sub, spec.run_len.max(0.5) * MM), spec.repeats);
                for (j, p) in line.iter().enumerate() {
                    pts.push((*p, j == 0 && !pts.is_empty()));
                }
            }
        }
        StitchKind::Satin => {
            let w = if line_w > 0.5 * MM && matches!(n.kind, Kind::Shape(_)) && line.is_some() { line_w } else { spec.width.max(0.5) * MM };
            let profile = match &n.kind {
                Kind::Shape(s) if !s.stroke.widths.is_empty() => Some(s.stroke.widths.clone()),
                _ => None,
            };
            let top = crate::stitchpro::SatinOpts { spacing: spec.density.max(0.15) * MM, pull: spec.pull * MM, split: spec.split_len.max(0.0) * MM, short_curves: spec.short_curves };
            let under = crate::stitchpro::UnderOpts { on: spec.underlay, kind: spec.underlay_kind, gap: spec.underlay_gap * MM };
            // In the order that travels least (a width that changes along the line keeps its
            // way and its start).
            let ordered = if profile.is_none() { crate::stitchmore::near_order(&subs, true) } else { subs.clone() };
            for (sub, _) in &ordered {
                let width = |t: f64| match &profile {
                    Some(wp) => w * crate::model::width_at(wp, t),
                    None => w,
                };
                for (j, p) in crate::stitchpro::satin_column(sub, &width, &top, &under).into_iter().enumerate() {
                    pts.push((p, j == 0 && !pts.is_empty()));
                }
            }
        }
        StitchKind::Fill => {
            let mut polys = closed_polys();
            // No thread where a fill above it covers it.
            if !covers.is_empty() && !polys.is_empty() {
                polys = crate::stitchknock::cut(&polys, covers);
            }
            if !polys.is_empty() {
                pts = crate::stitchpro::fill_object(spec, &polys, turn);
            }
        }
        StitchKind::Cross => {
            let polys = closed_polys();
            let cell = spec.cell.max(0.8) * MM;
            // Over the area of a filled shape; along the line otherwise.
            if has_fill && !polys.is_empty() {
                pts = crate::stitchpro::cross_fill(&polys, cell, spec.angle.to_radians() + turn);
            } else {
                for (sub, _) in &crate::stitchmore::near_order(&subs, true) {
                    for (j, p) in crate::stitchpro::cross_line(sub, cell).into_iter().enumerate() {
                        pts.push((p, j == 0 && !pts.is_empty()));
                    }
                }
            }
        }
        StitchKind::Blanket => {
            let polys = closed_polys();
            // (An open line isn't turned round: its spikes would change side.)
            for (sub, closed) in &crate::stitchmore::near_order(&subs, false) {
                let side = if *closed && !polys.is_empty() { crate::stitchpro::blanket_side(sub, &polys, !spec.outward) } else if spec.outward { -1.0 } else { 1.0 };
                for (j, p) in crate::stitchpro::blanket_line(sub, spec.cell.max(0.5) * MM, spec.gap.max(0.8) * MM, side).into_iter().enumerate() {
                    pts.push((p, j == 0 && !pts.is_empty()));
                }
            }
        }
        StitchKind::Motif => {
            let polys = closed_polys();
            if !polys.is_empty() {
                let m = crate::stitchmore::motif_fill(&polys, spec.motif, spec.motif_size.max(1.0) * MM, spec.motif_gap * MM, spec.motif_shift, spec.angle.to_radians() + turn, spec.run_len.max(0.5) * MM, spec.solid, spec.density * MM);
                pts.extend(m);
            }
        }
        StitchKind::MotifRun => {
            for (sub, _) in &subs {
                let line = crate::stitchmore::motif_run(sub, spec.motif, spec.motif_size.max(1.0) * MM, spec.motif_gap * MM, spec.run_len.max(0.5) * MM);
                for (j, p) in line.iter().enumerate() {
                    pts.push((*p, j == 0 && !pts.is_empty()));
                }
            }
        }
        StitchKind::Split => {
            let polys = closed_polys();
            if !polys.is_empty() {
                let a = spec.angle.to_radians() + turn;
                // The shape and the pattern in the rows' frame.
                let rp: Vec<Point> = polys.iter().flatten().map(|q| rot(*q, -a)).collect();
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for q in &rp {
                    x0 = x0.min(q.x);
                    y0 = y0.min(q.y);
                    x1 = x1.max(q.x);
                    y1 = y1.max(q.y);
                }
                let area = Rect::new(x0, y0, x1, y1);
                let stamp = spec.pattern == crate::stitchmore::SplitPattern::Stamp;
                let size = spec.pattern_size.max(1.0) * MM;
                let segs = crate::stitchmore::pattern_segments(spec.pattern, spec.motif, if stamp { size.max(area.width().min(area.height()) * 0.6) } else { size }, area, 0.0);
                let spacing = spec.density.max(0.15) * MM;
                let len = spec.fill_len.max(1.0) * MM;
                let stagger = [0.0, 1.0 / 3.0, 2.0 / 3.0];
                if spec.underlay {
                    let inner: Vec<Vec<Point>> = polys.iter().map(|p| offset(p, -0.6 * MM)).collect();
                    pts.extend(fill_polys(&inner, a + std::f64::consts::FRAC_PI_2, 2.0 * MM, 3.0 * MM, 0.0, None));
                }
                let from = pts.last().map(|p| p.0);
                let top = fill_polys_with(&polys, a, spacing, spec.pull * MM, from, &|xa, xb, y| {
                    let regular = stamp.then(|| (len, stagger[((y / spacing).round() as i64).rem_euclid(3) as usize] * len));
                    crate::stitchmore::split_points(&segs, xa, xb, y, 0.5 * MM, 7.0 * MM, regular)
                });
                let start = pts.is_empty();
                for (j, (p, jump)) in top.into_iter().enumerate() {
                    pts.push((p, jump && !(start && j == 0)));
                }
            }
        }
        StitchKind::Applique => {
            let parts = crate::stitchmore::applique(&subs, spec.width.max(1.0) * MM, spec.density.max(0.15) * MM, spec.run_len.max(0.5) * MM);
            let mut stop = false;
            for part in parts {
                if !part.is_empty() {
                    blocks.push(Block { color, pts: part, stop });
                }
                stop = true;
            }
            return blocks;
        }
    }
    if let Some(first) = pts.first_mut() {
        first.1 = false;
    }
    if spec.lock && pts.len() > 2 {
        let mut locked = vec![];
        lock_at(&mut locked, pts[0].0, pts[1].0, spec.lock_len);
        // The lock ends on the first point: no second needle hole there (a stitch of no length).
        let skip = usize::from(!locked.is_empty());
        locked.extend(pts.iter().copied().skip(skip));
        let n = pts.len();
        lock_at(&mut locked, pts[n - 1].0, pts[n - 2].0, spec.lock_len);
        pts = locked;
    }
    if !pts.is_empty() {
        blocks.push(Block { color, pts, stop: false });
    }
    // Its line too: satin when it's wide, else running stitch.
    if spec.outline && spec.kind == StitchKind::Fill {
        if let Some(lc) = line {
            let mut op = vec![];
            for (sub, _) in &crate::stitchmore::near_order(&subs, true) {
                let line_pts: Vec<Point> = if line_w >= 1.2 * MM { crate::stitchpro::simple_satin(sub, line_w, spec.density.max(0.15) * MM, spec.pull * MM) } else { run_line(sub, spec.run_len.max(0.5) * MM) };
                for (j, p) in line_pts.iter().enumerate() {
                    op.push((*p, j == 0 && !op.is_empty()));
                }
            }
            if !op.is_empty() {
                blocks.push(Block { color: lc, pts: op, stop: false });
            }
        }
    }
    blocks
}

// The stitches of each node, kept while the node doesn't change.
static CACHE: Mutex<Option<HashMap<u64, Arc<Vec<Block>>>>> = Mutex::new(None);

pub(crate) fn node_key(n: &Node, doc: &Document, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    n.id.hash(&mut h);
    h.write(serde_json::to_string(&(&n.kind, &n.stitch)).unwrap_or_default().as_bytes());
    if let Kind::Text(t) = &n.kind {
        h.write(serde_json::to_string(&doc.story(t.story)).unwrap_or_default().as_bytes());
        // Its letters as they're set now (another font, installed or turned on in YA! Font,
        // sets them again); not set yet: nothing to keep.
        let fl = layouts.get(&t.story).and_then(|l| l.frame(n.id))?;
        for g in &fl.glyphs {
            g.gid.hash(&mut h);
            for c in crate::text::glyph_affine(Affine::IDENTITY, g).as_coeffs() {
                c.to_bits().hash(&mut h);
            }
        }
    }
    Some(h.finish())
}

/// A node's stitches (kept from the last time when it didn't change).
pub fn cached_blocks(n: &Node, doc: &Document, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Arc<Vec<Block>> {
    let Some(key) = node_key(n, doc, layouts) else { return Arc::new(vec![]) };
    if let Ok(mut c) = CACHE.lock() {
        let map = c.get_or_insert_with(HashMap::new);
        if let Some(b) = map.get(&key) {
            return b.clone();
        }
        let b = Arc::new(node_blocks(n, doc, layouts));
        if map.len() > 4000 {
            map.clear();
        }
        map.insert(key, b.clone());
        return b;
    }
    Arc::new(node_blocks(n, doc, layouts))
}

/// The embroidered objects of a page in sewing order (bottom to top), each with where its copies
/// are (one: where it is).
pub(crate) fn page_items(page: &Page) -> Vec<(&Node, Vec<Affine>)> {
    fn walk<'a>(n: &'a Node, xfs: &[Affine], out: &mut Vec<(&'a Node, Vec<Affine>)>) {
        if !n.visible {
            return;
        }
        let mine: Vec<Affine> = match n.repeat_instances() {
            Some(copies) => xfs.iter().flat_map(|x| copies.iter().filter(|(_, op)| *op > 0.001).map(move |(t, _)| *x * *t)).collect(),
            None => xfs.to_vec(),
        };
        if n.stitch.is_some() {
            out.push((n, mine.clone()));
        }
        for c in &n.children {
            walk(c, &mine, out);
        }
    }
    let mut items: Vec<(&Node, Vec<Affine>)> = vec![];
    for l in &page.layers {
        walk(l, &[Affine::IDENTITY], &mut items);
    }
    items
}

/// Every embroidered object of a page, in sewing order (bottom to top), with its stitches; each
/// copy of an advanced repeat (Matriz de repetición) is sewn too.
pub fn page_blocks(page: &Page, doc: &Document, layouts: &HashMap<u64, crate::text::StoryLayout>) -> Vec<(u64, Arc<Vec<Block>>)> {
    let items = page_items(page);
    // Fills that ask for a hole under what lies above them are cut; the others are as they are.
    let blocks: Vec<Arc<Vec<Block>>> = if items.iter().any(|(n, _)| crate::stitchknock::wants(n)) {
        let singles: Vec<(&Node, bool)> = items.iter().map(|(n, xfs)| (*n, xfs.len() == 1 && xfs[0] == Affine::IDENTITY)).collect();
        crate::stitchknock::page_blocks_cut(&singles, doc, layouts)
    } else {
        items.iter().map(|(n, _)| cached_blocks(n, doc, layouts)).collect()
    };
    let mut out = vec![];
    for ((n, xfs), b) in items.iter().zip(blocks) {
        for x in xfs {
            if *x == Affine::IDENTITY {
                out.push((n.id, b.clone()));
            } else {
                let moved: Vec<Block> = b.iter().map(|blk| Block { color: blk.color, stop: blk.stop, pts: blk.pts.iter().map(|(p, j)| (*x * *p, *j)).collect() }).collect();
                out.push((n.id, Arc::new(moved)));
            }
        }
    }
    out
}

/// The simulation: how many stitches of the page are shown, and where each block of each object
/// (its number among the object's blocks) starts in the count, in the order the design sews
/// (None: all of them).
#[allow(clippy::type_complexity)]
pub static SIM: Mutex<Option<(usize, HashMap<(u64, usize), usize>)>> = Mutex::new(None);

fn mix(c: Rgba, to: f32, k: f32) -> tiny_skia::Color {
    let f = |v: f32| (v + (to - v) * k).clamp(0.0, 1.0);
    tiny_skia::Color::from_rgba(f(c.r), f(c.g), f(c.b), 1.0).unwrap_or(tiny_skia::Color::BLACK)
}

/// Draws a node's stitches as thread (a shadow, the thread and its sheen) through `xf`.
pub fn draw_node(ctx: &crate::render::Ctx, n: &Node, target: &mut tiny_skia::Pixmap, xf: Affine, clip: Option<&tiny_skia::Mask>) {
    // A fill with a hole under what lies above it is drawn as its page sews it.
    let cutting = crate::stitchknock::cut_blocks_of(n, ctx.doc, ctx.layouts);
    let blocks = match &cutting {
        Some((b, _)) => b.clone(),
        None => cached_blocks(n, ctx.doc, ctx.layouts),
    };
    // Each block shows as many stitches as the simulation has sewn of it so far.
    let limits: Option<Vec<usize>> = SIM.lock().ok().and_then(|s| s.as_ref().map(|(lim, starts)| (0..blocks.len()).map(|bi| lim.saturating_sub(starts.get(&(n.id, bi)).copied().unwrap_or(0))).collect()));
    // While sewing (the simulation) or dragging: plain thread, quick to draw every frame.
    if limits.is_some() || ctx.draft {
        match &limits {
            Some(ls) => {
                for (b, l) in blocks.iter().zip(ls) {
                    draw_blocks_fast(std::slice::from_ref(b), target, xf, clip, Some(*l));
                }
            }
            None => draw_blocks_fast(&blocks, target, xf, clip, None),
        }
        return;
    }
    // Otherwise the thread as it looks, drawn once per object and zoom step and kept as a
    // picture: redrawing the Lienzo (scrolling, other objects changing) only places it again.
    let c = xf.as_coeffs();
    let upright = c[1].abs() < 1e-9 && c[2].abs() < 1e-9 && c[0] > 0.0 && c[3] > 0.0 && (c[0] - c[3]).abs() < 1e-6 * c[0].abs().max(1.0);
    let key = match &cutting {
        Some((_, k)) => Some(*k),
        None => node_key(n, ctx.doc, ctx.layouts),
    };
    match (upright, key) {
        (true, Some(key)) => {
            if let Some(sp) = sprite(key, &blocks, c[0]) {
                let (pm, origin, k) = (&sp.0, sp.1, sp.2);
                let to = xf * Affine::translate(origin.to_vec2()) * Affine::scale(1.0 / k);
                let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
                target.draw_pixmap(0, 0, pm.as_ref(), &paint, crate::render::skia_xf(to), clip);
            } else {
                draw_blocks(&blocks, target, xf, clip, None);
            }
        }
        _ => draw_blocks(&blocks, target, xf, clip, None),
    }
}

/// Embroidery drawn once as pictures, by object (its stitches' key) and zoom step (a quarter of
/// an octave): the picture, where its corner is (page units) and its pixels per unit.
#[allow(clippy::type_complexity)]
static SPRITES: Mutex<Option<HashMap<(u64, i32), Arc<(tiny_skia::Pixmap, Point, f64)>>>> = Mutex::new(None);

/// Lets go of the stitches and pictures kept between frames (they are made again when asked for).
pub fn forget_caches() {
    if let Ok(mut c) = CACHE.lock() {
        *c = None;
    }
    if let Ok(mut s) = SPRITES.lock() {
        *s = None;
    }
    crate::stitchknock::forget();
}

/// The picture of these stitches at about `scale` device pixels per unit (made the first time).
fn sprite(key: u64, blocks: &[Block], scale: f64) -> Option<Arc<(tiny_skia::Pixmap, Point, f64)>> {
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let step = (scale.log2() * 4.0).round() as i32;
    if let Some(s) = SPRITES.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&(key, step)).cloned())) {
        return Some(s);
    }
    let k = 2f64.powf(step as f64 / 4.0);
    let mut b: Option<Rect> = None;
    for bl in blocks {
        for (p, _) in &bl.pts {
            let r = Rect::from_points(*p, *p);
            b = Some(b.map(|x| x.union(r)).unwrap_or(r));
        }
    }
    // Room for the thread's width and its shadow.
    let b = b?.inflate(1.2 * MM, 1.2 * MM);
    let (w, h) = ((b.width() * k).ceil(), (b.height() * k).ceil());
    if w < 1.0 || h < 1.0 || w * h > 24.0e6 {
        return None;
    }
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32)?;
    draw_blocks(blocks, &mut pm, Affine::scale(k) * Affine::translate(-b.origin().to_vec2()), None, None);
    let s = Arc::new((pm, b.origin(), k));
    if let Ok(mut m) = SPRITES.lock() {
        let map = m.get_or_insert_with(HashMap::new);
        // Kept within reason: the oldest go when there are many.
        let bytes: usize = map.values().map(|v| v.0.data().len()).sum();
        if map.len() > 48 || bytes > crate::memoria::share(32, 48 << 20, 600 << 20) {
            map.clear();
        }
        map.insert((key, step), s.clone());
    }
    Some(s)
}

/// Thread drawn plainly (its colour with a thin dark edge): the simulation's and a drag's look.
pub fn draw_blocks_fast(blocks: &[Block], target: &mut tiny_skia::Pixmap, xf: Affine, clip: Option<&tiny_skia::Mask>, limit: Option<usize>) {
    let scale = xf.determinant().abs().sqrt().max(1e-9);
    let thread = (0.38 * MM).max(0.7 / scale);
    let mut left = limit.unwrap_or(usize::MAX);
    let t = crate::render::skia_xf(xf);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    for b in blocks {
        if left == 0 {
            break;
        }
        let mut pb = tiny_skia::PathBuilder::new();
        let mut prev: Option<Point> = None;
        for (p, jump) in &b.pts {
            if left == 0 {
                break;
            }
            if let (Some(q), false) = (prev, *jump) {
                pb.move_to(q.x as f32, q.y as f32);
                pb.line_to(p.x as f32, p.y as f32);
                left -= 1;
            }
            prev = Some(*p);
        }
        let Some(path) = pb.finish() else { continue };
        let round = tiny_skia::Stroke { width: thread as f32, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
        paint.set_color(mix(b.color, 0.0, 0.28));
        target.stroke_path(&path, &paint, &round, t, clip);
        paint.set_color(mix(b.color, 1.0, 0.08));
        target.stroke_path(&path, &paint, &tiny_skia::Stroke { width: (thread * 0.62) as f32, ..round }, t, clip);
    }
}

pub fn draw_blocks(blocks: &[Block], target: &mut tiny_skia::Pixmap, xf: Affine, clip: Option<&tiny_skia::Mask>, limit: Option<usize>) {
    use crate::render::skia_xf;
    let scale = xf.determinant().abs().sqrt().max(1e-9);
    let thread = (0.38 * MM).max(0.7 / scale);
    let mut left = limit.unwrap_or(usize::MAX);
    let t = skia_xf(xf);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    // Thread shines as its fibres face the light (from the upper left): stitches are drawn in
    // groups by their direction, each lit its own way, as real embroidery catches the light.
    const BUCKETS: usize = 8;
    let light = std::f64::consts::FRAC_PI_4 * 3.0;
    for b in blocks {
        if left == 0 {
            break;
        }
        let mut groups: Vec<tiny_skia::PathBuilder> = (0..BUCKETS).map(|_| tiny_skia::PathBuilder::new()).collect();
        // The thread's plies: two fine strands along each stitch, lit with its direction
        // (2026-12-27: a more lifelike thread).
        let mut plies: Vec<tiny_skia::PathBuilder> = (0..BUCKETS).map(|_| tiny_skia::PathBuilder::new()).collect();
        let mut used = [false; BUCKETS];
        let mut all = tiny_skia::PathBuilder::new();
        let mut holes = tiny_skia::PathBuilder::new();
        let mut twists = tiny_skia::PathBuilder::new();
        // The twist's lit side, between its shaded marks: a corded look.
        let mut twists_lit = tiny_skia::PathBuilder::new();
        let mut twist_left = 6000usize;
        let mut prev: Option<Point> = None;
        for (p, jump) in &b.pts {
            if left == 0 {
                break;
            }
            match prev {
                Some(q) if !jump => {
                    let d = *p - q;
                    let len = d.hypot();
                    let ang = d.y.atan2(d.x).rem_euclid(std::f64::consts::PI);
                    let k = ((ang / std::f64::consts::PI) * BUCKETS as f64) as usize % BUCKETS;
                    groups[k].move_to(q.x as f32, q.y as f32);
                    groups[k].line_to(p.x as f32, p.y as f32);
                    used[k] = true;
                    all.move_to(q.x as f32, q.y as f32);
                    all.line_to(p.x as f32, p.y as f32);
                    // Where the needle went through the fabric.
                    holes.push_circle(p.x as f32, p.y as f32, (thread * 0.32) as f32);
                    // Its plies, a little short of its ends (the thread is pulled thin there).
                    if len > thread * 0.9 {
                        let u = d / len;
                        let n = kurbo::Vec2::new(-u.y, u.x);
                        let trim = (thread * 0.32).min(len * 0.25);
                        for side in [-0.22, 0.22] {
                            let a = q + u * trim + n * thread * side;
                            let z = *p - u * trim + n * thread * side;
                            plies[k].move_to(a.x as f32, a.y as f32);
                            plies[k].line_to(z.x as f32, z.y as f32);
                        }
                    }
                    // The thread's twist: short slanted marks along long stitches, shaded and lit
                    // in turn.
                    if len > 1.6 * MM && twist_left > 0 {
                        let u = d / len;
                        let n = kurbo::Vec2::new(-u.y, u.x);
                        let steps = ((len / (0.55 * MM)) as usize).min(40);
                        for i in 1..steps {
                            let c = q + d * (i as f64 / steps as f64);
                            let a = c - n * thread * 0.38 - u * thread * 0.22;
                            let z = c + n * thread * 0.38 + u * thread * 0.22;
                            twists.move_to(a.x as f32, a.y as f32);
                            twists.line_to(z.x as f32, z.y as f32);
                            let c2 = q + d * ((i as f64 + 0.5) / steps as f64);
                            let a2 = c2 - n * thread * 0.30 - u * thread * 0.18;
                            let z2 = c2 + n * thread * 0.30 + u * thread * 0.18;
                            twists_lit.move_to(a2.x as f32, a2.y as f32);
                            twists_lit.line_to(z2.x as f32, z2.y as f32);
                            twist_left = twist_left.saturating_sub(1);
                        }
                    }
                    left -= 1;
                }
                _ => {}
            }
            prev = Some(*p);
        }
        let Some(path) = all.finish() else { continue };
        let round = tiny_skia::Stroke { width: thread as f32, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
        // The shadow on the fabric: a soft wide one and a closer, darker one.
        paint.set_color(tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, 0.10).unwrap_or(tiny_skia::Color::BLACK));
        let soft = tiny_skia::Stroke { width: (thread * 1.9) as f32, ..round.clone() };
        target.stroke_path(&path, &paint, &soft, t.pre_translate((0.16 * MM) as f32, (0.26 * MM) as f32), clip);
        paint.set_color(tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, 0.24).unwrap_or(tiny_skia::Color::BLACK));
        let sh = tiny_skia::Stroke { width: (thread * 1.2) as f32, ..round.clone() };
        target.stroke_path(&path, &paint, &sh, t.pre_translate((0.08 * MM) as f32, (0.13 * MM) as f32), clip);
        // Each direction's stitches: the thread darker at its edges, its body, and a sheen as
        // strong as that direction faces the light.
        for (k, g) in groups.into_iter().enumerate() {
            if !used[k] {
                continue;
            }
            let Some(gp) = g.finish() else { continue };
            let ang = (k as f64 + 0.5) / BUCKETS as f64 * std::f64::consts::PI;
            let facing = ((ang - light).cos().abs()) as f32;
            paint.set_color(mix(b.color, 0.0, 0.30 - 0.12 * facing));
            target.stroke_path(&gp, &paint, &round, t, clip);
            paint.set_color(mix(b.color, if facing > 0.5 { 1.0 } else { 0.0 }, (facing - 0.5).abs() * 0.16));
            let mid = tiny_skia::Stroke { width: (thread * 0.7) as f32, ..round.clone() };
            target.stroke_path(&gp, &paint, &mid, t, clip);
            // The plies, each a fine strand catching the light a little.
            if let Some(pp) = std::mem::replace(&mut plies[k], tiny_skia::PathBuilder::new()).finish() {
                let mut c = mix(b.color, 1.0, 0.10 + 0.24 * facing);
                c.apply_opacity(0.75);
                paint.set_color(c);
                let fine = tiny_skia::Stroke { width: (thread * 0.11) as f32, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
                target.stroke_path(&pp, &paint, &fine, t, clip);
            }
            paint.set_color(mix(b.color, 1.0, 0.18 + 0.42 * facing));
            let hi = tiny_skia::Stroke { width: (thread * (0.18 + 0.16 * facing as f64)) as f32, ..round.clone() };
            target.stroke_path(&gp, &paint, &hi, t.pre_translate((-0.05 * MM) as f32, (-0.07 * MM) as f32), clip);
        }
        // The twist (its shaded and its lit marks) and the needle holes, faint.
        if let Some(tw) = twists.finish() {
            let mut c = mix(b.color, 0.0, 0.35);
            c.apply_opacity(0.45);
            paint.set_color(c);
            target.stroke_path(&tw, &paint, &tiny_skia::Stroke { width: (thread * 0.12) as f32, ..Default::default() }, t, clip);
        }
        if let Some(tw) = twists_lit.finish() {
            let mut c = mix(b.color, 1.0, 0.30);
            c.apply_opacity(0.35);
            paint.set_color(c);
            target.stroke_path(&tw, &paint, &tiny_skia::Stroke { width: (thread * 0.10) as f32, ..Default::default() }, t, clip);
        }
        if let Some(h) = holes.finish() {
            paint.set_color(tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, 0.18).unwrap_or(tiny_skia::Color::BLACK));
            target.fill_path(&h, &paint, tiny_skia::FillRule::Winding, t, clip);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The design for machines

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Stitch,
    Jump,
    Trim,
    Color,
    End,
}

/// A design for machines: absolute needle points in tenths of a millimetre (y down, centred on
/// the design), a thread for each colour block.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Design {
    pub name: String,
    pub stitches: Vec<(i32, i32, Cmd)>,
    pub colors: Vec<Rgba>,
}

/// What a design has: stitches, colours, jumps, trims, size (mm), thread (m) and time (min).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Stats {
    pub stitches: usize,
    pub colors: usize,
    pub jumps: usize,
    pub trims: usize,
    pub w: f64,
    pub h: f64,
    pub thread_m: f64,
    pub minutes: f64,
}

/// How a design for machines is made from the blocks (lengths in millimetres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesignOpts {
    /// A jump longer than this is preceded by a trim of the thread.
    pub trim_over: f64,
    /// A jump shorter than this (within one thread) is sewn as a stitch instead.
    pub join_under: f64,
    /// Stitches shorter than this are left out (0: all are kept).
    pub min_stitch: f64,
}

impl Default for DesignOpts {
    fn default() -> Self {
        DesignOpts { trim_over: 3.0, join_under: 0.0, min_stitch: 0.0 }
    }
}

impl Design {
    /// The design of these blocks, in order: a colour change between threads, a trim and a jump
    /// to each object further than 3 mm.
    pub fn from_blocks(name: &str, blocks: &[Block]) -> Design {
        Design::from_blocks_with(name, blocks, &DesignOpts::default())
    }

    /// The same, with the trims, the short jumps and the tiniest stitches as asked.
    pub fn from_blocks_with(name: &str, blocks: &[Block], o: &DesignOpts) -> Design {
        let k = 254.0 / 72.0;
        let (trim_at, join_at, min_at) = (o.trim_over.max(0.0) * 10.0, o.join_under.max(0.0) * 10.0, o.min_stitch.max(0.0) * 10.0);
        let mut all = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for b in blocks {
            for (p, _) in &b.pts {
                all = Rect::new(all.x0.min(p.x), all.y0.min(p.y), all.x1.max(p.x), all.y1.max(p.y));
            }
        }
        if all.x0 > all.x1 {
            return Design { name: name.into(), stitches: vec![(0, 0, Cmd::End)], colors: vec![] };
        }
        let c = all.center();
        let q = |p: Point| (((p.x - c.x) * k).round() as i32, ((p.y - c.y) * k).round() as i32);
        let mut out: Vec<(i32, i32, Cmd)> = vec![];
        let mut colors = vec![];
        let mut last: Option<(i32, i32)> = None;
        let mut color: Option<Rgba> = None;
        for b in blocks {
            if b.pts.is_empty() {
                continue;
            }
            // Another thread, or a stop in the same one (appliqué: the fabric is laid or trimmed).
            let mut changed = false;
            if color != Some(b.color) || (b.stop && last.is_some()) {
                if let (Some(l), Some(_)) = (last, color) {
                    out.push((l.0, l.1, Cmd::Trim));
                    out.push((l.0, l.1, Cmd::Color));
                    changed = true;
                }
                colors.push(b.color);
                color = Some(b.color);
            }
            for (i, (p, jump)) in b.pts.iter().enumerate() {
                let v = q(*p);
                let travel = i == 0 || *jump;
                let dist = |l: (i32, i32)| (((v.0 - l.0) as f64).powi(2) + ((v.1 - l.1) as f64).powi(2)).sqrt();
                if travel {
                    if let Some(l) = last {
                        let d = dist(l);
                        // A short hop within one thread is just a stitch (no jump command).
                        if !(changed && i == 0) && d <= join_at {
                            if d >= 1.0 {
                                out.push((v.0, v.1, Cmd::Stitch));
                                last = Some(v);
                            }
                            continue;
                        }
                        if d > trim_at && out.last().is_some_and(|x| x.2 != Cmd::Trim) {
                            out.push((l.0, l.1, Cmd::Trim));
                        }
                    }
                    out.push((v.0, v.1, Cmd::Jump));
                } else {
                    // The tiniest stitches (thread would only knot there) are left out.
                    if min_at > 0.0 && last.is_some_and(|l| dist(l) < min_at) && out.last().is_some_and(|x| x.2 == Cmd::Stitch) {
                        continue;
                    }
                    out.push((v.0, v.1, Cmd::Stitch));
                }
                last = Some(v);
            }
        }
        let l = last.unwrap_or((0, 0));
        out.push((l.0, l.1, Cmd::End));
        Design { name: name.into(), stitches: out, colors }
    }
    pub fn stats(&self) -> Stats {
        self.stats_at(700.0)
    }
    /// What it has, the machine sewing `spm` stitches a minute.
    pub fn stats_at(&self, spm: f64) -> Stats {
        let mut s = Stats { colors: self.colors.len(), ..Stats::default() };
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        let mut prev = (0, 0);
        let mut len = 0.0;
        for &(x, y, c) in &self.stitches {
            match c {
                Cmd::Stitch => {
                    s.stitches += 1;
                    len += (((x - prev.0) as f64).powi(2) + ((y - prev.1) as f64).powi(2)).sqrt();
                }
                Cmd::Jump => s.jumps += 1,
                Cmd::Trim => s.trims += 1,
                _ => {}
            }
            if c != Cmd::End {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
            prev = (x, y);
        }
        if x1 >= x0 {
            s.w = (x1 - x0) as f64 / 10.0;
            s.h = (y1 - y0) as f64 / 10.0;
        }
        // Top thread (plus a third for the bobbin), at 700 stitches a minute (or as asked) with a
        // pause for each colour and trim.
        s.thread_m = len / 10.0 / 1000.0 * 1.35;
        s.minutes = s.stitches as f64 / spm.clamp(100.0, 2000.0) + s.colors as f64 * 0.25 + s.trims as f64 * 0.05;
        s
    }
    /// Its moves no longer than `max` in x and y (long stitches and jumps cut into steps).
    fn split(&self, max: i32) -> Vec<(i32, i32, Cmd)> {
        let mut out = vec![];
        let mut prev = (0, 0);
        for &(x, y, c) in &self.stitches {
            if matches!(c, Cmd::Stitch | Cmd::Jump) {
                let (dx, dy) = (x - prev.0, y - prev.1);
                let n = ((dx.abs().max(dy.abs()) as f64) / max as f64).ceil().max(1.0) as i32;
                for i in 1..n {
                    out.push((prev.0 + dx * i / n, prev.1 + dy * i / n, c));
                }
            }
            out.push((x, y, c));
            if matches!(c, Cmd::Stitch | Cmd::Jump) {
                prev = (x, y);
            }
        }
        out
    }
}

// --- DST (Tajima) ---

fn dst_record(dx: i32, dy: i32, flag: u8) -> [u8; 3] {
    let (mut x, mut y) = (dx, -dy);
    let (mut b0, mut b1, mut b2) = (0u8, 0u8, 0b0000_0011u8 | flag);
    if x > 40 {
        b2 |= 0x04;
        x -= 81;
    }
    if x < -40 {
        b2 |= 0x08;
        x += 81;
    }
    if x > 13 {
        b1 |= 0x04;
        x -= 27;
    }
    if x < -13 {
        b1 |= 0x08;
        x += 27;
    }
    if x > 4 {
        b0 |= 0x04;
        x -= 9;
    }
    if x < -4 {
        b0 |= 0x08;
        x += 9;
    }
    if x > 1 {
        b1 |= 0x01;
        x -= 3;
    }
    if x < -1 {
        b1 |= 0x02;
        x += 3;
    }
    if x > 0 {
        b0 |= 0x01;
    }
    if x < 0 {
        b0 |= 0x02;
    }
    if y > 40 {
        b2 |= 0x20;
        y -= 81;
    }
    if y < -40 {
        b2 |= 0x10;
        y += 81;
    }
    if y > 13 {
        b1 |= 0x20;
        y -= 27;
    }
    if y < -13 {
        b1 |= 0x10;
        y += 27;
    }
    if y > 4 {
        b0 |= 0x20;
        y -= 9;
    }
    if y < -4 {
        b0 |= 0x10;
        y += 9;
    }
    if y > 1 {
        b1 |= 0x80;
        y -= 3;
    }
    if y < -1 {
        b1 |= 0x40;
        y += 3;
    }
    if y > 0 {
        b0 |= 0x80;
    }
    if y < 0 {
        b0 |= 0x40;
    }
    [b0, b1, b2]
}

pub fn write_dst(d: &Design) -> Vec<u8> {
    let st = d.split(121);
    let mut recs: Vec<u8> = vec![];
    let mut prev = (0, 0);
    let mut count = 0;
    let mut changes = 0;
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
    for &(x, y, c) in &st {
        match c {
            Cmd::Stitch | Cmd::Jump => {
                recs.extend_from_slice(&dst_record(x - prev.0, y - prev.1, if c == Cmd::Jump { 0x80 } else { 0 }));
                prev = (x, y);
                count += 1;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            Cmd::Trim => {
                // A trim: three small jumps that end where they began.
                for (dx, dy) in [(2, 2), (-4, -4), (2, 2)] {
                    recs.extend_from_slice(&dst_record(dx, dy, 0x80));
                    count += 1;
                }
            }
            Cmd::Color => {
                recs.extend_from_slice(&dst_record(0, 0, 0xC0));
                count += 1;
                changes += 1;
            }
            Cmd::End => {}
        }
    }
    recs.extend_from_slice(&[0x00, 0x00, 0xF3]);
    let name: String = d.name.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).take(16).collect();
    let mut head = String::new();
    head.push_str(&format!("LA:{name:<16}\r"));
    head.push_str(&format!("ST:{count:>7}\r"));
    head.push_str(&format!("CO:{changes:>3}\r"));
    head.push_str(&format!("+X:{:>5}\r", x1.max(0)));
    head.push_str(&format!("-X:{:>5}\r", (-x0).max(0)));
    head.push_str(&format!("+Y:{:>5}\r", (-y0).max(0)));
    head.push_str(&format!("-Y:{:>5}\r", y1.max(0)));
    let (ax, ay) = (prev.0, -prev.1);
    head.push_str(&format!("AX:{}{:>5}\r", if ax >= 0 { '+' } else { '-' }, ax.abs()));
    head.push_str(&format!("AY:{}{:>5}\r", if ay >= 0 { '+' } else { '-' }, ay.abs()));
    head.push_str("MX:+    0\rMY:+    0\rPD:******\r");
    let mut out = head.into_bytes();
    out.push(0x1A);
    out.resize(512, 0x20);
    out.extend_from_slice(&recs);
    out
}

pub fn read_dst(data: &[u8]) -> Option<Design> {
    if data.len() < 512 {
        return None;
    }
    let name = String::from_utf8_lossy(&data[3..19]).trim().to_string();
    let mut d = Design { name, ..Design::default() };
    let (mut x, mut y) = (0i32, 0i32);
    let mut first_color = true;
    for r in data[512..].chunks(3) {
        if r.len() < 3 {
            break;
        }
        let (b0, b1, b2) = (r[0], r[1], r[2]);
        if b2 == 0xF3 && b0 == 0 && b1 == 0 {
            break;
        }
        let bit = |b: u8, m: u8, v: i32| if b & m != 0 { v } else { 0 };
        let dx = bit(b0, 0x01, 1) - bit(b0, 0x02, 1) + bit(b0, 0x04, 9) - bit(b0, 0x08, 9) + bit(b1, 0x01, 3) - bit(b1, 0x02, 3) + bit(b1, 0x04, 27) - bit(b1, 0x08, 27) + bit(b2, 0x04, 81) - bit(b2, 0x08, 81);
        let dyu = bit(b0, 0x80, 1) - bit(b0, 0x40, 1) + bit(b0, 0x20, 9) - bit(b0, 0x10, 9) + bit(b1, 0x80, 3) - bit(b1, 0x40, 3) + bit(b1, 0x20, 27) - bit(b1, 0x10, 27) + bit(b2, 0x20, 81) - bit(b2, 0x10, 81);
        x += dx;
        y -= dyu;
        if b2 & 0xC0 == 0xC0 {
            d.stitches.push((x, y, Cmd::Color));
            if first_color {
                first_color = false;
            }
        } else if b2 & 0x80 != 0 {
            d.stitches.push((x, y, Cmd::Jump));
        } else {
            d.stitches.push((x, y, Cmd::Stitch));
        }
    }
    d.stitches.push((x, y, Cmd::End));
    Some(d)
}

// --- EXP (Melco) ---

pub fn write_exp(d: &Design) -> Vec<u8> {
    let mut out = vec![];
    let mut prev = (0, 0);
    for &(x, y, c) in &d.split(127) {
        let (dx, dy) = (x - prev.0, y - prev.1);
        match c {
            Cmd::Stitch => {
                out.extend_from_slice(&[dx as i8 as u8, (-dy) as i8 as u8]);
                prev = (x, y);
            }
            Cmd::Jump => {
                out.extend_from_slice(&[0x80, 0x04, dx as i8 as u8, (-dy) as i8 as u8]);
                prev = (x, y);
            }
            Cmd::Trim => out.extend_from_slice(&[0x80, 0x80, 0x07, 0x00]),
            Cmd::Color => out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]),
            Cmd::End => {}
        }
    }
    out
}

pub fn read_exp(data: &[u8]) -> Option<Design> {
    let mut d = Design::default();
    let (mut x, mut y) = (0i32, 0i32);
    let mut i = 0;
    while i + 1 < data.len() {
        let (b0, b1) = (data[i], data[i + 1]);
        i += 2;
        if b0 != 0x80 {
            x += b0 as i8 as i32;
            y -= b1 as i8 as i32;
            d.stitches.push((x, y, Cmd::Stitch));
            continue;
        }
        if i + 1 >= data.len() {
            break;
        }
        let (c0, c1) = (data[i], data[i + 1]);
        i += 2;
        match b1 {
            0x80 => d.stitches.push((x, y, Cmd::Trim)),
            0x01 => {
                d.stitches.push((x, y, Cmd::Color));
                x += c0 as i8 as i32;
                y -= c1 as i8 as i32;
                if c0 != 0 || c1 != 0 {
                    d.stitches.push((x, y, Cmd::Jump));
                }
            }
            0x04 | 0x02 => {
                x += c0 as i8 as i32;
                y -= c1 as i8 as i32;
                d.stitches.push((x, y, Cmd::Jump));
            }
            _ => break,
        }
    }
    d.stitches.push((x, y, Cmd::End));
    (d.stitches.len() > 1).then_some(d)
}

// --- JEF (Janome) ---

/// The last colour number of each chart that is a thread (Brother's last three are the
/// appliqué's fabric, position and cover, which a machine reads as instructions).
pub(crate) const JEF_LAST: usize = 78;
pub(crate) const PEC_LAST: usize = 61;

/// Janome's thread chart (its colour numbers).
pub(crate) const JEF_THREADS: [u32; 79] = [
    0x000000, 0x000000, 0xFFFFFF, 0xFFFF17, 0xFF6600, 0x2F5933, 0x237336, 0x65C2C8, 0xAB5A96, 0xF669A0, 0xFF0000, 0xB1704E, 0x0B2F84, 0xE4C35D, 0x481A05, 0xAC9CC7, 0xFCF294, 0xF999B7, 0xFAB381, 0xC9A480, 0x970533, 0xA0B8CC, 0x7FC21C, 0xE5E5E5, 0x889B9B, 0x98D6BD, 0xB2E1E3, 0x368BA0, 0x4F83AB, 0x386A91, 0x071650, 0xF999A2, 0xF9676B, 0xE3311F, 0xE2A188, 0xB59474, 0xE4CF99, 0xFFCB00, 0xE1ADD4, 0xC3007E, 0x80004B, 0x540571, 0xB10525, 0xCAE0C0, 0x899856, 0x5C941A, 0x003114, 0x5DAE94, 0x4CBF8F, 0x007772, 0x595B61, 0xFFFFF2, 0xB15818, 0xCB8A07, 0x986C80, 0x98692D, 0x4D3419, 0x4C330B, 0x33200A, 0x523A97, 0x0D217E, 0x1E77AC, 0xB2DD53, 0xF33689, 0xDE649E, 0x984161, 0x4C5612, 0x4C881F, 0xE4DE79, 0xCB8A1A, 0xCBA21C, 0xFF9805, 0xFCB257, 0xFFE505, 0xF0331F, 0x1A842D, 0x386CAE, 0xE3C4B4, 0xE3AC81,
];

/// Brother's PEC thread chart (its colour numbers, 1..=64).
pub(crate) const PEC_THREADS: [u32; 65] = [
    0x000000, 0x1A0A94, 0x0F75FF, 0x00934C, 0xBABDFE, 0xEC0000, 0xE4995A, 0xCC48AB, 0xFDC4FA, 0xDD84CD, 0x6BD38A, 0xE4A945, 0xFFBD42, 0xFFE600, 0x6CD900, 0xC1A941, 0xB5AD97, 0xBA9C5F, 0xFAF59E, 0x808080, 0x000000, 0x001CDF, 0xDF00B8, 0x626262, 0x69260D, 0xFF0060, 0xBF8200, 0xF39178, 0xFF6805, 0xF0F0F0, 0xC832CD, 0xB0BF9B, 0x65BFEB, 0xFFBA04, 0xFFF06C, 0xFECA15, 0xF38101, 0x37A923, 0x23465F, 0xA6A695, 0xCEBFA6, 0x96AA02, 0xFFE3C6, 0xFF99D7, 0x007004, 0xEDCCFB, 0xC089D8, 0xE7D9B4, 0xE90E86, 0xCF6829, 0x408615, 0xDB1797, 0xFFA704, 0xB9FFFF, 0x228927, 0xB612CD, 0x00AA00, 0xFEA9DC, 0xFED510, 0x0097DF, 0xFFFF84, 0xCFE774, 0xFFC864, 0xFFC8C8, 0xFFC8C8,
];

/// The thread of `from..=last` nearest to `c` as the eye sees it (L*a*b*), one not `taken`
/// when there is one.
fn nearest(chart: &[u32], from: usize, last: usize, c: Rgba, taken: &[usize]) -> usize {
    let dist = |h: u32| crate::stitchlib::ThreadChart::distance(c, Rgba::hex(h));
    let top = last.min(chart.len().saturating_sub(1));
    let pick = |skip: bool| (from..=top).filter(|i| !(skip && taken.contains(i))).min_by(|a, b| dist(chart[*a]).partial_cmp(&dist(chart[*b])).unwrap_or(std::cmp::Ordering::Equal));
    pick(true).or_else(|| pick(false)).unwrap_or(from)
}

/// Each colour's number in a chart (different colours get different numbers when they can).
fn chart_numbers(chart: &[u32], from: usize, last: usize, colors: &[Rgba]) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    let mut seen: Vec<(Rgba, usize)> = vec![];
    for c in colors {
        if let Some((_, i)) = seen.iter().find(|(s, _)| s == c) {
            out.push(*i);
            continue;
        }
        let taken: Vec<usize> = seen.iter().map(|s| s.1).collect();
        let i = nearest(chart, from, last, *c, &taken);
        seen.push((*c, i));
        out.push(i);
    }
    out
}

/// The thread number each of these colours gets in a chart as the machine file writes it
/// (different colours get different numbers when they can), with that thread's colour.
pub(crate) fn thread_numbers(chart: crate::stitchlib::ThreadChart, colors: &[Rgba]) -> Vec<(usize, Rgba)> {
    use crate::stitchlib::ThreadChart as T;
    let (table, last): (&[u32], usize) = match chart {
        T::Brother => (&PEC_THREADS[..], PEC_LAST),
        T::Janome => (&JEF_THREADS[..], JEF_LAST),
        T::None => return vec![],
    };
    chart_numbers(table, 1, last, colors).into_iter().map(|i| (i, Rgba::hex(table[i]))).collect()
}

fn le32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub fn write_jef(d: &Design) -> Vec<u8> {
    let st = d.split(127);
    let colors = d.colors.len().max(1);
    let mut points = 1;
    for (_, _, c) in &st {
        points += match c {
            Cmd::Stitch | Cmd::Jump => 1,
            Cmd::Trim => 1,
            Cmd::Color => 2,
            Cmd::End => 0,
        };
    }
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
    for (x, y, c) in &st {
        if *c != Cmd::End {
            x0 = x0.min(*x);
            x1 = x1.max(*x);
            y0 = y0.min(*y);
            y1 = y1.max(*y);
        }
    }
    let (hw, hh) = ((x1 - x0 + 1) / 2, (y1 - y0 + 1) / 2);
    let mut out = vec![];
    le32(&mut out, 0x74 + colors as i32 * 8);
    le32(&mut out, 0x14);
    out.extend_from_slice(crate::stitchsheet::stamp().as_bytes());
    out.extend_from_slice(&[0, 0]);
    le32(&mut out, colors as i32);
    le32(&mut out, points);
    let (w, h) = (x1 - x0, y1 - y0);
    let hoop = if w < 500 && h < 500 {
        1
    } else if w < 1260 && h < 1100 {
        3
    } else if w < 1400 && h < 2000 {
        2
    } else if w < 2000 && h < 2000 {
        4
    } else {
        0
    };
    le32(&mut out, hoop);
    for v in [hw, hh, hw, hh] {
        le32(&mut out, v);
    }
    for (ex, ey) in [(550, 550), (250, 250), (700, 1000), (630, 550)] {
        let (dx, dy) = (ex - hw, ey - hh);
        for v in if dx >= 0 && dy >= 0 { [dx, dy, dx, dy] } else { [-1; 4] } {
            le32(&mut out, v);
        }
    }
    let nums = chart_numbers(&JEF_THREADS, 1, JEF_LAST, if d.colors.is_empty() { &[Rgba::BLACK] } else { &d.colors });
    for n in &nums {
        le32(&mut out, *n as i32);
    }
    for _ in 0..colors {
        le32(&mut out, 0x0D);
    }
    let mut prev = (0, 0);
    for &(x, y, c) in &st {
        let (dx, dy) = (x - prev.0, y - prev.1);
        match c {
            Cmd::Stitch => {
                out.extend_from_slice(&[dx as i8 as u8, (-dy) as i8 as u8]);
                prev = (x, y);
            }
            Cmd::Jump => {
                out.extend_from_slice(&[0x80, 0x02, dx as i8 as u8, (-dy) as i8 as u8]);
                prev = (x, y);
            }
            Cmd::Trim => out.extend_from_slice(&[0x80, 0x02, 0x00, 0x00]),
            Cmd::Color => out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]),
            Cmd::End => {}
        }
    }
    out.extend_from_slice(&[0x80, 0x10]);
    out
}

pub fn read_jef(data: &[u8]) -> Option<Design> {
    if data.len() < 0x74 {
        return None;
    }
    let rd = |o: usize| i32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let start = rd(0) as usize;
    let ncol = rd(24).clamp(0, 256) as usize;
    let mut d = Design::default();
    for k in 0..ncol {
        let o = 0x74 + k * 4;
        if o + 4 <= data.len() {
            let i = rd(o).clamp(0, 78) as usize;
            d.colors.push(Rgba::hex(JEF_THREADS[i]));
        }
    }
    let (mut x, mut y) = (0i32, 0i32);
    let mut i = start;
    while i + 1 < data.len() {
        let (b0, b1) = (data[i], data[i + 1]);
        i += 2;
        if b0 != 0x80 {
            x += b0 as i8 as i32;
            y -= b1 as i8 as i32;
            d.stitches.push((x, y, Cmd::Stitch));
            continue;
        }
        match b1 {
            0x10 => break,
            0x01 | 0x02 => {
                if i + 1 >= data.len() {
                    break;
                }
                let (c0, c1) = (data[i], data[i + 1]);
                i += 2;
                if b1 == 0x01 {
                    d.stitches.push((x, y, Cmd::Color));
                }
                x += c0 as i8 as i32;
                y -= c1 as i8 as i32;
                d.stitches.push((x, y, Cmd::Jump));
            }
            _ => break,
        }
    }
    d.stitches.push((x, y, Cmd::End));
    Some(d)
}

// --- PEC and PES (Brother) ---

fn pec_icon(d: &Design, only: Option<usize>) -> [u8; 228] {
    let mut g = [0u8; 228];
    let mut set = |x: i32, y: i32| {
        if (0..48).contains(&x) && (0..38).contains(&y) {
            g[(y * 6 + x / 8) as usize] |= 1 << (x % 8);
        }
    };
    for x in 4..44 {
        set(x, 1);
        set(x, 36);
    }
    for y in 1..37 {
        set(4, y);
        set(43, y);
    }
    let pts: Vec<(i32, i32)> = d.stitches.iter().filter(|s| s.2 == Cmd::Stitch).map(|s| (s.0, s.1)).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (x, y) in &pts {
        x0 = x0.min(*x);
        x1 = x1.max(*x);
        y0 = y0.min(*y);
        y1 = y1.max(*y);
    }
    if x1 < x0 {
        return g;
    }
    let k = (34.0 / (x1 - x0).max(1) as f64).min(30.0 / (y1 - y0).max(1) as f64);
    let mut block = 0;
    for (x, y, c) in &d.stitches {
        if *c == Cmd::Color {
            block += 1;
        }
        if *c != Cmd::Stitch || only.is_some_and(|o| o != block) {
            continue;
        }
        let px = 7 + ((x - x0) as f64 * k) as i32;
        let py = 4 + ((y - y0) as f64 * k) as i32;
        set(px, py);
    }
    g
}

fn pec_long(v: i32, flags: u16) -> [u8; 2] {
    let w = ((v & 0x0FFF) as u16) | 0x8000 | flags;
    w.to_be_bytes()
}

/// The PEC section (its header, stitches and pictures).
fn write_pec(d: &Design) -> Vec<u8> {
    let st = d.split(2047);
    let mut out = vec![];
    let name: String = d.name.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).take(16).collect();
    out.extend_from_slice(format!("LA:{name:<16}\r").as_bytes());
    out.extend_from_slice(&[0x20; 12]);
    out.extend_from_slice(&[0xFF, 0x00]);
    out.extend_from_slice(&[6, 38]);
    out.extend_from_slice(&[0x20; 12]);
    let colors = if d.colors.is_empty() { vec![Rgba::BLACK] } else { d.colors.clone() };
    let nums = chart_numbers(&PEC_THREADS, 1, PEC_LAST, &colors);
    out.push((nums.len() - 1) as u8);
    for n in &nums {
        out.push(*n as u8);
    }
    out.resize(512, 0x20);
    // The stitch block.
    let start = out.len();
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
    for (x, y, c) in &st {
        if *c != Cmd::End {
            x0 = x0.min(*x);
            x1 = x1.max(*x);
            y0 = y0.min(*y);
            y1 = y1.max(*y);
        }
    }
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x31, 0xFF, 0xF0]);
    out.extend_from_slice(&((x1 - x0) as u16).to_le_bytes());
    out.extend_from_slice(&((y1 - y0) as u16).to_le_bytes());
    out.extend_from_slice(&0x1E0u16.to_le_bytes());
    out.extend_from_slice(&0x1B0u16.to_le_bytes());
    out.extend_from_slice(&(0x9000u16 | ((-x0) as u16 & 0x0FFF)).to_be_bytes());
    out.extend_from_slice(&(0x9000u16 | ((-y0) as u16 & 0x0FFF)).to_be_bytes());
    let mut prev = (0, 0);
    let mut first_jump = true;
    let mut two = true;
    for &(x, y, c) in &st {
        let (dx, dy) = (x - prev.0, y - prev.1);
        match c {
            Cmd::Stitch => {
                if (-64..63).contains(&dx) && (-64..63).contains(&dy) {
                    out.extend_from_slice(&[(dx & 0x7F) as u8, (dy & 0x7F) as u8]);
                } else {
                    out.extend_from_slice(&pec_long(dx, 0));
                    out.extend_from_slice(&pec_long(dy, 0));
                }
                prev = (x, y);
            }
            Cmd::Jump => {
                let flag = if first_jump { 0x1000 } else { 0x2000 };
                first_jump = false;
                out.extend_from_slice(&pec_long(dx, flag));
                out.extend_from_slice(&pec_long(dy, flag));
                prev = (x, y);
            }
            Cmd::Color => {
                out.extend_from_slice(&[0xFE, 0xB0, if two { 2 } else { 1 }]);
                two = !two;
            }
            Cmd::Trim => {}
            Cmd::End => {}
        }
    }
    out.push(0xFF);
    let len = (out.len() - start) as u32;
    out[start + 2] = (len & 0xFF) as u8;
    out[start + 3] = ((len >> 8) & 0xFF) as u8;
    out[start + 4] = ((len >> 16) & 0xFF) as u8;
    // Pictures: the whole design, then each colour.
    out.extend_from_slice(&pec_icon(d, None));
    for k in 0..nums.len() {
        out.extend_from_slice(&pec_icon(d, Some(k)));
    }
    out
}

pub fn write_pec_file(d: &Design) -> Vec<u8> {
    let mut out = b"#PEC0001".to_vec();
    out.extend_from_slice(&write_pec(d));
    out
}

/// A PES file whose design is its PEC section (version 1, as Brother's machines read it).
pub fn write_pes(d: &Design) -> Vec<u8> {
    let mut out = b"#PES0001".to_vec();
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 10]);
    out.extend_from_slice(&write_pec(d));
    out
}

fn read_pec_at(data: &[u8], at: usize) -> Option<Design> {
    if data.len() < at + 532 {
        return None;
    }
    let name = String::from_utf8_lossy(&data[at + 3..at + 19]).trim().to_string();
    let ncol = data[at + 48] as usize + 1;
    let mut d = Design { name, ..Design::default() };
    for k in 0..ncol {
        let i = (*data.get(at + 49 + k)? as usize).min(64);
        d.colors.push(Rgba::hex(PEC_THREADS[i]));
    }
    let mut i = at + 512 + 20;
    let (mut x, mut y) = (0i32, 0i32);
    let next = |i: &mut usize| -> Option<u8> {
        let b = *data.get(*i)?;
        *i += 1;
        Some(b)
    };
    loop {
        let v1 = next(&mut i)?;
        if v1 == 0xFF {
            break;
        }
        let v2 = next(&mut i)?;
        if v1 == 0xFE && v2 == 0xB0 {
            next(&mut i)?;
            d.stitches.push((x, y, Cmd::Color));
            continue;
        }
        let (mut jump, mut trim) = (false, false);
        let mut v2 = v2;
        let dx;
        if v1 & 0x80 != 0 {
            jump |= v1 & 0x10 != 0;
            trim |= v1 & 0x20 != 0;
            let mut v = (((v1 & 0x0F) as i32) << 8) | v2 as i32;
            if v & 0x800 != 0 {
                v -= 0x1000;
            }
            dx = v;
            v2 = next(&mut i)?;
        } else {
            dx = if v1 > 0x3F { v1 as i32 - 0x80 } else { v1 as i32 };
        }
        let dy;
        if v2 & 0x80 != 0 {
            jump |= v2 & 0x10 != 0;
            trim |= v2 & 0x20 != 0;
            let v3 = next(&mut i)?;
            let mut v = (((v2 & 0x0F) as i32) << 8) | v3 as i32;
            if v & 0x800 != 0 {
                v -= 0x1000;
            }
            dy = v;
        } else {
            dy = if v2 > 0x3F { v2 as i32 - 0x80 } else { v2 as i32 };
        }
        x += dx;
        y += dy;
        if trim {
            d.stitches.push((x - dx, y - dy, Cmd::Trim));
        }
        d.stitches.push((x, y, if jump || trim { Cmd::Jump } else { Cmd::Stitch }));
    }
    d.stitches.push((x, y, Cmd::End));
    Some(d)
}

pub fn read_pes(data: &[u8]) -> Option<Design> {
    if data.starts_with(b"#PEC") {
        return read_pec_at(data, 8);
    }
    if !data.starts_with(b"#PES") || data.len() < 12 {
        return None;
    }
    let at = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    read_pec_at(data, at)
}

/// The formats machines read: extension, name.
pub const FORMATS: [(&str, &str); 5] = [("dst", "DST · Tajima"), ("pes", "PES · Brother"), ("pec", "PEC · Brother"), ("jef", "JEF · Janome"), ("exp", "EXP · Melco")];

pub fn write(d: &Design, ext: &str) -> Vec<u8> {
    match ext {
        "pes" => write_pes(d),
        "pec" => write_pec_file(d),
        "jef" => write_jef(d),
        "exp" => write_exp(d),
        _ => write_dst(d),
    }
}

/// Reads a machine file (by its extension, or what it starts with).
pub fn read(data: &[u8], ext: &str) -> Option<Design> {
    match ext {
        "pes" | "pec" => read_pes(data),
        "jef" => read_jef(data),
        "exp" => read_exp(data),
        "dst" => read_dst(data),
        _ if data.starts_with(b"#PES") || data.starts_with(b"#PEC") => read_pes(data),
        _ if data.starts_with(b"LA:") => read_dst(data),
        _ => None,
    }
}

/// A design read from a file as objects: each colour block a path of manual stitches (their
/// points exactly where the needle goes), centred at `at` (page units).
pub fn design_nodes(d: &Design, at: Point, next_id: &mut dyn FnMut() -> u64) -> Vec<Node> {
    let k = 72.0 / 254.0;
    let mut out = vec![];
    let mut block = 0;
    let mut subs: Vec<SubPath> = vec![];
    let mut cur: Vec<PNode> = vec![];
    let flush_sub = |cur: &mut Vec<PNode>, subs: &mut Vec<SubPath>| {
        if cur.len() > 1 {
            subs.push(SubPath { nodes: std::mem::take(cur), closed: false });
        }
        cur.clear();
    };
    let mut flush_block = |subs: &mut Vec<SubPath>, block: usize, out: &mut Vec<Node>| {
        if subs.is_empty() {
            return;
        }
        let color = d.colors.get(block).copied().unwrap_or_else(|| [Rgba::hex(0x1D1D1F), Rgba::hex(0xD62828), Rgba::hex(0x1E6FD9), Rgba::hex(0x2A9D4B), Rgba::hex(0xF2B33D)][block % 5]);
        let mut n = Node::new(next_id(), &format!("Puntadas {}", block + 1), Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: std::mem::take(subs) }), fill: Paint::None, stroke: StrokeStyle::solid(color, 0.4), xf: Xf::default(), frame: false }));
        n.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Manual, color: Some(color), lock: false, underlay: false, ..StitchSpec::default() }));
        out.push(n);
    };
    let mut prev = at;
    for &(x, y, c) in &d.stitches {
        let p = Point::new(at.x + x as f64 * k, at.y + y as f64 * k);
        match c {
            Cmd::Stitch => {
                if cur.is_empty() {
                    cur.push(PNode::corner(prev.x, prev.y));
                }
                cur.push(PNode::corner(p.x, p.y));
            }
            Cmd::Jump | Cmd::Trim => flush_sub(&mut cur, &mut subs),
            Cmd::Color => {
                flush_sub(&mut cur, &mut subs);
                flush_block(&mut subs, block, &mut out);
                block += 1;
            }
            Cmd::End => {}
        }
        prev = p;
    }
    flush_sub(&mut cur, &mut subs);
    flush_block(&mut subs, block, &mut out);
    out
}
