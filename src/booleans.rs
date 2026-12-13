//! Boolean operations on shapes (Vector › Geometría): add, subtract, intersect, exclude and
//! divide. Shapes are flattened to polygons
//! in page space, combined with i_overlay, and fitted back to smooth Bézier curves.

use crate::model::{Kind, Node};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Affine, BezPath};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp {
    Add,
    Subtract,
    Intersect,
    Xor,
    Divide,
}

impl BoolOp {
    pub fn name(self) -> &'static str {
        match self {
            BoolOp::Add => "Añadir",
            BoolOp::Subtract => "Sustraer",
            BoolOp::Intersect => "Intersección",
            BoolOp::Xor => "Excluir",
            BoolOp::Divide => "Dividir",
        }
    }
}

type Contours = Vec<Vec<[f64; 2]>>;

/// The outline of a node in page space: a shape's own, a text's or a picture's box.
pub fn node_outline(n: &Node) -> Option<BezPath> {
    let (bez, xf): (BezPath, Affine) = match &n.kind {
        Kind::Shape(s) => (s.geom.to_bez(), s.xf.a()),
        Kind::Text(t) => (kurbo::Shape::to_path(&kurbo::Rect::new(0.0, 0.0, t.w, t.h), 0.1), t.xf.a()),
        Kind::Pixel(p) => (kurbo::Shape::to_path(&p.local_bounds(), 0.1), p.xf.a()),
        _ => return None,
    };
    let mut path = bez;
    path.apply_affine(xf);
    Some(path)
}

/// How closely the results of «Geometría», the knife and the eraser follow the exact outline
/// (points); they are worked out from the outlines flattened ten times finer.
pub const FIT_TOL: f64 = 0.04;

pub fn flatten(path: &BezPath) -> Contours {
    flatten_tol(path, 0.08)
}

/// The path as polygons, within `tol` of its curves.
pub fn flatten_tol(path: &BezPath, tol: f64) -> Contours {
    let mut out: Contours = vec![];
    let mut cur: Vec<[f64; 2]> = vec![];
    kurbo::flatten(path.elements().iter().cloned(), tol, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            if cur.len() > 2 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            cur.push([p.x, p.y]);
        }
        kurbo::PathEl::LineTo(p) => cur.push([p.x, p.y]),
        kurbo::PathEl::ClosePath => {
            if cur.len() > 2 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() > 2 {
        out.push(cur);
    }
    out
}

fn to_bez(shapes: &[Vec<Vec<[f64; 2]>>]) -> BezPath {
    to_bez_acc(shapes, 0.12)
}

/// A polygon's signed area.
fn poly_area(c: &[[f64; 2]]) -> f64 {
    let n = c.len();
    (0..n).map(|i| {
        let (a, b) = (c[i], c[(i + 1) % n]);
        a[0] * b[1] - b[0] * a[1]
    }).sum::<f64>() / 2.0
}

/// A polygon without the points that lie on the straight line between their neighbours.
fn drop_collinear(c: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let n = c.len();
    if n < 4 {
        return c;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p, q, r) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
        let cross = (q[0] - p[0]) * (r[1] - q[1]) - (q[1] - p[1]) * (r[0] - q[0]);
        let base = (r[0] - p[0]).hypot(r[1] - p[1]).max(1e-12);
        let back = (q[0] - p[0]) * (r[0] - q[0]) + (q[1] - p[1]) * (r[1] - q[1]) < 0.0;
        if (cross / base).abs() > 1e-4 || back {
            out.push(q);
        }
    }
    if out.len() >= 3 {
        out
    } else {
        c
    }
}

/// «Contornear trazado»: the area a line covers as one clean outline — its overlaps and the
/// loops its joins make merged (non-zero), cut to the inside or outside of the closed `shape` it
/// follows when the line is drawn there (`align` 1 inside, 2 outside, 0 centred), specks and
/// slivers dropped, and fitted back to few smooth curves with its corners kept (within a
/// fiftieth of the line's width, 0.04 pt at most, of the outline flattened ten times finer).
pub fn clean_stroke_outline(area: &BezPath, shape: Option<&BezPath>, align: u8, width: f64) -> BezPath {
    let fit_tol = (width * 0.02).clamp(0.004, 0.04);
    let tol = fit_tol / 10.0;
    let a = flatten_tol(area, tol);
    let empty: Contours = vec![];
    let mut shapes = a.overlay(&empty, OverlayRule::Union, FillRule::NonZero);
    if let (Some(sh), true) = (shape, align != 0) {
        let s = flatten_tol(sh, tol);
        let merged = shapes_to_contours(&shapes);
        shapes = merged.overlay(&s, if align == 1 { OverlayRule::Intersect } else { OverlayRule::Difference }, FillRule::NonZero);
    }
    let min_area = (width * width * 0.02).max(1e-4);
    let kept: Vec<Vec<Vec<[f64; 2]>>> = shapes
        .into_iter()
        .filter_map(|shape| {
            let mut it = shape.into_iter();
            let outer = it.next()?;
            if poly_area(&outer).abs() <= min_area {
                return None;
            }
            let mut v = vec![drop_collinear(outer)];
            v.extend(it.filter(|c| poly_area(c).abs() > min_area).map(drop_collinear));
            Some(v)
        })
        .collect();
    let polys: Vec<Vec<[f64; 2]>> = kept.into_iter().flatten().collect();
    crate::curvefit::fit_polygons(&polys, fit_tol, tol)
}

/// Areas as one (non-zero), each first as it fills (`true`: even-odd, as shapes fill; `false`:
/// non-zero, as lines' areas and letters do), flattened within `tol`: the outlines of what they
/// cover together.
pub fn merge_areas(pieces: &[(BezPath, bool)], tol: f64) -> Vec<Vec<[f64; 2]>> {
    let empty: Contours = vec![];
    let mut all: Contours = vec![];
    for (p, even_odd) in pieces {
        let c = flatten_tol(p, tol);
        if c.is_empty() {
            continue;
        }
        let rule = if *even_odd { FillRule::EvenOdd } else { FillRule::NonZero };
        all.extend(shapes_to_contours(&c.overlay(&empty, OverlayRule::Subject, rule)));
    }
    shapes_to_contours(&all.overlay(&empty, OverlayRule::Union, FillRule::NonZero))
}

fn to_bez_acc(shapes: &[Vec<Vec<[f64; 2]>>], accuracy: f64) -> BezPath {
    // Fit smooth curves back where the polygon came from curves; corners stay corners.
    // Flattened curves bend a few degrees per vertex; real corners turn much more. Each outline
    // on its own: fitted all together, one outline could run on into the next.
    let opts = kurbo::simplify::SimplifyOptions::default().angle_thresh(0.25);
    let mut out = BezPath::new();
    for shape in shapes {
        for c in shape {
            if c.len() < 3 {
                continue;
            }
            let mut b = BezPath::new();
            b.move_to((c[0][0], c[0][1]));
            for p in &c[1..] {
                b.line_to((p[0], p[1]));
            }
            b.close_path();
            let simplified = kurbo::simplify::simplify_bezpath(b.elements().iter().cloned(), accuracy, &opts);
            // A fit that strays outside the outline (a wild curve near a sharp turn) isn't kept.
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in c {
                x0 = x0.min(p[0]);
                y0 = y0.min(p[1]);
                x1 = x1.max(p[0]);
                y1 = y1.max(p[1]);
            }
            let slack = 1.0 + 0.02 * (x1 - x0).max(y1 - y0);
            let inside = |p: kurbo::Point| p.x >= x0 - slack && p.x <= x1 + slack && p.y >= y0 - slack && p.y <= y1 + slack;
            let tame = simplified.elements().iter().all(|el| match el {
                kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) => inside(*p),
                kurbo::PathEl::QuadTo(a, p) => inside(*a) && inside(*p),
                kurbo::PathEl::CurveTo(a, b2, p) => inside(*a) && inside(*b2) && inside(*p),
                kurbo::PathEl::ClosePath => true,
            });
            let part = if simplified.elements().is_empty() || !tame { b } else { simplified };
            for (k, el) in part.elements().iter().enumerate() {
                if k == 0 && !matches!(el, kurbo::PathEl::MoveTo(_)) {
                    out.move_to((c[0][0], c[0][1]));
                }
                out.push(*el);
            }
            if !matches!(out.elements().last(), Some(kurbo::PathEl::ClosePath)) {
                out.close_path();
            }
        }
    }
    out
}

fn op(a: &Contours, b: &Contours, rule: OverlayRule) -> Vec<Vec<Vec<[f64; 2]>>> {
    a.overlay(b, rule, FillRule::NonZero)
}

fn shapes_to_contours(s: &[Vec<Vec<[f64; 2]>>]) -> Contours {
    s.iter().flat_map(|shape| shape.iter().cloned()).collect()
}

/// Combines shapes (bottom first, as stacked). Returns the resulting paths in page space.
pub fn run(kind: BoolOp, items: &[Contours]) -> Vec<BezPath> {
    run_with(kind, items, &|c| to_bez(&[c]))
}

/// Combines outlines (page space, bottom first) as `run` does, worked out from them flattened
/// within a tenth of `FIT_TOL` and fitted back as «Contornear trazado» fits its outlines: few
/// cubic Béziers within `FIT_TOL`, corners kept sharp and straight edges kept as lines (no
/// quadratic curves, no runs of short pieces).
pub fn run_fit(kind: BoolOp, items: &[BezPath]) -> Vec<BezPath> {
    let ft = FIT_TOL / 10.0;
    let cs: Vec<Contours> = items.iter().map(|p| flatten_tol(p, ft)).collect();
    run_fit_contours(kind, &cs, ft)
}

/// `run_fit` on outlines already flattened within `ft`.
pub fn run_fit_contours(kind: BoolOp, items: &[Contours], ft: f64) -> Vec<BezPath> {
    run_with(kind, items, &|c| fit_contours(c, ft))
}

/// Outlines (polygons within `ft` of the real ones) as few cubic Béziers; specks dropped.
pub fn fit_contours(c: Contours, ft: f64) -> BezPath {
    let min = ft * ft;
    let polys: Vec<Vec<[f64; 2]>> = c.into_iter().filter(|p| p.len() >= 3 && poly_area(p).abs() > min).map(drop_collinear).collect();
    crate::curvefit::fit_polygons(&polys, FIT_TOL.max(ft * 10.0), ft)
}

/// `run` as the overlay gives it, each outline as its polygon (nothing smoothed): what the
/// checks measure the fitted results against.
pub fn run_polygons(kind: BoolOp, items: &[Contours]) -> Vec<BezPath> {
    run_with(kind, items, &|c| {
        let mut b = BezPath::new();
        for p in c.iter().filter(|p| p.len() >= 3) {
            b.move_to((p[0][0], p[0][1]));
            for q in &p[1..] {
                b.line_to((q[0], q[1]));
            }
            b.close_path();
        }
        b
    })
}

/// Whether two outlines share some area.
pub fn overlaps(a: &Contours, b: &Contours) -> bool {
    op(a, b, OverlayRule::Intersect).iter().flatten().map(|c| poly_area(c)).sum::<f64>().abs() > 1e-6
}

fn run_with(kind: BoolOp, items: &[Contours], out: &dyn Fn(Contours) -> BezPath) -> Vec<BezPath> {
    if items.len() < 2 {
        return vec![];
    }
    match kind {
        BoolOp::Add | BoolOp::Intersect | BoolOp::Xor => {
            let rule = match kind {
                BoolOp::Add => OverlayRule::Union,
                BoolOp::Intersect => OverlayRule::Intersect,
                _ => OverlayRule::Xor,
            };
            let mut acc = items[0].clone();
            for it in &items[1..] {
                acc = shapes_to_contours(&op(&acc, it, rule));
            }
            vec![out(acc)]
        }
        BoolOp::Subtract => {
            let mut acc = items[0].clone();
            for it in &items[1..] {
                acc = shapes_to_contours(&op(&acc, it, OverlayRule::Difference));
            }
            vec![out(acc)]
        }
        BoolOp::Divide => {
            let mut regions: Vec<Contours> = vec![items[0].clone()];
            for it in &items[1..] {
                let mut next: Vec<Contours> = vec![];
                let mut rest = it.clone();
                for r in &regions {
                    for piece in op(r, it, OverlayRule::Intersect) {
                        next.push(piece);
                    }
                    for piece in op(r, it, OverlayRule::Difference) {
                        next.push(piece);
                    }
                    rest = shapes_to_contours(&op(&rest, r, OverlayRule::Difference));
                }
                for piece in op(&rest, &vec![], OverlayRule::Subject) {
                    next.push(piece);
                }
                regions = next.into_iter().filter(|c| !c.is_empty()).collect();
            }
            regions.into_iter().map(out).collect()
        }
    }
}
