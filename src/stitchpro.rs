//! Stitch, the digitizer's kit (2026-12-16): what professional embroidery digitizing asks for
//! beyond the first Stitch. Satin columns with proper corners (fans), short stitches on the
//! inside of tight curves and wide columns split in pieces; underlay chosen by kind or by the
//! column's width; fills in four styles (tatami, satin rows, concentric contours, spiral) with
//! the rows' offset and a density that changes across; cross stitch, blanket stitch.
//! Everything works in page units (points); lengths of the settings are millimetres.

use crate::stitch::{run_line, MM};
use crate::stitchmore::inside;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{BezPath, Point, Vec2};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------------------------
// The settings' kinds

/// What is sewn under the top stitches to hold the fabric and lift them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum UnderlayKind {
    /// By the width of a column (narrow: a line down the middle; wide: its edges and a zigzag),
    /// by the size of a fill (its edge and a sparse tatami across).
    #[default]
    Auto,
    Centre,
    Edge,
    Zigzag,
    EdgeZigzag,
    Double,
    Tatami,
    EdgeTatami,
}

impl UnderlayKind {
    /// The ones a satin column offers.
    pub const SATIN: [UnderlayKind; 6] = [UnderlayKind::Auto, UnderlayKind::Centre, UnderlayKind::Edge, UnderlayKind::Zigzag, UnderlayKind::EdgeZigzag, UnderlayKind::Double];
    /// The ones a fill offers.
    pub const FILL: [UnderlayKind; 4] = [UnderlayKind::Auto, UnderlayKind::Edge, UnderlayKind::Tatami, UnderlayKind::EdgeTatami];
    pub fn name(self) -> &'static str {
        match self {
            UnderlayKind::Auto => "Automático",
            UnderlayKind::Centre => "Pespunte central",
            UnderlayKind::Edge => "Pespunte de borde",
            UnderlayKind::Zigzag => "Zigzag",
            UnderlayKind::EdgeZigzag => "Borde y zigzag",
            UnderlayKind::Double => "Doble zigzag",
            UnderlayKind::Tatami => "Tatami cruzado",
            UnderlayKind::EdgeTatami => "Borde y tatami",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            UnderlayKind::Auto => "Según el ancho de la columna o el tamaño del relleno",
            UnderlayKind::Centre => "Una línea por el centro: columnas estrechas",
            UnderlayKind::Edge => "Una línea por cada borde, algo hacia dentro",
            UnderlayKind::Zigzag => "Un zigzag de borde a borde: columnas medianas",
            UnderlayKind::EdgeZigzag => "Los bordes y un zigzag entre ellos: columnas anchas",
            UnderlayKind::Double => "Zigzag de ida y de vuelta cruzados: columnas muy anchas",
            UnderlayKind::Tatami => "Filas separadas cruzadas con el relleno",
            UnderlayKind::EdgeTatami => "El borde y filas separadas cruzadas con el relleno",
        }
    }
    pub fn for_fill(self) -> UnderlayKind {
        match self {
            UnderlayKind::Auto | UnderlayKind::Edge | UnderlayKind::Tatami | UnderlayKind::EdgeTatami => self,
            _ => UnderlayKind::Auto,
        }
    }
    pub fn for_satin(self) -> UnderlayKind {
        match self {
            UnderlayKind::Tatami | UnderlayKind::EdgeTatami => UnderlayKind::Auto,
            _ => self,
        }
    }
}

/// How a filled shape is sewn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FillStyle {
    /// Rows across the shape in short stitches, each row's needle points shifted.
    #[default]
    Tatami,
    /// Rows from edge to edge in long stitches (broken only when they pass the limit).
    Satin,
    /// Rings that follow the outline, one inside another.
    Contour,
    /// One spiral from the middle out, cut at the outline.
    Spiral,
}

impl FillStyle {
    pub const ALL: [FillStyle; 4] = [FillStyle::Tatami, FillStyle::Satin, FillStyle::Contour, FillStyle::Spiral];
    pub fn name(self) -> &'static str {
        match self {
            FillStyle::Tatami => "Tatami",
            FillStyle::Satin => "Satén",
            FillStyle::Contour => "Contornos",
            FillStyle::Spiral => "Espiral",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            FillStyle::Tatami => "Filas de puntadas cortas, cada fila desplazada: el relleno de siempre",
            FillStyle::Satin => "Filas de lado a lado en puntadas largas: más brillo, para formas pequeñas o medianas",
            FillStyle::Contour => "Anillos que siguen el contorno, uno dentro de otro",
            FillStyle::Spiral => "Una espiral desde el centro hacia fuera, cortada por el contorno",
        }
    }
}

/// How each tatami row's needle points are shifted from the row before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Stagger {
    /// Three steps: the usual cascade.
    #[default]
    Third,
    /// Brick: every other row half a stitch on.
    Half,
    /// Four steps: a finer cascade.
    Quarter,
    /// Each row shifted by chance: no pattern shows.
    Random,
}

impl Stagger {
    pub const ALL: [Stagger; 4] = [Stagger::Third, Stagger::Half, Stagger::Quarter, Stagger::Random];
    pub fn name(self) -> &'static str {
        match self {
            Stagger::Third => "Tercios",
            Stagger::Half => "Ladrillo",
            Stagger::Quarter => "Cuartos",
            Stagger::Random => "Al azar",
        }
    }
    /// Each row's shift as a share of the stitch's length.
    pub fn shift(self, row: usize) -> f64 {
        match self {
            Stagger::Third => [0.0, 1.0 / 3.0, 2.0 / 3.0][row % 3],
            Stagger::Half => [0.0, 0.5][row % 2],
            Stagger::Quarter => [0.0, 0.5, 0.25, 0.75][row % 4],
            Stagger::Random => {
                // A little hash of the row: always the same for the same row.
                let mut h = (row as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
                h ^= h >> 29;
                h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h ^= h >> 32;
                (h % 1000) as f64 / 1000.0
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Geometry helpers

fn rot(p: Point, a: f64) -> Point {
    let (s, c) = a.sin_cos();
    Point::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

fn left_normal(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// A polyline without repeated points.
fn dedup(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_none_or(|q| q.distance(*p) > 1e-6) {
            out.push(*p);
        }
    }
    out
}

fn cumulative(pts: &[Point]) -> Vec<f64> {
    let mut cum = vec![0.0];
    for w in pts.windows(2) {
        cum.push(cum.last().unwrap() + w[0].distance(w[1]));
    }
    cum
}

/// The polygons pushed in by `d` (page units), holes pushed out of their holes, whatever the
/// shape: a narrow part of it that `d` swallows is gone, and a shape that splits in two comes
/// back as two. A polygon is a ring of points (not repeated at the end).
pub fn inset(polys: &[Vec<Point>], d: f64) -> Vec<Vec<Point>> {
    let owned: Vec<Vec<Point>> = polys.iter().filter(|p| p.len() >= 3).cloned().collect();
    if owned.is_empty() {
        return vec![];
    }
    if d.abs() < 1e-9 {
        return owned;
    }
    // Outer boundaries one way round and holes the other, whatever way they were drawn.
    let mut subject: Vec<Vec<[f64; 2]>> = vec![];
    let mut path = BezPath::new();
    for (i, p) in owned.iter().enumerate() {
        let hole = crate::stitch::is_hole(&owned, i, p);
        let mut q = p.clone();
        if (crate::strokes::signed_area(&q) > 0.0) == hole {
            q.reverse();
        }
        path.move_to(q[0]);
        for r in &q[1..] {
            path.line_to(*r);
        }
        path.close_path();
        subject.push(q.iter().map(|r| [r.x, r.y]).collect());
    }
    let Some(sp) = crate::render::to_skia_path(&path) else { return vec![] };
    // The band within `d` of the outline (round joins: the exact distance), cut away.
    let st = tiny_skia::Stroke { width: (2.0 * d.abs()) as f32, line_join: tiny_skia::LineJoin::Round, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
    let Some(band) = sp.stroke(&st, 4.0) else { return vec![] };
    let band = crate::booleans::flatten_tol(&crate::strokes::skia_to_bez(&band), 0.1);
    if band.is_empty() {
        return owned;
    }
    let rule = if d > 0.0 { OverlayRule::Difference } else { OverlayRule::Union };
    let shapes = subject.overlay(&band, rule, FillRule::NonZero);
    let mut out = vec![];
    for shape in shapes {
        for c in shape {
            if c.len() >= 3 {
                let poly: Vec<Point> = c.iter().map(|p| Point::new(p[0], p[1])).collect();
                if crate::strokes::signed_area(&poly).abs() > 0.02 {
                    out.push(poly);
                }
            }
        }
    }
    out
}

/// Where the needle is after `pts` (the last point), if anywhere.
fn last_of(pts: &[(Point, bool)]) -> Option<Point> {
    pts.last().map(|p| p.0)
}

// ---------------------------------------------------------------------------------------------
// Satin columns

/// A cross-section of a satin column: the middle, which way across (a unit vector) and half
/// its width.
#[derive(Clone, Copy, Debug)]
pub struct Rung {
    pub c: Point,
    pub n: Vec2,
    pub half: f64,
    /// A stitch fanned round a corner.
    pub fan: bool,
}

/// How much a corner has to turn (radians) before the stitches fan round it.
const FAN_FROM: f64 = 0.6;

/// The column's cross-sections every `step` along `pts` (the polyline's own ends included), its
/// width `width(t)` (t from 0 at the start to 1 at the end), and, with `fans`, stitches fanned
/// round the corners so a turn keeps the column's width and is covered right to the edge.
pub fn rungs(pts: &[Point], width: &dyn Fn(f64) -> f64, step: f64, fans: bool) -> Vec<Rung> {
    let pts = dedup(pts);
    if pts.len() < 2 {
        return vec![];
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    if total < 1e-6 {
        return vec![];
    }
    let dirs: Vec<Vec2> = pts.windows(2).map(|w| (w[1] - w[0]).normalize()).collect();
    let closed = pts.len() > 2 && pts[0].distance(*pts.last().unwrap()) < 1e-4;
    let step = step.max(0.05 * MM);
    let n = ((total / step).round() as usize).max(1);
    // The corners: (the vertex, the length so far, the way across before and after, the turn).
    let mut corners: Vec<(usize, f64)> = vec![];
    if fans {
        for k in 1..pts.len() - 1 {
            let (a, b) = (dirs[k - 1], dirs[k]);
            let turn = (a.x * b.y - a.y * b.x).atan2(a.dot(b));
            if turn.abs() > FAN_FROM {
                corners.push((k, turn));
            }
        }
    }
    let half_at = |s: f64| width((s / total).clamp(0.0, 1.0)) / 2.0;
    let mut out: Vec<Rung> = Vec::with_capacity(n + 1 + corners.len() * 6);
    let mut ci = 0;
    let mut seg = 0;
    let fan_at = |out: &mut Vec<Rung>, k: usize, turn: f64| {
        let (n1, n2) = (left_normal(dirs[k - 1]), left_normal(dirs[k]));
        let half = half_at(cum[k]);
        let m = ((turn.abs() * half / step).ceil() as usize).clamp(1, 40);
        let a0 = n1.y.atan2(n1.x);
        for j in 0..=m {
            let a = a0 + turn * j as f64 / m as f64;
            let nn = if j == 0 { n1 } else if j == m { n2 } else { Vec2::new(a.cos(), a.sin()) };
            out.push(Rung { c: pts[k], n: nn, half, fan: j != 0 && j != m });
        }
    };
    for i in 0..=n {
        let s = (total * i as f64 / n as f64).min(total);
        // Corners before this point.
        while ci < corners.len() && cum[corners[ci].0] <= s + 1e-9 {
            let (k, turn) = corners[ci];
            fan_at(&mut out, k, turn);
            ci += 1;
        }
        // The segment that starts at or before here (at a corner, the one after it).
        while seg + 1 < dirs.len() && cum[seg + 1] <= s + 1e-9 {
            seg += 1;
        }
        let c = pts[seg] + dirs[seg] * (s - cum[seg]).clamp(0.0, cum[seg + 1] - cum[seg]);
        out.push(Rung { c, n: left_normal(dirs[seg]), half: half_at(s), fan: false });
    }
    // A closed column turns at its start too.
    if fans && closed {
        let (a, b) = (dirs[dirs.len() - 1], dirs[0]);
        let turn = (a.x * b.y - a.y * b.x).atan2(a.dot(b));
        if turn.abs() > FAN_FROM {
            let (n1, n2) = (left_normal(a), left_normal(b));
            let half = half_at(0.0);
            let m = ((turn.abs() * half / step).ceil() as usize).clamp(1, 40);
            let a0 = n1.y.atan2(n1.x);
            for j in 1..=m {
                let ang = a0 + turn * j as f64 / m as f64;
                let nn = if j == m { n2 } else { Vec2::new(ang.cos(), ang.sin()) };
                out.push(Rung { c: pts[0], n: nn, half, fan: j != m });
            }
        }
    }
    out
}

/// What a satin column's top stitches do.
#[derive(Clone, Copy, Debug)]
pub struct SatinOpts {
    /// Distance between stitches along the column (page units).
    pub spacing: f64,
    /// Pull compensation: the column wider by this much (page units).
    pub pull: f64,
    /// Stitches longer than this are split into pieces (page units; 0: never).
    pub split: f64,
    /// Short stitches on the inside of tight curves.
    pub short_curves: bool,
}

/// The needle points of a satin column from its cross-sections: each stitch crosses from one
/// edge to the other, the sides taking turns.
pub fn satin_points(rungs: &[Rung], o: &SatinOpts) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::with_capacity(rungs.len());
    let mut sides: Vec<f64> = Vec::with_capacity(rungs.len());
    for (i, r) in rungs.iter().enumerate() {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        pts.push(r.c + r.n * ((r.half + o.pull / 2.0) * side));
        sides.push(side);
    }
    // Inside a tight curve the stitches crowd together on that side: every other one there
    // stops short of the edge.
    if o.short_curves && pts.len() > 5 {
        let near = 2.0 * o.spacing * 0.55;
        let mut short = vec![false; pts.len()];
        for i in 2..pts.len() {
            if rungs[i].fan || rungs[i - 2].fan || rungs[i - 1].fan {
                continue;
            }
            if pts[i].distance(pts[i - 2]) < near && !short[i - 2] {
                short[i] = true;
            }
        }
        for i in 0..pts.len() {
            if short[i] {
                let r = rungs[i];
                let full = r.half + o.pull / 2.0;
                let keep = full * 0.62;
                pts[i] = r.c + r.n * (keep.max(full - 1.2 * MM) * sides[i]);
            }
        }
    }
    if o.split <= 0.0 {
        return pts;
    }
    // Wide columns: a stitch longer than the limit gets needle points part way across, their
    // places differing from one stitch to the next so no seam shows.
    let mut out: Vec<Point> = Vec::with_capacity(pts.len() * 2);
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            let q = pts[i - 1];
            let len = q.distance(*p);
            if len > o.split {
                let k = ((1.6 * len / o.split).ceil() as usize).max(2);
                for j in 1..k {
                    let jit = (((i * 5 + j * 3) % 7) as f64 / 6.0 - 0.5) * 0.6;
                    let f = ((j as f64 + jit) / k as f64).clamp(0.05, 0.95);
                    out.push(q + (*p - q) * f);
                }
            }
        }
        out.push(*p);
    }
    out
}

/// A closed polyline's way of telling it from an open one.
fn is_closed(pts: &[Point]) -> bool {
    pts.len() > 3 && pts[0].distance(*pts.last().unwrap()) < 1e-4
}

/// What the underlay of a column or a fill is made of, as the design asks for it.
#[derive(Clone, Copy, Debug)]
pub struct UnderOpts {
    pub on: bool,
    pub kind: UnderlayKind,
    /// The gap between its zigzag's points or its rows (page units; 0: by itself).
    pub gap: f64,
}

/// The kind an Auto underlay comes to for a column that wide (page units).
pub fn auto_satin_underlay(width: f64) -> UnderlayKind {
    if width <= 3.5 * MM {
        UnderlayKind::Centre
    } else if width <= 6.5 * MM {
        UnderlayKind::EdgeZigzag
    } else {
        UnderlayKind::Double
    }
}

/// A satin column along `sub` with its underlay: where the needle goes, and the way it ends (it
/// starts at `sub`'s start, or, when `reversed`, at its end).
pub fn satin_column(sub: &[Point], width: &dyn Fn(f64) -> f64, top: &SatinOpts, under: &UnderOpts) -> Vec<Point> {
    let sub = dedup(sub);
    if sub.len() < 2 {
        return vec![];
    }
    let closed = is_closed(&sub);
    let spacing = top.spacing.max(0.15 * MM);
    // The widest it gets (what the automatic underlay goes by).
    let samples = 24;
    let widest = (0..=samples).map(|i| width(i as f64 / samples as f64)).fold(0.0, f64::max) + top.pull;
    let mut out: Vec<Point> = vec![];
    // Where the needle is: at the start of the column (false) or at its end (true).
    let mut at_end = false;
    if under.on && widest > 0.6 * MM {
        let kind = match under.kind.for_satin() {
            UnderlayKind::Auto => auto_satin_underlay(widest),
            k => k,
        };
        let edge_ok = widest > 2.0 * MM;
        let inset_by = (0.35 * MM).min(widest * 0.2);
        let coarse = |step: f64, fans: bool| rungs(&sub, width, step, fans);
        let zig_gap = if under.gap > 0.0 { under.gap } else { (widest * 0.4).clamp(1.2 * MM, 2.2 * MM) };
        // Along the edges and back.
        let edges = |out: &mut Vec<Point>| {
            let r = coarse(1.5 * MM, true);
            let side = |sg: f64| -> Vec<Point> { r.iter().map(|x| x.c + x.n * ((x.half - inset_by).max(0.05 * MM) * sg)).collect() };
            let left = run_line(&side(1.0), 2.5 * MM);
            let mut right = run_line(&side(-1.0), 2.5 * MM);
            right.reverse();
            out.extend(left);
            out.extend(right);
        };
        let zigzag = |forward: bool, phase: f64| -> Vec<Point> {
            let r = coarse(zig_gap, false);
            let mut v: Vec<Point> = r.iter().enumerate().map(|(i, x)| x.c + x.n * ((x.half - inset_by).max(0.05 * MM) * if i % 2 == 0 { phase } else { -phase })).collect();
            if !forward {
                v.reverse();
            }
            v
        };
        match kind {
            UnderlayKind::Centre | UnderlayKind::Auto => {
                out.extend(run_line(&sub, 2.0 * MM));
                at_end = true;
            }
            UnderlayKind::Edge => {
                if edge_ok {
                    edges(&mut out);
                } else {
                    out.extend(run_line(&sub, 2.0 * MM));
                    at_end = true;
                }
            }
            UnderlayKind::Zigzag => {
                out.extend(zigzag(true, 1.0));
                at_end = true;
            }
            UnderlayKind::EdgeZigzag => {
                if edge_ok {
                    edges(&mut out);
                }
                out.extend(zigzag(true, 1.0));
                at_end = true;
            }
            UnderlayKind::Double => {
                if edge_ok {
                    edges(&mut out);
                    out.extend(zigzag(true, 1.0));
                    out.extend(zigzag(false, -1.0));
                } else {
                    out.extend(zigzag(true, 1.0));
                    out.extend(zigzag(false, -1.0));
                }
            }
            UnderlayKind::Tatami | UnderlayKind::EdgeTatami => {}
        }
    }
    // The top stitches, back along the way the underlay ended (no jump between them). A closed
    // column keeps its way.
    let reversed = at_end && !closed;
    let mut path = sub.clone();
    if reversed {
        path.reverse();
    }
    let w = |t: f64| width(if reversed { 1.0 - t } else { t });
    let r = rungs(&path, &w, spacing, true);
    out.extend(satin_points(&r, top));
    out
}

/// A satin column `width` wide (constant), the way the old one was made, for appliqué and
/// the like: a zigzag down `pts` with the stitches `spacing` apart.
pub fn simple_satin(pts: &[Point], width: f64, spacing: f64, pull: f64) -> Vec<Point> {
    let r = rungs(pts, &|_| width, spacing.max(0.15 * MM), true);
    satin_points(&r, &SatinOpts { spacing: spacing.max(0.15 * MM), pull, split: 0.0, short_curves: false })
}

// ---------------------------------------------------------------------------------------------
// Fills

/// Where the rows of a fill are and how it is cut into sections: the rows at `angle`, each one
/// `spacing(t)` after the row before (t: 0..1 across the fill), their needle points given by
/// `points(a, b, y, row)` (the span's ends and its row's place in the rows' frame, and the
/// row's number); each section of rows sewn in turn, the nearest first.
pub fn fill_variable(polys: &[Vec<Point>], angle: f64, spacing: &dyn Fn(f64) -> f64, pull: f64, from: Option<Point>, points: &dyn Fn(f64, f64, f64, usize) -> Vec<f64>) -> Vec<(Point, bool)> {
    let rp: Vec<Vec<Point>> = polys.iter().map(|p| p.iter().map(|q| rot(*q, -angle)).collect()).collect();
    let (mut y0, mut y1) = (f64::MAX, f64::MIN);
    for p in &rp {
        for q in p {
            y0 = y0.min(q.y);
            y1 = y1.max(q.y);
        }
    }
    let min_sp = spacing(0.0).min(spacing(1.0)).max(0.05 * MM);
    if y1 <= y0 || !(min_sp > 0.0) {
        return vec![];
    }
    // Each row's spans.
    let mut rows: Vec<(f64, Vec<(f64, f64)>)> = vec![];
    let mut y = y0 + spacing(0.0).max(0.05 * MM) / 2.0;
    while y < y1 {
        let t = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
        let step = spacing(t).max(0.05 * MM);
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
        let spans: Vec<(f64, f64)> = xs.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0] - pull, c[1] + pull)).filter(|(a, b)| b - a > step * 0.5).collect();
        rows.push((y, spans));
        y += step;
        if rows.len() > 200_000 {
            break;
        }
    }
    // Sections: spans joined row to row while they follow on one from another.
    struct Section {
        rows: Vec<(f64, f64, f64, usize)>,
        last_row: usize,
    }
    let mut done: Vec<Section> = vec![];
    let mut open: Vec<Section> = vec![];
    for (ri, (y, spans)) in rows.iter().enumerate() {
        let mut next: Vec<Section> = vec![];
        let mut used = vec![false; open.len()];
        for &(a, b) in spans {
            let overlapping: Vec<usize> = open
                .iter()
                .enumerate()
                .filter(|(k, s)| {
                    !used[*k] && s.last_row + 1 == ri && {
                        let (_, pa, pb, _) = *s.rows.last().unwrap();
                        pa < b && a < pb
                    }
                })
                .map(|(k, _)| k)
                .collect();
            let single = overlapping.len() == 1 && {
                let (_, pa, pb, _) = *open[overlapping[0]].rows.last().unwrap();
                spans.iter().filter(|(c, d)| pa < *d && *c < pb).count() == 1
            };
            if single {
                let k = overlapping[0];
                used[k] = true;
                let mut s = std::mem::replace(&mut open[k], Section { rows: vec![], last_row: 0 });
                s.rows.push((*y, a, b, ri));
                s.last_row = ri;
                next.push(s);
            } else {
                next.push(Section { rows: vec![(*y, a, b, ri)], last_row: ri });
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
            Some(p) => (0..done.len())
                .min_by(|&i, &j| {
                    let di = Point::new(done[i].rows[0].1, done[i].rows[0].0).distance(p);
                    let dj = Point::new(done[j].rows[0].1, done[j].rows[0].0).distance(p);
                    di.partial_cmp(&dj).unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap_or(0),
            None => 0,
        };
        let s = done.remove(k);
        let mut first = true;
        for (n, (y, a, b, ri)) in s.rows.iter().enumerate() {
            let ltr = n % 2 == 0;
            let mut xs = points(*a, *b, *y, *ri);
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

/// The tatami's needle points along a span: every `len`, the places shifted for each row by
/// the stagger.
pub fn tatami_xs(a: f64, b: f64, len: f64, row: usize, stagger: Stagger) -> Vec<f64> {
    let off = stagger.shift(row) * len;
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
}

/// A satin fill's needle points along a span: only its ends, and part way when it is longer
/// than `max` (the places differing from row to row so no seam shows).
pub fn satin_xs(a: f64, b: f64, max: f64, row: usize) -> Vec<f64> {
    let len = b - a;
    if max <= 0.0 || len <= max {
        return vec![a, b];
    }
    let k = ((1.6 * len / max).ceil() as usize).max(2);
    let mut xs = vec![a];
    for j in 1..k {
        let jit = (((row * 5 + j * 3) % 7) as f64 / 6.0 - 0.5) * 0.6;
        xs.push(a + len * ((j as f64 + jit) / k as f64).clamp(0.05, 0.95));
    }
    xs.push(b);
    xs
}

/// A filled shape's stitches: the underlay the spec asks for, then the top in its style.
pub fn fill_object(spec: &crate::stitch::StitchSpec, polys: &[Vec<Point>], turn: f64) -> Vec<(Point, bool)> {
    let a = spec.angle.to_radians() + turn;
    let mut pts: Vec<(Point, bool)> = vec![];
    if spec.underlay {
        // (A fill whose density changes shows what is under its sparse side: only its edge then.)
        let kind = match spec.underlay_kind.for_fill() {
            UnderlayKind::Auto if spec.density_end > 0.0 => UnderlayKind::Edge,
            UnderlayKind::Auto => UnderlayKind::EdgeTatami,
            k => k,
        };
        // Round the inside of the edge (a hole's edge pushed out of the hole)...
        if matches!(kind, UnderlayKind::Edge | UnderlayKind::EdgeTatami) {
            for ring in inset(polys, 0.5 * MM) {
                let mut closed = ring.clone();
                closed.push(ring[0]);
                for (j, p) in run_line(&closed, 2.5 * MM).iter().enumerate() {
                    pts.push((*p, j == 0 && !pts.is_empty()));
                }
            }
        }
        // ...then sparse rows across the top ones.
        if matches!(kind, UnderlayKind::Tatami | UnderlayKind::EdgeTatami) {
            let inner = inset(polys, 0.6 * MM);
            if !inner.is_empty() {
                let gap = if spec.underlay_gap > 0.0 { spec.underlay_gap.max(0.6) * MM } else { 2.0 * MM };
                let from = last_of(&pts);
                let rows = fill_variable(&inner, a + std::f64::consts::FRAC_PI_2, &|_| gap, 0.0, from, &|xa, xb, _y, row| tatami_xs(xa, xb, 3.0 * MM, row, Stagger::Third));
                pts.extend(rows);
            }
        }
    }
    let from = last_of(&pts);
    let spacing = spec.density.max(0.15) * MM;
    // A density that changes across the fill: the rows' gap goes from `density` to `density_end`.
    let end = if spec.density_end > 0.0 { spec.density_end.max(0.15) * MM } else { spacing };
    let gap_at = move |t: f64| spacing + (end - spacing) * t;
    let top: Vec<(Point, bool)> = match spec.fill_style {
        FillStyle::Tatami => {
            let len = spec.fill_len.max(1.0) * MM;
            fill_variable(polys, a, &gap_at, spec.pull * MM, from, &|xa, xb, _y, row| tatami_xs(xa, xb, len, row, spec.stagger))
        }
        FillStyle::Satin => {
            let max = if spec.split_len > 0.0 { spec.split_len.max(2.0) * MM } else { 12.0 * MM };
            fill_variable(polys, a, &gap_at, spec.pull * MM, from, &|xa, xb, _y, row| satin_xs(xa, xb, max, row))
        }
        FillStyle::Contour => contour_fill(polys, spacing, spec.fill_len.max(1.0) * MM, from),
        FillStyle::Spiral => spiral_fill(polys, spacing, spec.fill_len.max(1.0) * MM),
    };
    let start = pts.is_empty();
    let last = last_of(&pts);
    for (j, (p, jump)) in top.into_iter().enumerate() {
        // A long way from where the underlay ended: a jump, not a stitch across the fill.
        let far = j == 0 && last.is_some_and(|l| l.distance(p) > 3.0 * MM);
        pts.push((p, (jump || far) && !(start && j == 0)));
    }
    pts
}

/// Concentric rings: the outline pushed in again and again `spacing` apart, every ring sewn
/// all the way round (stitches `len` long) before the next, starting where the last ended and
/// stopping a little short so the rings step in as a spiral and show no seam.
pub fn contour_fill(polys: &[Vec<Point>], spacing: f64, len: f64, from: Option<Point>) -> Vec<(Point, bool)> {
    let mut out: Vec<(Point, bool)> = vec![];
    let spacing = spacing.max(0.15 * MM);
    let mut level = inset(polys, spacing / 2.0);
    let mut rings = 0;
    while !level.is_empty() && rings < 600 {
        // The rings of this level, the nearest to the needle first.
        let mut rest: Vec<Vec<Point>> = level.clone();
        while !rest.is_empty() {
            let at = last_of(&out).or(from);
            let k = match at {
                Some(p) => (0..rest.len())
                    .min_by(|&i, &j| ring_near(&rest[i], p).1.partial_cmp(&ring_near(&rest[j], p).1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or(0),
                None => 0,
            };
            let ring = rest.remove(k);
            let (start, _) = at.map(|p| ring_near(&ring, p)).unwrap_or((0, 0.0));
            let mut loop_pts: Vec<Point> = (0..ring.len()).map(|i| ring[(start + i) % ring.len()]).collect();
            loop_pts.push(loop_pts[0]);
            let perimeter: f64 = loop_pts.windows(2).map(|w| w[0].distance(w[1])).sum();
            let mut sewn = run_line(&loop_pts, len);
            // A little short of all the way round (a ring too small for that is sewn whole).
            if perimeter > 4.0 * spacing {
                let cut = perimeter - spacing * 0.9;
                let cum = cumulative(&sewn);
                let keep = cum.iter().position(|c| *c > cut).unwrap_or(sewn.len());
                sewn.truncate(keep.max(2));
            }
            let jump = at.is_some_and(|p| p.distance(sewn[0]) > 4.0 * spacing + len);
            for (j, p) in sewn.iter().enumerate() {
                out.push((*p, j == 0 && jump && !out.is_empty()));
            }
        }
        rings += 1;
        level = inset(&level, spacing);
    }
    out
}

/// The vertex of a ring nearest to `p`, and how far it is.
fn ring_near(ring: &[Point], p: Point) -> (usize, f64) {
    let mut best = (0, f64::MAX);
    for (i, q) in ring.iter().enumerate() {
        let d = q.distance(p);
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

/// One spiral from the middle of the shape out, its turns `spacing` apart, cut where it leaves
/// the outline (a stitch to where it comes back, or a jump when that is far).
pub fn spiral_fill(polys: &[Vec<Point>], spacing: f64, len: f64) -> Vec<(Point, bool)> {
    let mut out: Vec<(Point, bool)> = vec![];
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in polys.iter().flatten() {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let c = Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let reach = (x1 - x0).hypot(y1 - y0) / 2.0 + spacing;
    let spacing = spacing.max(0.15 * MM);
    let len = len.max(0.8 * MM);
    let at = |theta: f64| -> Point {
        let r = spacing * theta / std::f64::consts::TAU;
        Point::new(c.x + r * theta.cos(), c.y + r * theta.sin())
    };
    // Points along the spiral about `len` apart.
    let mut theta = 0.0f64;
    let mut prev = at(0.0);
    let mut prev_in = inside(polys, prev);
    if prev_in {
        out.push((prev, false));
    }
    let mut guard = 0;
    while spacing * theta / std::f64::consts::TAU < reach && guard < 400_000 {
        guard += 1;
        let r = (spacing * theta / std::f64::consts::TAU).max(0.5 * MM);
        let step = (len / r).clamp(0.01, 0.6);
        let next_theta = theta + step;
        let p = at(next_theta);
        let now_in = inside(polys, p);
        match (prev_in, now_in) {
            (true, true) => out.push((p, false)),
            (true, false) => {
                // Leaving: to the outline.
                let e = edge_between(polys, prev, p);
                out.push((e, false));
            }
            (false, true) => {
                // Coming in: from the outline; a stitch from where it left when that is near
                // and straight inside, else a jump.
                let e = edge_between(polys, p, prev);
                let travel = last_of(&out);
                let direct = travel.is_some_and(|q| q.distance(e) < 5.0 * MM && inside(polys, Point::new((q.x + e.x) / 2.0, (q.y + e.y) / 2.0)));
                out.push((e, !direct && !out.is_empty()));
                out.push((p, false));
            }
            (false, false) => {}
        }
        prev = p;
        prev_in = now_in;
        theta = next_theta;
    }
    out
}

/// The point on the outline between `a` (inside) and `b` (outside), found by halving.
fn edge_between(polys: &[Vec<Point>], a: Point, b: Point) -> Point {
    let (mut lo, mut hi) = (a, b);
    for _ in 0..10 {
        let m = Point::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        if inside(polys, m) {
            lo = m;
        } else {
            hi = m;
        }
    }
    lo
}

// ---------------------------------------------------------------------------------------------
// Cross stitch and blanket stitch

/// Cross stitch over a shape: a grid of cells `cell` wide turned by `angle`, a cross in each
/// whole cell. Each run of cells in a row is sewn as a zigzag of diagonals out and the other
/// diagonals back (no bar between the crosses); runs and rows follow on.
pub fn cross_fill(polys: &[Vec<Point>], cell: f64, angle: f64) -> Vec<(Point, bool)> {
    let mut out: Vec<(Point, bool)> = vec![];
    let cell = cell.max(0.8 * MM);
    let rp: Vec<Vec<Point>> = polys.iter().map(|p| p.iter().map(|q| rot(*q, -angle)).collect()).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in rp.iter().flatten() {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let cols = (((x1 - x0) / cell).ceil() as usize).min(2000);
    let rows = (((y1 - y0) / cell).ceil() as usize).min(2000);
    if cols * rows > 400_000 {
        return out;
    }
    let corner = |i: usize, j: usize| Point::new(x0 + i as f64 * cell, y0 + j as f64 * cell);
    // A whole cell: its four corners (drawn a hair in) inside the shape.
    let eps = cell * 0.04;
    let whole = |i: usize, j: usize| -> bool {
        let (a, b) = (corner(i, j), corner(i + 1, j + 1));
        [Point::new(a.x + eps, a.y + eps), Point::new(b.x - eps, a.y + eps), Point::new(a.x + eps, b.y - eps), Point::new(b.x - eps, b.y - eps)].iter().all(|q| inside(&rp, *q))
    };
    for j in 0..rows {
        let mut i = 0;
        while i < cols {
            if !whole(i, j) {
                i += 1;
                continue;
            }
            let start = i;
            while i < cols && whole(i, j) {
                i += 1;
            }
            let n = i - start;
            // Out: points on the bottom and top edges in turn; back: the other way round.
            let mut run: Vec<Point> = vec![];
            for k in 0..=n {
                run.push(corner(start + k, if k % 2 == 0 { j } else { j + 1 }));
            }
            for k in (0..=n).rev() {
                run.push(corner(start + k, if k % 2 == 0 { j + 1 } else { j }));
            }
            let first = out.is_empty();
            for (m, p) in run.iter().enumerate() {
                out.push((rot(*p, angle), m == 0 && !first));
            }
        }
    }
    out
}

/// Cross stitch along a line: crosses `cell` wide along it, a zigzag of diagonals out and the
/// others back.
pub fn cross_line(line: &[Point], cell: f64) -> Vec<Point> {
    let cell = cell.max(0.8 * MM);
    let r = rungs(line, &|_| cell, cell, false);
    if r.len() < 2 {
        return vec![];
    }
    let point = |i: usize, phase: f64| -> Point {
        let side = if i % 2 == 0 { phase } else { -phase };
        r[i].c + r[i].n * (cell / 2.0 * side)
    };
    let mut out: Vec<Point> = (0..r.len()).map(|i| point(i, 1.0)).collect();
    out.extend((0..r.len()).rev().map(|i| point(i, -1.0)));
    out
}

/// Blanket stitch along a line: a running line with a spike `leg` long every `gap`, out
/// from the line to one side (`side` 1 the left of the way it goes, -1 the right) and back.
pub fn blanket_line(line: &[Point], leg: f64, gap: f64, side: f64) -> Vec<Point> {
    let pts = dedup(line);
    if pts.len() < 2 {
        return vec![];
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let gap = gap.max(0.8 * MM);
    let n = ((total / gap).round() as usize).max(1);
    let dirs: Vec<Vec2> = pts.windows(2).map(|w| (w[1] - w[0]).normalize()).collect();
    let mut out: Vec<Point> = vec![];
    let mut seg = 0;
    let mut vertex = 1;
    for i in 0..=n {
        let s = total * i as f64 / n as f64;
        // The line's corners on the way here.
        while vertex < pts.len() - 1 && cum[vertex] < s - 1e-6 {
            if i > 0 {
                out.push(pts[vertex]);
            }
            vertex += 1;
        }
        while seg + 1 < dirs.len() && cum[seg + 1] < s - 1e-6 {
            seg += 1;
        }
        let c = pts[seg] + dirs[seg] * (s - cum[seg]).clamp(0.0, cum[seg + 1] - cum[seg]);
        // The spike leans toward the next stitch a little, as the blanket stitch does.
        let nrm = left_normal(dirs[seg]) * side;
        out.push(c);
        out.push(c + nrm * leg);
        out.push(c);
    }
    out
}

/// Which side of a polygon's way round (`side` 1 for its left) lies inside the shape, `into`:
/// into the fill or away from it.
pub fn blanket_side(ring: &[Point], polys: &[Vec<Point>], into: bool) -> f64 {
    let ring = dedup(ring);
    if ring.len() < 2 {
        return 1.0;
    }
    // A point just to the left of the longest side's middle.
    let k = (0..ring.len() - 1).max_by(|&a, &b| ring[a].distance(ring[a + 1]).partial_cmp(&ring[b].distance(ring[b + 1])).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    let (a, b) = (ring[k], ring[k + 1]);
    let m = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let d = (b - a).normalize();
    let probe = m + left_normal(d) * (0.3 * MM);
    let left_in = inside(polys, probe);
    if left_in == into {
        1.0
    } else {
        -1.0
    }
}
