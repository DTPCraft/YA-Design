//! Graph's «Vista 3D» (asked for on 2026-12-19): a diagram's nodes as solids — each extruded from
//! its own outline with its face slanted in round its edge (a bevel); a pyramid's levels a true
//! pyramid and a funnel's stages a cone; a Venn diagram's sets discs one above another — standing
//! up (their faces to the front) or lying on the floor, with their lines and whatever else the
//! diagram draws on the plane behind or under them, and a light shading every face. Every face is
//! a flat filled shape and they go back to front (Chart's 3D engine, src/chart3d.rs), so the
//! Lienzo, PDF, SVG and print show the same crisp vector pieces; the texts stay flat and readable
//! where their faces fall, and a node is still picked, typed in and moved as in the flat view.

use super::*;
use crate::chart::chart3d::{self as c3, Cam, Face, Item, Lighting, Solid, View3D, V3};

/// A diagram's 3D view: on or not, the camera, the solids' thickness and bevel, the light, and
/// whether the diagram lies on the floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diagram3D {
    pub on: bool,
    /// Degrees round the upright axis (positive: seen from the right) and from above.
    pub yaw: f64,
    pub pitch: f64,
    /// How much larger near things show, %.
    pub perspective: f64,
    /// How thick the nodes are and how wide the slant round their faces (points).
    pub depth: f64,
    pub bevel: f64,
    /// Where the light comes from (degrees round the view: 0 from the right, 90 from above) and
    /// how strongly it shades (%).
    pub light: f64,
    pub light_k: f64,
    /// Lying on the floor (the nodes rise from it) instead of standing (they come forward).
    pub floor: bool,
    /// How the light looks on the solids, as a chart's (Normal, Suave, Brillante, Metálico,
    /// Plástico, Mate), and how dark the shadow they cast on the floor or the plane behind them is
    /// (%; 0: none) — 2026-12-19, alike in Chart and Graph.
    pub lighting: Lighting,
    pub shadow: f64,
}

impl Default for Diagram3D {
    fn default() -> Self {
        Diagram3D { on: false, yaw: 22.0, pitch: 20.0, perspective: 35.0, depth: 16.0, bevel: 2.5, light: 125.0, light_k: 60.0, floor: false, lighting: Lighting::Normal, shadow: 0.0 }
    }
}

/// The views to start from: their names and pop-up help.
pub const PRESETS_3D: [(&str, &str); 4] = [
    ("Isométrica", "Tumbado, desde una esquina y desde arriba,\nsin perspectiva"),
    ("Perspectiva", "De pie, como lo vería una cámara"),
    ("Frontal", "De pie, de frente y un poco desde arriba"),
    ("Sobre la mesa", "Tumbado y visto casi desde arriba"),
];

impl Diagram3D {
    pub fn is_plain(&self) -> bool {
        *self == Diagram3D::default()
    }
    pub(super) fn hash_into(&self, h: &mut impl Hasher) {
        (self.on, self.floor, self.lighting).hash(h);
        for v in [self.yaw, self.pitch, self.perspective, self.depth, self.bevel, self.light, self.light_k, self.shadow] {
            v.to_bits().hash(h);
        }
    }
    /// Preset `i` (its other settings kept).
    pub fn preset(&self, i: usize) -> Diagram3D {
        let (yaw, pitch, perspective, floor) = match i {
            0 => (45.0, 35.26, 0.0, true),
            1 => (22.0, 20.0, 35.0, false),
            2 => (0.0, 12.0, 20.0, false),
            _ => (0.0, 58.0, 25.0, true),
        };
        Diagram3D { yaw, pitch, perspective, floor, ..self.clone() }
    }
    /// Which preset its camera is (None: turned by hand).
    pub fn which(&self) -> Option<usize> {
        (0..PRESETS_3D.len()).find(|i| {
            let p = self.preset(*i);
            (p.yaw - self.yaw).abs() < 0.01 && (p.pitch - self.pitch).abs() < 0.01 && (p.perspective - self.perspective).abs() < 0.01 && p.floor == self.floor
        })
    }
    /// How far the camera turns and tilts: standing, never from behind; lying, never from below;
    /// a pyramid or a funnel all the way round.
    pub fn limits(&self, kind: DiagramKind) -> ((f64, f64), (f64, f64)) {
        if upright(kind) {
            ((-180.0, 180.0), (-10.0, 80.0))
        } else if self.floor {
            ((-180.0, 180.0), (8.0, 89.0))
        } else {
            ((-75.0, 75.0), (-30.0, 80.0))
        }
    }
}

/// The kinds a 3D view makes sense for (not a Gantt's or a timeline's grid, a swimlane's lanes,
/// compartments of entities and classes, a fishbone's bones or a synoptic chart's braces).
pub fn has_3d(k: DiagramKind) -> bool {
    !matches!(k, DiagramKind::Gantt | DiagramKind::Timeline | DiagramKind::Swimlane | DiagramKind::Er | DiagramKind::Uml | DiagramKind::Ishikawa | DiagramKind::Synoptic)
}

/// Kinds whose nodes are solids standing on the floor whatever the view: a pyramid, a funnel.
pub fn upright(k: DiagramKind) -> bool {
    matches!(k, DiagramKind::Pyramid | DiagramKind::Funnel)
}

/// A path's outline as points (its largest piece), without the closing repeat.
fn ring_of(path: &BezPath) -> Vec<Point> {
    let mut subs: Vec<Vec<Point>> = vec![];
    kurbo::flatten(path.elements().iter().cloned(), 0.4, |el| match el {
        kurbo::PathEl::MoveTo(q) => subs.push(vec![q]),
        kurbo::PathEl::LineTo(q) => match subs.last_mut() {
            Some(s) => s.push(q),
            None => subs.push(vec![q]),
        },
        _ => {}
    });
    let mut p = subs.into_iter().max_by(|a, b| area(a).abs().total_cmp(&area(b).abs())).unwrap_or_default();
    p.dedup_by(|a, b| a.distance(*b) < 1e-6);
    while p.len() > 2 && p.first().zip(p.last()).is_some_and(|(a, b)| a.distance(*b) < 1e-6) {
        p.pop();
    }
    p
}

/// A path as polylines (each of its pieces).
fn polylines(path: &BezPath) -> Vec<Vec<Point>> {
    let mut subs: Vec<Vec<Point>> = vec![];
    kurbo::flatten(path.elements().iter().cloned(), 0.3, |el| match el {
        kurbo::PathEl::MoveTo(q) => subs.push(vec![q]),
        kurbo::PathEl::LineTo(q) => match subs.last_mut() {
            Some(s) => s.push(q),
            None => subs.push(vec![q]),
        },
        kurbo::PathEl::ClosePath => {
            if let Some(s) = subs.last_mut() {
                if let Some(f) = s.first().copied() {
                    s.push(f);
                }
            }
        }
        _ => {}
    });
    subs.retain(|s| s.len() > 1);
    subs
}

/// Twice a polygon's area, signed by the way it goes round.
fn area(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].x * p[(i + 1) % n].y - p[(i + 1) % n].x * p[i].y).sum()
}

fn convex(p: &[Point]) -> bool {
    let n = p.len();
    let mut sign = 0.0;
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let cr = (b - a).cross(c - b);
        if cr.abs() > 1e-7 {
            if sign == 0.0 {
                sign = cr.signum();
            } else if cr.signum() != sign {
                return false;
            }
        }
    }
    true
}

fn centroid3(p: &[V3]) -> V3 {
    let n = p.len().max(1) as f64;
    p.iter().fold(V3::default(), |s, q| s + *q) * (1.0 / n)
}

/// A thing of the scene from its faces, with its box.
fn item(faces: Vec<Face>, convex: bool) -> Item {
    let (mut lo, mut hi) = (V3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY), V3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in faces.iter().flat_map(|f| f.pts.iter()) {
        lo = V3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = V3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    if !lo.x.is_finite() {
        (lo, hi) = (V3::default(), V3::default());
    }
    Item { faces, convex, lo, hi, ..Default::default() }
}

fn face(pts: Vec<V3>, n: V3, color: Rgba) -> Face {
    Face { pts, n: n.norm(), color, gloss: 0.0, last: false, lit: true }
}

/// Where the flat diagram goes in space: standing, its plane faces the front (`t` is how far a
/// point stands out from the plane behind, the nodes' faces at `depth`); lying, its plane is the
/// floor (`t` is the height).
#[derive(Clone, Copy)]
struct Place {
    floor: bool,
    depth: f64,
}

impl Place {
    fn at(&self, p: Point, t: f64) -> V3 {
        if self.floor {
            V3::new(p.x, t, -p.y)
        } else {
            V3::new(p.x, -p.y, self.depth - t)
        }
    }
    /// A direction in the diagram's plane, in space.
    fn dir(&self, v: Vec2) -> V3 {
        if self.floor {
            V3::new(v.x, 0.0, -v.y)
        } else {
            V3::new(v.x, -v.y, 0.0)
        }
    }
    /// Out of the plane, towards the nodes' faces.
    fn up(&self) -> V3 {
        if self.floor {
            V3::new(0.0, 1.0, 0.0)
        } else {
            V3::new(0.0, 0.0, -1.0)
        }
    }
}

/// A node's solid: its outline `poly` from `t0` to `t1` out of the plane, its face slanted in by
/// `bevel` round its edge.
fn prism(poly: &[Point], pl: Place, t0: f64, t1: f64, bevel: f64, color: Rgba) -> Item {
    let n = poly.len();
    let bb = poly.iter().skip(1).fold(Rect::from_points(poly[0], poly[0]), |r, p| r.union_pt(*p));
    let mid = bb.center();
    let b = bevel.min((t1 - t0) * 0.45).min(bb.width().min(bb.height()) * 0.25).max(0.0);
    let bevelled = b > 0.05;
    let inset: Vec<Point> = if bevelled {
        let (kx, ky) = ((bb.width() - 2.0 * b) / bb.width().max(1e-9), (bb.height() - 2.0 * b) / bb.height().max(1e-9));
        poly.iter().map(|p| Point::new(mid.x + (p.x - mid.x) * kx, mid.y + (p.y - mid.y) * ky)).collect()
    } else {
        poly.to_vec()
    };
    let ts = if bevelled { t1 - b } else { t1 };
    let up = pl.up();
    let turn = area(poly).signum();
    let mut faces = vec![face(inset.iter().map(|p| pl.at(*p, t1)).collect(), up, color), face(poly.iter().rev().map(|p| pl.at(*p, t0)).collect(), -up, color)];
    for k in 0..n {
        let j = (k + 1) % n;
        let e = poly[j] - poly[k];
        if e.hypot() < 1e-9 {
            continue;
        }
        let out = pl.dir(Vec2::new(e.y, -e.x) * turn).norm();
        faces.push(face(vec![pl.at(poly[k], t0), pl.at(poly[j], t0), pl.at(poly[j], ts), pl.at(poly[k], ts)], out, color));
        if bevelled {
            faces.push(face(vec![pl.at(poly[k], ts), pl.at(poly[j], ts), pl.at(inset[j], t1), pl.at(inset[k], t1)], (out + up).norm(), color));
        }
    }
    item(faces, convex(poly))
}

/// A pyramid's level or a funnel's stage from its outline: its top and bottom (diagram units)
/// and its widths there.
fn level_of(poly: &[Point]) -> Option<(f64, f64, f64, f64, f64)> {
    let bb = poly.iter().skip(1).fold(Rect::from_points(*poly.first()?, *poly.first()?), |r, p| r.union_pt(*p));
    let width_at = |y: f64| {
        let xs: Vec<f64> = poly.iter().filter(|p| (p.y - y).abs() < 0.5).map(|p| p.x).collect();
        xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - xs.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let (wt, wb) = (width_at(bb.y0).max(0.0), width_at(bb.y1).max(0.0));
    Some((bb.center().x, bb.y0, bb.y1, if wt.is_finite() { wt } else { 0.0 }, if wb.is_finite() { wb } else { 0.0 }))
}

fn polygon(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (i, q) in pts.iter().enumerate() {
        if i == 0 {
            p.move_to(*q);
        } else {
            p.line_to(*q);
        }
    }
    p.close_path();
    p
}

fn average(cols: &[Rgba]) -> Rgba {
    let n = cols.len().max(1) as f32;
    let s = cols.iter().fold((0.0, 0.0, 0.0), |s, c| (s.0 + c.r, s.1 + c.g, s.2 + c.b));
    Rgba { r: s.0 / n, g: s.1 / n, b: s.2 / n, a: 1.0 }
}

/// A line's dashes as a stroke draws them (points), dots as short dashes.
fn dashes_of(e: &LEdge) -> Vec<f64> {
    let w = e.width.max(0.3);
    if !e.pattern.is_empty() {
        e.pattern.iter().map(|v| (v * w).max(w * 0.8)).collect()
    } else if e.dashed {
        vec![w * 4.0, w * 3.0]
    } else if e.dotted {
        vec![w * 1.0, w * 1.8]
    } else {
        vec![]
    }
}

/// The diagram laid out flat, seen in 3D.
pub(super) fn view(d: &Diagram, mut l: Laid) -> Laid {
    let v = &d.view3d;
    let standing_solids = upright(d.kind);
    let pl = Place { floor: v.floor && !standing_solids, depth: v.depth.clamp(1.0, 400.0) };
    let depth = pl.depth;
    let ((y0, y1), (p0, p1)) = v.limits(d.kind);
    let cam_v = View3D { on: true, yaw: v.yaw.clamp(y0, y1), pitch: v.pitch.clamp(p0, p1), perspective: v.perspective.clamp(0.0, 100.0), oblique: false, light: v.light, light_k: v.light_k.clamp(0.0, 100.0), lighting: v.lighting, ..View3D::default() };
    // The plane behind or under the nodes (a pyramid's or a funnel's: through their middle).
    let base = |p: Point| if standing_solids { V3::new(p.x, -p.y, 0.0) } else { pl.at(p, 0.0) };
    let mut items: Vec<Item> = vec![];
    let mut owner: Vec<u32> = vec![];
    // The plane each node's text is painted on (how far out), or, a pyramid's and a funnel's,
    // where it stands flat; the top of everything (a Venn's items float over all its sets).
    let mut planes: HashMap<u32, f64> = HashMap::new();
    let mut anchors: HashMap<u32, V3> = HashMap::new();
    let mut accents: Vec<(BezPath, Rgba, f64)> = vec![];
    let sets: Vec<u32> = if d.kind == DiagramKind::Venn { l.nodes.iter().filter(|n| n.depth == 1 && n.path.is_some()).map(|n| n.id).collect() } else { vec![] };
    let venn_top = sets.len() as f64 * depth * 0.7 + depth * 0.35;
    for n in &l.nodes {
        let colour = n.paint.as_ref().and_then(|p| p.main_color()).unwrap_or(n.fill);
        let tr = n.text_rect.unwrap_or(n.rect);
        let open = n.path.is_none() && n.shape.open();
        if open || colour.a < 0.01 {
            // No solid: its text on the plane (a Venn's items above all the sets), an underlined
            // idea's line under it there.
            if standing_solids {
                anchors.insert(n.id, base(tr.center()));
            } else {
                planes.insert(n.id, if d.kind == DiagramKind::Venn && n.depth >= 2 { venn_top } else { 0.0 });
            }
            if n.shape == NodeShape::Underline && n.path.is_none() {
                accents.push((node_outline(n), n.accent, n.accent_w));
            }
            continue;
        }
        let mut poly = ring_of(&node_outline(n));
        if n.rotate.abs() > 0.01 {
            let turn = kurbo::Affine::rotate_about(n.rotate.to_radians(), n.rect.center());
            for p in &mut poly {
                *p = turn * *p;
            }
        }
        if poly.len() < 3 {
            continue;
        }
        if standing_solids {
            // A level of a pyramid (a frustum of a square pyramid) or a funnel's stage (of a cone),
            // standing on the floor with its axis up.
            let Some((cx, top, bottom, wt, wb)) = level_of(&poly) else { continue };
            let shape = if d.kind == DiagramKind::Pyramid { Solid::Pyramid } else { Solid::Cylinder };
            let it = c3::solid(V3::new(cx, -bottom, 0.0), V3::new(0.0, 1.0, 0.0), bottom - top, V3::new(1.0, 0.0, 0.0), V3::new(0.0, 0.0, 1.0), (wb / 2.0, wb / 2.0), (wt / 2.0, wt / 2.0), shape, colour);
            items.push(it);
            owner.push(n.id);
            // Its text where it was (in the level, or outside beside it).
            let inside = n.rect.contains(tr.center());
            anchors.insert(n.id, if inside { V3::new(tr.center().x, -tr.center().y, -(wt + wb) / 4.0 * 0.9) } else { base(tr.center()) });
            continue;
        }
        // A Venn diagram's sets: discs one above another.
        let (t0, t1) = match sets.iter().position(|s| *s == n.id) {
            Some(i) => (i as f64 * depth * 0.7, i as f64 * depth * 0.7 + depth * 0.35),
            None => (0.0, depth),
        };
        items.push(prism(&poly, pl, t0, t1, v.bevel.clamp(0.0, 40.0), colour));
        owner.push(n.id);
        // Its text on its face (a set's name outside it, at its height).
        planes.insert(n.id, t1);
    }
    // Lines and what else the diagram draws, on the plane behind or under the nodes.
    let flat_edges: Vec<Vec<Vec<V3>>> = l.edges.iter().map(|e| polylines(&edge_body(e)).into_iter().map(|s| s.into_iter().map(base).collect()).collect()).collect();
    let flat_heads: Vec<Vec<Vec<V3>>> = l.edges.iter().map(|e| edge_heads(e).iter().flat_map(polylines).map(|s| s.into_iter().map(base).collect()).collect()).collect();
    let flat_decor: Vec<Vec<Vec<V3>>> = l.decor.iter().map(|dc| polylines(&dc.path).into_iter().map(|s| s.into_iter().map(base).collect()).collect()).collect();
    // The camera, at the same scale as the flat diagram, round where it was.
    let mut pts: Vec<V3> = items.iter().flat_map(|it| [it.lo, it.hi, V3::new(it.lo.x, it.hi.y, it.lo.z), V3::new(it.hi.x, it.lo.y, it.hi.z), V3::new(it.lo.x, it.lo.y, it.hi.z), V3::new(it.hi.x, it.hi.y, it.lo.z), V3::new(it.lo.x, it.hi.y, it.hi.z), V3::new(it.hi.x, it.lo.y, it.lo.z)]).collect();
    pts.extend(flat_edges.iter().chain(flat_decor.iter()).flatten().flatten().copied());
    pts.extend(anchors.values().copied());
    for n in &l.nodes {
        if let Some(t) = planes.get(&n.id) {
            let tr = n.text_rect.unwrap_or(n.rect);
            pts.extend([Point::new(tr.x0, tr.y0), Point::new(tr.x1, tr.y0), Point::new(tr.x1, tr.y1), Point::new(tr.x0, tr.y1)].map(|p| pl.at(p, *t)));
        }
    }
    if pts.is_empty() {
        return l;
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = V3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = V3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    let centre = (lo + hi) * 0.5;
    let main = if standing_solids { V3::new(0.0, 0.0, -1.0) } else { pl.up() };
    let mut cam = Cam::new(&cam_v, centre, ((hi - lo).len() / 2.0).max(1.0), main);
    cam.fit(&pts, Rect::new(0.0, 0.0, 1000.0, 1000.0));
    let yaw = cam_v.yaw.to_radians();
    let s = (cam.pt(centre + V3::new(yaw.cos(), 0.0, yaw.sin())) - cam.pt(centre)).hypot().max(1e-9);
    let shown: Vec<Point> = pts.iter().map(|p| cam.pt(*p)).collect();
    let pb = shown.iter().skip(1).fold(Rect::from_points(shown[0], shown[0]), |r, p| r.union_pt(*p));
    cam.fit(&pts, Rect::from_center_size(l.bounds.center(), (pb.width() / s, pb.height() / s)));
    let flat = |s: &[V3]| -> Vec<Point> { s.iter().map(|p| cam.pt(*p)).collect() };
    let open_path = |s: &[Point]| {
        let mut p = BezPath::new();
        for (i, q) in s.iter().enumerate() {
            if i == 0 {
                p.move_to(*q);
            } else {
                p.line_to(*q);
            }
        }
        p
    };
    // On the plane: what the diagram draws besides, then the lines and their arrowheads.
    let mut decor: Vec<Decor> = vec![];
    for (dc, subs) in l.decor.iter().zip(&flat_decor) {
        let mut path = BezPath::new();
        for s in subs {
            path.extend(if dc.fill.is_some() { polygon(&flat(s)) } else { open_path(&flat(s)) });
        }
        decor.push(Decor { path, ..dc.clone() });
    }
    for (i, e) in l.edges.iter().enumerate() {
        let mut path = BezPath::new();
        for s in &flat_edges[i] {
            path.extend(open_path(&flat(s)));
        }
        decor.push(Decor { path: path.clone(), fill: None, stroke: Some((e.color, e.width)), dash: dashes_of(e), node: None });
        for h in &flat_heads[i] {
            decor.push(Decor::fill(polygon(&flat(h)), e.color));
        }
    }
    // An underlined idea's line, under its text on the plane.
    for (path, c, w) in &accents {
        let mut p = BezPath::new();
        for s in polylines(path) {
            p.extend(open_path(&s.into_iter().map(|q| cam.pt(pl.at(q, 0.0))).collect::<Vec<_>>()));
        }
        decor.push(Decor { path: p, fill: None, stroke: Some((*c, *w)), dash: vec![], node: None });
    }
    // The shadows the solids cast away from the light, as a chart's do on its floor: on the floor
    // a pyramid or a funnel stands on, or on the plane under or behind the nodes.
    if v.shadow > 0.5 {
        let (at, up) = if standing_solids {
            (V3::new(0.0, items.iter().map(|it| it.lo.y).fold(f64::INFINITY, f64::min).min(0.0), 0.0), V3::new(0.0, 1.0, 0.0))
        } else {
            (pl.at(Point::ZERO, 0.0), pl.up())
        };
        for (path, colour) in c3::shadows_on(&cam, &items, v.shadow.clamp(0.0, 100.0) / 100.0, at, up) {
            decor.push(Decor::fill(path, colour));
        }
    }
    // The solids, back to front: each one's faces turned to the eye, shaded, over their outline in
    // their mean colour (no hairline between them); its face's edge in its outline's colour.
    let mut hulls: HashMap<u32, Rect> = HashMap::new();
    for i in c3::order(&items, &cam) {
        let it = &items[i];
        let id = owner[i];
        let mut vis: Vec<(f64, Vec<Point>, Rgba, bool)> = vec![];
        for f in &it.faces {
            if f.pts.len() < 3 {
                continue;
            }
            let c = centroid3(&f.pts);
            if !cam.faces(c, f.n) {
                continue;
            }
            let col = if f.lit { cam.shade(f.color, f.n, f.gloss) } else { f.color };
            let top = (f.n.dot(if standing_solids { V3::new(0.0, 1.0, 0.0) } else { pl.up() }) - 1.0).abs() < 1e-6;
            vis.push((cam.depth(c), flat(&f.pts), col, top));
        }
        if !it.convex {
            vis.sort_by(|a, b| b.0.total_cmp(&a.0));
        }
        let all: Vec<Point> = vis.iter().flat_map(|v| v.1.iter().copied()).collect();
        let outline = c3::hull(&all);
        if it.convex && vis.len() > 1 && outline.len() >= 3 && vis.iter().all(|v| v.2.a >= 0.999) {
            let cols: Vec<Rgba> = vis.iter().map(|v| v.2).collect();
            decor.push(Decor { path: polygon(&outline), fill: Some(average(&cols)), stroke: None, dash: vec![], node: Some(id) });
        }
        let edge = l.node(id).map(|n| n.outline.as_ref().and_then(|s| s.paint.main_color()).unwrap_or(n.stroke)).filter(|c| c.a > 0.01);
        for (_, pts, col, top) in &vis {
            let path = polygon(pts);
            let seam = (!it.convex && col.a >= 0.999).then_some((*col, 0.4));
            decor.push(Decor { path: path.clone(), fill: Some(*col), stroke: seam, dash: vec![], node: Some(id) });
            if let (true, Some(c)) = (*top, edge) {
                decor.push(Decor { path, fill: None, stroke: Some((c, 0.8)), dash: vec![], node: Some(id) });
            }
        }
        if let Some(r) = all.iter().skip(1).fold(all.first().map(|p| Rect::from_points(*p, *p)), |r, p| r.map(|r| r.union_pt(*p))) {
            hulls.entry(id).and_modify(|h| *h = h.union(r)).or_insert(r);
        }
    }
    // The nodes: their flat shapes no longer drawn (their solids are), their boxes (to pick them)
    // their pictures', their texts painted on their faces — or on the plane where they lie (a
    // pyramid's and a funnel's flat where their levels fall).
    for n in &mut l.nodes {
        let tr = n.text_rect.unwrap_or(n.rect);
        let was = text_affine(n);
        let turn = if n.rotate.abs() > 0.01 { kurbo::Affine::rotate_about(n.rotate.to_radians(), n.rect.center()) } else { kurbo::Affine::IDENTITY };
        let solid_box = hulls.get(&n.id).copied();
        if let Some(a) = anchors.get(&n.id) {
            let off = cam.pt(*a) - tr.center();
            match solid_box {
                Some(h) => {
                    n.text_rect = Some(tr + off);
                    n.rect = h;
                }
                None => {
                    n.rect = n.rect + off;
                    n.text_rect = n.text_rect.map(|t| t + off);
                }
            }
        } else if let Some(t) = planes.get(&n.id).copied() {
            // The plane's own map round the text's middle (near enough with perspective).
            let c0 = tr.center();
            let (hw, hh) = ((tr.width() / 2.0).max(1.0), (tr.height() / 2.0).max(1.0));
            let p = |q: Point| cam.pt(pl.at(q, t));
            let c = p(c0);
            let ex = (p(c0 + Vec2::new(hw, 0.0)) - p(c0 - Vec2::new(hw, 0.0))) / (2.0 * hw);
            let ey = (p(c0 + Vec2::new(0.0, hh)) - p(c0 - Vec2::new(0.0, hh))) / (2.0 * hh);
            let face = kurbo::Affine::new([ex.x, ex.y, ey.x, ey.y, c.x - ex.x * c0.x - ey.x * c0.y, c.y - ex.y * c0.x - ey.y * c0.y]);
            let r = n.rect;
            let corners: Vec<Point> = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].iter().map(|q| p(turn * *q)).collect();
            n.rect = solid_box.unwrap_or_else(|| corners.iter().skip(1).fold(Rect::from_points(corners[0], corners[0]), |b, q| b.union_pt(*q)));
            n.text_rect = Some(tr);
            n.shape = NodeShape::Plain;
            // Drawn where it was in the flat diagram (turned with its node), then onto its face.
            let now = text_affine(n);
            n.text_xf = Some(face * turn * was * now.inverse());
        } else {
            continue;
        }
        if solid_box.is_some() || planes.contains_key(&n.id) {
            n.shape = NodeShape::Plain;
            n.path = None;
            n.paint = None;
            n.outline = None;
            n.band = None;
            n.rotate = 0.0;
        }
    }
    // The lines: drawn on the plane above; here only their place (to pick them) and their labels.
    for (i, e) in l.edges.iter_mut().enumerate() {
        let mut path = BezPath::new();
        for s in &flat_edges[i] {
            path.extend(open_path(&flat(s)));
        }
        e.label_at = cam.pt(base(e.label_at));
        e.path = path;
        e.color = Rgba { a: 0.0, ..e.color };
        e.arrow = None;
        e.tail = None;
        e.mid = None;
    }
    for lb in &mut l.labels {
        lb.at = cam.pt(base(lb.at));
    }
    l.decor = decor;
    l.bars.clear();
    l.bounds = laid_bounds(&l.decor, &l.labels, &l.nodes, &l.edges);
    l
}
