//! Chart's 3D view («Vista 3D»): the chart's own data drawn as solids seen by a camera. Columns
//! and bars are prisms, cylinders, cones or pyramids (side by side, stacked, or each series in a
//! row of its own in depth), lines are ribbons, areas slabs, pie and donut slices thick wedges
//! (pulled out as in the flat chart), points and bubbles balls, funnel stages, boxes, candles and
//! tiles blocks, a radial chart's series plates over its web; floor and back walls carry the
//! gridlines. The camera turns round the chart («Giro»), looks down on it («Inclinación»),
//! shows near things larger («Perspectiva») or keeps the front flat («Ejes en ángulo recto»);
//! a light shades every face.
//!
//! Every face is a flat filled shape, and the faces go back to front (each solid's own faces
//! facing away left out, solids ordered by the planes that part them), so the Lienzo, PDF, SVG
//! and print all show it as crisp vector pieces. Texts stay flat and readable at the places
//! their 3D anchors fall; picking a series or a value keeps working (each solid's outline is its
//! mark).

use super::*;

// ---------------------------------------------------------------------------------------------
// Settings

/// What stands for a bar (or a funnel stage) in 3D.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Solid {
    #[default]
    Box,
    Cylinder,
    Cone,
    Pyramid,
}
named!(Solid { Box => "Prismas", Cylinder => "Cilindros", Cone => "Conos", Pyramid => "Pirámides" });

/// A chart's 3D view: whether it's on, the camera, the light, the solids and the room round
/// them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View3D {
    pub on: bool,
    /// Degrees round the upright axis (positive: the camera to the right, the depth going right)
    /// and from above.
    pub yaw: f64,
    pub pitch: f64,
    /// How much larger near things show (0: not at all, 100: a wide lens), %.
    pub perspective: f64,
    /// The front kept flat and the depth drawn slanting («Ejes en ángulo recto»).
    pub oblique: bool,
    /// How deep bars are (% of their width); pies, rings, plates and tiles: how thick.
    pub depth: f64,
    pub solid: Solid,
    /// Where the light comes from (degrees round the view: 0 from the right, 90 from above) and
    /// how strongly it shades (%).
    pub light: f64,
    pub light_k: f64,
    pub floor: bool,
    pub walls: bool,
    /// Each series in its own row, one behind another, and the room between rows (% of a row).
    pub rows: bool,
    pub gap: f64,
    /// How the light looks on the solids (2026-12-16): soft, bright, metallic, plastic, matte.
    #[serde(default)]
    pub lighting: Lighting,
    /// Bevelled edges on bars, stages and tiles (% of how far they can go; 0: square), and how
    /// dark the shadow the solids cast on the floor is (%; 0: none).
    #[serde(default)]
    pub bevel: f64,
    #[serde(default)]
    pub shadow: f64,
}

impl Default for View3D {
    fn default() -> Self {
        View3D { on: false, yaw: 22.0, pitch: 18.0, perspective: 45.0, oblique: false, depth: 100.0, solid: Solid::Box, light: 125.0, light_k: 60.0, floor: true, walls: true, rows: false, gap: 60.0, lighting: Lighting::Normal, bevel: 0.0, shadow: 0.0 }
    }
}

/// How the light looks on a chart's solids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lighting {
    #[default]
    Normal,
    Soft,
    Bright,
    Metal,
    Plastic,
    Matte,
}
named!(Lighting { Normal => "Normal", Soft => "Suave", Bright => "Brillante", Metal => "Metálico", Plastic => "Plástico", Matte => "Mate" });

impl Lighting {
    pub fn tip(self) -> &'static str {
        match self {
            Lighting::Normal => "Luz lateral con brillo en lo redondo",
            Lighting::Soft => "Contrastes suaves, sin brillos fuertes",
            Lighting::Bright => "Más claro, con brillo en todas las caras",
            Lighting::Metal => "Mucho contraste y reflejos, como metal pulido",
            Lighting::Plastic => "Reflejos pequeños e intensos, como plástico",
            Lighting::Matte => "Sin ningún brillo, como papel",
        }
    }
    /// How strongly faces turned from the light darken, the light added everywhere, how strong
    /// and how tight the shine is, the shine flat faces get, and how much colour stays (metal
    /// greys).
    pub fn params(self) -> (f64, f64, f64, f64, f64, f64) {
        match self {
            Lighting::Normal => (1.0, 0.0, 1.0, 30.0, 0.0, 1.0),
            Lighting::Soft => (0.5, 0.05, 0.35, 10.0, 0.0, 1.0),
            Lighting::Bright => (0.85, 0.1, 1.2, 16.0, 0.3, 1.0),
            Lighting::Metal => (1.55, -0.04, 1.6, 8.0, 0.55, 0.72),
            Lighting::Plastic => (1.0, 0.03, 1.5, 60.0, 0.45, 1.0),
            Lighting::Matte => (0.8, 0.0, 0.0, 30.0, 0.0, 1.0),
        }
    }
}

/// The views to start from: their names and pop-up help.
pub struct Preset {
    pub name: &'static str,
    pub tip: &'static str,
}

pub const PRESETS: [Preset; 4] = [
    Preset { name: "Isométrica", tip: "Sin perspectiva: lo lejano no se hace más pequeño" },
    Preset { name: "Perspectiva", tip: "Como la vería una cámara: lo lejano, más pequeño" },
    Preset { name: "Oblicua", tip: "El frente sin girar y el fondo en diagonal" },
    Preset { name: "Frontal", tip: "De frente y un poco desde arriba" },
];

/// Kinds drawn in 3D (all of them).
pub fn has_3d(_k: ChartKind) -> bool {
    true
}

/// Kinds that lie on the floor (seen from above): pie, donut, radial and tiles.
pub fn lying(k: ChartKind) -> bool {
    matches!(k, ChartKind::Pie | ChartKind::Donut | ChartKind::Radar | ChartKind::Treemap | ChartKind::Sunburst | ChartKind::Gauge)
}

/// Kinds whose bars (or stages) can be prisms, cylinders, cones or pyramids.
pub fn has_solids(k: ChartKind) -> bool {
    matches!(k, ChartKind::Column | ChartKind::Bar | ChartKind::Combo | ChartKind::Waterfall | ChartKind::Histogram | ChartKind::Funnel)
}

/// Kinds with a floor and walls.
pub fn has_room(k: ChartKind) -> bool {
    k.cartesian()
}

/// Kinds whose series can stand in rows one behind another.
pub fn has_rows(k: ChartKind) -> bool {
    matches!(k, ChartKind::Column | ChartKind::Bar | ChartKind::Combo | ChartKind::Scatter | ChartKind::Bubble)
}

impl View3D {
    /// Preset `i` for a chart of kind `k`, its other settings kept.
    pub fn preset(&self, i: usize, k: ChartKind) -> View3D {
        // Lying on the floor (seen more from above), a funnel standing alone (seen more from
        // the side, straight on), or a chart on axes (turned to show its depth; a wide chart
        // seen from its corner would be a thin strip).
        let (yaw, pitch, perspective, oblique) = if lying(k) {
            match i {
                0 => (0.0, 35.26, 0.0, false),
                1 => (0.0, 48.0, 45.0, false),
                2 => (0.0, 40.0, 0.0, true),
                _ => (0.0, 26.0, 25.0, false),
            }
        } else if k == ChartKind::Funnel {
            match i {
                0 => (25.0, 14.0, 0.0, false),
                1 => (0.0, 14.0, 45.0, false),
                2 => (30.0, 20.0, 0.0, true),
                _ => (0.0, 8.0, 25.0, false),
            }
        } else {
            match i {
                0 => (25.0, 20.0, 0.0, false),
                1 => (22.0, 18.0, 45.0, false),
                2 => (30.0, 30.0, 0.0, true),
                _ => (0.0, 10.0, 25.0, false),
            }
        };
        View3D { yaw, pitch, perspective, oblique, ..self.clone() }
    }
    /// Which preset its camera is (None: turned by hand).
    pub fn which(&self, k: ChartKind) -> Option<usize> {
        (0..PRESETS.len()).find(|i| {
            let p = self.preset(*i, k);
            (p.yaw - self.yaw).abs() < 0.01 && (p.pitch - self.pitch).abs() < 0.01 && (p.perspective - self.perspective).abs() < 0.01 && p.oblique == self.oblique
        })
    }
    /// The view of a chart changed from kind `from` to `to`: a preset camera becomes the same
    /// preset for the new kind (a pie wants to be seen more from above than columns).
    pub fn kind_changed(&mut self, from: ChartKind, to: ChartKind) {
        if let Some(i) = self.which(from) {
            *self = self.preset(i, to);
        }
    }
    /// Turned on: the first time, «Perspectiva» for its kind.
    pub fn turned_on(&self, k: ChartKind) -> View3D {
        let d = View3D::default();
        let untouched = (self.yaw - d.yaw).abs() < 1e-9 && (self.pitch - d.pitch).abs() < 1e-9 && (self.perspective - d.perspective).abs() < 1e-9 && self.oblique == d.oblique;
        let mut v = if untouched { self.preset(1, k) } else { self.clone() };
        v.on = true;
        v
    }
}

// ---------------------------------------------------------------------------------------------
// Points in space

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl V3 {
    pub const fn new(x: f64, y: f64, z: f64) -> V3 {
        V3 { x, y, z }
    }
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        V3::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-12 {
            self * (1.0 / l)
        } else {
            V3::new(0.0, 1.0, 0.0)
        }
    }
    fn get(self, k: usize) -> f64 {
        match k {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
    fn min(self, o: V3) -> V3 {
        V3::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    fn max(self, o: V3) -> V3 {
        V3::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

impl std::ops::Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl std::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl std::ops::Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        V3::new(self.x * k, self.y * k, self.z * k)
    }
}

impl std::ops::Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        V3::new(-self.x, -self.y, -self.z)
    }
}

fn centroid(p: &[V3]) -> V3 {
    let n = p.len().max(1) as f64;
    p.iter().fold(V3::default(), |s, q| s + *q) * (1.0 / n)
}

const X: V3 = V3::new(1.0, 0.0, 0.0);
const Y: V3 = V3::new(0.0, 1.0, 0.0);
const Z: V3 = V3::new(0.0, 0.0, 1.0);

// ---------------------------------------------------------------------------------------------
// The camera and the light

/// A camera looking at the scene's centre, and where its picture goes on the chart.
pub struct Cam {
    yaw: f64,
    pitch: f64,
    /// Ejes en ángulo recto: how far a step in depth moves across and up.
    oblique: Option<(f64, f64)>,
    center: V3,
    /// The eye's distance from the centre (None: seen from infinitely far, no perspective).
    dist: Option<f64>,
    /// Towards the eye.
    view: V3,
    /// Towards the light, and how strongly it shades (0..1).
    light: V3,
    k: f64,
    /// Where the light falls on the screen (x right, y down).
    light2d: Vec2,
    /// How lit the chart's main face is: that face shows its colour as it is.
    main_lit: f64,
    /// The light's look (`Lighting::params`).
    look: (f64, f64, f64, f64, f64, f64),
    s: f64,
    tx: f64,
    ty: f64,
}

/// A direction given in the camera's terms (right, up, away) in the scene's.
fn cam_to_world(yaw: f64, pitch: f64, (x, y, d): (f64, f64, f64)) -> V3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let wy = y * cp - d * sp;
    let z1 = y * sp + d * cp;
    V3::new(x * cy - z1 * sy, wy, x * sy + z1 * cy)
}

impl Cam {
    /// The camera of `v` round `center` (the scene `radius` across), the chart's main face
    /// facing `main`.
    pub fn new(v: &View3D, center: V3, radius: f64, main: V3) -> Cam {
        let yaw = v.yaw.clamp(-180.0, 180.0).to_radians();
        let pitch = v.pitch.clamp(-85.0, 89.0).to_radians();
        let oblique = v.oblique.then(|| (yaw.sin(), pitch.sin()));
        let view = match oblique {
            Some((a, b)) => V3::new(a, b, -1.0).norm(),
            None => V3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()),
        };
        // Perspective: the nearest point of the scene shows up to 2.5 times larger than the
        // farthest.
        let p = v.perspective.clamp(0.0, 100.0) / 100.0;
        let dist = (p > 0.004).then(|| {
            let q = 1.0 + 1.5 * p;
            radius.max(1e-6) * (q + 1.0) / (q - 1.0)
        });
        let az = v.light.to_radians();
        let el = 40f64.to_radians();
        let light = cam_to_world(yaw, pitch, (az.cos() * el.cos(), az.sin() * el.cos(), -el.sin())).norm();
        let light2d = Vec2::new(az.cos(), -az.sin());
        let mut cam = Cam { yaw, pitch, oblique, center, dist, view, light, k: (v.light_k / 100.0).clamp(0.0, 1.0), light2d, main_lit: 0.0, look: v.lighting.params(), s: 1.0, tx: 0.0, ty: 0.0 };
        cam.main_lit = cam.lit(main);
        cam
    }
    /// A point in the camera's terms: across, up (unscaled) and how far away.
    fn raw(&self, p: V3) -> (f64, f64, f64) {
        let q = p - self.center;
        let (x, y, d) = match self.oblique {
            Some((a, b)) => (q.x + q.z * a, q.y + q.z * b, -q.dot(self.view)),
            None => {
                let (sy, cy) = self.yaw.sin_cos();
                let (sp, cp) = self.pitch.sin_cos();
                let x1 = q.x * cy + q.z * sy;
                let z1 = -q.x * sy + q.z * cy;
                (x1, q.y * cp + z1 * sp, -q.y * sp + z1 * cp)
            }
        };
        match self.dist {
            Some(l) => {
                let k = l / (l + d).max(l * 0.1);
                (x * k, y * k, d)
            }
            None => (x, y, d),
        }
    }
    /// How far a point is from the eye (larger: farther).
    pub fn depth(&self, p: V3) -> f64 {
        -(p - self.center).dot(self.view)
    }
    fn eye(&self) -> Option<V3> {
        self.dist.map(|l| self.center + self.view * l)
    }
    /// The box the points show in, unscaled.
    fn bbox(&self, pts: &[V3]) -> Rect {
        let mut r: Option<Rect> = None;
        for p in pts {
            let (x, y, _) = self.raw(*p);
            let q = Rect::new(x, y, x, y);
            r = Some(r.map(|a| a.union(q)).unwrap_or(q));
        }
        r.unwrap_or(Rect::new(-1.0, -1.0, 1.0, 1.0))
    }
    /// Scales and moves the picture so that `pts` fill `into` (centred).
    pub fn fit(&mut self, pts: &[V3], into: Rect) {
        let bb = self.bbox(pts);
        let s = (into.width() / bb.width().max(1e-9)).min(into.height() / bb.height().max(1e-9));
        self.s = if s.is_finite() && s > 0.0 { s } else { 1.0 };
        self.tx = into.center().x - bb.center().x * self.s;
        self.ty = into.center().y + bb.center().y * self.s;
    }
    /// Where a point of the scene falls on the chart.
    pub fn pt(&self, p: V3) -> Point {
        let (x, y, _) = self.raw(p);
        Point::new(self.tx + x * self.s, self.ty - y * self.s)
    }
    /// Chart points per unit of the scene at `p`.
    fn scale_at(&self, p: V3) -> f64 {
        match self.dist {
            Some(l) => self.s * l / (l + self.depth(p)).max(l * 0.1),
            None => self.s,
        }
    }
    /// A face at `at` with outward normal `n` faces the eye.
    pub fn faces(&self, at: V3, n: V3) -> bool {
        match self.eye() {
            Some(e) => n.dot(e - at) > 1e-9,
            None => n.dot(self.view) > 1e-9,
        }
    }
    /// Whether the eye is on the low side of the plane where coordinate `k` is `plane` (None:
    /// in it).
    fn eye_low(&self, k: usize, plane: f64) -> Option<bool> {
        match self.eye() {
            Some(e) => {
                let v = e.get(k) - plane;
                (v.abs() > 1e-9).then_some(v < 0.0)
            }
            None => {
                let v = self.view.get(k);
                (v.abs() > 1e-9).then_some(v < 0.0)
            }
        }
    }
    fn lit(&self, n: V3) -> f64 {
        n.norm().dot(self.light).max(0.0)
    }
    /// A face's colour under the light: the main face as it is, faces turned to the light
    /// lighter, the others darker; `gloss` adds a shine (round things).
    pub fn shade(&self, c: Rgba, n: V3, gloss: f64) -> Rgba {
        // As the lighting style asks: contrast, light added, shine (on flat faces too) and how
        // much colour stays.
        let (kk, amb, spec, pow, flat, keep) = self.look;
        let c = if keep < 1.0 {
            let l = 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
            let k = keep as f32;
            Rgba { r: l + (c.r - l) * k, g: l + (c.g - l) * k, b: l + (c.b - l) * k, a: c.a }
        } else {
            c
        };
        let f = 1.0 + self.k * (self.lit(n) - self.main_lit) * 1.15 * kk + amb;
        let mut out = tone(c, f);
        let g = gloss.max(flat);
        if g > 0.0 && spec > 0.0 {
            let h = (self.light + self.view).norm();
            let sp = n.norm().dot(h).max(0.0).powf(pow) * g * self.k * spec;
            out = toward_white(out, sp);
        }
        out
    }
    /// How strong the shine of round things is under this light (0: none).
    fn shine(&self) -> f64 {
        self.look.2
    }
}

/// The shadows `items` cast on the plane through `at` facing `up` (a chart's floor, a diagram's
/// plane), away from the light, as dark as `k` (0..1): each one's outline thrown along the light
/// onto the plane, in a few soft layers, as shapes on the picture.
pub fn shadows_on(cam: &Cam, items: &[Item], k: f64, at: V3, up: V3) -> Vec<(BezPath, Rgba)> {
    let mut out = vec![];
    if k < 0.005 {
        return out;
    }
    let up = up.norm();
    // The light from above the plane (a light along it would throw endless shadows).
    let along = cam.light.dot(up);
    let l = (cam.light + up * (along.max(0.35) - along)).norm();
    let lu = l.dot(up).max(1e-6);
    let flat = l - up * l.dot(up);
    for it in items {
        let pts: Vec<V3> = it.faces.iter().flat_map(|f| f.pts.iter().copied()).chain(it.ball.iter().flat_map(|(c, r, _)| (0..16).map(move |q| {
            let a = TAU * q as f64 / 16.0;
            *c + V3::new(r * a.cos(), r * a.sin(), 0.0)
        }))).collect();
        if pts.is_empty() {
            continue;
        }
        let thrown: Vec<Point> = pts
            .iter()
            .flat_map(|p| {
                let h = (*p - at).dot(up);
                let foot = *p - up * h;
                let t = h.max(0.0) / lu;
                [cam.pt(foot), cam.pt(foot - flat * t)]
            })
            .collect();
        let outline = hull(&thrown);
        if outline.len() < 3 {
            continue;
        }
        let c = outline.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / outline.len() as f64;
        for (grow, a) in [(1.06, 0.05), (1.0, 0.07), (0.94, 0.08)] {
            let pts: Vec<Point> = outline.iter().map(|p| (c + (p.to_vec2() - c) * grow).to_point()).collect();
            out.push((polygon(&pts), with_alpha(Rgba::BLACK, (a * k * 1.6).min(0.5))));
        }
    }
    out
}

/// `c` made darker (`f` < 1) or lighter (towards white, `f` > 1).
pub fn tone(c: Rgba, f: f64) -> Rgba {
    if f >= 1.0 {
        toward_white(c, ((f - 1.0) * 1.3).min(0.8))
    } else {
        let f = f.max(0.12) as f32;
        Rgba { r: c.r * f, g: c.g * f, b: c.b * f, a: c.a }
    }
}

pub fn toward_white(c: Rgba, t: f64) -> Rgba {
    let t = t.clamp(0.0, 1.0) as f32;
    Rgba { r: c.r + (1.0 - c.r) * t, g: c.g + (1.0 - c.g) * t, b: c.b + (1.0 - c.b) * t, a: c.a }
}

// ---------------------------------------------------------------------------------------------
// What a scene is made of

/// A flat face of a solid: its corners (in order round it), its outward normal and colour.
#[derive(Clone, Debug)]
pub struct Face {
    pub pts: Vec<V3>,
    pub n: V3,
    pub color: Rgba,
    pub gloss: f64,
    /// A face with all of its solid behind it: drawn after the solid's other faces.
    pub last: bool,
    /// Shaded by the light (walls and shadows keep their colour).
    pub lit: bool,
}

impl Face {
    fn new(pts: Vec<V3>, n: V3, color: Rgba) -> Face {
        Face { pts, n: n.norm(), color, gloss: 0.0, last: false, lit: true }
    }
    fn last(mut self) -> Face {
        self.last = true;
        self
    }
}

/// A line in space: its points, colour, width and dashes.
#[derive(Clone, Debug)]
pub struct Line3 {
    pub pts: Vec<V3>,
    pub color: Rgba,
    pub width: f64,
    pub dash: Option<(f64, f64)>,
}

/// One thing of the scene, drawn whole before or after the others: a solid's faces, lines under
/// and over them, or a ball; its box in space; whether it's convex (its faces never hide one
/// another); its stacking level (among things whose boxes overlap: lower first) and the value it
/// stands for.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub faces: Vec<Face>,
    pub under: Vec<Line3>,
    pub over: Vec<Line3>,
    pub ball: Option<(V3, f64, Rgba)>,
    pub lo: V3,
    pub hi: V3,
    pub convex: bool,
    pub level: i32,
    pub mark: Option<(usize, usize)>,
}

impl Item {
    /// Its box from what it holds.
    fn bound(mut self) -> Item {
        let mut lo = V3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = V3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in self.faces.iter().flat_map(|f| f.pts.iter()).chain(self.under.iter().chain(self.over.iter()).flat_map(|l| l.pts.iter())) {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        if let Some((c, r, _)) = self.ball {
            lo = lo.min(c - V3::new(r, r, r));
            hi = hi.max(c + V3::new(r, r, r));
        }
        if lo.x.is_finite() {
            self.lo = lo;
            self.hi = hi;
        }
        self
    }
    fn corners(&self) -> [V3; 8] {
        let (a, b) = (self.lo, self.hi);
        [V3::new(a.x, a.y, a.z), V3::new(b.x, a.y, a.z), V3::new(a.x, b.y, a.z), V3::new(b.x, b.y, a.z), V3::new(a.x, a.y, b.z), V3::new(b.x, a.y, b.z), V3::new(a.x, b.y, b.z), V3::new(b.x, b.y, b.z)]
    }
}

/// Whether `a` goes before `b` (None: either way). Things whose boxes a plane parts: the one on
/// the eye's side last; others by their stacking level, then the farther first.
fn before(cam: &Cam, a: &Item, b: &Item, da: f64, db: f64, eps: f64) -> Option<bool> {
    for k in 0..3 {
        if a.hi.get(k) <= b.lo.get(k) + eps {
            if let Some(low) = cam.eye_low(k, (a.hi.get(k) + b.lo.get(k)) / 2.0) {
                // The eye on a's side: a is nearer and goes last.
                return Some(!low);
            }
        }
        if b.hi.get(k) <= a.lo.get(k) + eps {
            if let Some(low) = cam.eye_low(k, (b.hi.get(k) + a.lo.get(k)) / 2.0) {
                return Some(low);
            }
        }
    }
    if a.level != b.level {
        return Some(a.level < b.level);
    }
    if (da - db).abs() < 1e-12 {
        return None;
    }
    Some(da > db)
}

/// The order to draw things in: back to front.
pub fn order(items: &[Item], cam: &Cam) -> Vec<usize> {
    let n = items.len();
    let boxes: Vec<Rect> = items
        .iter()
        .map(|it| {
            let pts: Vec<Point> = it.corners().iter().map(|p| cam.pt(*p)).collect();
            pts.iter().skip(1).fold(Rect::from_points(pts[0], pts[0]), |r, p| r.union_pt(*p))
        })
        .collect();
    let depth: Vec<f64> = items.iter().map(|it| cam.depth((it.lo + it.hi) * 0.5)).collect();
    let size = items.iter().map(|it| (it.hi - it.lo).len()).fold(0.0, f64::max).max(1e-6);
    let eps = size * 1e-7;
    let mut next: Vec<Vec<usize>> = vec![vec![]; n];
    let mut need = vec![0usize; n];
    for i in 0..n {
        for j in i + 1..n {
            let (bi, bj) = (boxes[i], boxes[j]);
            if bi.x1 < bj.x0 || bj.x1 < bi.x0 || bi.y1 < bj.y0 || bj.y1 < bi.y0 {
                continue;
            }
            match before(cam, &items[i], &items[j], depth[i], depth[j], eps) {
                Some(true) => {
                    next[i].push(j);
                    need[j] += 1;
                }
                Some(false) => {
                    next[j].push(i);
                    need[i] += 1;
                }
                None => {}
            }
        }
    }
    // Whatever is free goes, the farthest first; a loop is broken at its farthest thing.
    let mut done = vec![false; n];
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let far = |free: bool| (0..n).filter(|k| !done[*k] && (!free || need[*k] == 0)).max_by(|a, b| depth[*a].total_cmp(&depth[*b]));
        let Some(k) = far(true).or_else(|| far(false)) else { break };
        done[k] = true;
        out.push(k);
        for &j in &next[k] {
            need[j] = need[j].saturating_sub(1);
        }
    }
    out
}

/// The convex hull of points (counter-clockwise on the chart).
pub fn hull(pts: &[Point]) -> Vec<Point> {
    let mut p: Vec<Point> = pts.iter().copied().filter(|q| q.x.is_finite() && q.y.is_finite()).collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<Point> = vec![];
    for q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *q) <= 0.0 {
            lower.pop();
        }
        lower.push(*q);
    }
    let mut upper: Vec<Point> = vec![];
    for q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *q) <= 0.0 {
            upper.pop();
        }
        upper.push(*q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn open_path(pts: &[Point]) -> BezPath {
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

fn average(cols: &[Rgba]) -> Rgba {
    let n = cols.len().max(1) as f32;
    let s = cols.iter().fold((0.0, 0.0, 0.0), |s, c| (s.0 + c.r, s.1 + c.g, s.2 + c.b));
    Rgba { r: s.0 / n, g: s.1 / n, b: s.2 / n, a: 1.0 }
}

// ---------------------------------------------------------------------------------------------
// Solids

/// A prism, cylinder, cone or pyramid (or a frustum of one) standing on `foot` along `axis` (a
/// unit vector) for `len`: its cross-section `ra` × `rb` half-sizes across `u` and `w` at its
/// foot, `ea` × `eb` at its end (0: a point).
#[allow(clippy::too_many_arguments)]
pub fn solid(foot: V3, axis: V3, len: f64, u: V3, w: V3, r0: (f64, f64), e0: (f64, f64), shape: Solid, color: Rgba) -> Item {
    solid_bev(foot, axis, len, u, w, r0, e0, shape, color, 0.0)
}

/// The same with its end's edges bevelled: `bevel` (0..1) of the most they can be cut (a third
/// of its narrower side, or of its length). Cones and pyramids keep their point.
#[allow(clippy::too_many_arguments)]
pub fn solid_bev(foot: V3, axis: V3, len: f64, u: V3, w: V3, (ra, rb): (f64, f64), (ea, eb): (f64, f64), shape: Solid, color: Rgba, bevel: f64) -> Item {
    let b = bevel.clamp(0.0, 1.0) * (ea.min(eb) * 0.66).min(len * 0.33);
    if b > 1e-9 && !(ea < 1e-9 && eb < 1e-9) && !matches!(shape, Solid::Cone | Solid::Pyramid) {
        return bevelled(foot, axis, len, u, w, (ra, rb), (ea, eb), shape, color, b);
    }
    let round = matches!(shape, Solid::Cylinder | Solid::Cone);
    let n = if round { 40 } else { 4 };
    let ring = |c: V3, a: f64, b: f64| -> Vec<V3> {
        (0..n)
            .map(|k| {
                if round {
                    let t = TAU * k as f64 / n as f64;
                    c + u * (a * t.cos()) + w * (b * t.sin())
                } else {
                    let (sa, sb) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k];
                    c + u * (a * sa) + w * (b * sb)
                }
            })
            .collect()
    };
    let end = foot + axis * len;
    let r0 = ring(foot, ra, rb);
    let apex = ea < 1e-9 && eb < 1e-9;
    let r1 = if apex { vec![end; n] } else { ring(end, ea, eb) };
    let gloss = if round { 0.55 } else { 0.0 };
    let mut faces = vec![Face::new(r0.iter().rev().copied().collect(), -axis, color)];
    if !apex {
        faces.push(Face::new(r1.clone(), axis, color));
    }
    let mid = foot + axis * (len / 2.0);
    for k in 0..n {
        let j = (k + 1) % n;
        let mut pts = vec![r0[k], r0[j], r1[j], r1[k]];
        if apex {
            pts.truncate(3);
        }
        let c = centroid(&pts);
        let mut nn = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
        if nn.len() < 1e-12 {
            continue;
        }
        if nn.dot(c - mid) < 0.0 {
            nn = -nn;
        }
        let mut f = Face::new(pts, nn, color);
        f.gloss = gloss;
        faces.push(f);
    }
    Item { faces, convex: true, ..Default::default() }.bound()
}

/// A prism or cylinder whose end's edges are cut `b` deep: its sides up to `b` short of its end,
/// then a sloping band to its end face, `b` smaller all round.
#[allow(clippy::too_many_arguments)]
fn bevelled(foot: V3, axis: V3, len: f64, u: V3, w: V3, (ra, rb): (f64, f64), (ea, eb): (f64, f64), shape: Solid, color: Rgba, b: f64) -> Item {
    let round = shape == Solid::Cylinder;
    let n = if round { 40 } else { 4 };
    let ring = |c: V3, a: f64, bb: f64| -> Vec<V3> {
        (0..n)
            .map(|k| {
                if round {
                    let t = TAU * k as f64 / n as f64;
                    c + u * (a * t.cos()) + w * (bb * t.sin())
                } else {
                    let (sa, sb) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k];
                    c + u * (a * sa) + w * (bb * sb)
                }
            })
            .collect()
    };
    let t = ((len - b) / len.max(1e-9)).clamp(0.0, 1.0);
    let (ma, mb) = (ra + (ea - ra) * t, rb + (eb - rb) * t);
    let r0 = ring(foot, ra, rb);
    let r1 = ring(foot + axis * (len - b), ma, mb);
    let r2 = ring(foot + axis * len, (ea - b).max(ea * 0.1), (eb - b).max(eb * 0.1));
    let gloss = if round { 0.55 } else { 0.0 };
    let mid = foot + axis * (len / 2.0);
    let mut faces = vec![Face::new(r0.iter().rev().copied().collect(), -axis, color), Face::new(r2.clone(), axis, color)];
    for (lo, hi) in [(&r0, &r1), (&r1, &r2)] {
        for k in 0..n {
            let j = (k + 1) % n;
            let pts = vec![lo[k], lo[j], hi[j], hi[k]];
            let c = centroid(&pts);
            let mut nn = (pts[1] - pts[0]).cross(pts[3] - pts[0]);
            if nn.len() < 1e-12 {
                continue;
            }
            if nn.dot(c - mid) < 0.0 {
                nn = -nn;
            }
            let mut f = Face::new(pts, nn, color);
            f.gloss = gloss;
            faces.push(f);
        }
    }
    Item { faces, convex: true, ..Default::default() }.bound()
}

/// A ball.
fn ball(c: V3, r: f64, color: Rgba) -> Item {
    Item { ball: Some((c, r, color)), convex: true, ..Default::default() }.bound()
}

/// Points along a line through `pts` (along, value): straight, smooth or in steps.
fn line_points(pts: &[(f64, f64)], kind: LineKind) -> Vec<(f64, f64)> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    match kind {
        LineKind::Straight => pts.to_vec(),
        LineKind::Stepped => {
            let mut out = vec![pts[0]];
            for i in 1..n {
                let (a, b) = (pts[i - 1], pts[i]);
                let m = (a.0 + b.0) / 2.0;
                out.push((m, a.1));
                out.push((m, b.1));
                out.push(b);
            }
            out
        }
        LineKind::Smooth => {
            let mut out = vec![pts[0]];
            for i in 0..n - 1 {
                let (p0, p1, p2, p3) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]);
                let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
                let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
                for k in 1..=10 {
                    let t = k as f64 / 10.0;
                    let mt = 1.0 - t;
                    let b = |a: f64, b: f64, c: f64, d: f64| mt * mt * mt * a + 3.0 * mt * mt * t * b + 3.0 * mt * t * t * c + t * t * t * d;
                    out.push((b(p1.0, c1.0, c2.0, p2.0), b(p1.1, c1.1, c2.1, p2.1)));
                }
            }
            out
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The axes of a chart on axes, in space

/// Where things go in a chart on axes: x across (categories for columns, values for bars), y up,
/// z in depth; the box is `w` × `h` × `d`.
struct Axes3 {
    horizontal: bool,
    w: f64,
    h: f64,
    n: usize,
    rev: bool,
}

impl Axes3 {
    /// Category `i`'s room along its axis (bars: the first at the top).
    fn slot(&self, i: usize) -> (f64, f64) {
        let k = if self.rev { self.n - 1 - i.min(self.n - 1) } else { i };
        if self.horizontal {
            let len = self.h / self.n as f64;
            let top = self.h - k as f64 * len;
            (top - len, top)
        } else {
            let len = self.w / self.n as f64;
            (k as f64 * len, (k + 1) as f64 * len)
        }
    }
    fn vlen(&self) -> f64 {
        if self.horizontal {
            self.w
        } else {
            self.h
        }
    }
    fn val(&self, s: &Scale, v: f64) -> f64 {
        let t = s.frac(v);
        (if t.is_finite() { t } else { 0.0 }) * self.vlen()
    }
    fn at(&self, along: f64, val: f64, z: f64) -> V3 {
        if self.horizontal {
            V3::new(val, along, z)
        } else {
            V3::new(along, val, z)
        }
    }
    fn up(&self) -> V3 {
        if self.horizontal {
            X
        } else {
            Y
        }
    }
    fn across(&self) -> V3 {
        if self.horizontal {
            Y
        } else {
            X
        }
    }
}

/// A ribbon's piece from `a` to `b` (along, value), `t` thick, from depth `z0` to `z1`; `first`
/// and `last` close its ends.
#[allow(clippy::too_many_arguments)]
fn ribbon(ax: &Axes3, a: (f64, f64), b: (f64, f64), t: f64, z0: f64, z1: f64, color: Rgba, first: bool, last: bool) -> Item {
    let at = |p: (f64, f64), dv: f64, z: f64| ax.at(p.0, p.1 + dv, z);
    let h = t / 2.0;
    let (a0t, a0b, b0t, b0b) = (at(a, h, z0), at(a, -h, z0), at(b, h, z0), at(b, -h, z0));
    let (a1t, a1b, b1t, b1b) = (at(a, h, z1), at(a, -h, z1), at(b, h, z1), at(b, -h, z1));
    let up = ax.up();
    let across = ax.across();
    let side = |pts: Vec<V3>, toward: V3| -> Face {
        let mut n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
        if n.dot(toward) < 0.0 {
            n = -n;
        }
        Face::new(pts, n, color)
    };
    let mut faces = vec![
        Face::new(vec![a0b, b0b, b0t, a0t], -Z, color).last(),
        Face::new(vec![a1b, b1b, b1t, a1t], Z, color).last(),
        side(vec![a0t, b0t, b1t, a1t], up),
        side(vec![a0b, b0b, b1b, a1b], -up),
    ];
    let dir = if b.0 >= a.0 { 1.0 } else { -1.0 };
    if first {
        faces.push(Face::new(vec![a0b, a0t, a1t, a1b], across * -dir, color));
    }
    if last {
        faces.push(Face::new(vec![b0b, b0t, b1t, b1b], across * dir, color));
    }
    Item { faces, convex: true, ..Default::default() }.bound()
}

/// An area's slab: its top and base lines (along, value; sampled alike) from depth `z0` to `z1`.
fn slab(ax: &Axes3, top: &[(f64, f64)], base: &[(f64, f64)], z0: f64, z1: f64, color: Rgba) -> Item {
    let n = top.len().min(base.len());
    if n < 2 {
        return Item::default();
    }
    let p = |q: (f64, f64), z: f64| ax.at(q.0, q.1, z);
    let up = ax.up();
    let across = ax.across();
    let mut front: Vec<V3> = top[..n].iter().map(|q| p(*q, z0)).collect();
    front.extend(base[..n].iter().rev().map(|q| p(*q, z0)));
    let back: Vec<V3> = front.iter().map(|q| V3::new(q.x, q.y, z1)).collect();
    let mut faces = vec![Face::new(front, -Z, color).last(), Face::new(back, Z, color).last()];
    for i in 0..n - 1 {
        // The top faces away from the base, the base away from the top.
        let above = (top[i].1 + top[i + 1].1) >= (base[i].1 + base[i + 1].1);
        for (line, out) in [(top, if above { 1.0 } else { -1.0 }), (base, if above { -1.0 } else { 1.0 })] {
            let pts = vec![p(line[i], z0), p(line[i + 1], z0), p(line[i + 1], z1), p(line[i], z1)];
            let mut nn = (pts[1] - pts[0]).cross(pts[3] - pts[0]);
            if nn.len() < 1e-12 {
                continue;
            }
            if nn.dot(up * out) < 0.0 {
                nn = -nn;
            }
            faces.push(Face::new(pts, nn, color));
        }
    }
    let dir = if top[n - 1].0 >= top[0].0 { 1.0 } else { -1.0 };
    for (k, out) in [(0usize, -dir), (n - 1, dir)] {
        faces.push(Face::new(vec![p(base[k], z0), p(top[k], z0), p(top[k], z1), p(base[k], z1)], across * out, color).last());
    }
    Item { faces, convex: false, ..Default::default() }.bound()
}

/// A plate: the polygon `pts` (x, z) from height `y0` to `y1`.
fn plate(pts: &[(f64, f64)], y0: f64, y1: f64, color: Rgba, top: Rgba) -> Item {
    let n = pts.len();
    let mut faces = vec![];
    if n < 3 {
        return Item::default();
    }
    let c = pts.iter().fold((0.0, 0.0), |s, q| (s.0 + q.0, s.1 + q.1));
    let c = V3::new(c.0 / n as f64, 0.0, c.1 / n as f64);
    faces.push(Face { pts: pts.iter().map(|q| V3::new(q.0, y1, q.1)).collect(), n: Y, color: top, gloss: 0.0, last: true, lit: true });
    faces.push(Face::new(pts.iter().rev().map(|q| V3::new(q.0, y0, q.1)).collect(), -Y, color));
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let quad = vec![V3::new(a.0, y0, a.1), V3::new(b.0, y0, b.1), V3::new(b.0, y1, b.1), V3::new(a.0, y1, a.1)];
        let mut nn = (quad[1] - quad[0]).cross(quad[3] - quad[0]);
        if nn.len() < 1e-12 {
            continue;
        }
        // Outward: away from the inside next to the edge (the polygon may be concave).
        let mid = V3::new((a.0 + b.0) / 2.0, 0.0, (a.1 + b.1) / 2.0);
        let probe = mid + V3::new(nn.x, 0.0, nn.z).norm() * 1e-3;
        let inside_probe = point_in(pts, (probe.x, probe.z));
        if inside_probe || (nn.dot(mid - c) < 0.0 && !point_in(pts, (mid.x - nn.x * 1e-3, mid.z - nn.z * 1e-3))) {
            nn = -nn;
        }
        faces.push(Face::new(quad, nn, color));
    }
    Item { faces, convex: false, ..Default::default() }.bound()
}

/// Whether (x, z) is inside the polygon (even-odd).
fn point_in(poly: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// A data label of a bar in 3D: what it says and where its front face, its end and its base are.
struct BarLabel {
    series: usize,
    point: usize,
    value: f64,
    share: Option<f64>,
    /// Its front face's colour (as lit).
    color: Rgba,
    outward: bool,
    front: V3,
    front_end: V3,
    front_base: V3,
    /// Its end's middle at the front and at the back.
    ends: [V3; 2],
}

// ---------------------------------------------------------------------------------------------
// Drawing a scene

impl B<'_> {
    /// The chart in 3D, in `area` (below its titles and legend).
    pub(super) fn build3d(&mut self, area: Rect) {
        // The plot area's picture (2026-12-28: it didn't show in 3D): on the back wall of the
        // charts that have one shown (below), else behind the whole scene, in its area.
        let c = self.c;
        if !has_room(c.kind) {
            if let Some(p) = c.more.plot_pic.as_ref().filter(|p| p.pic.is_some()) {
                self.pic_fill(&kurbo::Shape::to_path(&area, 0.1), p);
            }
        }
        match self.c.kind {
            ChartKind::Pie => self.pie3d(area, false),
            ChartKind::Donut => self.pie3d(area, true),
            ChartKind::Funnel => self.funnel3d(area),
            ChartKind::Treemap => self.treemap3d(area),
            ChartKind::Radar => self.radar3d(area),
            ChartKind::Sunburst => self.sunburst3d(area),
            ChartKind::Gauge => self.gauge3d(area),
            _ => self.cartesian3d(area),
        }
    }

    /// Pieces of rings lying on the floor, `hh` thick (rays of «Rayos de sol», a dial's arcs):
    /// their walls back to front, then their tops edged in white, each to pick. Returns where
    /// each top's middle is on the page.
    fn slabs3d(&mut self, cam: &Cam, slabs: &[Slab], hh: f64) -> Vec<Point> {
        let at = |ctr: (f64, f64), a: f64, rr: f64, y: f64| V3::new(ctr.0 + rr * a.cos(), y, ctr.1 - rr * a.sin());
        let mid_of = |s: &Slab, y: f64| at(s.ctr, (s.a0 + s.a1) / 2.0, (s.ro + s.ri) / 2.0, y);
        let mut sides: Vec<(f64, usize)> = slabs.iter().enumerate().map(|(k, s)| (cam.depth(mid_of(s, hh / 2.0)), k)).collect();
        sides.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, k) in &sides {
            let s = &slabs[*k];
            let whole = s.a1 - s.a0 >= TAU - 1e-6;
            if s.inner && s.ri > 0.0 {
                self.curved_wall(cam, s.ctr, s.a0, s.a1, s.ri, hh, -1.0, s.col, !whole);
            }
            if !whole {
                for (on, a, nrm) in [(s.cut0, s.a0, V3::new(s.a0.sin(), 0.0, s.a0.cos())), (s.cut1, s.a1, V3::new(-s.a1.sin(), 0.0, -s.a1.cos()))] {
                    if !on {
                        continue;
                    }
                    let quad = vec![at(s.ctr, a, s.ri, 0.0), at(s.ctr, a, s.ro, 0.0), at(s.ctr, a, s.ro, hh), at(s.ctr, a, s.ri, hh)];
                    if cam.faces(centroid(&quad), nrm) {
                        let pts: Vec<Point> = quad.iter().map(|p| cam.pt(*p)).collect();
                        let col = cam.shade(s.col, nrm, 0.0);
                        self.stroke(polygon(&pts), col, 0.4, None);
                        self.fill(polygon(&pts), col);
                    }
                }
            }
            if s.outer {
                self.curved_wall(cam, s.ctr, s.a0, s.a1, s.ro, hh, 1.0, s.col, !whole);
            }
        }
        let mut tops: Vec<(f64, usize)> = slabs.iter().enumerate().map(|(k, s)| (cam.depth(mid_of(s, hh)), k)).collect();
        tops.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out = vec![Point::ZERO; slabs.len()];
        for (_, k) in &tops {
            let s = &slabs[*k];
            let m = ((s.a1 - s.a0) / 3f64.to_radians()).ceil().max(1.0) as usize;
            let arc = |rr: f64, rev: bool| -> Vec<Point> {
                (0..=m)
                    .map(|q| {
                        let q = if rev { m - q } else { q };
                        cam.pt(at(s.ctr, s.a0 + (s.a1 - s.a0) * q as f64 / m as f64, rr, hh))
                    })
                    .collect()
            };
            let whole = s.a1 - s.a0 >= TAU - 1e-6;
            let path = if whole {
                let mut p = polygon(&arc(s.ro, false));
                if s.ri > 0.0 {
                    for el in polygon(&arc(s.ri, true)).elements() {
                        p.push(*el);
                    }
                }
                p
            } else {
                let mut pts = arc(s.ro, false);
                if s.ri > 0.0 {
                    pts.extend(arc(s.ri, true));
                } else {
                    pts.push(cam.pt(at(s.ctr, 0.0, 0.0, hh)));
                }
                polygon(&pts)
            };
            let col = cam.shade(s.col, Y, 0.0);
            self.fill(path.clone(), col);
            if s.edge {
                self.stroke(path.clone(), Rgba::WHITE, 1.0, None);
            }
            if let Some((se, p)) = s.mark {
                self.marks.push(Mark { series: se, point: p, path });
            }
            out[*k] = cam.pt(mid_of(s, hh));
        }
        out
    }

    // -- «Rayos de sol»: its rings lying on the floor

    fn sunburst3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let (rays, rings) = self.rays();
        let lab = c.size * 0.92;
        if rays.is_empty() {
            let m = self.muted();
            self.text("Rayos de sol necesita valores positivos", Point::new(area.center().x, base(area.center().y, lab)), lab, m, false, 0.5, 0.0);
            return;
        }
        let r = 100.0;
        let hole = c.more.hole.clamp(0.0, 0.8) * r;
        let thick = (r - hole) / rings.max(1) as f64;
        let hh = r * 0.16 * (v3.depth / 100.0).clamp(0.05, 5.0);
        let mut cam = Cam::new(&v3, V3::new(0.0, hh / 2.0, 0.0), (r * r + hh * hh / 4.0).sqrt(), Y);
        let rim: Vec<V3> = (0..72)
            .flat_map(|k| {
                let a = TAU * k as f64 / 72.0;
                [V3::new(r * a.cos(), 0.0, r * a.sin()), V3::new(r * a.cos(), hh, r * a.sin())]
            })
            .collect();
        cam.fit(&rim, area.inflate(-2.0, -2.0));
        let top: Vec<V3> = rim.iter().filter(|p| p.y > 0.0).copied().collect();
        self.cast_shadows(&cam, &[Item { faces: vec![Face::new(top, Y, Rgba::BLACK)], ..Default::default() }]);
        // A piece's cut end shows where no piece of its ring goes on from it.
        let near = |a: f64, b: f64| ((a - b).rem_euclid(TAU) < 1e-6) || ((b - a).rem_euclid(TAU) < 1e-6);
        let slabs: Vec<Slab> = rays
            .iter()
            .map(|ray| {
                let ri = hole + ray.ring as f64 * thick;
                Slab {
                    ctr: (0.0, 0.0),
                    a0: ray.a0,
                    a1: ray.a1,
                    ri,
                    ro: ri + thick,
                    col: ray.color,
                    mark: Some((ray.series, ray.point.unwrap_or(usize::MAX))),
                    outer: ray.leaf || ray.ring + 1 == rings,
                    inner: ray.ring == 0,
                    cut0: !rays.iter().any(|o| o.ring == ray.ring && near(o.a1, ray.a0)),
                    cut1: !rays.iter().any(|o| o.ring == ray.ring && near(o.a0, ray.a1)),
                    edge: true,
                }
            })
            .collect();
        let mids = self.slabs3d(&cam, &slabs, hh);
        let total: f64 = rays.iter().filter(|x| x.ring == 0).map(|x| x.value).sum();
        for (ray, p) in rays.iter().zip(mids) {
            let lines = self.ray_label(ray, total);
            let part = Self::ray_part(ray);
            let size = self.psize(part, lab);
            let rm = (hole + (ray.ring as f64 + 0.5) * thick) * cam.s;
            let along = (ray.a1 - ray.a0).min(std::f64::consts::PI) * rm;
            let lh = size * 1.2;
            let mut shown = vec![];
            for l in &lines {
                let w = self.ptw(part, l, size, false) + 4.0;
                if w <= along * 0.9 && w <= thick * cam.s * 1.6 && (shown.len() + 1) as f64 * lh <= thick * cam.s * 0.8 {
                    shown.push(l.clone());
                } else {
                    break;
                }
            }
            let y0 = p.y - (shown.len() as f64 - 1.0) * lh / 2.0;
            for (k, l) in shown.iter().enumerate() {
                self.ptext(part, l, Point::new(p.x, base(y0 + k as f64 * lh, size)), size, ink_on(ray.color), false, 0.5, 0.0);
            }
        }
    }

    // -- «Medidor»: each dial's arc lying on the floor

    fn gauge3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let lab = c.size * 0.92;
        let vals: Vec<(usize, f64)> = (0..c.rows()).filter_map(|i| c.value(0, i).map(|v| (i, v))).collect();
        if vals.is_empty() {
            let m = self.muted();
            self.text("Un medidor necesita un valor", Point::new(area.center().x, base(area.center().y, lab)), lab, m, false, 0.5, 0.0);
            return;
        }
        let g = c.more.gauge.clone();
        let sweep = g.sweep.clamp(90.0, 340.0).to_radians();
        // On the floor the arc goes round the back and opens towards the viewer.
        let start = -FRAC_PI_2 - sweep / 2.0;
        let (lo, hi) = self.gauge_range();
        let r = 100.0;
        let t = g.thick.clamp(0.04, 0.5) * r;
        let gap = r * 0.5;
        let k = vals.len() as f64;
        let hh = r * 0.14 * (v3.depth / 100.0).clamp(0.05, 5.0);
        let span = k * 2.0 * r + (k - 1.0) * gap;
        let ctr_of = |n: usize| (-span / 2.0 + r + n as f64 * (2.0 * r + gap), 0.0);
        let mut cam = Cam::new(&v3, V3::new(0.0, hh / 2.0, 0.0), ((span / 2.0).powi(2) + r * r).sqrt(), Y);
        let rim: Vec<V3> = (0..vals.len())
            .flat_map(|n| {
                let (cx, cz) = ctr_of(n);
                (0..36).flat_map(move |q| {
                    let a = TAU * q as f64 / 36.0;
                    [V3::new(cx + r * a.cos(), 0.0, cz + r * a.sin()), V3::new(cx + r * a.cos(), hh, cz + r * a.sin())]
                })
            })
            .collect();
        let room = Rect::new(area.x0 + 2.0, area.y0 + 2.0, area.x1 - 2.0, area.y1 - lab * 2.6);
        cam.fit(&rim, room);
        let top: Vec<V3> = rim.iter().filter(|p| p.y > 0.0).copied().collect();
        self.cast_shadows(&cam, &[Item { faces: vec![Face::new(top, Y, Rgba::BLACK)], ..Default::default() }]);
        let mut slabs = vec![];
        for (n, (i, v)) in vals.iter().enumerate() {
            let f = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            let col = if c.vary || vals.len() > 1 { self.pcolor(*i) } else { self.scolor(0) };
            let a_v = start + sweep * f;
            let piece = |a0: f64, a1: f64, col: Rgba, cut0: bool, cut1: bool| Slab { ctr: ctr_of(n), a0, a1, ri: r - t, ro: r, col, mark: Some((0, *i)), outer: true, inner: true, cut0, cut1, edge: false };
            if g.bands {
                for (f0, f1, bc) in [(0.0, 1.0 / 3.0, c.down), (1.0 / 3.0, 2.0 / 3.0, Rgba::hex(0xFFCC00)), (2.0 / 3.0, 1.0, c.up)] {
                    slabs.push(piece(start + sweep * f0, start + sweep * f1, bc, f0 == 0.0, f1 == 1.0));
                }
            } else {
                if f > 0.0005 {
                    slabs.push(piece(start, a_v, col, true, f > 0.9995));
                }
                if f < 0.9995 {
                    slabs.push(piece(a_v, start + sweep, with_alpha(c.grid_color, 1.0), f <= 0.0005, true));
                }
            }
        }
        self.slabs3d(&cam, &slabs, hh);
        let muted = self.muted();
        for (n, (i, v)) in vals.iter().enumerate() {
            let (cx, cz) = ctr_of(n);
            let f = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            if g.needle || g.bands {
                let a = start + sweep * f;
                let tip = cam.pt(V3::new(cx + (r - t * 0.4) * a.cos(), hh, cz - (r - t * 0.4) * a.sin()));
                let hub = cam.pt(V3::new(cx, hh, cz));
                let side = Vec2::new(-(tip.y - hub.y), tip.x - hub.x).normalize() * 3.0;
                self.fill(polygon(&[hub + side, tip, hub - side]), c.ink);
                self.fill(kurbo::Circle::new(hub, 5.0).to_path(0.05), c.ink);
            }
            let part = Part::PointValue(0, *i as u32);
            let p = cam.pt(V3::new(cx, hh, cz));
            let size = self.psize(part, (r * 0.3 * cam.s).clamp(lab, c.size * 3.0));
            let words = self.fmt(*v);
            let y = if g.needle || g.bands { p.y + size * 1.2 } else { base(p.y, size) };
            self.ptext(part, &words, Point::new(p.x, y), size, c.ink, true, 0.5, 0.0);
            let front = (0..36).map(|q| {
                let a = TAU * q as f64 / 36.0;
                cam.pt(V3::new(cx + r * a.cos(), 0.0, cz + r * a.sin())).y
            }).fold(f64::NEG_INFINITY, f64::max);
            let name = c.category(*i);
            self.ptext(Part::XLabels, &name, Point::new(p.x, front.max(y) + lab * 1.6), lab, muted, false, 0.5, 0.0);
        }
    }

    /// Things drawn back to front.
    fn draw_items(&mut self, cam: &Cam, items: &[Item]) {
        for i in order(items, cam) {
            self.draw_item(cam, &items[i]);
        }
    }

    fn line3(&mut self, cam: &Cam, l: &Line3) {
        if l.pts.len() < 2 {
            return;
        }
        let pts: Vec<Point> = l.pts.iter().map(|p| cam.pt(*p)).collect();
        self.stroke(open_path(&pts), l.color, l.width, l.dash);
    }

    /// One thing: its lines underneath, its faces turned to the eye (a convex solid over its own
    /// outline in their mean colour, so no hairline shows between them; others back to front,
    /// edged in their own colour), its ball, its lines on top, and its outline to pick it.
    fn draw_item(&mut self, cam: &Cam, it: &Item) {
        for l in &it.under {
            self.line3(cam, l);
        }
        let mut vis: Vec<(bool, f64, Vec<Point>, Rgba)> = vec![];
        for f in &it.faces {
            if f.pts.len() < 3 {
                continue;
            }
            let c = centroid(&f.pts);
            if !cam.faces(c, f.n) {
                continue;
            }
            let col = if f.lit { cam.shade(f.color, f.n, f.gloss) } else { f.color };
            vis.push((f.last, cam.depth(c), f.pts.iter().map(|p| cam.pt(*p)).collect(), col));
        }
        if !it.convex {
            vis.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        }
        let outline = hull(&vis.iter().flat_map(|v| v.2.iter().copied()).collect::<Vec<_>>());
        if it.convex && vis.len() > 1 && outline.len() >= 3 && vis.iter().all(|v| v.3.a >= 0.999) {
            let cols: Vec<Rgba> = vis.iter().map(|v| v.3).collect();
            self.fill(polygon(&outline), average(&cols));
        }
        for (_, _, pts, col) in &vis {
            let path = polygon(pts);
            if !it.convex && col.a >= 0.999 {
                self.stroke(path.clone(), *col, 0.4, None);
            }
            self.fill(path, *col);
        }
        if let Some((c, r, col)) = it.ball {
            self.ball2d(cam, c, r, col);
        }
        for l in &it.over {
            self.line3(cam, l);
        }
        if let Some((s, p)) = it.mark {
            let path = if let Some((c, r, _)) = it.ball {
                kurbo::Circle::new(cam.pt(c), (r * cam.scale_at(c)).max(3.0)).to_path(0.1)
            } else if outline.len() >= 3 {
                polygon(&outline)
            } else {
                let pts: Vec<Point> = it.corners().iter().map(|p| cam.pt(*p)).collect();
                let r = pts.iter().skip(1).fold(Rect::from_points(pts[0], pts[0]), |r, p| r.union_pt(*p));
                r.inflate(3.0, 3.0).to_path(0.1)
            };
            self.marks.push(Mark { series: s, point: p, path });
        }
    }

    /// A ball: rings from its shaded rim to its lit side, and a small shine.
    fn ball2d(&mut self, cam: &Cam, c: V3, r: f64, col: Rgba) {
        let p = cam.pt(c);
        let rs = (r * cam.scale_at(c)).max(1.0);
        let col = Rgba { a: 1.0, ..col };
        let l = cam.light2d;
        let k = cam.k;
        let steps = 9;
        for i in 0..steps {
            let t = i as f64 / steps as f64;
            let rr = rs * (1.0 - 0.84 * t);
            let ctr = p + l * (rs * 0.4 * t);
            self.fill(kurbo::Circle::new(ctr, rr).to_path(0.05), tone(col, 1.0 - 0.5 * k + t * 0.8 * k));
        }
        let shine = cam.shine();
        if k > 0.05 && shine > 0.0 {
            self.fill(kurbo::Circle::new(p + l * (rs * 0.46), rs * 0.14).to_path(0.05), with_alpha(Rgba::WHITE, (0.5 * k * shine).min(0.9)));
        }
    }

    /// The shadows solids cast on the floor (y = 0) away from the light, as dark as the view
    /// asks (`shadows_on`, which a diagram in 3D casts its shadows with too).
    fn cast_shadows(&mut self, cam: &Cam, items: &[Item]) {
        let k = self.c.view3d.shadow.clamp(0.0, 100.0) / 100.0;
        for (path, colour) in shadows_on(cam, items, k, V3::default(), Y) {
            self.fill(path, colour);
        }
    }

    /// A curved wall of a slice, `rr` from its centre, `out` 1 facing out (its rim) or -1 in
    /// (its hole): the strips turned to the eye over one shape in their mean colour, and white
    /// lines where the slice ends.
    #[allow(clippy::too_many_arguments)]
    fn curved_wall(&mut self, cam: &Cam, ctr: (f64, f64), a0: f64, a1: f64, rr: f64, hh: f64, out: f64, col: Rgba, ends: bool) {
        let at = |a: f64, y: f64| V3::new(ctr.0 + rr * a.cos(), y, ctr.1 - rr * a.sin());
        let m = ((a1 - a0) / 3f64.to_radians()).ceil().max(1.0) as usize;
        let angle = |q: usize| a0 + (a1 - a0) * q as f64 / m as f64;
        let mut runs: Vec<Vec<usize>> = vec![];
        let mut cur: Vec<usize> = vec![];
        for q in 0..m {
            let am = (angle(q) + angle(q + 1)) / 2.0;
            let nrm = V3::new(am.cos(), 0.0, -am.sin()) * out;
            if cam.faces(at(am, hh / 2.0), nrm) {
                cur.push(q);
            } else if !cur.is_empty() {
                runs.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            runs.push(cur);
        }
        for run in runs {
            let strips: Vec<(Vec<Point>, Rgba)> = run
                .iter()
                .map(|q| {
                    let (x0, x1) = (angle(*q), angle(*q + 1));
                    let am = (x0 + x1) / 2.0;
                    let pts = vec![cam.pt(at(x0, 0.0)), cam.pt(at(x1, 0.0)), cam.pt(at(x1, hh)), cam.pt(at(x0, hh))];
                    (pts, cam.shade(col, V3::new(am.cos(), 0.0, -am.sin()) * out, 0.35))
                })
                .collect();
            let first = run[0];
            let last = run[run.len() - 1] + 1;
            let mut under: Vec<Point> = (first..=last).map(|q| cam.pt(at(angle(q), hh))).collect();
            under.extend((first..=last).rev().map(|q| cam.pt(at(angle(q), 0.0))));
            let cols: Vec<Rgba> = strips.iter().map(|s| s.1).collect();
            self.fill(polygon(&under), average(&cols));
            for (pts, c) in strips {
                self.fill(polygon(&pts), c);
            }
            if ends {
                for (q, a) in [(first, a0), (last, a1)] {
                    if (q == 0 && a == a0) || (q == m && a == a1) {
                        self.seg(cam.pt(at(a, 0.0)), cam.pt(at(a, hh)), Rgba::WHITE, 1.0);
                    }
                }
            }
        }
    }

    // -- Charts on axes

    fn cartesian3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let plan = self.plan();
        let horizontal = c.kind == ChartKind::Bar;
        let xy = c.kind.xy();
        let lab = c.size * 0.92;
        let muted = self.muted();
        let n = plan.labels.len().max(1);
        let ns = c.series.len();
        // The scales, as the flat chart has them.
        let vlen = (if horizontal { area.width() } else { area.height() }) - lab * 4.0;
        let neg = plan.r1.is_some_and(|(lo, _)| lo < 0.0);
        let s1 = if plan.percent { Scale::percent(neg, &c.y) } else { Scale::new(plan.r1.map(|r| r.0).unwrap_or(0.0), plan.r1.map(|r| r.1).unwrap_or(1.0), &c.y, vlen, plan.zero) };
        let s2 = plan.r2.map(|r| if plan.percent2 { Scale::percent(r.0 < 0.0, &c.y2) } else { Scale::new(r.0, r.1, &c.y2, vlen, plan.zero2) });
        let sx = plan.xr.map(|r| Scale::new(r.0, r.1, &c.x, (if horizontal { area.height() } else { area.width() }) - lab * 6.0, false));
        let axis_text = |b: &B, v: f64, s: &Scale, pct: bool| -> String {
            if pct {
                format!("{}\u{a0}%", plain(v, 0, false, b.c.number.point))
            } else if s.log {
                b.c.number.format(v, decimals_of(v).min(6))
            } else {
                b.c.number.format(v, s.decimals())
            }
        };
        let t1: Vec<(f64, String)> = s1.ticks().into_iter().map(|v| (v, axis_text(self, v, &s1, plan.percent))).collect();
        let t2: Vec<(f64, String)> = s2.as_ref().map(|s| s.ticks().into_iter().map(|v| (v, axis_text(self, v, s, plan.percent2))).collect()).unwrap_or_default();
        let tx: Vec<(f64, String)> = sx.as_ref().map(|s| s.ticks().into_iter().map(|v| (v, plain(v, s.decimals(), true, c.number.point))).collect()).unwrap_or_default();
        let w1 = t1.iter().map(|(_, s)| self.tw(s, lab, false)).fold(0.0, f64::max);
        let w2 = t2.iter().map(|(_, s)| self.tw(s, lab, false)).fold(0.0, f64::max);
        let title_h = c.size * 1.5;
        let labels_on = c.show_values || c.show_percent || c.show_category || c.show_series;
        // The rows in depth: each series in its own (lines, areas, and bars when asked), or one.
        let roles: Vec<Role> = (0..ns).map(|s| self.role(s)).collect();
        let mut bar_series: Vec<usize> = vec![];
        for b in &plan.bars {
            if !bar_series.contains(&b.series) {
                bar_series.push(b.series);
            }
        }
        let rows_mode = v3.rows && !plan.stacked && matches!(c.kind, ChartKind::Column | ChartKind::Bar | ChartKind::Combo) && ns > 1;
        let mut row_of = vec![0usize; ns.max(2)];
        let rows = match c.kind {
            ChartKind::Column | ChartKind::Bar if rows_mode => {
                for (k, s) in bar_series.iter().enumerate() {
                    row_of[*s] = k;
                }
                bar_series.len()
            }
            ChartKind::Line | ChartKind::Area if !plan.stacked => {
                for (s, r) in row_of.iter_mut().enumerate().take(ns) {
                    *r = s;
                }
                ns
            }
            ChartKind::Combo if rows_mode => {
                for (s, r) in row_of.iter_mut().enumerate().take(ns) {
                    *r = s;
                }
                ns
            }
            ChartKind::Combo => {
                let others: Vec<usize> = (0..ns).filter(|s| roles[*s] != Role::Bar).collect();
                let k = if plan.stacked { others.len().min(1) } else { others.len() };
                for (i, s) in others.iter().enumerate() {
                    row_of[*s] = if plan.stacked { 0 } else { i };
                }
                for s in &bar_series {
                    row_of[*s] = k;
                }
                k + usize::from(!bar_series.is_empty())
            }
            ChartKind::Histogram if c.pareto => {
                row_of[0] = 1;
                row_of[1] = 0;
                2
            }
            ChartKind::Scatter | ChartKind::Bubble if v3.rows => {
                for (s, r) in row_of.iter_mut().enumerate().take(ns) {
                    *r = s;
                }
                ns
            }
            _ => 1,
        }
        .max(1);
        // The series' names along the floor's side when each has a row.
        let own_rows = rows > 1 && rows == ns && c.kind != ChartKind::Histogram;
        let depth_w = if own_rows && c.x.show { c.series.iter().map(|s| self.tw(&s.name, lab, false)).fold(0.0, f64::max).min(area.width() * 0.22) + 10.0 } else { 0.0 };
        // Room round the plot for the labels and titles of the axes.
        let (left, right, top, bottom);
        let mut angle = 0.0f64;
        let mut every = 1usize;
        let mut cap = f64::INFINITY;
        let widest = plan.labels.iter().map(|s| self.tw(s, lab, false)).fold(0.0, f64::max);
        if horizontal {
            let catw = widest.min(area.width() * 0.32);
            cap = catw;
            left = (if c.x.show { catw + 8.0 } else { 2.0 }) + if c.x.title.is_empty() { 0.0 } else { title_h };
            bottom = (if c.y.show { lab * 1.4 + 4.0 } else { 2.0 }) + if c.y.title.is_empty() { 0.0 } else { title_h };
            right = (lab * 0.8 + if labels_on { lab * 3.6 } else { 0.0 }).max(depth_w);
            top = lab * 0.5;
        } else {
            left = (if c.y.show { w1 + 7.0 } else { 2.0 }) + if c.y.title.is_empty() { 0.0 } else { title_h };
            right = (if s2.is_some() && c.y2.show { w2 + 7.0 } else { lab * 0.9 }).max(depth_w) + if s2.is_some() && !c.y2.title.is_empty() { title_h } else { 0.0 };
            top = lab * 0.7 + if labels_on { lab * 1.3 } else { 0.0 };
            // A category's room as it will show: narrower, turned, with the depth beside it.
            let slot = ((area.x1 - right) - (area.x0 + left)).max(10.0) / n as f64 * (v3.yaw.to_radians().cos().abs() * 0.85).max(0.2);
            if !xy {
                angle = c.x.angle.unwrap_or(if widest <= slot * 0.94 {
                    0.0
                } else if lab * 1.6 < slot {
                    45.0
                } else {
                    90.0
                });
                cap = (area.height() * 0.3).max(lab * 3.0);
                let need = if angle == 0.0 { widest * 1.08 + lab * 0.5 } else { lab * 1.35 / angle.to_radians().sin().max(0.2) };
                every = if c.x.every > 0 { c.x.every as usize } else { (need / slot).ceil().max(1.0) as usize };
            }
            let a = angle.to_radians();
            let lab_h = if xy || angle == 0.0 { lab * 1.35 } else { widest.min(cap) * a.sin() + lab * a.cos() + 2.0 };
            bottom = (if c.x.show { lab_h + 6.0 } else { 2.0 }) + if c.x.title.is_empty() { 0.0 } else { title_h };
        }
        let plot = Rect::new(area.x0 + left, area.y0 + top, (area.x1 - right).max(area.x0 + left + 10.0), (area.y1 - bottom).max(area.y0 + top + 10.0));
        // The scene: the plot's width across, the values up, the rows in depth.
        let gg = plan.group_gap.max(0.0) / 100.0;
        let gb = c.bar_gap.max(0.0) / 100.0;
        let lanes = (if rows_mode { 1 } else { plan.bars.first().map(|b| b.lanes.max(1)).unwrap_or(1) }) as f64;
        let dk = (v3.depth / 100.0).clamp(0.05, 10.0);
        let w = plot.width().max(10.0);
        let has_bars = !plan.bars.is_empty();
        let scene = |h: f64| -> (f64, f64, f64) {
            let slot = (if horizontal { h } else { w }) / n as f64;
            let d = match c.kind {
                ChartKind::Scatter | ChartKind::Bubble => w.min(h) * 0.07,
                ChartKind::BoxPlot => slot * 0.46,
                ChartKind::Stock => slot / (1.0 + gg),
                _ if has_bars => slot / (lanes + (lanes - 1.0) * gb + gg),
                _ => slot * 0.5,
            } * dk;
            let g = if rows > 1 { d * v3.gap.clamp(0.0, 400.0) / 100.0 } else { d * 0.5 };
            (d, g, rows as f64 * (d + g))
        };
        let make_cam = |h: f64| -> (Cam, Vec<V3>) {
            let (_, _, dd) = scene(h);
            let corners = vec![V3::new(0.0, 0.0, 0.0), V3::new(w, 0.0, 0.0), V3::new(0.0, h, 0.0), V3::new(w, h, 0.0), V3::new(0.0, 0.0, dd), V3::new(w, 0.0, dd), V3::new(0.0, h, dd), V3::new(w, h, dd)];
            let cam = Cam::new(&v3, V3::new(w / 2.0, h / 2.0, dd / 2.0), (w * w + h * h + dd * dd).sqrt() / 2.0, -Z);
            (cam, corners)
        };
        // The box as tall as makes its picture as wide as the plot for its height.
        let mut h = plot.height().max(10.0);
        let target = plot.height() / plot.width().max(1e-9);
        for _ in 0..5 {
            let (cam, corners) = make_cam(h);
            let bb = cam.bbox(&corners);
            let now = bb.height() / bb.width().max(1e-9);
            if (now - target).abs() <= target * 0.01 {
                break;
            }
            h = (h * target / now).clamp(plot.height() * 0.25, plot.height() * 3.0);
        }
        let (d, g, dd) = scene(h);
        let (mut cam, corners) = make_cam(h);
        cam.fit(&corners, plot);
        let unit = 1.0 / cam.s;
        let ax = Axes3 { horizontal, w, h, n, rev: c.x.reverse };
        let row_z = |r: usize| -> (f64, f64) {
            let z0 = g / 2.0 + r as f64 * (d + g);
            (z0, z0 + d)
        };
        let s_of = |axis2: bool| if axis2 { s2.as_ref().unwrap_or(&s1) } else { &s1 };

        // The room: back wall, side wall and floor, with their gridlines.
        let wall_col = c.plot_bg.unwrap_or(with_alpha(c.ink, 0.035));
        let side_col = c.plot_bg.map(|b| tone(b, 0.95)).unwrap_or(with_alpha(c.ink, 0.05));
        let floor_col = c.plot_bg.map(|b| tone(b, 0.9)).unwrap_or(with_alpha(c.ink, 0.07));
        let grid = c.grid_color;
        let fine = with_alpha(grid, 0.5);
        let floor_on = v3.floor && cam.faces(V3::new(w / 2.0, 0.0, dd / 2.0), Y);
        let back_on = v3.walls && cam.faces(V3::new(w / 2.0, h / 2.0, dd), -Z);
        let side_x = if cam.faces(V3::new(0.0, h / 2.0, dd / 2.0), X) { 0.0 } else { w };
        let side_on = v3.walls && cam.faces(V3::new(side_x, h / 2.0, dd / 2.0), if side_x == 0.0 { X } else { -X });
        let quad = |p: [V3; 4]| polygon(&p.iter().map(|q| cam.pt(*q)).collect::<Vec<_>>());
        let back = [V3::new(0.0, 0.0, dd), V3::new(w, 0.0, dd), V3::new(w, h, dd), V3::new(0.0, h, dd)];
        let side = [V3::new(side_x, 0.0, 0.0), V3::new(side_x, 0.0, dd), V3::new(side_x, h, dd), V3::new(side_x, h, 0.0)];
        let floor = [V3::new(0.0, 0.0, 0.0), V3::new(w, 0.0, 0.0), V3::new(w, 0.0, dd), V3::new(0.0, 0.0, dd)];
        // The plot area's picture: on the back wall when it shows, else behind the room.
        let pic = c.more.plot_pic.as_ref().filter(|p| p.pic.is_some());
        if let Some(p) = pic.filter(|_| !back_on) {
            self.pic_fill(&kurbo::Shape::to_path(&plot, 0.1), p);
        }
        if back_on {
            self.fill(quad(back), wall_col);
            if let Some(p) = pic {
                self.pic_fill(&quad(back), p);
            }
        }
        if side_on {
            self.fill(quad(side), side_col);
        }
        if floor_on {
            self.fill(quad(floor), floor_col);
        }
        let seg3 = |b: &mut B, a: V3, e: V3, col: Rgba, wd: f64| b.seg(cam.pt(a), cam.pt(e), col, wd);
        let value_line = |b: &mut B, vv: f64, col: Rgba, wd: f64| {
            if horizontal {
                if back_on {
                    seg3(b, V3::new(vv, 0.0, dd), V3::new(vv, h, dd), col, wd);
                }
                if floor_on {
                    seg3(b, V3::new(vv, 0.0, 0.0), V3::new(vv, 0.0, dd), col, wd);
                }
            } else {
                if back_on {
                    seg3(b, V3::new(0.0, vv, dd), V3::new(w, vv, dd), col, wd);
                }
                if side_on {
                    seg3(b, V3::new(side_x, vv, 0.0), V3::new(side_x, vv, dd), col, wd);
                }
            }
        };
        if c.y.minor_grid {
            for v in s1.minor_ticks() {
                value_line(self, ax.val(&s1, v), fine, 0.5);
            }
        }
        if c.y.grid {
            for (v, _) in &t1 {
                value_line(self, ax.val(&s1, *v), grid, 0.75);
            }
        }
        if let Some(s) = &s2 {
            if c.y2.grid {
                for (v, _) in &t2 {
                    value_line(self, ax.val(s, *v), with_alpha(grid, 0.7), 0.75);
                }
            }
        }
        if c.x.grid {
            let along: Vec<f64> = match &sx {
                Some(s) => tx.iter().map(|(v, _)| s.frac(*v) * w).filter(|x| x.is_finite()).collect(),
                None => (0..=n).map(|i| i as f64 * (if horizontal { h } else { w }) / n as f64).collect(),
            };
            for a in along {
                if horizontal {
                    if back_on {
                        seg3(self, V3::new(0.0, a, dd), V3::new(w, a, dd), grid, 0.75);
                    }
                    if side_on {
                        seg3(self, V3::new(side_x, a, 0.0), V3::new(side_x, a, dd), grid, 0.75);
                    }
                } else {
                    if back_on {
                        seg3(self, V3::new(a, 0.0, dd), V3::new(a, h, dd), grid, 0.75);
                    }
                    if floor_on {
                        seg3(self, V3::new(a, 0.0, 0.0), V3::new(a, 0.0, dd), grid, 0.75);
                    }
                }
            }
        }
        // Zero, where values go both ways.
        if !s1.log && s1.lo < 0.0 && s1.hi > 0.0 {
            value_line(self, ax.val(&s1, 0.0), c.axis_color, 1.0);
        }
        // The walls' and the floor's edges.
        let edge = with_alpha(grid, 0.9);
        for (on, q) in [(back_on, back), (side_on, side), (floor_on, floor)] {
            if on {
                let pts: Vec<Point> = q.iter().map(|p| cam.pt(*p)).collect();
                self.stroke(polygon(&pts), edge, 0.6, None);
            }
        }
        // The axes' lines: the floor's front edge, and the upright edge at the far left.
        let uprights = [(0.0, 0.0), (w, 0.0), (0.0, dd), (w, dd)];
        let sx_of = |e: &(f64, f64)| cam.pt(V3::new(e.0, h / 2.0, e.1)).x;
        let leftmost = uprights.iter().copied().min_by(|a, b| sx_of(a).total_cmp(&sx_of(b))).unwrap_or((0.0, 0.0));
        let rightmost = uprights.iter().copied().max_by(|a, b| sx_of(a).total_cmp(&sx_of(b))).unwrap_or((w, 0.0));
        let axc = c.axis_color;
        let floor_v = if !s1.log && s1.lo < 0.0 && s1.hi > 0.0 { ax.val(&s1, 0.0) } else { 0.0 };
        if c.x.line {
            if horizontal {
                seg3(self, V3::new(floor_v, 0.0, 0.0), V3::new(floor_v, h, 0.0), axc, 1.0);
            } else {
                seg3(self, V3::new(0.0, floor_v, 0.0), V3::new(w, floor_v, 0.0), axc, 1.0);
            }
        }
        if c.y.line {
            if horizontal {
                seg3(self, V3::new(0.0, 0.0, 0.0), V3::new(w, 0.0, 0.0), axc, 1.0);
            } else {
                seg3(self, V3::new(leftmost.0, 0.0, leftmost.1), V3::new(leftmost.0, h, leftmost.1), axc, 1.0);
            }
        }

        // What it shows.
        let mut items: Vec<Item> = vec![];
        let mut bar_labels: Vec<BarLabel> = vec![];
        let mut point_labels: Vec<(usize, usize, V3, f64, Option<f64>, Rgba)> = vec![];
        let mut shadows: Vec<(V3, f64)> = vec![];
        let mut overlay: Vec<Line3> = vec![];
        // Bars (cones and pyramids taper over their whole stack).
        let key_of = |bar: &BarSeg, up: bool| (bar.slot, if rows_mode { bar.series } else { bar.lane }, up, bar.axis2);
        let mut stacks: Vec<((usize, usize, bool, bool), f64, f64)> = vec![];
        for bar in &plan.bars {
            let s = s_of(bar.axis2);
            let v0 = if s.log && bar.v0 <= 0.0 { s.floor() } else { bar.v0 };
            let (p0, p1) = (ax.val(s, v0), ax.val(s, bar.v1));
            let key = key_of(bar, p1 >= p0);
            match stacks.iter_mut().find(|x| x.0 == key) {
                Some(x) if key.2 => {
                    x.1 = x.1.min(p0);
                    x.2 = x.2.max(p1);
                }
                Some(x) => {
                    x.1 = x.1.max(p0);
                    x.2 = x.2.min(p1);
                }
                None => stacks.push((key, p0, p1)),
            }
        }
        for bar in &plan.bars {
            let s = s_of(bar.axis2);
            let (a0, a1) = ax.slot(bar.slot);
            let lanes_n = if rows_mode { 1 } else { bar.lanes.max(1) };
            let lane = if rows_mode {
                0
            } else if c.x.reverse && horizontal {
                bar.lanes - 1 - bar.lane.min(bar.lanes - 1)
            } else {
                bar.lane
            };
            let bw = (a1 - a0) / (lanes_n as f64 + (lanes_n as f64 - 1.0) * gb + gg);
            let off = bw * gg / 2.0 + lane as f64 * bw * (1.0 + gb) + bw / 2.0;
            let mid = if horizontal { a1 - off } else { a0 + off };
            let v0 = if s.log && bar.v0 <= 0.0 { s.floor() } else { bar.v0 };
            let (p0, p1) = (ax.val(s, v0), ax.val(s, bar.v1));
            let len = p1 - p0;
            if len.abs() < 1e-9 {
                continue;
            }
            let (z0, z1) = row_z(row_of.get(bar.series).copied().unwrap_or(0));
            let zc = (z0 + z1) / 2.0;
            let (hw, hd) = (bw / 2.0, (z1 - z0) / 2.0);
            let (foot, end) = match v3.solid {
                Solid::Box | Solid::Cylinder => ((hw, hd), (hw, hd)),
                Solid::Cone | Solid::Pyramid => {
                    let (b0, b1) = stacks.iter().find(|x| x.0 == key_of(bar, p1 >= p0)).map(|x| (x.1, x.2)).unwrap_or((p0, p1));
                    let k = |p: f64| if (b1 - b0).abs() > 1e-12 { ((b1 - p) / (b1 - b0)).clamp(0.0, 1.0) } else { 0.0 };
                    ((hw * k(p0), hd * k(p0)), (hw * k(p1), hd * k(p1)))
                }
            };
            let up = if len >= 0.0 { ax.up() } else { -ax.up() };
            let mut it = solid_bev(ax.at(mid, p0, zc), up, len.abs(), ax.across(), Z, foot, end, v3.solid, bar.color, v3.bevel / 100.0);
            it.mark = Some((bar.series, bar.point));
            items.push(it);
            let fz = zc - hd * if matches!(v3.solid, Solid::Box) { 1.0 } else { 0.98 };
            bar_labels.push(BarLabel {
                series: bar.series,
                point: bar.point,
                value: bar.value,
                share: bar.share,
                color: cam.shade(bar.color, -Z, 0.0),
                outward: len >= 0.0,
                front: ax.at(mid, (p0 + p1) / 2.0, fz),
                front_end: ax.at(mid, p1, fz),
                front_base: ax.at(mid, p0, fz),
                ends: [ax.at(mid, p1, z0), ax.at(mid, p1, z1)],
            });
        }
        // Waterfall: dotted lines from each bar's end to the next bar, in front.
        if c.kind == ChartKind::Waterfall && c.connectors {
            let (z0, _) = row_z(0);
            for wp in plan.links.windows(2) {
                let ((i, v), (j, _)) = (wp[0], wp[1]);
                if j != i + 1 {
                    continue;
                }
                let (a0, a1) = ax.slot(i);
                let (b0, b1) = ax.slot(j);
                let bw_a = (a1 - a0) / (1.0 + gg);
                let bw_b = (b1 - b0) / (1.0 + gg);
                let from = a0 + bw_a * gg / 2.0 + bw_a;
                let to = b0 + bw_b * gg / 2.0;
                let y = ax.val(&s1, v);
                overlay.push(Line3 { pts: vec![ax.at(from.min(to), y, z0), ax.at(from.max(to), y, z0)], color: c.axis_color, width: 0.75, dash: Some((2.0, 2.0)) });
            }
        }
        // Lines as ribbons and areas as slabs.
        if !xy {
            for ls in &plan.lines {
                let s = s_of(ls.axis2);
                let (z0, z1) = row_z(row_of.get(ls.series).copied().unwrap_or(0));
                let level = ls.series as i32;
                let pts: Vec<Option<((f64, f64), (f64, f64))>> = ls
                    .pts
                    .iter()
                    .map(|q| {
                        q.map(|q| {
                            let (a, b) = ax.slot(q.x as usize);
                            let al = (a + b) / 2.0;
                            ((al, ax.val(s, q.y)), (al, ax.val(s, q.base)))
                        })
                    })
                    .collect();
                let t = (if ls.pareto { 1.8 } else { c.line_w }).max(0.5) * 1.7 * unit;
                for run in runs(&pts, c.missing == Missing::Connect) {
                    let top: Vec<(f64, f64)> = run.iter().map(|(_, q)| q.0).collect();
                    if ls.area {
                        let base_l: Vec<(f64, f64)> = run.iter().map(|(_, q)| q.1).collect();
                        let col = toward_white(ls.color, (1.0 - c.fill_opacity.clamp(0.05, 1.0)) * 0.6);
                        let mut it = slab(&ax, &line_points(&top, c.line), &line_points(&base_l, c.line), z0, z1, col);
                        it.level = level;
                        it.mark = Some((ls.series, usize::MAX));
                        if !it.faces.is_empty() {
                            items.push(it);
                        }
                        for (i, q) in &run {
                            if let Some(lp) = ls.pts[*i] {
                                point_labels.push((ls.series, *i, ax.at(q.0 .0, q.0 .1, z0), lp.value, lp.share, ls.color));
                            }
                        }
                        continue;
                    }
                    let kind = if ls.pareto { LineKind::Straight } else { c.line };
                    let lp = line_points(&top, kind);
                    let per = if kind == LineKind::Smooth { 10 } else if kind == LineKind::Stepped { 3 } else { 1 };
                    if lp.len() == 1 {
                        let mut it = solid(ax.at(lp[0].0, lp[0].1 - t / 2.0, (z0 + z1) / 2.0), ax.up(), t, ax.across(), Z, (t, (z1 - z0) / 2.0), (t, (z1 - z0) / 2.0), Solid::Box, ls.color);
                        it.level = level;
                        it.mark = Some((ls.series, run[0].0));
                        items.push(it);
                    }
                    for k in 0..lp.len().saturating_sub(1) {
                        let point = run[(k / per).min(run.len() - 1)].0;
                        let (a, b) = (lp[k], lp[k + 1]);
                        let mut it = if kind == LineKind::Stepped {
                            // Steps: flat pieces and upright ones, each a thin box.
                            let zc = (z0 + z1) / 2.0;
                            if (a.1 - b.1).abs() < 1e-9 {
                                let half = (b.0 - a.0).abs() / 2.0 + t / 2.0;
                                solid(ax.at((a.0 + b.0) / 2.0, a.1 - t / 2.0, zc), ax.up(), t, ax.across(), Z, (half, (z1 - z0) / 2.0), (half, (z1 - z0) / 2.0), Solid::Box, ls.color)
                            } else {
                                let (lo, hi) = (a.1.min(b.1) + t / 2.0, a.1.max(b.1) - t / 2.0);
                                if hi - lo < 1e-9 {
                                    continue;
                                }
                                solid(ax.at(a.0, lo, zc), ax.up(), hi - lo, ax.across(), Z, (t / 2.0, (z1 - z0) / 2.0), (t / 2.0, (z1 - z0) / 2.0), Solid::Box, ls.color)
                            }
                        } else {
                            ribbon(&ax, a, b, t, z0, z1, ls.color, k == 0, k + 2 == lp.len())
                        };
                        it.level = level;
                        it.mark = Some((ls.series, point));
                        items.push(it);
                    }
                    if !ls.pareto {
                        for (i, q) in &run {
                            if let Some(lpt) = ls.pts[*i] {
                                point_labels.push((ls.series, *i, ax.at(q.0 .0, q.0 .1 + t / 2.0, z0), lpt.value, lpt.share, ls.color));
                            }
                        }
                    }
                }
            }
        }
        // Points and bubbles as balls (and their joining lines).
        if xy {
            let biggest = plot.width().min(plot.height()) * 0.11 * c.bubble_scale.clamp(0.2, 3.0) * unit;
            let max_size = plan.lines.iter().filter(|l| l.bubbles).flat_map(|l| l.pts.iter().flatten().map(|q| q.size)).fold(0.0, f64::max);
            for ls in &plan.lines {
                let s = s_of(ls.axis2);
                let (z0, z1) = row_z(row_of.get(ls.series).copied().unwrap_or(0));
                let zc = (z0 + z1) / 2.0;
                let xw = |x: f64| sx.as_ref().map(|s| s.frac(x)).filter(|t| t.is_finite()).unwrap_or(0.0) * w;
                let pos: Vec<Option<V3>> = ls.pts.iter().map(|q| q.map(|q| V3::new(xw(q.x), ax.val(s, q.y), zc))).collect();
                if c.join && !ls.bubbles {
                    for run in runs(&pos, c.missing == Missing::Connect) {
                        let mut v: Vec<V3> = run.iter().map(|(_, p)| *p).collect();
                        v.sort_by(|a, b| a.x.total_cmp(&b.x));
                        for k in 0..v.len().saturating_sub(1) {
                            items.push(Item { over: vec![Line3 { pts: vec![v[k], v[k + 1]], color: ls.color, width: c.line_w, dash: None }], ..Default::default() }.bound());
                        }
                    }
                }
                for (i, (q, p)) in ls.pts.iter().zip(&pos).enumerate() {
                    let (Some(q), Some(p)) = (q, p) else { continue };
                    let r = if ls.bubbles {
                        (if max_size > 0.0 { (q.size / max_size).sqrt() * biggest } else { biggest * 0.5 }).max(1.5 * unit)
                    } else {
                        c.marker_size.max(2.0) / 2.0 * 1.3 * unit
                    };
                    let mut it = ball(*p, r, ls.color);
                    it.mark = Some((ls.series, i));
                    items.push(it);
                    if floor_on {
                        shadows.push((V3::new(p.x, 0.0, p.z), r));
                    }
                    point_labels.push((ls.series, i, *p + V3::new(0.0, r, 0.0), q.value, q.share, ls.color));
                }
            }
        }
        // Box and whisker: a block from the first to the third quartile, whiskers through it.
        for bx in &plan.boxes {
            let (a0, a1) = ax.slot(bx.slot);
            let (wb, cx) = ((a1 - a0) * 0.46, (a0 + a1) / 2.0);
            let (z0, z1) = row_z(0);
            let (zc, hd) = ((z0 + z1) / 2.0, (z1 - z0) / 2.0);
            let col = self.scolor(bx.series);
            let y = |v: f64| ax.val(&s1, v);
            let shape = if matches!(v3.solid, Solid::Cylinder | Solid::Cone) { Solid::Cylinder } else { Solid::Box };
            let (q1, q3) = (y(bx.q1), y(bx.q3));
            let mut it = solid(ax.at(cx, q1.min(q3), zc), ax.up(), (q3 - q1).abs().max(unit), ax.across(), Z, (wb / 2.0, hd), (wb / 2.0, hd), shape, col);
            let ink = c.ink;
            let lw = |pts: Vec<V3>, color: Rgba, width: f64| Line3 { pts, color, width, dash: None };
            it.under.push(lw(vec![ax.at(cx, y(bx.q1), zc), ax.at(cx, y(bx.lo), zc)], ink, 1.0));
            it.under.push(lw(vec![ax.at(cx - wb / 4.0, y(bx.lo), zc), ax.at(cx + wb / 4.0, y(bx.lo), zc)], ink, 1.0));
            it.over.push(lw(vec![ax.at(cx, y(bx.q3), zc), ax.at(cx, y(bx.hi), zc)], ink, 1.0));
            it.over.push(lw(vec![ax.at(cx - wb / 4.0, y(bx.hi), zc), ax.at(cx + wb / 4.0, y(bx.hi), zc)], ink, 1.0));
            let front = zc - hd;
            let on = ink_on(cam.shade(col, -Z, 0.0));
            it.over.push(lw(vec![ax.at(cx - wb / 2.0, y(bx.med), front), ax.at(cx + wb / 2.0, y(bx.med), front)], on, 1.6));
            if c.mean {
                let k = (wb * 0.12).clamp(2.5 * unit, 5.0 * unit);
                let m = y(bx.mean);
                it.over.push(lw(vec![ax.at(cx - k, m - k, front), ax.at(cx + k, m + k, front)], on, 1.3));
                it.over.push(lw(vec![ax.at(cx - k, m + k, front), ax.at(cx + k, m - k, front)], on, 1.3));
            }
            it.mark = Some((bx.series, 0));
            items.push(it.bound());
            for o in &bx.out {
                items.push(ball(ax.at(cx, y(*o), zc), 2.6 * unit, col));
            }
        }
        // Stock candles: blocks from the opening to the closing price, wicks through them.
        for cd in &plan.candles {
            let (a0, a1) = ax.slot(cd.slot);
            let cx = (a0 + a1) / 2.0;
            let wc = (a1 - a0) / (1.0 + gg);
            let rising = cd.close >= cd.open.unwrap_or(cd.close);
            let col = if rising { c.up } else { c.down };
            let y = |v: f64| ax.val(&s1, v);
            let (z0, z1) = row_z(0);
            let (zc, hd) = ((z0 + z1) / 2.0, (z1 - z0) / 2.0);
            let wick = |a: f64, b: f64| Line3 { pts: vec![ax.at(cx, a, zc), ax.at(cx, b, zc)], color: col, width: 1.2, dash: None };
            match cd.open {
                Some(o) => {
                    let lo = y(o).min(y(cd.close));
                    let hi = y(o).max(y(cd.close)).max(lo + unit);
                    let shape = if matches!(v3.solid, Solid::Cylinder | Solid::Cone) { Solid::Cylinder } else { Solid::Box };
                    let mut it = solid(ax.at(cx, lo, zc), ax.up(), hi - lo, ax.across(), Z, (wc / 2.0, hd), (wc / 2.0, hd), shape, col);
                    it.under.push(wick(y(cd.low), lo));
                    it.over.push(wick(hi, y(cd.high)));
                    it.mark = Some((3, cd.slot));
                    items.push(it.bound());
                }
                None => {
                    let tick = Line3 { pts: vec![ax.at(cx, y(cd.close), zc), ax.at(cx + wc / 2.0, y(cd.close), zc)], color: col, width: 1.5, dash: None };
                    items.push(Item { over: vec![wick(y(cd.low), y(cd.high)), tick], mark: Some((2, cd.slot)), ..Default::default() }.bound());
                }
            }
        }
        // Balls' shadows on the floor, then everything back to front.
        for (p, r) in &shadows {
            let pts: Vec<Point> = (0..24).map(|k| {
                let a = TAU * k as f64 / 24.0;
                cam.pt(*p + V3::new(r * a.cos(), 0.0, r * a.sin()))
            }).collect();
            self.fill(polygon(&pts), with_alpha(Rgba::BLACK, 0.1));
        }
        self.cast_shadows(&cam, &items);
        self.draw_items(&cam, &items);
        for l in &overlay {
            self.line3(&cam, l);
        }

        // The labels of the axes: values up the upright edge at the far left (the second axis at
        // the right), categories under the floor's front edge (bars: at the left).
        if c.y.show {
            for (v, s) in &t1 {
                let vv = ax.val(&s1, *v);
                if horizontal {
                    let p = cam.pt(V3::new(vv, 0.0, 0.0));
                    self.ptext(Part::YLabels, s, Point::new(p.x, p.y + 5.0 + lab * 0.95), lab, muted, false, 0.5, 0.0);
                } else {
                    let p = cam.pt(V3::new(leftmost.0, vv, leftmost.1));
                    self.ptext(Part::YLabels, s, Point::new(p.x - 6.0, base(p.y, lab)), lab, muted, false, 1.0, 0.0);
                }
            }
        }
        if let Some(sc) = &s2 {
            if c.y2.show {
                for (v, s) in &t2 {
                    let p = cam.pt(V3::new(rightmost.0, ax.val(sc, *v), rightmost.1));
                    self.ptext(Part::Y2Labels, s, Point::new(p.x + 6.0, base(p.y, lab)), lab, muted, false, 0.0, 0.0);
                }
            }
        }
        if c.x.show {
            if xy {
                if let Some(s) = &sx {
                    for (v, t) in &tx {
                        let x = s.frac(*v) * w;
                        if !x.is_finite() {
                            continue;
                        }
                        let p = cam.pt(V3::new(x, 0.0, 0.0));
                        self.ptext(Part::XLabels, t, Point::new(p.x, p.y + 5.0 + lab * 0.95), lab, muted, false, 0.5, 0.0);
                    }
                }
            } else {
                for (i, l) in plan.labels.iter().enumerate() {
                    if every > 1 && i % every != 0 {
                        continue;
                    }
                    let (a, b) = ax.slot(i);
                    let mid = (a + b) / 2.0;
                    if horizontal {
                        let y = cam.pt(V3::new(0.0, mid, dd / 2.0)).y;
                        let x = cam.pt(V3::new(leftmost.0, mid, leftmost.1)).x;
                        let t = self.fit_text(l, lab, cap);
                        self.ptext(Part::XLabels, &t, Point::new(x - 7.0, base(y, lab)), lab, muted, false, 1.0, 0.0);
                    } else if angle == 0.0 {
                        let p = cam.pt(V3::new(mid, 0.0, 0.0));
                        self.ptext(Part::XLabels, l, Point::new(p.x, p.y + 5.0 + lab * 0.95), lab, muted, false, 0.5, 0.0);
                    } else {
                        let p = cam.pt(V3::new(mid, 0.0, 0.0));
                        let t = self.fit_text(l, lab, cap);
                        let ar = angle.to_radians();
                        self.ptext(Part::XLabels, &t, Point::new(p.x + lab * 0.35 * ar.sin(), p.y + 5.0 + lab * 0.35 * ar.cos()), lab, muted, false, 1.0, -ar);
                    }
                }
            }
            // The rows' series along the floor's receding side.
            if own_rows {
                let right_side = cam.pt(V3::new(w, 0.0, dd)).x >= cam.pt(V3::new(w, 0.0, 0.0)).x;
                let xe = if right_side { w } else { 0.0 };
                // Each at its row, moved down out of the way of the one above when rows are close.
                let mut names: Vec<(Point, String)> = (0..ns)
                    .map(|s| {
                        let (z0, z1) = row_z(row_of[s]);
                        (cam.pt(V3::new(xe, 0.0, (z0 + z1) / 2.0)), self.fit_text(&c.series[s].name, lab, (depth_w - 10.0).max(lab * 3.0)))
                    })
                    .collect();
                names.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
                let mut last = f64::NEG_INFINITY;
                for (p, t) in names {
                    let y = p.y.max(last + lab * 1.15);
                    last = y;
                    self.ptext(Part::XLabels, &t, Point::new(if right_side { p.x + 6.0 } else { p.x - 6.0 }, base(y, lab)), lab, muted, false, if right_side { 0.0 } else { 1.0 }, 0.0);
                }
            }
        }
        // The axes' titles.
        let tsize = c.size * 0.95;
        if !c.x.title.is_empty() {
            if horizontal {
                self.ptext(Part::XTitle, &c.x.title, Point::new(area.x0 + tsize * 0.75 + tsize * 0.35, plot.center().y), tsize, muted, false, 0.5, -FRAC_PI_2);
            } else {
                self.ptext(Part::XTitle, &c.x.title, Point::new(plot.center().x, area.y1 - tsize * 0.3), tsize, muted, false, 0.5, 0.0);
            }
        }
        if !c.y.title.is_empty() {
            if horizontal {
                self.ptext(Part::YTitle, &c.y.title, Point::new(plot.center().x, area.y1 - tsize * 0.3), tsize, muted, false, 0.5, 0.0);
            } else {
                self.ptext(Part::YTitle, &c.y.title, Point::new(area.x0 + tsize * 0.75 + tsize * 0.35, plot.center().y), tsize, muted, false, 0.5, -FRAC_PI_2);
            }
        }
        if s2.is_some() && !c.y2.title.is_empty() {
            self.ptext(Part::Y2Title, &c.y2.title, Point::new(area.x1 - tsize * 0.75 - tsize * 0.35, plot.center().y), tsize, muted, false, 0.5, FRAC_PI_2);
        }
        // Data labels.
        if labels_on {
            for bl in &bar_labels {
                let t = self.label_text(bl.series, bl.point, bl.value, bl.share);
                if t.is_empty() {
                    continue;
                }
                let part = Part::PointValue(bl.series as u32, bl.point as u32);
                let lab = self.psize(part, lab);
                let tw = self.ptw(part, &t, lab, false);
                let pos = match c.label_pos {
                    LabelPos::Auto => {
                        if plan.stacked {
                            LabelPos::Center
                        } else {
                            LabelPos::Outside
                        }
                    }
                    // (In 3D a bubble's label goes outside.)
                    LabelPos::Callout => LabelPos::Outside,
                    p => p,
                };
                let (fc, fe, fb) = (cam.pt(bl.front), cam.pt(bl.front_end), cam.pt(bl.front_base));
                let len = fe.distance(fb);
                let fits = if horizontal { tw + 6.0 <= len } else { lab * 1.3 <= len };
                let pos = if pos != LabelPos::Outside && !fits { LabelPos::Outside } else { pos };
                let col = if pos == LabelPos::Outside { c.ink } else { ink_on(bl.color) };
                let ends = [cam.pt(bl.ends[0]), cam.pt(bl.ends[1])];
                if horizontal {
                    let (x, align) = match (pos, bl.outward) {
                        (LabelPos::Outside, true) => (ends[0].x.max(ends[1].x) + 4.0, 0.0),
                        (LabelPos::Outside, false) => (ends[0].x.min(ends[1].x) - 4.0, 1.0),
                        (LabelPos::InsideEnd, true) => (fe.x - 4.0, 1.0),
                        (LabelPos::InsideEnd, false) => (fe.x + 4.0, 0.0),
                        (LabelPos::InsideBase, true) => (fb.x + 4.0, 0.0),
                        (LabelPos::InsideBase, false) => (fb.x - 4.0, 1.0),
                        _ => (fc.x, 0.5),
                    };
                    self.ptext(part, &t, Point::new(x, base(fc.y, lab)), lab, col, false, align, 0.0);
                } else {
                    let top_y = ends[0].y.min(ends[1].y);
                    let bottom_y = ends[0].y.max(ends[1].y);
                    let (x, y) = match (pos, bl.outward) {
                        (LabelPos::Outside, true) => ((ends[0].x + ends[1].x) / 2.0, top_y - 4.0),
                        (LabelPos::Outside, false) => (fe.x, bottom_y.max(fe.y) + lab + 2.0),
                        (LabelPos::InsideEnd, true) => (fe.x, fe.y + lab + 3.0),
                        (LabelPos::InsideEnd, false) => (fe.x, fe.y - 4.0),
                        (LabelPos::InsideBase, true) => (fb.x, fb.y - 4.0),
                        (LabelPos::InsideBase, false) => (fb.x, fb.y + lab + 3.0),
                        _ => (fc.x, base(fc.y, lab)),
                    };
                    self.ptext(part, &t, Point::new(x, y), lab, col, false, 0.5, 0.0);
                }
            }
            for (s, i, anchor, v, share, _) in point_labels {
                let t = self.label_text(s, i, v, share);
                if t.is_empty() {
                    continue;
                }
                let part = Part::PointValue(s as u32, i as u32);
                let lab = self.psize(part, lab);
                let p = cam.pt(anchor);
                let (at, align) = match c.label_pos {
                    LabelPos::Center => (Point::new(p.x, base(p.y, lab)), 0.5),
                    LabelPos::InsideBase => (Point::new(p.x, p.y + lab + 4.0), 0.5),
                    LabelPos::InsideEnd => (Point::new(p.x + 5.0, base(p.y, lab)), 0.0),
                    _ => (Point::new(p.x, p.y - 4.0), 0.5),
                };
                self.ptext(part, &t, at, lab, c.ink, false, align, 0.0);
            }
        }
    }
}

/// A piece of a ring lying on the floor (src/chartmore.rs's kinds in 3D): its centre, angles and
/// radii, colour, what a click on it picks, which of its walls and cut ends show, and whether its
/// top is edged in white.
struct Slab {
    ctr: (f64, f64),
    a0: f64,
    a1: f64,
    ri: f64,
    ro: f64,
    col: Rgba,
    mark: Option<(usize, usize)>,
    outer: bool,
    inner: bool,
    cut0: bool,
    cut1: bool,
    edge: bool,
}

/// A slice of a pie or a ring in 3D.
struct Wedge {
    series: usize,
    point: usize,
    a0: f64,
    a1: f64,
    ro: f64,
    ri: f64,
    ctr: (f64, f64),
    col: Rgba,
    /// Away from its neighbours (its cut sides show).
    apart: bool,
    outer: bool,
    innermost: bool,
    value: f64,
    total: f64,
    ring: usize,
    /// Its label goes outside.
    out_label: bool,
}

impl B<'_> {
    // -- Pie and donut: thick slices lying on the floor

    fn pie3d(&mut self, area: Rect, donut: bool) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let n = c.rows();
        let rings: Vec<usize> = if donut { (0..c.series.len()).filter(|s| (0..n).any(|i| c.value(*s, i).is_some_and(|v| v > 0.0))).collect() } else { vec![0] };
        let values = |s: usize| -> Vec<(usize, f64)> { (0..n).filter_map(|i| c.value(s, i).filter(|v| *v > 0.0).map(|v| (i, v))).collect() };
        let first = rings.first().map(|s| values(*s)).unwrap_or_default();
        let lab = c.size * 0.92;
        let muted = self.muted();
        if first.is_empty() {
            self.text("Un circular necesita valores positivos", Point::new(area.center().x, base(area.center().y, lab)), lab, muted, false, 0.5, 0.0);
            return;
        }
        let labels_on = c.show_values || c.show_percent || c.show_category || c.show_series;
        let total0: f64 = first.iter().map(|x| x.1).sum();
        let outside: Vec<bool> = first
            .iter()
            .map(|(_, v)| {
                labels_on
                    && match c.label_pos {
                        LabelPos::Outside | LabelPos::Callout => true,
                        LabelPos::Auto => v / total0 * TAU < 0.42,
                        _ => false,
                    }
            })
            .collect();
        let widest_out = first
            .iter()
            .zip(&outside)
            .filter(|(_, o)| **o)
            .map(|((i, v), _)| self.pie_label(rings[0], *i, *v, total0).iter().map(|l| self.tw(l, lab, false)).fold(0.0, f64::max))
            .fold(0.0, f64::max);
        let any_out = outside.iter().any(|x| *x);
        // The pie's room: the area less the labels outside it.
        let mut room = Rect::new(area.x0 + 2.0, area.y0 + 2.0, area.x1 - 2.0, area.y1 - 2.0);
        if any_out {
            room = Rect::new(area.x0 + widest_out + lab * 2.4, area.y0 + lab * 1.4, area.x1 - widest_out - lab * 2.4, area.y1 - lab * 1.4);
        }
        if room.width() < area.width() * 0.3 || room.height() < area.height() * 0.3 {
            let k: f64 = 0.35;
            room = Rect::from_center_size(area.center(), (area.width() * (1.0 - k).max(room.width() / area.width().max(1e-9)), area.height() * (1.0 - k).max(room.height() / area.height().max(1e-9))));
        }
        let r = 100.0;
        let pulled_any = c.pulled.iter().any(|x| *x);
        let explode = c.explode.clamp(0.0, 0.5);
        let reach = r * (1.0 + explode + if pulled_any { 0.08 } else { 0.0 });
        let hh = r * 0.22 * (v3.depth / 100.0).clamp(0.05, 5.0);
        let inner = if donut { r * c.hole.clamp(0.1, 0.92) } else { 0.0 };
        let thick = (r - inner) / rings.len().max(1) as f64;
        let start = -FRAC_PI_2 + c.start_angle.to_radians();
        let dir = if c.clockwise { 1.0 } else { -1.0 };
        let mut cam = Cam::new(&v3, V3::new(0.0, hh / 2.0, 0.0), (reach * reach + hh * hh / 4.0).sqrt(), Y);
        let rim: Vec<V3> = (0..72)
            .flat_map(|k| {
                let a = TAU * k as f64 / 72.0;
                [V3::new(reach * a.cos(), 0.0, reach * a.sin()), V3::new(reach * a.cos(), hh, reach * a.sin())]
            })
            .collect();
        cam.fit(&rim, room);
        let pie_box = {
            let pts: Vec<Point> = rim.iter().map(|p| cam.pt(*p)).collect();
            pts.iter().skip(1).fold(Rect::from_points(pts[0], pts[0]), |r, p| r.union_pt(*p))
        };
        // Its shadow on the floor, under it.
        let top: Vec<V3> = rim.iter().filter(|p| p.y > 0.0).copied().collect();
        self.cast_shadows(&cam, &[Item { faces: vec![Face::new(top, Y, Rgba::BLACK)], ..Default::default() }]);
        let at = |ctr: (f64, f64), a: f64, rr: f64, y: f64| V3::new(ctr.0 + rr * a.cos(), y, ctr.1 - rr * a.sin());
        // The slices, ring by ring.
        let mut wedges: Vec<Wedge> = vec![];
        for (k, &s) in rings.iter().enumerate() {
            let r_out = r - k as f64 * thick;
            let r_in = if donut { (r_out - thick).max(inner) } else { 0.0 };
            let vals = values(s);
            let total: f64 = vals.iter().map(|x| x.1).sum();
            if total <= 0.0 {
                continue;
            }
            let first_w = wedges.len();
            let mut a = start;
            for (j, (i, v)) in vals.iter().enumerate() {
                let sweep = v / total * TAU;
                let (a0, a1) = if dir > 0.0 { (a, a + sweep) } else { (a - sweep, a) };
                a += dir * sweep;
                let mid = (a0 + a1) / 2.0;
                let pulled = c.pulled.get(*i).copied().unwrap_or(false);
                let off = (explode + if pulled { 0.08 } else { 0.0 }) * r;
                wedges.push(Wedge {
                    series: s,
                    point: *i,
                    a0,
                    a1,
                    ro: r_out,
                    ri: r_in,
                    ctr: (mid.cos() * off, -mid.sin() * off),
                    col: self.pcolor(*i),
                    apart: explode > 0.0 || pulled,
                    outer: k == 0,
                    innermost: k + 1 == rings.len(),
                    value: *v,
                    total,
                    ring: k,
                    out_label: k == 0 && outside.get(j).copied().unwrap_or(false),
                });
            }
            // A slice next to one pulled out shows its cut side too.
            let m = wedges.len() - first_w;
            if m > 1 {
                let pulled: Vec<bool> = wedges[first_w..].iter().map(|w| c.pulled.get(w.point).copied().unwrap_or(false)).collect();
                for q in 0..m {
                    if pulled[(q + 1) % m] || pulled[(q + m - 1) % m] {
                        wedges[first_w + q].apart = true;
                    }
                }
            }
        }
        // Their sides, the farthest first: the hole's wall, the cuts, the rim.
        let mut sides: Vec<(f64, usize)> = wedges.iter().enumerate().map(|(k, w)| (cam.depth(at(w.ctr, (w.a0 + w.a1) / 2.0, (w.ro + w.ri) / 2.0, hh / 2.0)), k)).collect();
        sides.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, k) in &sides {
            let w = &wedges[*k];
            let whole = w.a1 - w.a0 >= TAU - 1e-6;
            if w.ri > 0.0 && w.innermost {
                self.curved_wall(&cam, w.ctr, w.a0, w.a1, w.ri, hh, -1.0, w.col, !whole);
            }
            if w.apart && !whole {
                for (a, nrm) in [(w.a0, V3::new(w.a0.sin(), 0.0, w.a0.cos())), (w.a1, V3::new(-w.a1.sin(), 0.0, -w.a1.cos()))] {
                    let quad = vec![at(w.ctr, a, w.ri, 0.0), at(w.ctr, a, w.ro, 0.0), at(w.ctr, a, w.ro, hh), at(w.ctr, a, w.ri, hh)];
                    if cam.faces(centroid(&quad), nrm) {
                        let pts: Vec<Point> = quad.iter().map(|p| cam.pt(*p)).collect();
                        let col = cam.shade(w.col, nrm, 0.0);
                        self.stroke(polygon(&pts), col, 0.4, None);
                        self.fill(polygon(&pts), col);
                    }
                }
            }
            if w.outer {
                self.curved_wall(&cam, w.ctr, w.a0, w.a1, w.ro, hh, 1.0, w.col, !whole);
            }
        }
        // Their tops, edged in white as the flat chart's slices.
        let mut tops: Vec<(f64, usize)> = wedges.iter().enumerate().map(|(k, w)| (cam.depth(at(w.ctr, (w.a0 + w.a1) / 2.0, (w.ro + w.ri) / 2.0, hh)), k)).collect();
        tops.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut inside_labels: Vec<(Point, Vec<String>, Rgba, Part)> = vec![];
        let mut outer_labels: Vec<(f64, Point, Vec<String>, Part)> = vec![];
        for (_, k) in &tops {
            let w = &wedges[*k];
            let m = ((w.a1 - w.a0) / 3f64.to_radians()).ceil().max(1.0) as usize;
            let arc = |rr: f64, rev: bool| -> Vec<Point> {
                (0..=m)
                    .map(|q| {
                        let q = if rev { m - q } else { q };
                        cam.pt(at(w.ctr, w.a0 + (w.a1 - w.a0) * q as f64 / m as f64, rr, hh))
                    })
                    .collect()
            };
            let whole = w.a1 - w.a0 >= TAU - 1e-6;
            let path = if whole {
                let mut p = polygon(&arc(w.ro, false));
                if w.ri > 0.0 {
                    for el in polygon(&arc(w.ri, true)).elements() {
                        p.push(*el);
                    }
                }
                p
            } else {
                let mut pts = arc(w.ro, false);
                if w.ri > 0.0 {
                    pts.extend(arc(w.ri, true));
                } else {
                    pts.push(cam.pt(at(w.ctr, 0.0, 0.0, hh)));
                }
                polygon(&pts)
            };
            let col = cam.shade(w.col, Y, 0.0);
            self.fill(path.clone(), col);
            self.stroke(path.clone(), Rgba::WHITE, 1.0, None);
            self.marks.push(Mark { series: w.series, point: w.point, path });
            if !labels_on {
                continue;
            }
            let lines = self.pie_label(w.series, w.point, w.value, w.total);
            if lines.is_empty() {
                continue;
            }
            let mid = (w.a0 + w.a1) / 2.0;
            let part = Part::PointValue(w.series as u32, w.point as u32);
            if w.out_label {
                outer_labels.push((mid, cam.pt(at(w.ctr, mid, w.ro, hh)), lines, part));
            } else {
                let rr = if donut || rings.len() > 1 { (w.ro + w.ri) / 2.0 } else { w.ro * 0.64 };
                inside_labels.push((cam.pt(at(w.ctr, mid, rr, hh)), lines, col, part));
            }
            let _ = w.ring;
        }
        let lh = lab * 1.2;
        for (p, lines, col, part) in inside_labels {
            let lab = self.psize(part, lab);
            let lh = lab * 1.2;
            let y0 = p.y - (lines.len() as f64 - 1.0) * lh / 2.0;
            for (m, l) in lines.iter().enumerate() {
                self.ptext(part, l, Point::new(p.x, base(y0 + m as f64 * lh, lab)), lab, ink_on(col), false, 0.5, 0.0);
            }
        }
        // Labels outside, each side in order and apart, with lines to their slices.
        for right in [true, false] {
            let mut side: Vec<(f64, f64, Point, Vec<String>, Part)> = outer_labels
                .iter()
                .filter(|(m, _, _, _)| (m.cos() >= 0.0) == right)
                .map(|(m, e, l, p)| (cam.pt(at((0.0, 0.0), *m, reach * 1.08, hh / 2.0)).y, *m, *e, l.clone(), *p))
                .collect();
            side.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut last = f64::NEG_INFINITY;
            for it in side.iter_mut() {
                let h = it.3.len() as f64 * lh;
                let top = it.0 - h / 2.0;
                if top < last {
                    it.0 += last - top;
                }
                last = it.0 + h / 2.0 + 2.0;
            }
            let mut floor = area.y1;
            for it in side.iter_mut().rev() {
                let h = it.3.len() as f64 * lh;
                if it.0 + h / 2.0 > floor {
                    it.0 = floor - h / 2.0;
                }
                floor = it.0 - h / 2.0 - 2.0;
            }
            for (y, m, edge, lines, part) in side {
                let x_text = if right { pie_box.x1 + lab * 1.4 } else { pie_box.x0 - lab * 1.4 };
                if c.leader {
                    let bx = cam.pt(at((0.0, 0.0), m, reach + lab * 0.6 / cam.s.max(1e-9), hh)).x;
                    let mut p = BezPath::new();
                    p.move_to(edge);
                    p.line_to(Point::new(bx, y));
                    p.line_to(Point::new(x_text + if right { -3.0 } else { 3.0 }, y));
                    self.stroke(p, muted, 0.75, None);
                }
                let y0 = y - (lines.len() as f64 - 1.0) * lh / 2.0;
                for (k, l) in lines.iter().enumerate() {
                    self.ptext(part, l, Point::new(x_text, base(y0 + k as f64 * lh, lab)), lab, c.ink, false, if right { 0.0 } else { 1.0 }, 0.0);
                }
            }
        }
        if donut && c.hole_total && rings.len() == 1 && inner * cam.s > lab * 3.0 {
            let t = self.fmt(total0);
            let p = cam.pt(V3::new(0.0, hh, 0.0));
            let size = (inner * cam.s * 0.42).min(c.size * 2.4);
            self.ptext(Part::Total, &t, Point::new(p.x, p.y + size * 0.3), size, c.ink, true, 0.5, 0.0);
            self.ptext(Part::Total, "Total", Point::new(p.x, p.y + size * 0.3 + lab * 1.3), lab, muted, false, 0.5, 0.0);
        }
    }

    // -- Funnel: its stages stacked as solids

    fn funnel3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let n = c.rows();
        let lab = c.size * 0.92;
        let vals: Vec<f64> = (0..n).map(|i| c.value(0, i).unwrap_or(0.0).abs()).collect();
        let max = vals.iter().cloned().fold(0.0, f64::max);
        if max <= 0.0 || n == 0 {
            return;
        }
        let catw = if c.x.show { (0..n).map(|i| self.tw(&c.category(i), lab, false)).fold(0.0, f64::max).min(area.width() * 0.3) } else { 0.0 };
        let plot = Rect::new(area.x0 + if c.x.show { catw + 10.0 } else { 0.0 }, area.y0, area.x1, area.y1);
        let wmax = plot.width().max(10.0);
        let hall = plot.height().max(10.0);
        let hs = hall / n as f64;
        let gg = c.group_gap.max(0.0) / 100.0;
        let gap = (hs * gg / (1.0 + gg)).min(hs * 0.6);
        let dk = (v3.depth / 100.0).clamp(0.05, 10.0);
        let taper = matches!(v3.solid, Solid::Cone | Solid::Pyramid);
        let widths: Vec<f64> = vals.iter().map(|v| (v / max * wmax).max(1.0)).collect();
        // Round and pyramid stages are as deep as they are wide; blocks keep a depth of their
        // own (a wide block as deep as it is wide would show mostly its top).
        let deep = |w: f64| (if v3.solid == Solid::Box { w.min(wmax * 0.3) } else { w }) / 2.0 * dk;
        let mut items = vec![];
        let mut stages = vec![];
        for i in 0..n {
            let wt = widths[i];
            let wb = if taper { widths.get(i + 1).copied().unwrap_or(wt * 0.55).min(wt) } else { wt };
            let y1 = hall - i as f64 * hs - gap / 2.0;
            let y0 = hall - (i + 1) as f64 * hs + gap / 2.0;
            let col = if c.vary { self.pcolor(i) } else { self.scolor(0) };
            let mut it = solid_bev(V3::new(0.0, y0, 0.0), Y, (y1 - y0).max(0.5), X, Z, (wb / 2.0, deep(wb)), (wt / 2.0, deep(wt)), v3.solid, col, v3.bevel / 100.0);
            it.mark = Some((0, i));
            items.push(it);
            stages.push((i, (y0 + y1) / 2.0, (wt + wb) / 4.0, deep((wt + wb) / 2.0), col));
        }
        let radius = ((wmax / 2.0).powi(2) * (1.0 + dk * dk) + (hall / 2.0).powi(2)).sqrt();
        let mut cam = Cam::new(&v3, V3::new(0.0, hall / 2.0, 0.0), radius, -Z);
        let pts: Vec<V3> = items.iter().flat_map(|it| it.corners()).collect();
        cam.fit(&pts, plot);
        self.cast_shadows(&cam, &items);
        self.draw_items(&cam, &items);
        let first = vals.first().copied().unwrap_or(0.0);
        for (i, ym, hw, hd, col) in stages {
            let v = vals[i];
            let (l, r) = (cam.pt(V3::new(-hw, ym, -hd)), cam.pt(V3::new(hw, ym, -hd)));
            let right_x = [V3::new(hw, ym, -hd), V3::new(hw, ym, hd), V3::new(-hw, ym, hd), V3::new(-hw, ym, -hd)].iter().map(|p| cam.pt(*p).x).fold(f64::NEG_INFINITY, f64::max);
            let share = (first > 0.0).then(|| v / first * 100.0);
            let t = self.label_text(0, i, v, share);
            if !t.is_empty() {
                let part = Part::PointValue(0, i as u32);
                let tw = self.ptw(part, &t, lab, false);
                let front = cam.shade(col, -Z, 0.0);
                if tw + 8.0 <= (r.x - l.x).abs() {
                    self.ptext(part, &t, Point::new((l.x + r.x) / 2.0, base((l.y + r.y) / 2.0, lab)), lab, ink_on(front), false, 0.5, 0.0);
                } else {
                    self.ptext(part, &t, Point::new(right_x + 5.0, base((l.y + r.y) / 2.0, lab)), lab, c.ink, false, 0.0, 0.0);
                }
            }
            if c.x.show {
                let t = self.fit_text(&c.category(i), lab, catw);
                let m = self.muted();
                self.ptext(Part::XLabels, &t, Point::new(plot.x0 - 8.0, base(cam.pt(V3::new(0.0, ym, 0.0)).y, lab)), lab, m, false, 1.0, 0.0);
            }
        }
    }

    // -- Treemap: blocks as tall as their values, on the floor

    fn treemap3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let n = c.rows();
        let lab = c.size * 0.92;
        let mut vals: Vec<(usize, f64)> = (0..n).filter_map(|i| c.value(0, i).filter(|v| *v > 0.0).map(|v| (i, v))).collect();
        vals.sort_by(|a, b| b.1.total_cmp(&a.1));
        let Some(&(_, max)) = vals.first() else { return };
        let total: f64 = vals.iter().map(|x| x.1).sum();
        let wf = 1000.0;
        let pitch = v3.pitch.clamp(5.0, 89.0).to_radians();
        let df = (wf * area.height() / area.width().max(1e-9) / pitch.sin().max(0.3)).clamp(wf * 0.25, wf * 3.0);
        let hmax = wf.min(df) * 0.2 * (v3.depth / 100.0).clamp(0.05, 5.0);
        let gap = wf * 0.003;
        let mut items = vec![];
        let mut tops = vec![];
        for (i, r) in squarify(&vals, Rect::new(0.0, 0.0, wf, df)) {
            let v = c.value(0, i).unwrap_or(0.0);
            let hb = (v / max * hmax).max(hmax * 0.04);
            let (x0, x1) = (r.x0 + gap, (r.x1 - gap).max(r.x0 + gap * 1.5));
            let (z0, z1) = (df - r.y1 + gap, (df - r.y0 - gap).max(df - r.y1 + gap * 1.5));
            let col = self.pcolor(i);
            let mut it = solid_bev(V3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0), Y, hb, X, Z, ((x1 - x0) / 2.0, (z1 - z0) / 2.0), ((x1 - x0) / 2.0, (z1 - z0) / 2.0), Solid::Box, col, v3.bevel / 100.0);
            it.mark = Some((0, i));
            items.push(it);
            tops.push((i, v, [V3::new(x0, hb, z0), V3::new(x1, hb, z0), V3::new(x1, hb, z1), V3::new(x0, hb, z1)], col));
        }
        let radius = (wf * wf + df * df + hmax * hmax).sqrt() / 2.0;
        let mut cam = Cam::new(&v3, V3::new(wf / 2.0, hmax / 2.0, df / 2.0), radius, Y);
        let mut pts: Vec<V3> = items.iter().flat_map(|it| it.corners()).collect();
        pts.extend([V3::new(0.0, 0.0, 0.0), V3::new(wf, 0.0, 0.0), V3::new(0.0, 0.0, df), V3::new(wf, 0.0, df)]);
        cam.fit(&pts, area);
        if v3.floor && cam.faces(V3::new(wf / 2.0, 0.0, df / 2.0), Y) {
            let f: Vec<Point> = [V3::new(0.0, 0.0, 0.0), V3::new(wf, 0.0, 0.0), V3::new(wf, 0.0, df), V3::new(0.0, 0.0, df)].iter().map(|p| cam.pt(*p)).collect();
            self.fill(polygon(&f), with_alpha(c.ink, 0.06));
        }
        self.cast_shadows(&cam, &items);
        self.draw_items(&cam, &items);
        for (i, v, q, col) in tops {
            let pts: Vec<Point> = q.iter().map(|p| cam.pt(*p)).collect();
            let bb = pts.iter().skip(1).fold(Rect::from_points(pts[0], pts[0]), |r, p| r.union_pt(*p));
            if !cam.faces(q[0], Y) || bb.width() < lab * 3.0 || bb.height() < lab * 1.5 {
                continue;
            }
            let ink = ink_on(cam.shade(col, Y, 0.0));
            let ctr = bb.center();
            let name = self.fit_text(&c.category(i), lab, bb.width() * 0.8);
            let two = bb.height() > lab * 2.8 && (c.show_values || c.show_percent);
            let y = if two { ctr.y - lab * 0.15 } else { base(ctr.y, lab) };
            self.ptext(Part::XLabels, &name, Point::new(ctr.x, y), lab, ink, true, 0.5, 0.0);
            if two {
                let mut parts = vec![];
                if c.show_values {
                    parts.push(self.fmt(v));
                }
                if c.show_percent && total > 0.0 {
                    parts.push(self.pct(v / total * 100.0));
                }
                let part = Part::PointValue(0, i as u32);
                let t = self.fit_part(part, &parts.join(" · "), lab, false, bb.width() * 0.8);
                self.ptext(part, &t, Point::new(ctr.x, ctr.y + lab * 1.05), lab, with_alpha(ink, 0.85), false, 0.5, 0.0);
            }
        }
    }

    // -- Radar: the web on the floor, each series a plate above it

    fn radar3d(&mut self, area: Rect) {
        let c = self.c;
        let v3 = c.view3d.clone();
        let n = c.rows();
        let lab = c.size * 0.92;
        let muted = self.muted();
        if n < 3 {
            self.text("Un gráfico radial necesita tres categorías o más", Point::new(area.center().x, base(area.center().y, lab)), lab, muted, false, 0.5, 0.0);
            return;
        }
        let widest = (0..n).map(|i| self.tw(&c.category(i), lab, false)).fold(0.0, f64::max).min(area.width() * 0.25);
        let room = Rect::new(area.x0 + widest + 10.0, area.y0 + lab * 1.6, (area.x1 - widest - 10.0).max(area.x0 + widest + 30.0), (area.y1 - lab * 1.6).max(area.y0 + lab * 1.6 + 20.0));
        let mut range = None;
        for s in 0..c.series.len() {
            for i in 0..n {
                if let Some(v) = c.value(s, i) {
                    grow(&mut range, v);
                }
            }
        }
        let (lo, hi) = range.unwrap_or((0.0, 1.0));
        let sc = Scale::new(lo.min(0.0), hi, &Axis { log: false, ..c.y.clone() }, room.width().min(room.height()) / 2.0, true);
        let rr = 100.0;
        let turn = if c.x.reverse { -1.0 } else { 1.0 };
        let ang = |i: usize| -FRAC_PI_2 + turn * i as f64 * TAU / n as f64;
        let at = |i: usize, t: f64, y: f64| V3::new(rr * t * ang(i).cos(), y, -rr * t * ang(i).sin());
        let ns = c.series.len();
        let t = rr * 0.045 * (v3.depth / 100.0).clamp(0.05, 5.0);
        let step = t * 2.6;
        let top_y = ns as f64 * step;
        let mut cam = Cam::new(&v3, V3::new(0.0, top_y / 2.0, 0.0), (rr * rr + top_y * top_y / 4.0).sqrt(), Y);
        let mut rim: Vec<V3> = (0..48).flat_map(|k| {
            let a = TAU * k as f64 / 48.0;
            [V3::new(rr * a.cos(), 0.0, rr * a.sin()), V3::new(rr * a.cos(), top_y, rr * a.sin())]
        }).collect();
        rim.push(V3::new(0.0, top_y, 0.0));
        cam.fit(&rim, room);
        // The web.
        let grid = c.grid_color;
        if c.y.grid {
            for tk in sc.ticks() {
                let f = sc.frac(tk);
                if !(f * rr > 0.5) {
                    continue;
                }
                let pts: Vec<Point> = if c.radar_round {
                    (0..72).map(|q| {
                        let a = TAU * q as f64 / 72.0;
                        cam.pt(V3::new(rr * f * a.cos(), 0.0, rr * f * a.sin()))
                    }).collect()
                } else {
                    (0..n).map(|i| cam.pt(at(i, f, 0.0))).collect()
                };
                self.stroke(polygon(&pts), grid, 0.75, None);
            }
        }
        if c.x.grid || c.x.line {
            for i in 0..n {
                self.seg(cam.pt(at(i, 0.0, 0.0)), cam.pt(at(i, 1.0, 0.0)), grid, 0.75);
            }
        }
        if c.y.show {
            for tk in sc.ticks() {
                let p = cam.pt(at(0, sc.frac(tk), 0.0));
                let s = c.number.format(tk, sc.decimals());
                self.ptext(Part::YLabels, &s, Point::new(p.x + 4.0, base(p.y, lab * 0.85)), lab * 0.85, muted, false, 0.0, 0.0);
            }
        }
        // The plates, one above another.
        let mut items = vec![];
        let mut corners: Vec<(usize, Vec<V3>)> = vec![];
        for s in 0..ns {
            let col = self.scolor(s);
            let y0 = s as f64 * step;
            let pts3: Vec<V3> = (0..n).map(|i| at(i, sc.frac(c.value(s, i).unwrap_or(sc.lo)).clamp(0.0, 1.1), y0 + t)).collect();
            let pts: Vec<(f64, f64)> = pts3.iter().map(|p| (p.x, p.z)).collect();
            let top = if c.radar_fill { with_alpha(col, c.fill_opacity.clamp(0.05, 1.0).max(0.4)) } else { with_alpha(col, 0.16) };
            let mut it = plate(&pts, y0, y0 + t, col, top);
            it.mark = Some((s, usize::MAX));
            if !it.faces.is_empty() {
                items.push(it);
            }
            corners.push((s, pts3));
        }
        self.cast_shadows(&cam, &items);
        self.draw_items(&cam, &items);
        for (s, pts) in &corners {
            let col = self.scolor(*s);
            let p2: Vec<Point> = pts.iter().map(|p| cam.pt(*p)).collect();
            self.stroke(polygon(&p2), col, c.line_w.min(2.0), None);
            for (i, p) in p2.iter().enumerate() {
                if c.marker != Marker::None {
                    self.fill(marker_path(c.marker, *p, c.marker_size * 0.85), col);
                }
                if c.show_values || c.show_category || c.show_series {
                    if let Some(v) = c.value(*s, i) {
                        let t = self.label_text(*s, i, v, None);
                        self.ptext(Part::PointValue(*s as u32, i as u32), &t, Point::new(p.x, p.y - 5.0), lab * 0.9, c.ink, false, 0.5, 0.0);
                    }
                }
            }
        }
        if c.x.show {
            for i in 0..n {
                let a = ang(i);
                let p = cam.pt(at(i, 1.0, 0.0));
                let q = cam.pt(at(i, 1.18, 0.0));
                let d = q - p;
                let align = if d.x > 2.0 {
                    0.0
                } else if d.x < -2.0 {
                    1.0
                } else {
                    0.5
                };
                let _ = a;
                let y = q.y + if d.y > 0.0 { lab * 0.4 } else { 0.0 };
                let t = self.fit_text(&c.category(i), lab, widest + 2.0);
                self.ptext(Part::XLabels, &t, Point::new(q.x, base(y, lab)), lab, c.ink, false, align, 0.0);
            }
        }
    }
}
