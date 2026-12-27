//! Presión del lápiz: pen tablets and styluses. How hard the pen presses (and, on a Mac's
//! tablet, how it leans) is read once a frame on every system: the Apple Pencil, Android styluses
//! and Windows pens through the touch events' force; a Mac's graphics tablet through the window
//! library (the pressure of its mouse events, which vendor/winit's macOS view keeps). A mouse or a
//! trackpad has none, and draws as always. What the drawing tools make of it, each with its own
//! «Presión del lápiz» card in its options:
//! - Lápiz, Pincel vectorial and Línea caligráfica: the line's width points, so it stays an
//!   editable vector line (Trazado's width editor shows and changes them);
//! - Línea: its width at each end; Pluma: its width at each node;
//! - Pixel's brushes: each dab's size, opacity or both (src/raster.rs).
//!
//! Also the self-test's checks and YADESIGN_TEST=pluma:presion and =pluma:presionpixel, which draw
//! with a pen's pressure made up frame by frame (no tablet needed).

use std::collections::HashMap;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use kurbo::{ParamCurveArclen, Point, Shape as _};

use crate::app::{App, Persona};
use crate::model::*;
use crate::raster::PenRun;
use crate::theme::{Pal, Tip};
use crate::tools::{Drag, Tool};

/// What the pen's pressure changes in a pixel brush's dabs (a vector line: its width always).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Controls {
    Size,
    Opacity,
    Both,
}

/// A tool's «Presión del lápiz» options.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PenOpts {
    /// «Usar la presión».
    pub on: bool,
    /// What it changes (pixel brushes).
    pub controls: Controls,
    /// «Mínimo»: the width (size, opacity) with the lightest touch, a share of the full one.
    pub min: f32,
    /// «Sensibilidad», 0..1: at 0.5 it follows the pressure evenly; more, a light touch already
    /// goes far; less, it takes a firmer one.
    pub sensitivity: f32,
}

impl Default for PenOpts {
    fn default() -> Self {
        PenOpts { on: true, controls: Controls::Size, min: 0.1, sensitivity: 0.5 }
    }
}

impl PenOpts {
    /// The share of the full width (size, opacity) pressure `p` (0..1) gives.
    pub fn factor(&self, p: f32) -> f32 {
        let gamma = 4f32.powf((0.5 - self.sensitivity.clamp(0.0, 1.0)) * 2.0);
        let m = self.min.clamp(0.0, 1.0);
        let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 1.0 };
        m + (1.0 - m) * p.powf(gamma)
    }
    fn size(&self) -> bool {
        self.controls != Controls::Opacity
    }
    fn opacity(&self) -> bool {
        self.controls != Controls::Size
    }
}

/// The tools that take a pen's pressure.
pub fn uses_pressure(t: Tool) -> bool {
    matches!(t, Tool::Pen | Tool::Pencil | Tool::Line | Tool::VBrush | Tool::Calligraphic) || crate::tools::is_pixel_brush(t)
}

/// `st` with the width points a pen gave it (as it is without them).
pub fn with_widths(st: StrokeStyle, widths: Option<Vec<WidthPoint>>) -> StrokeStyle {
    match widths {
        Some(w) if w.len() >= 2 => StrokeStyle { widths: w, profile: None, ..st },
        _ => st,
    }
}

/// One reading of the pen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    pressure: f32,
    /// Its tip touches.
    down: bool,
    tilt: Option<(f32, f32)>,
}

/// How long the pressure of the last moment is kept (seconds): a lifting pen's last readings
/// don't pull a line's end down.
const HELD_SECS: f64 = 0.15;

/// The pen as read this frame, each tool's options for it, and what the lines being drawn have
/// recorded of it.
#[derive(Default)]
pub struct Pressure {
    opts: HashMap<Tool, PenOpts>,
    /// A pen has been seen since YA! Design opened (its options light up).
    pub seen: bool,
    /// The pen touches now.
    pub down: bool,
    /// How hard it presses now (while it touches; the last value once lifted), 0..1.
    pub now: f32,
    /// How it leans, across and up (-1..1 each), when the device tells it.
    pub tilt: Option<(f32, f32)>,
    /// The pressure when it went down, and the firmest since.
    at_press: f32,
    peak: f32,
    /// The pointer's last press was the pen's (not the mouse's).
    pen_press: bool,
    /// The readings of the last moment (time, pressure), and the time now.
    recent: Vec<(f64, f32)>,
    time: f64,
    /// The touch the pen is (touch screens): its end is known even when it comes with no force.
    touch: Option<(egui::TouchDeviceId, egui::TouchId)>,
    /// Lápiz, Pincel vectorial, Línea caligráfica: the pressure at each point of the line being
    /// drawn (None: drawn with a mouse).
    free: Option<Vec<f32>>,
    /// A pixel brush's stroke takes the pen's pressure, and its last dab's size and opacity.
    dab_pen: bool,
    dab_last: Option<[f32; 2]>,
    /// Línea: the line being drawn and the pressure at its start.
    line: Option<(u64, f32)>,
    /// Pluma: the path being drawn and each node's pressure (None: placed with the mouse).
    pen_path: Option<(u64, Vec<Option<f32>>)>,
}

impl Pressure {
    /// The options of `tool`.
    pub fn opts(&self, tool: Tool) -> PenOpts {
        self.opts.get(&tool).copied().unwrap_or_default()
    }

    pub(crate) fn set_opts(&mut self, tool: Tool, o: PenOpts) {
        self.opts.insert(tool, o);
    }

    /// `tool` takes the pen's pressure now: its option is on and the last press was the pen's.
    fn active(&self, tool: Tool) -> bool {
        uses_pressure(tool) && self.pen_press && self.opts(tool).on
    }

    /// The firmest pressure of the last moment.
    fn held(&self) -> f32 {
        self.recent.iter().map(|r| r.1).fold(self.now, f32::max)
    }

    /// This frame's readings (touch screens' forces, a Mac's tablet), before the tools use them.
    fn read(&mut self, ctx: &egui::Context) {
        let mut samples: Vec<Sample> = vec![];
        let touch = &mut self.touch;
        let (pressed, held, time) = ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Touch { device_id, id, phase, force, .. } = e {
                    let key = (*device_id, *id);
                    let ends = matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel);
                    match force {
                        // A pen touching (a finger has no force on these systems).
                        Some(f) if !ends => {
                            *touch = Some(key);
                            samples.push(Sample { pressure: *f, down: true, tilt: None });
                        }
                        _ if ends && *touch == Some(key) => {
                            *touch = None;
                            samples.push(Sample { pressure: 0.0, down: false, tilt: None });
                        }
                        _ => {}
                    }
                }
            }
            (i.pointer.primary_pressed(), i.pointer.primary_down(), i.time)
        });
        // A Mac's graphics tablet: what the window library kept of its pen's events.
        #[cfg(target_os = "macos")]
        for s in winit::platform::macos::take_tablet_samples() {
            self.seen = true;
            if s.proximity.is_none() {
                samples.push(Sample { pressure: s.pressure, down: s.down, tilt: Some(s.tilt) });
            }
        }
        self.time = time;
        let went_down = self.feed(&samples);
        if pressed {
            self.pen_press = went_down || self.down;
        }
        // Nothing presses while the pointer's button is up (a lift-off that got lost).
        if !held {
            self.down = false;
        }
    }

    /// Takes the readings in order; true when the pen went down among them.
    fn feed(&mut self, samples: &[Sample]) -> bool {
        let mut went_down = false;
        for s in samples {
            self.seen = true;
            if s.tilt.is_some() {
                self.tilt = s.tilt;
            }
            if s.down {
                let p = if s.pressure.is_finite() { s.pressure.clamp(0.0, 1.0) } else { 0.0 };
                if !self.down {
                    self.down = true;
                    went_down = true;
                    self.at_press = p;
                    self.peak = p;
                    self.recent.clear();
                }
                self.now = p;
                self.peak = self.peak.max(p);
                self.recent.push((self.time, p));
            } else {
                self.down = false;
            }
        }
        let t = self.time;
        self.recent.retain(|(at, _)| t - at <= HELD_SECS);
        went_down
    }

    /// Lápiz, Pincel vectorial, Línea caligráfica (interact.rs): point `n` (counting from 1) of the
    /// line being drawn was just added; with a pen, the pressure there.
    pub fn free_point(&mut self, tool: Tool, n: usize) {
        if n <= 2 {
            // A new line: its first point where the pen went down.
            self.free = self.active(tool).then(|| vec![self.at_press]);
        }
        if let Some(v) = &mut self.free {
            let p = self.now;
            while v.len() < n {
                v.push(p);
            }
        }
    }

    /// The line just drawn through `pts` (interact.rs): with a pen, its width points from the
    /// pressure along it; None when drawn with a mouse (or with the option off).
    pub fn free_widths(&mut self, tool: Tool, pts: &[Point]) -> Option<Vec<WidthPoint>> {
        let v = self.free.take()?;
        let o = self.opts(tool);
        if !o.on {
            return None;
        }
        profile_from(pts, &v, &o)
    }

    /// Línea (interact.rs): the line `n` being dragged out; with a pen, its start as wide as the pen
    /// pressed when the line appeared, its end as it presses now.
    pub fn line_update(&mut self, n: &mut Node, tool: Tool) {
        if tool != Tool::Line || !self.active(tool) {
            return;
        }
        let start = match self.line {
            Some((id, p)) if id == n.id => p,
            _ => {
                let p = self.held();
                self.line = Some((n.id, p));
                p
            }
        };
        let (o, end) = (self.opts(tool), self.held());
        if let Kind::Shape(s) = &mut n.kind {
            s.stroke.widths = vec![WidthPoint::new(0.0, o.factor(start) as f64), WidthPoint::new(1.0, o.factor(end) as f64)];
            s.stroke.profile = None;
        }
    }

    /// A pixel brush's next dabs (`first`: the stroke's first): their size and opacity from the last
    /// point's pressure to this one's; None, as the brush says.
    fn dabs(&mut self, tool: Tool, first: bool) -> Option<PenRun> {
        if first {
            self.dab_pen = self.active(tool);
            self.dab_last = None;
        }
        if !self.dab_pen {
            return None;
        }
        let o = self.opts(tool);
        let f = o.factor(self.now);
        let to = [if o.size() { f } else { 1.0 }, if o.opacity() { f } else { 1.0 }];
        let from = self.dab_last.unwrap_or(to);
        self.dab_last = Some(to);
        Some(PenRun { from, to })
    }

    /// The card's controls for `tool`.
    fn card(&mut self, ui: &mut egui::Ui, pal: &Pal, tool: Tool) {
        const WHY: &str = "Aún no se ha detectado ningún lápiz. Acércalo a la tableta o toca la pantalla con él y estas opciones se activan.";
        let seen = self.seen;
        let pixel = crate::tools::is_pixel_brush(tool);
        let mut o = self.opts(tool);
        if !seen {
            crate::theme::note(ui, WHY);
        }
        // Dimmed until a pen is seen: their pop-up help says why.
        let why = |r: egui::Response| {
            if !seen && !crate::theme::tips_hidden(&r.ctx) {
                let _ = r.on_disabled_hover_text(WHY);
            }
        };
        ui.add_enabled_ui(seen, |ui| {
            let what = match tool {
                Tool::Pen => "El grosor de la curva en cada nodo sigue la presión con que lo pones",
                Tool::Line => "El grosor de la línea en cada extremo sigue la presión del lápiz",
                _ if pixel => "Cada pincelada sigue la presión del lápiz",
                _ => "El grosor del trazo sigue la presión del lápiz; la línea queda con puntos de grosor que se pueden editar",
            };
            why(crate::theme::checkbox(ui, &mut o.on, "Usar la presión").tip(what));
            ui.add_enabled_ui(o.on, |ui| {
                if pixel {
                    ui.add_space(2.0);
                    let (at, w) = (ui.cursor().min, ui.available_width());
                    crate::theme::segmented(ui, pal, &mut o.controls, &[(Controls::Size, "Grosor"), (Controls::Opacity, "Opacidad"), (Controls::Both, "Ambos")], w);
                    if !seen {
                        why(ui.interact(Rect::from_min_size(at, Vec2::new(w, 24.0)), ui.scope_id().with("pen-controls"), Sense::hover()));
                    }
                }
                let mut m = o.min * 100.0;
                let min_tip = if pixel { "Con el toque más suave: el % del tamaño o de la opacidad completos" } else { "El grosor con el toque más suave, en % del grosor completo" };
                let sens_tip = "Más: un toque suave ya llega lejos.\nMenos: hace falta apretar más.";
                let mut s = o.sensitivity * 100.0;
                if pixel {
                    // Pixel's brushes: number fields only, no sliders (asked for on 2026-12-26).
                    why(crate::theme::num_row(ui, "Mínimo", &mut m, 0.0..=100.0, " %", 0).tip(min_tip));
                    why(crate::theme::num_row(ui, "Sensibilidad", &mut s, 0.0..=100.0, " %", 0).tip(sens_tip));
                } else {
                    why(crate::theme::pslider(ui, "Mínimo", &mut m, 0.0..=100.0, " %", 0, false).tip(min_tip));
                    why(crate::theme::pslider(ui, "Sensibilidad", &mut s, 0.0..=100.0, " %", 0, false).tip(sens_tip));
                }
                o.min = m / 100.0;
                o.sensitivity = s / 100.0;
                why(self.curve(ui, pal, &o).tip("Cómo responde: de un toque suave (izquierda) a uno firme (derecha)"));
            });
        });
        self.set_opts(tool, o);
    }

    /// A small picture of the response: what each pressure gives, from a light touch (left) to a
    /// firm one (right), and where the pen presses now.
    fn curve(&self, ui: &mut egui::Ui, pal: &Pal, o: &PenOpts) -> egui::Response {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::hover());
        let p = ui.painter_at(rect.expand(2.0));
        let fill = if pal.dark { Color32::from_white_alpha(10) } else { Color32::from_black_alpha(8) };
        p.rect_filled(rect, CornerRadius::same(6), fill);
        let inner = rect.shrink2(Vec2::new(8.0, 6.0));
        let at = |x: f32, y: f32| Pos2::new(inner.left() + inner.width() * x, inner.bottom() - inner.height() * y);
        // An even response, faint, to compare with.
        p.line_segment([at(0.0, 0.0), at(1.0, 1.0)], Stroke::new(1.0, pal.line));
        let n = 48;
        let pts: Vec<Pos2> = (0..=n).map(|i| i as f32 / n as f32).map(|x| at(x, o.factor(x))).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.8, pal.accent)));
        if self.down {
            p.circle_filled(at(self.now, o.factor(self.now)), 3.5, pal.accent);
        }
        resp
    }
}

/// The most width points a pen's line gets (they stay easy to handle in the width editor).
const MAX_POINTS: usize = 24;

/// Width points along the polyline `pts` from the pen's pressure at each of its points: smoothed a
/// little (a pen's readings jitter), then only the few that keep its shape.
fn profile_from(pts: &[Point], pressures: &[f32], o: &PenOpts) -> Option<Vec<WidthPoint>> {
    let n = pts.len();
    if n < 2 || pressures.is_empty() {
        return None;
    }
    let mut acc = vec![0.0f64; n];
    for i in 1..n {
        acc[i] = acc[i - 1] + pts[i].distance(pts[i - 1]);
    }
    let total = acc[n - 1];
    if total <= 1e-9 {
        return None;
    }
    let raw: Vec<f64> = (0..n).map(|i| o.factor(pressures.get(i).or(pressures.last()).copied().unwrap_or(1.0)) as f64).collect();
    // Each point with two neighbours each side (the ends as they were).
    let k = [1.0, 2.0, 3.0, 2.0, 1.0];
    let smooth: Vec<f64> = (0..n)
        .map(|i| {
            if i == 0 || i + 1 == n {
                return raw[i];
            }
            let (mut s, mut sum) = (0.0, 0.0);
            for (j, kw) in k.iter().enumerate() {
                let idx = i as isize + j as isize - 2;
                if idx >= 0 && (idx as usize) < n {
                    s += raw[idx as usize] * kw;
                    sum += kw;
                }
            }
            s / sum
        })
        .collect();
    let all: Vec<WidthPoint> = (0..n).map(|i| WidthPoint::new(acc[i] / total, smooth[i])).collect();
    let mut tol = 0.02;
    loop {
        let kept = thin(&all, tol);
        if kept.len() <= MAX_POINTS || tol > 1.0 {
            return Some(kept);
        }
        tol *= 1.5;
    }
}

/// The points of `v` (in order along the line) that keep its shape within `tol` of the width, the
/// width eased between them as the line draws it (`model::width_at`).
fn thin(v: &[WidthPoint], tol: f64) -> Vec<WidthPoint> {
    let n = v.len();
    if n <= 2 {
        return v.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (pa, pb) = (v[a], v[b]);
        let mut worst = (0.0f64, 0usize);
        for (i, q) in v.iter().enumerate().take(b).skip(a + 1) {
            let u = if pb.t - pa.t > 1e-12 { (q.t - pa.t) / (pb.t - pa.t) } else { 1.0 };
            let s = u * u * (3.0 - 2.0 * u);
            let d = (q.w - (pa.w + (pb.w - pa.w) * s)).abs();
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tol {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    v.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// A Pluma path's width points: one at each node (where it falls along the path), as wide as
/// that node's pressure gives (full width for one placed with the mouse).
fn node_widths(sub: &SubPath, pressures: &[Option<f32>], o: &PenOpts) -> Vec<WidthPoint> {
    let n = sub.nodes.len();
    if n < 2 {
        return vec![];
    }
    let pt = |q: [f64; 2]| Point::new(q[0], q[1]);
    let seg = |a: &PNode, b: &PNode| -> f64 {
        if a.cout == a.p && b.cin == b.p {
            pt(a.p).distance(pt(b.p))
        } else {
            kurbo::CubicBez::new(pt(a.p), pt(a.cout), pt(b.cin), pt(b.p)).arclen(0.05)
        }
    };
    let mut at = vec![0.0f64];
    for i in 1..n {
        at.push(at[i - 1] + seg(&sub.nodes[i - 1], &sub.nodes[i]));
    }
    let total = at[n - 1] + if sub.closed { seg(&sub.nodes[n - 1], &sub.nodes[0]) } else { 0.0 };
    if total <= 1e-9 {
        return vec![];
    }
    let w = |i: usize| o.factor(pressures.get(i).copied().flatten().unwrap_or(1.0)) as f64;
    let mut v: Vec<WidthPoint> = (0..n).map(|i| WidthPoint::new(at[i] / total, w(i))).collect();
    if sub.closed {
        v.push(WidthPoint::new(1.0, w(0)));
    }
    v
}

/// Pluma: the path being drawn (or closed with a drag now). Each node keeps the pressure of the
/// press that placed it (the firmest of it) and the path's width points follow them. Runs before
/// this frame's readings, so a node placed by a click has its own press's, not the next one's.
fn pen_nodes(app: &mut App) {
    let dragged = match app.drag {
        Drag::PenDrag { node } | Drag::PenClose { node, .. } => Some(node),
        _ => None,
    };
    let placing = matches!(app.drag, Drag::PenDrag { .. });
    let Some(id) = dragged.or_else(|| app.tab().and_then(|t| t.pen)) else {
        app.pressure.pen_path = None;
        return;
    };
    let pr = &mut app.pressure;
    let o = pr.opts(Tool::Pen);
    let (pen, down, peak) = (pr.pen_press && o.on, pr.down, pr.peak);
    if !matches!(&pr.pen_path, Some((pid, _)) if *pid == id) {
        pr.pen_path = Some((id, vec![]));
    }
    let Some((_, rec)) = pr.pen_path.as_mut() else { return };
    let Some(tab) = app.docs.get_mut(app.active) else { return };
    let changed = match tab.doc.get_mut(id) {
        Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), stroke, .. }), .. }) => {
            let Some(sub) = p.subs.last() else { return };
            let count = sub.nodes.len();
            rec.truncate(count);
            while rec.len() < count {
                rec.push(pen.then_some(peak));
            }
            // The node being placed: the firmest of its press so far.
            if placing && pen && down {
                if let Some(l) = rec.last_mut() {
                    *l = Some(peak);
                }
            }
            if rec.iter().all(|r| r.is_none()) {
                return;
            }
            let widths = node_widths(sub, rec, &o);
            if widths.len() >= 2 && stroke.widths != widths {
                stroke.widths = widths;
                stroke.profile = None;
                true
            } else {
                false
            }
        }
        _ => false,
    };
    if changed {
        tab.touch();
    }
}

impl App {
    /// The «Presión del lápiz» card of `tool`'s options (palettes.rs), for the tools that take a
    /// pen's pressure.
    pub(crate) fn pressure_card(&mut self, ui: &mut egui::Ui, tool: Tool) {
        if !uses_pressure(tool) {
            return;
        }
        let pal = self.pal;
        let pr = &mut self.pressure;
        crate::theme::section(ui, &pal, "Presión del lápiz", None, |ui| pr.card(ui, &pal, tool));
    }

    /// The pen's share of a pixel brush's next dabs (interact.rs's paint_to).
    pub(crate) fn pen_dabs(&mut self, tool: Tool) -> Option<PenRun> {
        let first = self.stroke_buf.as_ref().is_none_or(|s| s.last.is_none());
        self.pressure.dabs(tool, first)
    }

    /// The line being drawn with a pen through `pts` (page points; `a` puts them on the screen),
    /// on the Lienzo (canvas.rs): each stretch as wide as the line will be there. False without a
    /// pen (the usual thin line shows).
    pub(crate) fn pen_preview(&self, tool: Tool, pts: &[Point], a: kurbo::Affine, zoom: f64, color: Color32, painter: &egui::Painter) -> bool {
        let Some(v) = &self.pressure.free else { return false };
        if pts.len() < 2 {
            return false;
        }
        let full = if matches!(tool, Tool::VBrush | Tool::Calligraphic) {
            self.shape_opts.vbrush_width
        } else if self.stroke.visible() {
            self.stroke.width
        } else {
            1.0
        };
        let o = self.pressure.opts(tool);
        let at = |i: usize| crate::canvas::pt(a * pts[i]);
        for i in 1..pts.len() {
            let p = v.get(i).or(v.last()).copied().unwrap_or(1.0);
            let w = ((full * zoom) as f32 * o.factor(p)).max(1.0);
            painter.line_segment([at(i - 1), at(i)], Stroke::new(w, color));
            painter.circle_filled(at(i), w / 2.0, color);
        }
        true
    }
}

/// Once a frame before the tools (app.rs's `ui`): the Pen's nodes take the last press's pressure,
/// this frame's readings come in, and the window checks take their step.
pub fn frame(app: &mut App, ctx: &egui::Context) {
    pen_nodes(app);
    app.pressure.read(ctx);
    if let Some(t) = std::env::var("YADESIGN_TEST").ok().filter(|t| t.starts_with("pluma:presion")) {
        test_step(app, &t);
    }
}

// ---------------------------------------------------------------------------------------------
// Window checks (YADESIGN_TEST=pluma:presion…) and self-test checks

/// The events of a stroke made with a pen, for frame `f`: down at frame `f0` where `at(0)` is,
/// along `at(t)` to frame `f1`, lifted at `f1 + 1`; pressing `pres(t)`. Like a touch screen's pen:
/// a touch with its force and the pointer that follows it.
fn pen_events(f: u64, f0: u64, f1: u64, at: &dyn Fn(f64) -> Pos2, pres: &dyn Fn(f64) -> f32, ev: &mut Vec<egui::Event>) {
    let touch = |phase, pos, force| egui::Event::Touch { device_id: egui::TouchDeviceId(7), id: egui::TouchId(f0), phase, pos, force };
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    if f == f0 {
        let p = at(0.0);
        ev.push(egui::Event::PointerMoved(p));
        ev.push(touch(egui::TouchPhase::Start, p, Some(pres(0.0))));
        ev.push(button(p, true));
    } else if f > f0 && f <= f1 {
        let t = (f - f0) as f64 / (f1 - f0).max(1) as f64;
        let p = at(t);
        ev.push(egui::Event::PointerMoved(p));
        ev.push(touch(egui::TouchPhase::Move, p, Some(pres(t))));
    } else if f == f1 + 1 {
        let p = at(1.0);
        ev.push(touch(egui::TouchPhase::End, p, None));
        ev.push(button(p, false));
    }
}

/// YADESIGN_TEST=pluma:presion: on the Pen checks' page (400 × 300, src/pennodes.rs makes it at
/// frame 20), lines drawn with a made-up pen: Lápiz (light, firm, light), Pincel vectorial
/// (growing), Línea caligráfica (fading), Línea (light to firm) and Pluma (four nodes, each
/// pressed differently); then the Lápiz chosen, its options in view. =pluma:presionpixel: Pixel's
/// brush, its pressure on the size, then on the opacity, then on both. Each prints what it made
/// (PRESION_…).
fn test_step(app: &mut App, test: &str) {
    use std::f64::consts::PI;
    let f = app.frame_no;
    let pixel = test == "pluma:presionpixel";
    let Some(tab) = app.tab() else { return };
    let rect = app.canvas_rect;
    let at = |x: f64, y: f64| crate::canvas::page_to_screen(tab, rect, 0, Point::new(x, y));
    let mut ev = vec![];
    if pixel {
        let row = |y: f64| move |t: f64| (30.0 + 340.0 * t, y + 10.0 * (t * PI * 2.0).sin());
        let swell = |t: f64| (0.1 + 0.9 * (t * PI).sin()) as f32;
        let grow = |t: f64| (0.1 + 0.9 * t) as f32;
        let (r1, r2, r3) = (row(70.0), row(150.0), row(230.0));
        pen_events(f, 30, 56, &|t| at(r1(t).0, r1(t).1), &swell, &mut ev);
        pen_events(f, 62, 88, &|t| at(r2(t).0, r2(t).1), &grow, &mut ev);
        pen_events(f, 94, 120, &|t| at(r3(t).0, r3(t).1), &swell, &mut ev);
    } else {
        let wave = |y: f64, amp: f64, turns: f64| move |t: f64| (30.0 + 340.0 * t, y + amp * (t * PI * turns).sin());
        let (w1, w2, w3) = (wave(45.0, 10.0, 3.0), wave(105.0, 12.0, 2.0), wave(165.0, 14.0, 2.5));
        pen_events(f, 32, 58, &|t| at(w1(t).0, w1(t).1), &|t| (0.12 + 0.88 * (t * PI).sin()) as f32, &mut ev);
        pen_events(f, 64, 90, &|t| at(w2(t).0, w2(t).1), &|t| (0.1 + 0.9 * t) as f32, &mut ev);
        pen_events(f, 96, 122, &|t| at(w3(t).0, w3(t).1), &|t| (1.0 - 0.85 * t) as f32, &mut ev);
        pen_events(f, 128, 146, &|t| at(30.0 + 340.0 * t, 228.0 - 14.0 * t), &|t| (0.12 + 0.88 * t) as f32, &mut ev);
        // Pluma: four clicks, each pressed differently.
        for (i, (x, y, p)) in [(40.0, 282.0, 0.2f32), (150.0, 258.0, 1.0), (260.0, 284.0, 0.45), (362.0, 262.0, 0.9)].into_iter().enumerate() {
            let f0 = 152 + 8 * i as u64;
            pen_events(f, f0, f0, &|_| at(x, y), &|_| p, &mut ev);
        }
    }
    app.pending_events.extend(ev);
    // Each line drawn with nothing chosen (no box whose handles a press could take).
    let pick = |app: &mut App, t: Tool| {
        if let Some(tab) = app.tab_mut() {
            tab.sel.clear();
        }
        app.set_tool(t);
    };
    match (pixel, f) {
        (false, 30) => {
            app.stroke.width = 6.0;
            app.shape_opts.vbrush_width = 12.0;
            pick(app, Tool::Pencil);
        }
        (false, 62) => pick(app, Tool::VBrush),
        (false, 94) => pick(app, Tool::Calligraphic),
        (false, 126) => pick(app, Tool::Line),
        (false, 150) => pick(app, Tool::Pen),
        (false, 190) => pick(app, Tool::Pencil),
        (false, 200) => {
            if let Some(t) = app.tab() {
                for n in t.doc.pages.iter().flat_map(|p| p.layers.iter()).flat_map(|l| l.children.iter()) {
                    if let Kind::Shape(s) = &n.kind {
                        let w: Vec<String> = s.stroke.widths.iter().map(|q| format!("{:.2}", q.w)).collect();
                        println!("PRESION: {} · {} puntos de grosor [{}]", n.name, w.len(), w.join(" "));
                    }
                }
            }
        }
        (true, 24) => app.set_persona(Persona::Pixel),
        (true, 26) => {
            app.set_tool(Tool::Brush);
            app.brush.size = 40.0;
            app.brush.hardness = 0.7;
        }
        (true, 60) | (true, 92) => {
            let mut o = app.pressure.opts(Tool::Brush);
            o.controls = if f == 60 { Controls::Opacity } else { Controls::Both };
            app.pressure.set_opts(Tool::Brush, o);
        }
        (true, 200) => {
            let layers = app.tab().map(|t| t.doc.pages.iter().flat_map(|p| p.layers.iter()).flat_map(|l| l.children.iter()).filter(|n| matches!(n.kind, Kind::Pixel(_))).count()).unwrap_or(0);
            println!("PRESION_PIXEL: {layers} capa(s) de píxeles pintadas con presión");
        }
        _ => {}
    }
}

/// The self-test's checks (`--selftest`): a pressure sequence read from touch events, a Lápiz line
/// with a width profile that follows it, Línea's and Pluma's widths, and a pixel brush whose dabs
/// grow and darken with it; with a mouse, nothing changes.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    let sample = |p: f32| Sample { pressure: p, down: true, tilt: None };

    // Read from the events: a pen's touch (its force) and the pointer that follows it, then a
    // mouse's click.
    {
        let ctx = egui::Context::default();
        let mut pr = Pressure::default();
        let pos = Pos2::new(100.0, 100.0);
        let pass = |pr: &mut Pressure, events: Vec<egui::Event>| {
            ctx.begin_pass(egui::RawInput { events, ..Default::default() });
            pr.read(&ctx);
            // No window takes the font textures: they are let go on purpose.
            ctx.end_pass().textures_delta.clear();
        };
        let touch = |phase, force| egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force };
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        pass(&mut pr, vec![egui::Event::PointerMoved(pos), touch(egui::TouchPhase::Start, Some(0.6)), button(true)]);
        let pen = pr.seen && pr.down && pr.pen_press && (pr.now - 0.6).abs() < 1e-6;
        pass(&mut pr, vec![touch(egui::TouchPhase::Move, Some(0.8))]);
        let moved = (pr.now - 0.8).abs() < 1e-6 && (pr.peak - 0.8).abs() < 1e-6;
        pass(&mut pr, vec![touch(egui::TouchPhase::End, None), button(false)]);
        let lifted = !pr.down && (pr.now - 0.8).abs() < 1e-6;
        pass(&mut pr, vec![button(true)]);
        let mouse = !pr.pen_press;
        pr.free_point(Tool::Pencil, 2);
        let mouse_line = pr.free_widths(Tool::Pencil, &[Point::new(0.0, 0.0), Point::new(50.0, 0.0)]).is_none();
        pr.feed(&[Sample { pressure: 0.3, down: true, tilt: Some((0.25, -0.5)) }]);
        let tilt = pr.tilt == Some((0.25, -0.5));
        out.push((format!("presión del lápiz: se lee del toque del lápiz (su fuerza) y sigue al apretar y al levantarlo; un clic del ratón no es del lápiz y su línea queda igual; la inclinación se guarda (lápiz {pen}, sigue {moved}, levantado {lifted}, ratón {mouse}/{mouse_line}, inclinación {tilt})"), pen && moved && lifted && mouse && mouse_line && tilt));
    }

    // Lápiz: a horizontal line pressed light, firm, light.
    {
        let mut pr = Pressure::default();
        let n = 40;
        let pts: Vec<Point> = (0..=n).map(|i| Point::new(20.0 + i as f64 * 5.0, 50.0)).collect();
        let pres = |i: usize| 0.15 + 0.85 * (std::f32::consts::PI * i as f32 / n as f32).sin();
        pr.feed(&[sample(pres(0))]);
        pr.pen_press = true;
        for i in 1..=n {
            pr.feed(&[sample(pres(i))]);
            pr.free_point(Tool::Pencil, i + 1);
        }
        let widths = pr.free_widths(Tool::Pencil, &pts).unwrap_or_default();
        let o = PenOpts::default();
        let ordered = widths.windows(2).all(|w| w[0].t <= w[1].t) && widths.first().is_some_and(|p| p.t == 0.0) && widths.last().is_some_and(|p| (p.t - 1.0).abs() < 1e-9);
        let peak = widths.iter().map(|p| p.w).fold(0.0, f64::max);
        let ends = widths.first().map(|p| p.w).unwrap_or(1.0).max(widths.last().map(|p| p.w).unwrap_or(1.0));
        let shape = (2..=MAX_POINTS).contains(&widths.len()) && peak > 0.9 && ends < 0.35 && (ends - o.factor(0.15) as f64).abs() < 0.05;
        // The line drawn: wider in the middle than near its start, and no wider than its width.
        let path = crate::tools::fit_freehand(&pts, 0.5).to_bez();
        let st = with_widths(StrokeStyle::solid(Rgba::BLACK, 10.0), Some(widths.clone()));
        let area = crate::strokes::stroke_area(&path, &st, 1.0, false).unwrap_or_default();
        let drawn = area.contains(Point::new(120.0, 54.2)) && !area.contains(Point::new(120.0, 55.6)) && area.contains(Point::new(22.0, 50.5)) && !area.contains(Point::new(22.0, 54.2));
        out.push((format!("presión del lápiz: el Lápiz guarda la presión como puntos de grosor editables (fino, grueso, fino) y la línea es más ancha donde se apretó más ({} puntos, extremos {ends:.2}, máximo {peak:.2}, en orden {ordered}, dibujada {drawn})", widths.len()), ordered && shape && drawn));
    }

    // Línea and Pluma: their ends' and nodes' widths.
    {
        let mut pr = Pressure::default();
        pr.feed(&[sample(0.2)]);
        pr.pen_press = true;
        let line = |a: Point, b: Point| Node::new(9, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: vec![SubPath { nodes: vec![PNode::corner(a.x, a.y), PNode::corner(b.x, b.y)], closed: false }] }), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 4.0), xf: Xf::default(), frame: false }));
        let mut n = line(Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        pr.line_update(&mut n, Tool::Line);
        pr.feed(&[sample(0.9)]);
        pr.line_update(&mut n, Tool::Line);
        let o = PenOpts::default();
        let got = |n: &Node| if let Kind::Shape(s) = &n.kind { s.stroke.widths.clone() } else { vec![] };
        let w = got(&n);
        let line_ok = w.len() == 2 && (w[0].w - o.factor(0.2) as f64).abs() < 1e-6 && (w[1].w - o.factor(0.9) as f64).abs() < 1e-6;
        // With a mouse, a line keeps its stroke as it was.
        let mut mouse = Pressure::default();
        let mut m = line(Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        mouse.line_update(&mut m, Tool::Line);
        let mouse_ok = got(&m).is_empty();
        let sub = SubPath { nodes: vec![PNode::corner(0.0, 0.0), PNode::corner(100.0, 0.0), PNode::corner(300.0, 0.0)], closed: false };
        let nw = node_widths(&sub, &[Some(0.2), Some(1.0), None], &o);
        let pen_ok = nw.len() == 3 && nw[0].t == 0.0 && (nw[1].t - 1.0 / 3.0).abs() < 1e-6 && (nw[2].t - 1.0).abs() < 1e-9 && (nw[0].w - o.factor(0.2) as f64).abs() < 1e-6 && (nw[1].w - 1.0).abs() < 1e-6 && (nw[2].w - 1.0).abs() < 1e-6;
        out.push((format!("presión del lápiz: la Línea toma el grosor de cada extremo y la Pluma el de cada nodo (línea {line_ok}, con ratón igual {mouse_ok}, pluma {pen_ok})"), line_ok && mouse_ok && pen_ok));
    }

    // Pixel: a brush stroke pressed harder and harder, on its size, then on its opacity.
    {
        let paint = |controls: Controls, back: bool| -> Option<tiny_skia::Pixmap> {
            let pm = tiny_skia::Pixmap::new(220, 60)?;
            let mut layer = pm.clone();
            let mut sb = crate::raster::StrokeBuf::new(pm);
            let o = PenOpts { controls, ..Default::default() };
            let mut pr = Pressure::default();
            pr.opts.insert(Tool::Brush, o);
            pr.feed(&[sample(0.1)]);
            pr.pen_press = true;
            let mut first = true;
            let mut go = |pr: &mut Pressure, layer: &mut tiny_skia::Pixmap, sb: &mut crate::raster::StrokeBuf, x: f32, p: f32| {
                pr.feed(&[sample(p)]);
                let pen = pr.dabs(Tool::Brush, first);
                first = false;
                let bp = crate::raster::BrushParams { size: 20.0, hardness: 0.9, opacity: 1.0, flow: 1.0, spacing: 0.1, color: Rgba::BLACK, mode: crate::raster::BrushMode::Paint, strength: 1.0, pen, grain: 0.0, scatter: 0.0 };
                crate::raster::stroke_to(layer, sb, x, 30.0, &bp, &|_, _| 1.0);
            };
            for i in 0..=18 {
                go(&mut pr, &mut layer, &mut sb, 20.0 + i as f32 * 10.0, 0.1 + 0.9 * i as f32 / 18.0);
            }
            // Back over it, lighter: what a firmer press painted stays.
            if back {
                for i in (0..=18).rev() {
                    go(&mut pr, &mut layer, &mut sb, 20.0 + i as f32 * 10.0, 0.15);
                }
            }
            Some(layer)
        };
        let alpha = |pm: &tiny_skia::Pixmap, x: u32, y: u32| pm.pixels()[(y * pm.width() + x) as usize].alpha();
        let tall = |pm: &tiny_skia::Pixmap, x: u32| (0..pm.height()).filter(|y| alpha(pm, x, *y) > 128).count();
        let (size, opac) = (paint(Controls::Size, false), paint(Controls::Opacity, true));
        let (mut grew, mut darker) = (String::from("–"), String::from("–"));
        let size_ok = size.as_ref().is_some_and(|pm| {
            let (a, b) = (tall(pm, 40), tall(pm, 180));
            grew = format!("{a} → {b} px");
            a >= 1 && a <= 8 && b >= 15 && b <= 21
        });
        let opac_ok = opac.as_ref().is_some_and(|pm| {
            let (a, b) = (alpha(pm, 40, 30), alpha(pm, 180, 30));
            let tall_same = tall(pm, 180) >= 15;
            darker = format!("{a} → {b}");
            a > 15 && a < 120 && b > 225 && tall_same
        });
        out.push((format!("presión del lápiz: las pinceladas del pincel de píxeles crecen con la presión (alto {grew}) y se oscurecen con ella sin aclarar lo pintado al volver más suave (opacidad {darker})"), size_ok && opac_ok));
    }

    // The options: on, 10 % at the lightest touch, an even response; more sensitive goes further.
    {
        let o = PenOpts::default();
        let even = (o.factor(0.5) - (0.1 + 0.9 * 0.5)).abs() < 1e-6 && (o.factor(1.0) - 1.0).abs() < 1e-6 && (o.factor(0.0) - 0.1).abs() < 1e-6;
        let more = PenOpts { sensitivity: 0.9, ..o }.factor(0.3) > o.factor(0.3) && PenOpts { sensitivity: 0.1, ..o }.factor(0.3) < o.factor(0.3);
        let tools = [Tool::Pen, Tool::Pencil, Tool::Line, Tool::VBrush, Tool::Calligraphic, Tool::Brush, Tool::Eraser].into_iter().all(uses_pressure) && !uses_pressure(Tool::Rect) && !uses_pressure(Tool::Move);
        out.push((format!("presión del lápiz: opciones de cada herramienta (activada, mínimo 10 %, sensibilidad 50 % pareja; más sensible llega antes) en Pluma, Lápiz, Línea, pinceles y borrador (pareja {even}, sensibilidad {more}, herramientas {tools})"), o.on && even && more && tools));
    }
    out
}
