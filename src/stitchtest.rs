//! Stitch's checks and test hooks (2026-12-16).
//!
//! Hooks (with `--studio stitch --screenshot <file>`; `YADESIGN_TEST=tool:selección` keeps the
//! scripted session off):
//! - `YADESIGN_STITCH=pro1`: a 200 mm hoop with satin columns (corners, a wide curve, each
//!   underlay) — seen as thread.
//! - `YADESIGN_STITCH=pro2`: the fills (tatami with its offset, satin rows, contours, spiral, a
//!   density gradient), cross stitch and blanket stitch.
//! - `YADESIGN_STITCH=review`: the sample badge with an object too dense, too small and outside the
//!   hoop, the Revisión card and the density map on.
//! - `YADESIGN_STITCH=threads`: the badge with the Hilos card in a chart.
//! - `YADESIGN_STITCH_SCROLL=<points>` scrolls the options that far down.
//! The checks (`selftest_checks`) run with `--selftest`.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::stitch::{self, Block, Cmd, Design, DesignOpts, StitchKind, StitchSpec, MM};
use crate::stitchcheck::{self, Limits, Problem};
use crate::stitchlib::{self, ThreadChart};
use crate::stitchpro::{self, FillStyle, SatinOpts, Stagger, UnderOpts, UnderlayKind};
use eframe::egui;
use kurbo::Point;
use std::collections::HashMap;
use std::sync::Arc;

fn hoop_tab(title: &str, side_mm: f64) -> DocTab {
    let side = side_mm * MM;
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: title.into(),
        kind: DocKind::Vector,
        w: side,
        h: side,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 12.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: Unit::Mm,
        color: ColorMode::Cmyk,
        profile: None,
        transparent: false,
    });
    if let Some(p) = doc.pages.first_mut() {
        p.bg = Some(Rgba::hex(0xEFEAE0));
    }
    DocTab::new(doc, None)
}

fn add_shape(tab: &mut DocTab, name: &str, geom: Geom, fill: Paint, stroke: StrokeStyle, xf: Xf, spec: StitchSpec) -> u64 {
    let id = tab.doc.new_id();
    let mut n = Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf, frame: false }));
    n.stitch = Some(Box::new(spec));
    tab.insert(0, n);
    id
}

fn poly_path(pts: &[(f64, f64)], closed: bool) -> Geom {
    Geom::Path(VPath { subs: vec![SubPath { nodes: pts.iter().map(|(x, y)| PNode::corner(x * MM, y * MM)).collect(), closed }] })
}

impl App {
    /// One frame of the hooks (every frame).
    pub(crate) fn stitch_test_step(&mut self, ctx: &egui::Context) {
        let Ok(v) = std::env::var("YADESIGN_STITCH") else { return };
        match self.frame_no {
            60 => self.test_stitch_pro(&v),
            100 => {
                if let Some(down) = std::env::var("YADESIGN_STITCH_SCROLL").ok().and_then(|s| s.trim().parse::<f32>().ok()) {
                    self.pending_events.push(egui::Event::PointerMoved(egui::pos2(200.0, 420.0)));
                    self.pending_events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -down), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
                    ctx.request_repaint();
                }
            }
            _ => {}
        }
    }

    fn test_stitch_pro(&mut self, which: &str) {
        self.set_persona(crate::app::Persona::Stitch);
        let ink = |c: u32| Paint::Solid(Rgba::hex(c));
        let none = StrokeStyle::default();
        let mut tab = match which {
            "pro1" => {
                let mut tab = hoop_tab("Puntadas", 200.0);
                // A star in satin: its corners fan.
                let s = 46.0 * MM;
                add_shape(&mut tab, "Estrella", Geom::Polygon { w: s, h: s, sides: 5, star: true, inner: 0.45, round: 0.0, twist: 0.0 }, Paint::None, StrokeStyle::solid(Rgba::hex(0xC0392B), 3.0 * MM), Xf::translate(14.0 * MM, 14.0 * MM), StitchSpec { kind: StitchKind::Satin, ..StitchSpec::default() });
                // A wide column along a curve: split in pieces, short stitches inside the bend.
                let mut b = kurbo::BezPath::new();
                b.move_to((80.0 * MM, 60.0 * MM));
                b.curve_to((100.0 * MM, 14.0 * MM), (150.0 * MM, 14.0 * MM), (186.0 * MM, 58.0 * MM));
                add_shape(&mut tab, "Columna ancha", Geom::Path(VPath::from_bez(&b)), Paint::None, StrokeStyle::solid(Rgba::hex(0x1E4E8C), 11.0 * MM), Xf::default(), StitchSpec { kind: StitchKind::Satin, ..StitchSpec::default() });
                // The same width without splitting or short stitches, under it.
                let mut b2 = kurbo::BezPath::new();
                b2.move_to((80.0 * MM, 120.0 * MM));
                b2.curve_to((100.0 * MM, 74.0 * MM), (150.0 * MM, 74.0 * MM), (186.0 * MM, 118.0 * MM));
                add_shape(&mut tab, "Columna sin ajustes", Geom::Path(VPath::from_bez(&b2)), Paint::None, StrokeStyle::solid(Rgba::hex(0x1E4E8C), 11.0 * MM), Xf::default(), StitchSpec { kind: StitchKind::Satin, split_len: 0.0, short_curves: false, ..StitchSpec::default() });
                // Columns of three widths with their own underlay.
                for (i, (w, k)) in [(2.0, UnderlayKind::Centre), (5.0, UnderlayKind::EdgeZigzag), (9.0, UnderlayKind::Double)].iter().enumerate() {
                    let y = 150.0 + i as f64 * 15.0;
                    add_shape(&mut tab, &format!("Columna {w} mm"), poly_path(&[(20.0, y), (110.0, y)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0x2E7D6B), w * MM), Xf::default(), StitchSpec { kind: StitchKind::Satin, underlay_kind: *k, ..StitchSpec::default() });
                }
                // A zigzag path in satin: sharp turns.
                add_shape(&mut tab, "Zigzag", poly_path(&[(125.0, 190.0), (140.0, 150.0), (155.0, 190.0), (170.0, 150.0), (185.0, 190.0)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0xF2B33D), 4.0 * MM), Xf::default(), StitchSpec { kind: StitchKind::Satin, ..StitchSpec::default() });
                tab
            }
            "pro2" => {
                let mut tab = hoop_tab("Puntadas", 200.0);
                let d = 44.0 * MM;
                let styles = [
                    ("Tatami ladrillo", FillStyle::Tatami, Stagger::Half, 0xE0457B),
                    ("Satén de lado a lado", FillStyle::Satin, Stagger::Third, 0x3F5BA9),
                    ("Contornos", FillStyle::Contour, Stagger::Third, 0x2E7D6B),
                    ("Espiral", FillStyle::Spiral, Stagger::Third, 0xC0392B),
                ];
                for (i, (name, st, sg, c)) in styles.iter().enumerate() {
                    let (cx, cy) = (8.0 + (i % 2) as f64 * 50.0, 8.0 + (i / 2) as f64 * 50.0);
                    add_shape(&mut tab, name, Geom::Ellipse { w: d, h: d }, ink(*c), none.clone(), Xf::translate(cx * MM, cy * MM), StitchSpec { kind: StitchKind::Fill, fill_style: *st, stagger: *sg, angle: 30.0, ..StitchSpec::default() });
                }
                add_shape(&mut tab, "Degradado", Geom::Rect { w: 80.0 * MM, h: 40.0 * MM, r: 0.0, rc: None, ck: None }, ink(0x1E4E8C), none.clone(), Xf::translate(108.0 * MM, 8.0 * MM), StitchSpec { kind: StitchKind::Fill, angle: 90.0, density: 0.35, density_end: 1.6, ..StitchSpec::default() });
                add_shape(&mut tab, "Cruces", Geom::Ellipse { w: 44.0 * MM, h: 44.0 * MM }, ink(0xE0457B), none.clone(), Xf::translate(108.0 * MM, 58.0 * MM), StitchSpec { kind: StitchKind::Cross, cell: 2.5, angle: 0.0, ..StitchSpec::default() });
                add_shape(&mut tab, "Cruces en línea", poly_path(&[(10.0, 112.0), (60.0, 112.0), (90.0, 130.0), (120.0, 112.0)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0x3F5BA9), 0.6 * MM), Xf::default(), StitchSpec { kind: StitchKind::Cross, cell: 3.0, ..StitchSpec::default() });
                add_shape(&mut tab, "Manta", Geom::Rect { w: 70.0 * MM, h: 40.0 * MM, r: 6.0 * MM, rc: None, ck: None }, ink(0xF2B33D), StrokeStyle::solid(Rgba::hex(0x1D1D1F), 0.5 * MM), Xf::translate(10.0 * MM, 142.0 * MM), StitchSpec { kind: StitchKind::Blanket, cell: 2.5, gap: 2.2, ..StitchSpec::default() });
                add_shape(&mut tab, "Manta fuera", Geom::Ellipse { w: 44.0 * MM, h: 44.0 * MM }, Paint::None, StrokeStyle::solid(Rgba::hex(0xC0392B), 0.5 * MM), Xf::translate(108.0 * MM, 140.0 * MM), StitchSpec { kind: StitchKind::Blanket, cell: 3.0, gap: 2.5, outward: true, ..StitchSpec::default() });
                tab
            }
            _ => {
                // The review and the threads: the badge and what's wrong beside it.
                let mut tab = self.stitch_sample_tab();
                if which == "review" {
                    // Far too dense: three fills one over another in the same place.
                    for (i, c) in [0xD62828u32, 0x2A9D4B, 0x1E6FD9].iter().enumerate() {
                        add_shape(&mut tab, &format!("Capa {i}"), Geom::Rect { w: 14.0 * MM, h: 10.0 * MM, r: 0.0, rc: None, ck: None }, ink(*c), none.clone(), Xf::translate(4.0 * MM, 4.0 * MM), StitchSpec { kind: StitchKind::Fill, density: 0.18, angle: 20.0 * i as f64, underlay: false, ..StitchSpec::default() });
                    }
                    // Stitches too short and too long, and outside the hoop.
                    add_shape(&mut tab, "Puntadas diminutas", Geom::Rect { w: 6.0 * MM, h: 6.0 * MM, r: 0.0, rc: None, ck: None }, ink(0x7D3C98), none.clone(), Xf::translate(80.0 * MM, 4.0 * MM), StitchSpec { kind: StitchKind::Fill, fill_len: 1.0, density: 0.15, ..StitchSpec::default() });
                    add_shape(&mut tab, "Puntadas largas", poly_path(&[(8.0, 94.0), (60.0, 94.0)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0x1D1D1F), 0.4 * MM), Xf::default(), StitchSpec { kind: StitchKind::Manual, ..StitchSpec::default() });
                    add_shape(&mut tab, "Fuera del bastidor", Geom::Ellipse { w: 14.0 * MM, h: 14.0 * MM }, ink(0xF2B33D), none.clone(), Xf::translate(92.0 * MM, 86.0 * MM), StitchSpec { kind: StitchKind::Fill, ..StitchSpec::default() });
                    self.stitch.show_density = true;
                }
                // The badge with its density seen, with and without a hole under what lies above.
                if which == "knock" || which == "noknock" {
                    self.stitch.show_density = true;
                    if which == "knock" {
                        for l in tab.doc.pages[0].layers.iter_mut() {
                            for n in l.children.iter_mut() {
                                if let Some(s) = &mut n.stitch {
                                    if s.kind == StitchKind::Fill {
                                        s.knockout = true;
                                    }
                                }
                            }
                        }
                    }
                }
                tab
            }
        };
        tab.need_fit = true;
        self.docs.push(tab);
        self.active = self.docs.len() - 1;
        self.set_tool(crate::tools::Tool::Move);
        if which == "review" {
            // The first warning marked on the Lienzo, as a click on its row does.
            self.stitch.flag = self.stitch_review().issues.first().map(|i| (i.node, i.problem));
            if let Some(t) = self.tab_mut() {
                t.sel.clear();
            }
        }
        // `YADESIGN_STITCH_SELECT=<object's name>` chooses that object (to see its options).
        if let Ok(name) = std::env::var("YADESIGN_STITCH_SELECT") {
            if let Some(t) = self.tab_mut() {
                let id = t.pages().get(t.page).and_then(|p| p.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == name).map(|n| n.id));
                if let Some(id) = id {
                    t.sel = vec![id];
                }
            }
        }
        if let Some(t) = self.tab_mut() {
            t.canvas.key = None;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The checks

fn shape_node(id: u64, geom: Geom, fill: Paint, stroke: StrokeStyle, xf: Xf, spec: StitchSpec) -> Node {
    let mut n = Node::new(id, "Forma", Kind::Shape(ShapeData { geom, fill, stroke, xf, frame: false }));
    n.stitch = Some(Box::new(spec));
    n
}

fn pts_of(blocks: &[Block]) -> Vec<(Point, bool)> {
    blocks.iter().flat_map(|b| b.pts.iter().copied()).collect()
}

fn lengths_mm(blocks: &[Block]) -> Vec<f64> {
    let mut out = vec![];
    for b in blocks {
        for w in b.pts.windows(2) {
            if !w[1].1 {
                out.push(w[0].0.distance(w[1].0) / MM);
            }
        }
    }
    out
}

/// The stitch positions of a design in order.
fn sewn(d: &Design) -> Vec<(i32, i32)> {
    d.stitches.iter().filter(|s| s.2 == Cmd::Stitch).map(|s| (s.0, s.1)).collect()
}

pub fn selftest_checks(_fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let doc = crate::sample::sample_document();
    let layouts: HashMap<u64, crate::text::StoryLayout> = HashMap::new();
    let solid = |c: u32| Paint::Solid(Rgba::hex(c));
    let rect = |w: f64, h: f64| Geom::Rect { w: w * MM, h: h * MM, r: 0.0, rc: None, ck: None };
    let blocks_of = |n: &Node| stitch::node_blocks(n, &doc, &layouts);

    // The robust inset: a square pushed in, a hole pushed out, a thin part gone.
    {
        let sq = vec![vec![Point::new(0.0, 0.0), Point::new(20.0 * MM, 0.0), Point::new(20.0 * MM, 20.0 * MM), Point::new(0.0, 20.0 * MM)]];
        let inner = stitchpro::inset(&sq, 2.0 * MM);
        let bb = |polys: &[Vec<Point>]| {
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in polys.iter().flatten() {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
            (x0 / MM, y0 / MM, x1 / MM, y1 / MM)
        };
        let (x0, y0, x1, y1) = bb(&inner);
        let square_ok = inner.len() == 1 && (x0 - 2.0).abs() < 0.2 && (y0 - 2.0).abs() < 0.2 && (x1 - 18.0).abs() < 0.2 && (y1 - 18.0).abs() < 0.2;
        // A frame (a hole inside): the ring's hole grows and its outside shrinks.
        let frame = vec![sq[0].clone(), vec![Point::new(6.0 * MM, 6.0 * MM), Point::new(14.0 * MM, 6.0 * MM), Point::new(14.0 * MM, 14.0 * MM), Point::new(6.0 * MM, 14.0 * MM)]];
        let f2 = stitchpro::inset(&frame, 1.0 * MM);
        let areas: Vec<f64> = f2.iter().map(|p| crate::strokes::signed_area(p).abs() / (MM * MM)).collect();
        let hole_grew = areas.len() == 2 && areas.iter().any(|a| (*a - 324.0).abs() < 8.0) && areas.iter().any(|a| (*a - 100.0).abs() < 8.0);
        // A strip 3 mm wide pushed in 2 mm is gone.
        let strip = vec![vec![Point::new(0.0, 0.0), Point::new(30.0 * MM, 0.0), Point::new(30.0 * MM, 3.0 * MM), Point::new(0.0, 3.0 * MM)]];
        let gone = stitchpro::inset(&strip, 2.0 * MM).is_empty();
        out.push((format!("bordados: el borde se mete con exactitud (cuadrado {square_ok}, el hueco de un marco crece {hole_grew}, una tira estrecha desaparece {gone})"), square_ok && hole_grew && gone));
    }

    // Satin: stitches are as far apart as the density says, corners are covered to their edge,
    // wide columns are split and tight curves get short stitches.
    {
        let line = vec![Point::new(0.0, 0.0), Point::new(20.0 * MM, 0.0)];
        let top = SatinOpts { spacing: 0.4 * MM, pull: 0.0, split: 0.0, short_curves: false };
        let pts = stitchpro::satin_column(&line, &|_| 3.0 * MM, &top, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 });
        let per_mm = (pts.len() as f64 - 1.0) / 20.0;
        let dense_ok = (per_mm - 2.5).abs() < 0.2;
        // A right-angle corner: the outer end of the fan reaches the mitre's corner.
        let corner = vec![Point::new(0.0, 0.0), Point::new(10.0 * MM, 0.0), Point::new(10.0 * MM, 10.0 * MM)];
        let cp = stitchpro::satin_column(&corner, &|_| 4.0 * MM, &top, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 });
        let near_vertex: Vec<f64> = cp.iter().map(|p| p.distance(Point::new(10.0 * MM, 0.0)) / MM).collect();
        let fanned = near_vertex.iter().filter(|d| (**d - 2.0).abs() < 0.05).count() >= 4;
        let within = cp.iter().all(|p| {
            let d = [(Point::new(0.0, 0.0), Point::new(10.0 * MM, 0.0)), (Point::new(10.0 * MM, 0.0), Point::new(10.0 * MM, 10.0 * MM))].iter().map(|(a, b)| {
                let ab = *b - *a;
                let t = ((*p - *a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
                p.distance(*a + ab * t)
            }).fold(f64::MAX, f64::min);
            d <= 2.0 * MM + 0.05
        });
        // A wide column: no stitch past the limit when it is split.
        let wide = vec![Point::new(0.0, 0.0), Point::new(30.0 * MM, 0.0)];
        let plain = stitchpro::satin_column(&wide, &|_| 11.0 * MM, &top, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 });
        let split = stitchpro::satin_column(&wide, &|_| 11.0 * MM, &SatinOpts { split: 7.0 * MM, ..top }, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 });
        let longest = |v: &[Point]| v.windows(2).map(|w| w[0].distance(w[1]) / MM).fold(0.0, f64::max);
        let split_ok = longest(&plain) > 10.5 && longest(&split) < 7.01 && split.len() > plain.len();
        // A tight bend (4 mm radius, 6 mm wide): the inside stitches crowd; with short stitches
        // every other one stops short of the inner edge, so far fewer reach it.
        let arc: Vec<Point> = (0..=40).map(|i| {
            let a = std::f64::consts::PI * 0.9 * i as f64 / 40.0;
            Point::new(4.0 * MM * a.cos(), 4.0 * MM * a.sin())
        }).collect();
        let deep = |o: SatinOpts| {
            let p = stitchpro::satin_column(&arc, &|_| 6.0 * MM, &o, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 });
            p.iter().filter(|q| q.to_vec2().hypot() < 1.5 * MM).count()
        };
        let (n_full, n_short) = (deep(top), deep(SatinOpts { short_curves: true, ..top }));
        let short_ok = n_full > 8 && n_short * 10 < n_full * 7;
        out.push((format!("bordados: satén con la densidad que dice, esquinas en abanico hasta el borde, columnas anchas partidas y puntadas cortas en la curva (densidad {dense_ok}, abanico {fanned}/{within}, partido {split_ok}, curva {short_ok})"), dense_ok && fanned && within && split_ok && short_ok));
    }

    // Underlay: automatic by width, and each kind makes its own stitches.
    {
        let auto_ok = stitchpro::auto_satin_underlay(2.0 * MM) == UnderlayKind::Centre && stitchpro::auto_satin_underlay(5.0 * MM) == UnderlayKind::EdgeZigzag && stitchpro::auto_satin_underlay(9.0 * MM) == UnderlayKind::Double;
        let line = vec![Point::new(0.0, 0.0), Point::new(40.0 * MM, 0.0)];
        let top = SatinOpts { spacing: 0.4 * MM, pull: 0.0, split: 0.0, short_curves: false };
        let count = |k: UnderlayKind, w: f64| stitchpro::satin_column(&line, &|_| w * MM, &top, &UnderOpts { on: true, kind: k, gap: 0.0 }).len();
        let none = stitchpro::satin_column(&line, &|_| 6.0 * MM, &top, &UnderOpts { on: false, kind: UnderlayKind::Auto, gap: 0.0 }).len();
        let (c, e, z, ez, dz) = (count(UnderlayKind::Centre, 6.0), count(UnderlayKind::Edge, 6.0), count(UnderlayKind::Zigzag, 6.0), count(UnderlayKind::EdgeZigzag, 6.0), count(UnderlayKind::Double, 6.0));
        let kinds_ok = c > none && e > c && z > none && ez > e.max(z) && dz > ez;
        // The column's top stitches are sewn back from where the underlay ended: no stitch
        // crosses the whole column length.
        let pts = stitchpro::satin_column(&line, &|_| 6.0 * MM, &top, &UnderOpts { on: true, kind: UnderlayKind::EdgeZigzag, gap: 0.0 });
        let no_leap = pts.windows(2).all(|w| w[0].distance(w[1]) < 12.0 * MM);
        // Old documents' settings still read: split off, short stitches off, underlay automatic.
        let old: StitchSpec = serde_json::from_str(r#"{"kind":"Satin","density":0.5,"underlay":true}"#).unwrap_or_default();
        let old_ok = old.split_len == 0.0 && !old.short_curves && old.underlay_kind == UnderlayKind::Auto && old.fill_style == FillStyle::Tatami && old.lock_len == 0.4 && old.density == 0.5;
        let fresh = StitchSpec::default();
        let fresh_ok = fresh.split_len == 7.0 && fresh.short_curves;
        out.push((format!("bordados: el refuerzo se elige solo por el ancho y cada tipo cose lo suyo; los documentos antiguos se abren como estaban (auto {auto_ok}, tipos {kinds_ok}, sin saltos {no_leap}, antiguos {old_ok}, nuevos {fresh_ok})"), auto_ok && kinds_ok && no_leap && old_ok && fresh_ok));
    }

    // Fills: every style stays inside the shape; contours step in; the spiral is one piece; the
    // density changes across; satin rows go edge to edge; the offset changes the pattern.
    {
        let side = 30.0;
        let sq = rect(side, side);
        let inside_all = |blocks: &[Block]| {
            let r = kurbo::Rect::new(-0.3 * MM, -0.3 * MM, (side + 0.3) * MM, (side + 0.3) * MM);
            pts_of(blocks).iter().all(|(p, _)| r.contains(*p))
        };
        let mk = |st: FillStyle, tweak: &dyn Fn(&mut StitchSpec)| {
            let mut spec = StitchSpec { kind: StitchKind::Fill, fill_style: st, underlay: false, lock: false, pull: 0.0, angle: 0.0, ..StitchSpec::default() };
            tweak(&mut spec);
            blocks_of(&shape_node(1, sq.clone(), solid(0x336699), StrokeStyle::default(), Xf::default(), spec))
        };
        let tatami = mk(FillStyle::Tatami, &|_| {});
        let satin = mk(FillStyle::Satin, &|s| s.split_len = 0.0);
        let contour = mk(FillStyle::Contour, &|_| {});
        let spiral = mk(FillStyle::Spiral, &|_| {});
        let all_in = [&tatami, &satin, &contour, &spiral].iter().all(|b| inside_all(b));
        let count = |b: &[Block]| b.iter().map(|x| x.stitches()).sum::<usize>();
        let satin_fewer = count(&satin) < count(&tatami) && !satin.is_empty() && lengths_mm(&satin).iter().all(|l| *l <= 12.05);
        let satin_long = lengths_mm(&satin).iter().cloned().fold(0.0, f64::max) > 8.0;
        // Contours: the rings step in by the density: about side / 2 / spacing of them.
        let ring_gap_ok = {
            let first = contour.first().map(|b| b.pts.len()).unwrap_or(0);
            let ys: Vec<f64> = contour.first().map(|b| b.pts.iter().map(|(p, _)| p.y / MM).collect()).unwrap_or_default();
            let (lo, hi) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
            first > 200 && lo < 0.5 && hi > side - 0.5
        };
        // On a round shape the spiral is one piece from the middle out (a few jumps at most).
        let round = blocks_of(&shape_node(5, Geom::Ellipse { w: side * MM, h: side * MM }, solid(0x336699), StrokeStyle::default(), Xf::default(), StitchSpec { kind: StitchKind::Fill, fill_style: FillStyle::Spiral, underlay: false, lock: false, pull: 0.0, ..StitchSpec::default() }));
        let spiral_one = round.first().is_some_and(|b| b.pts.iter().filter(|p| p.1).count() < 4 && b.stitches() > 400);
        // Density gradient: rows far apart at one end, close at the other.
        let grad = mk(FillStyle::Tatami, &|s| {
            s.angle = 90.0;
            s.density = 0.3;
            s.density_end = 1.5;
        });
        let xs: Vec<f64> = {
            let mut v: Vec<f64> = pts_of(&grad).iter().map(|(p, _)| (p.x / MM * 100.0).round() / 100.0).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            v.dedup();
            v
        };
        let gaps: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.1).collect();
        let (a0, a1) = (gaps.iter().take(5).sum::<f64>() / 5.0, gaps.iter().rev().take(5).sum::<f64>() / 5.0);
        // (The rows go from one side to the other, whichever way.)
        let (g0, g1) = (a0.min(a1), a0.max(a1));
        let gradient_ok = gaps.len() > 20 && g1 > g0 * 2.5;
        // The offset: brick and thirds make different needle points.
        let half = mk(FillStyle::Tatami, &|s| s.stagger = Stagger::Half);
        let third = mk(FillStyle::Tatami, &|_| {});
        let stagger_ok = half.first().map(|b| b.pts.len()) != third.first().map(|b| b.pts.len()) || pts_of(&half) != pts_of(&third);
        out.push((format!("bordados: rellenos de satén, contornos, espiral y degradado de densidad, siempre dentro de la forma (dentro {all_in}, satén {satin_fewer}/{satin_long}, contornos {ring_gap_ok}, espiral {spiral_one}, degradado {gradient_ok} {:.2}→{:.2} mm, desfase {stagger_ok})", g0, g1), all_in && satin_fewer && satin_long && ring_gap_ok && spiral_one && gradient_ok && stagger_ok));
    }

    // Cross stitch and blanket stitch.
    {
        let side = 10.0;
        let cross = blocks_of(&shape_node(2, rect(side, side), solid(0x336699), StrokeStyle::default(), Xf::default(), StitchSpec { kind: StitchKind::Cross, cell: 2.0, angle: 0.0, lock: false, ..StitchSpec::default() }));
        let n = pts_of(&cross).len();
        let in_box = pts_of(&cross).iter().all(|(p, _)| kurbo::Rect::new(-0.01, -0.01, side * MM + 0.01, side * MM + 0.01).contains(*p));
        // 5 rows of 5 crosses: each row goes out and back over 6 points each way.
        let rows_ok = n == 5 * 12;
        // Every cell's two diagonals are sewn.
        let diag = |a: (f64, f64), b: (f64, f64)| {
            let mut found = false;
            for bl in &cross {
                for w in bl.pts.windows(2) {
                    let (p, q) = (w[0].0, w[1].0);
                    let eq = |u: Point, v: (f64, f64)| (u.x / MM - v.0).abs() < 0.02 && (u.y / MM - v.1).abs() < 0.02;
                    if (eq(p, a) && eq(q, b)) || (eq(p, b) && eq(q, a)) {
                        found = true;
                    }
                }
            }
            found
        };
        let cells_ok = diag((0.0, 0.0), (2.0, 2.0)) && diag((0.0, 2.0), (2.0, 0.0)) && diag((8.0, 8.0), (10.0, 10.0)) && diag((8.0, 10.0), (10.0, 8.0));
        // Blanket: a spike every gap, each leg as long as asked, pointing inside.
        let blanket = blocks_of(&shape_node(3, rect(20.0, 10.0), solid(0xF2B33D), StrokeStyle::default(), Xf::default(), StitchSpec { kind: StitchKind::Blanket, cell: 2.5, gap: 2.0, lock: false, ..StitchSpec::default() }));
        let legs: Vec<f64> = pts_of(&blanket).windows(3).filter(|w| w[0].0.distance(w[2].0) < 1e-6 && w[0].0.distance(w[1].0) > 0.1).map(|w| w[0].0.distance(w[1].0) / MM).collect();
        let legs_ok = legs.len() >= 14 && legs.iter().all(|l| (*l - 2.5).abs() < 0.01);
        let tips_in = pts_of(&blanket).windows(3).filter(|w| w[0].0.distance(w[2].0) < 1e-6 && w[0].0.distance(w[1].0) > 0.1).all(|w| {
            let tip = w[1].0;
            tip.x > -0.01 && tip.x < 20.0 * MM + 0.01 && tip.y > -0.01 && tip.y < 10.0 * MM + 0.01
        });
        let outward = blocks_of(&shape_node(4, rect(20.0, 10.0), solid(0xF2B33D), StrokeStyle::default(), Xf::default(), StitchSpec { kind: StitchKind::Blanket, cell: 2.5, gap: 2.0, lock: false, outward: true, ..StitchSpec::default() }));
        let tips_out = pts_of(&outward).windows(3).filter(|w| w[0].0.distance(w[2].0) < 1e-6 && w[0].0.distance(w[1].0) > 0.1).any(|w| {
            let tip = w[1].0;
            tip.x < -0.5 || tip.x > 20.0 * MM + 0.5 || tip.y < -0.5 || tip.y > 10.0 * MM + 0.5
        });
        out.push((format!("bordados: punto de cruz con las dos diagonales de cada cruz y puntada de manta con púas hacia dentro o hacia fuera (cruces {rows_ok}/{in_box}/{cells_ok}, púas {legs_ok}, dentro {tips_in}, fuera {tips_out})"), rows_ok && in_box && cells_ok && legs_ok && tips_in && tips_out));
    }

    // The machine design: trims, short jumps joined, tiny stitches left out; the files read back.
    {
        let p = |x: f64, y: f64| Point::new(x * MM, y * MM);
        let red = Rgba::hex(0xD62828);
        let blocks = vec![
            Block { color: red, pts: vec![(p(0.0, 0.0), false), (p(5.0, 0.0), false), (p(5.4, 0.0), false), (p(5.5, 0.0), false)], stop: false },
            // A jump of 0.8 mm and one of 10 mm, in the same thread.
            Block { color: red, pts: vec![(p(6.3, 0.0), false), (p(9.0, 0.0), false), (p(19.0, 0.0), true), (p(21.0, 0.0), false)], stop: false },
        ];
        let base = Design::from_blocks("Prueba", &blocks);
        let joined = Design::from_blocks_with("Prueba", &blocks, &DesignOpts { trim_over: 3.0, join_under: 1.0, min_stitch: 0.0 });
        let clean = Design::from_blocks_with("Prueba", &blocks, &DesignOpts { trim_over: 3.0, join_under: 1.0, min_stitch: 0.2 });
        let patient = Design::from_blocks_with("Prueba", &blocks, &DesignOpts { trim_over: 15.0, join_under: 0.0, min_stitch: 0.0 });
        let (sb, sj, sc, sp) = (base.stats(), joined.stats(), clean.stats(), patient.stats());
        let join_ok = sj.jumps + 1 == sb.jumps && sj.stitches == sb.stitches + 1;
        let trim_ok = sb.trims == 1 && sp.trims == 0;
        let clean_ok = sc.stitches < sj.stitches;
        // The files read back with the same stitches.
        let mut wrong = vec![];
        for (ext, _) in stitch::FORMATS {
            let back = stitch::read(&stitch::write(&joined, ext), ext);
            if !back.as_ref().is_some_and(|b| sewn(b) == sewn(&joined)) {
                wrong.push(ext);
            }
        }
        out.push((format!("bordados: los cortes, los saltos cortos unidos y las puntadas diminutas quitadas se ven en el diseño y en los archivos (unir {join_ok}, cortes {trim_ok}, limpiar {clean_ok}{})", if wrong.is_empty() { String::new() } else { format!("; fallan {}", wrong.join(", ")) }), join_ok && trim_ok && clean_ok && wrong.is_empty()));
        // The time follows the machine's speed.
        let (fast, slow) = (joined.stats_at(1000.0), joined.stats_at(400.0));
        out.push((format!("bordados: el tiempo cambia con la velocidad de la máquina ({:.2} y {:.2} min)", fast.minutes, slow.minutes), slow.minutes > fast.minutes));
    }

    // Thread charts: the nearest thread, one number for each colour, colour names.
    {
        let brother_red = ThreadChart::Brother.nearest(Rgba::hex(0xEC0000));
        let janome_white = ThreadChart::Janome.nearest(Rgba::hex(0xFFFFFF));
        let near_ok = brother_red.map(|r| r.0) == Some(5) && janome_white.map(|r| r.0) == Some(2);
        // Brother's appliqué colours are never taken as threads.
        let never_app = (0..40).all(|i| {
            let c = Rgba::hex(0xFFC864 + i * 0x010101);
            ThreadChart::Brother.nearest(c).is_some_and(|(n, _)| n <= 61)
        });
        let nums = stitch::thread_numbers(ThreadChart::Brother, &[Rgba::hex(0xEC0000), Rgba::hex(0xEB0000), Rgba::hex(0xEC0000)]);
        let distinct = nums.len() == 3 && nums[0].0 == nums[2].0 && nums[0].0 != nums[1].0;
        let names_ok = stitchlib::color_name(Rgba::hex(0xFF0000)) == "Rojo" && stitchlib::color_name(Rgba::hex(0x000000)) == "Negro" && stitchlib::color_name(Rgba::hex(0xFFFFFF)) == "Blanco" && stitchlib::color_name(Rgba::hex(0x1E4E8C)).starts_with("Azul") && stitchlib::color_name(Rgba::hex(0x2A9D4B)).starts_with("Verde") && stitchlib::color_name(Rgba::hex(0x8B5A2B)).starts_with("Marrón");
        let hoop_ok = stitchlib::hoop_for(80.0, 80.0, 5.0) == Some((100.0, 100.0)) && stitchlib::hoop_for(95.0, 95.0, 5.0) == Some((130.0, 130.0)) && stitchlib::hoop_for(500.0, 500.0, 5.0).is_none();
        out.push((format!("bordados: cartas de hilos de Brother y Janome (el más cercano {near_ok}, sin hilos de aplicación {never_app}, números distintos {distinct}), nombres de color {names_ok} y bastidor que cabe {hoop_ok}"), near_ok && never_app && distinct && names_ok && hoop_ok));
    }

    // The review: too short, too long, outside the hoop, too dense; and a clean design is clean.
    {
        let p = |x: f64, y: f64| Point::new(x * MM, y * MM);
        let blue = Rgba::hex(0x1E6FD9);
        let hoop = (100.0 * MM, 100.0 * MM);
        let clean_blocks: Vec<(u64, Arc<Vec<Block>>)> = vec![(1, Arc::new(vec![Block { color: blue, pts: (0..20).map(|i| (p(10.0 + i as f64 * 3.0, 20.0), false)).collect(), stop: false }]))];
        let clean = stitchcheck::review(&clean_blocks, hoop, &Limits::default());
        let clean_ok = clean.issues.is_empty() && clean.stitches == 19;
        let bad_blocks: Vec<(u64, Arc<Vec<Block>>)> = vec![
            (2, Arc::new(vec![Block { color: blue, pts: vec![(p(10.0, 10.0), false), (p(10.1, 10.0), false), (p(10.2, 10.0), false)], stop: false }])),
            (3, Arc::new(vec![Block { color: blue, pts: vec![(p(10.0, 30.0), false), (p(30.0, 30.0), false)], stop: false }])),
            (4, Arc::new(vec![Block { color: blue, pts: vec![(p(90.0, 50.0), false), (p(104.0, 50.0), false)], stop: false }])),
        ];
        let bad = stitchcheck::review(&bad_blocks, hoop, &Limits::default());
        let has = |pr: Problem, id: u64| bad.issues.iter().any(|i| i.problem == pr && i.node == id);
        let kinds_ok = has(Problem::Short, 2) && has(Problem::Long, 3) && has(Problem::Outside, 4) && has(Problem::Long, 4);
        // Six layers of rows over the same square millimetres are far too much thread; one layer
        // (rows 0.4 mm apart, out and back: twice the cloth's cover) is not.
        let layer = |i: usize| {
            let pts: Vec<(Point, bool)> = (0..15).flat_map(|k| [(p(10.0, 10.0 + k as f64 * 0.4 + i as f64 * 0.03), false), (p(14.0, 10.0 + k as f64 * 0.4 + i as f64 * 0.03), false)]).collect();
            (10 + i as u64, Arc::new(vec![Block { color: blue, pts, stop: false }]))
        };
        let heavy: Vec<(u64, Arc<Vec<Block>>)> = (0..6).map(layer).collect();
        let dense = stitchcheck::review(&heavy, hoop, &Limits::default());
        let dense_ok = dense.issues.iter().any(|i| i.problem == Problem::Dense) && dense.peak > 3.6;
        let one: Vec<(u64, Arc<Vec<Block>>)> = vec![layer(0)];
        let light = stitchcheck::review(&one, hoop, &Limits::default());
        let light_ok = !light.issues.iter().any(|i| i.problem == Problem::Dense) && light.peak > 0.8;
        // A thread almost the cloth's colour is lost on it; on a white cloth it is seen.
        let lost_blocks: Vec<(u64, Arc<Vec<Block>>)> = vec![(5, Arc::new(vec![Block { color: Rgba::hex(0x232E4A), pts: (0..30).map(|i| (p(10.0 + i as f64 * 2.0, 70.0), false)).collect(), stop: false }]))];
        let lost = stitchcheck::review(&lost_blocks, hoop, &Limits { fabric: Some(Rgba::hex(0x1F2A44)), ..Limits::default() });
        let seen = stitchcheck::review(&lost_blocks, hoop, &Limits { fabric: Some(Rgba::hex(0xFFFFFF)), ..Limits::default() });
        let blend_ok = lost.issues.iter().any(|i| i.problem == Problem::Blend && i.node == 5) && !seen.issues.iter().any(|i| i.problem == Problem::Blend) && !clean.issues.iter().any(|i| i.problem == Problem::Blend);
        out.push((format!("bordados: la revisión encuentra puntadas cortas y largas, lo que sale del bastidor, el exceso de hilo y el hilo que se pierde en la tela, y un diseño limpio no tiene avisos (limpio {clean_ok}, avisos {kinds_ok}, denso {dense_ok}, uno solo {light_ok} hasta {:.1}×, hilo como la tela {blend_ok})", dense.peak), clean_ok && kinds_ok && dense_ok && light_ok && blend_ok));
    }

    // The production sheet and the stitches made editable.
    {
        let spec = |c: u32, kind: StitchKind| StitchSpec { kind, color: Some(Rgba::hex(c)), ..StitchSpec::default() };
        let nodes = vec![
            shape_node(1, rect(30.0, 30.0), solid(0xD62828), StrokeStyle::default(), Xf::translate(10.0 * MM, 10.0 * MM), spec(0xD62828, StitchKind::Fill)),
            shape_node(2, rect(20.0, 20.0), solid(0x1E6FD9), StrokeStyle::default(), Xf::translate(20.0 * MM, 20.0 * MM), spec(0x1E6FD9, StitchKind::Fill)),
        ];
        let page: Vec<Block> = nodes.iter().flat_map(|n| blocks_of(n)).collect();
        let d = Design::from_blocks("Prueba", &page);
        let st = d.stats();
        let stops = crate::stitchsheet::color_stops(&d, ThreadChart::Brother);
        let stops_ok = stops.len() == 2 && stops.iter().map(|s| s.stitches).sum::<usize>() == st.stitches && stops.iter().all(|s| s.thread.is_some());
        let info = crate::stitchsheet::SheetInfo { name: "Prueba", hoop: (100.0, 100.0), stats: st, spm: 700.0, chart: ThreadChart::Brother, format: "DST · Tajima" };
        let pdf = crate::stitchsheet::production_sheet(&d, &info);
        let text = String::from_utf8_lossy(&pdf).to_string();
        let images = text.matches("/Subtype /Image").count();
        // Every object where the table says it is.
        let xref_ok = {
            let at = pdf.windows(9).rposition(|w| w == b"startxref");
            let start = at.and_then(|i| String::from_utf8_lossy(&pdf[i + 9..pdf.len().min(i + 40)]).lines().find(|l| !l.trim().is_empty()).and_then(|l| l.trim().parse::<usize>().ok()));
            start.is_some_and(|s| pdf.get(s..s + 4) == Some(b"xref") && {
                let tail = String::from_utf8_lossy(&pdf[s..]).to_string();
                let table: Vec<usize> = tail.lines().skip(3).take_while(|l| l.ends_with(" n ")).filter_map(|l| l[..10].parse().ok()).collect();
                !table.is_empty() && table.iter().enumerate().all(|(i, o)| pdf.get(*o..).is_some_and(|rest| rest.starts_with(format!("{} 0 obj", i + 1).as_bytes())))
            })
        };
        let sheet_ok = pdf.starts_with(b"%PDF-") && pdf.ends_with(b"%%EOF\n") && text.contains("Hoja de producci") && text.contains("/Count 1") && images == 3 && xref_ok;
        // Made editable: the manual paths' stitches are the same as the object's.
        let before = blocks_of(&nodes[0]);
        let after: Vec<Block> = {
            let mut made = vec![];
            let mut id = 100u64;
            for n in crate::stitchcards::manual_nodes(&before, &mut || {
                id += 1;
                id
            }) {
                made.extend(blocks_of(&n));
            }
            made
        };
        // (A point alone between two jumps can't be a path, and a point repeated is one needle hole.)
        let dedup = |v: Vec<Point>| -> Vec<Point> {
            let mut out: Vec<Point> = vec![];
            for p in v {
                if out.last().is_none_or(|q| q.distance(p) > 1e-6) {
                    out.push(p);
                }
            }
            out
        };
        let want: Vec<Point> = dedup(
            before
                .iter()
                .flat_map(|b| b.pts.iter().enumerate().filter(|(i, (_, j))| !(*j && b.pts.get(i + 1).is_none_or(|n| n.1))).map(|(_, p)| p.0))
                .collect(),
        );
        let got: Vec<Point> = dedup(after.iter().flat_map(|b| b.pts.iter().map(|p| p.0)).collect());
        let same = want.len() == got.len() && want.iter().zip(&got).all(|(a, b)| a.distance(*b) < 1e-6);
        let manual_ok = same && after.iter().all(|b| b.color == before[0].color);
        // The thread view of a design read from the file's own stitches is made of the same blocks.
        let blocks_back = crate::stitchsheet::design_blocks(&d, Point::new(0.0, 0.0));
        let back_ok = blocks_back.len() == 2 && blocks_back.iter().map(|b| b.stitches()).sum::<usize>() == st.stitches;
        out.push((format!("bordados: la hoja de producción es un PDF válido con el diseño y un dibujo de cada color, y las puntadas editables son las mismas puntadas (hoja {sheet_ok} con {images} imágenes, editables {manual_ok}, bloques {back_ok}, colores {stops_ok})"), sheet_ok && manual_ok && back_ok && stops_ok));
    }

    // Quitar solapes: the fill under another fill leaves a hole for it, a hair smaller than the
    // one above so no cloth shows; nothing changes when nothing lies above.
    {
        let spec = |ko: bool| StitchSpec { kind: StitchKind::Fill, underlay: false, lock: false, pull: 0.0, angle: 0.0, knockout: ko, ..StitchSpec::default() };
        let page_with = |ko: bool, top_at: f64| -> Page {
            let under = shape_node(1, rect(30.0, 30.0), solid(0x336699), StrokeStyle::default(), Xf::default(), spec(ko));
            let over = shape_node(2, rect(10.0, 10.0), solid(0xCC3333), StrokeStyle::default(), Xf::translate(top_at * MM, 10.0 * MM), spec(false));
            let mut layer = Node::new(100, "Capa", Kind::Group);
            layer.children = vec![under, over];
            let mut pg = Page::new(1, "Prueba", 100.0 * MM, 100.0 * MM);
            pg.layers.push(layer);
            pg
        };
        let blocks_for = |pg: &Page, id: u64| -> Vec<Block> { stitch::page_blocks(pg, &doc, &layouts).iter().filter(|(i, _)| *i == id).flat_map(|(_, b)| b.iter().cloned()).collect() };
        let (plain, cut, apart) = (page_with(false, 10.0), page_with(true, 10.0), page_with(true, 60.0));
        let (a_plain, a_cut, b_cut, a_apart) = (blocks_for(&plain, 1), blocks_for(&cut, 1), blocks_for(&cut, 2), blocks_for(&apart, 1));
        let n_plain = pts_of(&a_plain).len();
        let n_cut = pts_of(&a_cut).len();
        // Nothing of the fill under the square (10..20 mm) except a hair at its edge.
        let in_hole = |bl: &[Block]| pts_of(bl).iter().filter(|(p, _)| p.x > 10.3 * MM && p.x < 19.7 * MM && p.y > 10.3 * MM && p.y < 19.7 * MM).count();
        // (Fewer points, though not a ninth fewer: each row crossing the hole is split in two, and
        // both new ends are needle points.)
        let (inside_plain, inside_cut) = (in_hole(&a_plain), in_hole(&a_cut));
        let hole_ok = inside_plain > 20 && inside_cut == 0 && n_cut < n_plain;
        // It goes up to the edge of the hole (under the square's edge, by the overlap): rows
        // end at 9.75... the left edge at x = 10 + 0.25 mm, at the height of its middle.
        let edge_ok = pts_of(&a_cut).iter().any(|(p, _)| (p.x / MM - 10.25).abs() < 0.06 && p.y > 14.0 * MM && p.y < 16.0 * MM);
        // The one above is what it was; the one with nothing above it is too.
        let top_same = blocks_for(&plain, 2) == b_cut;
        let apart_same = pts_of(&a_apart) == pts_of(&a_plain);
        // The page says which fills lie under another and leave no hole yet.
        let want = crate::stitchknock::overlapped(&plain, &doc, &layouts) == vec![1] && crate::stitchknock::overlapped(&cut, &doc, &layouts).is_empty() && crate::stitchknock::overlapped(&apart, &doc, &layouts).is_empty();
        // Old documents open as they were (no hole), and the setting is saved.
        let old: StitchSpec = serde_json::from_str(r#"{"kind":"Fill","density":0.5}"#).unwrap_or_default();
        let saved = serde_json::to_string(&spec(true)).unwrap_or_default().contains("\"knockout\":true");
        let old_ok = !old.knockout && saved;
        out.push((format!("bordados: quitar solapes deja un hueco bajo el relleno de encima sin descubrir la tela (hueco {hole_ok}: {inside_cut} de {inside_plain} puntadas dentro, {} de {} puntos, borde {edge_ok}, el de encima igual {top_same}, sin nada encima igual {apart_same}, avisa {want}, guardado {old_ok})", n_cut, n_plain), hole_ok && edge_ok && top_same && apart_same && want && old_ok));
    }

    // The simulation, the needle and the thread's travel follow the order the design is sewn in:
    // with the optimised order the reds come together; every block is sewn once.
    {
        let p = |x: f64, y: f64| Point::new(x * MM, y * MM);
        let mk = |c: u32, x: f64| Block { color: Rgba::hex(c), pts: (0..6).map(|i| (p(x + i as f64, 10.0), false)).collect(), stop: false };
        let blocks = vec![mk(0xD62828, 0.0), mk(0x1E6FD9, 20.0), mk(0xD62828, 40.0), mk(0x1E6FD9, 60.0), mk(0xD62828, 80.0)];
        let page: Vec<(u64, Arc<Vec<Block>>)> = blocks.iter().enumerate().map(|(i, b)| (i as u64 + 1, Arc::new(vec![b.clone()]))).collect();
        let key = crate::stitchcards::blocks_key(&page);
        let plain = crate::stitchcards::sewn_order(&page, key, false);
        let best = crate::stitchcards::sewn_order(&page, key, true);
        let changes = |ord: &[(usize, usize)]| ord.windows(2).filter(|w| page[w[0].0].1[w[0].1].color != page[w[1].0].1[w[1].1].color).count();
        let perm = {
            let mut v: Vec<usize> = best.iter().map(|x| x.0).collect();
            v.sort();
            v == vec![0, 1, 2, 3, 4]
        };
        let ordered: Vec<Block> = best.iter().map(|(i, b)| page[*i].1[*b].clone()).collect();
        let same_as_design = ordered == crate::stitchmore::sew_order(blocks.clone());
        let counts = Block { color: Rgba::BLACK, pts: vec![(p(0.0, 0.0), false), (p(1.0, 0.0), false), (p(5.0, 0.0), true), (p(6.0, 0.0), false)], stop: false };
        // Three needle points (the jump's landing only moves the frame), two lengths of thread.
        let seg_ok = counts.stitches() == 3 && counts.segments() == 2;
        let (cp, cb) = (changes(&plain), changes(&best));
        out.push((format!("bordados: la simulación y el paso del hilo siguen el orden del diseño (en el orden de las capas {cp} cambios de color, optimizado {cb}; cada bloque una vez {perm}, igual que el diseño {same_as_design}, puntadas contadas {seg_ok})"), cp == 4 && cb == 1 && perm && same_as_design && seg_ok));
    }

    // No stitch of no length: the lock ends on the first point itself, not on a second needle
    // hole there (the review would flag every object).
    {
        let fill = blocks_of(&shape_node(1, rect(20.0, 20.0), solid(0x336699), StrokeStyle::default(), Xf::default(), StitchSpec::default()));
        let satin = blocks_of(&shape_node(2, poly_path(&[(0.0, 0.0), (20.0, 5.0), (30.0, 0.0)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0x1E6FD9), 3.0 * MM), Xf::default(), StitchSpec { kind: StitchKind::Satin, ..StitchSpec::default() }));
        let run = blocks_of(&shape_node(3, poly_path(&[(0.0, 0.0), (30.0, 0.0)], false), Paint::None, StrokeStyle::solid(Rgba::hex(0x1D1D1F), 0.4 * MM), Xf::default(), StitchSpec { kind: StitchKind::Run, ..StitchSpec::default() }));
        let zero = |b: &[Block]| lengths_mm(b).iter().filter(|l| **l < 0.05).count();
        let locked = |b: &[Block]| b.first().is_some_and(|x| x.pts.len() > 8 && x.pts[0].0 == x.pts[2].0 && x.pts[1].0 == x.pts[3].0 && x.pts[0].0 != x.pts[1].0);
        let (zf, zs, zr) = (zero(&fill), zero(&satin), zero(&run));
        out.push((format!("bordados: ninguna puntada mide cero y el remate sigue ahí (relleno {zf}, satén {zs}, corrido {zr}; remate {})", locked(&fill) && locked(&satin) && locked(&run)), zf == 0 && zs == 0 && zr == 0 && locked(&fill) && locked(&satin) && locked(&run)));
    }

    // The machine files hold what the design has: the stitches, the colour changes, the size
    // and, in the files that carry them, each colour's thread.
    {
        let spec = |c: u32, kind: StitchKind| StitchSpec { kind, color: Some(Rgba::hex(c)), ..StitchSpec::default() };
        let line = |c: u32, pts: &[(f64, f64)], w: f64, kind: StitchKind| shape_node(10 + c as u64 % 97, poly_path(pts, false), Paint::None, StrokeStyle::solid(Rgba::hex(c), w * MM), Xf::default(), spec(c, kind));
        let nodes = vec![
            shape_node(1, rect(24.0, 18.0), solid(0xD62828), StrokeStyle::default(), Xf::translate(5.0 * MM, 5.0 * MM), spec(0xD62828, StitchKind::Fill)),
            line(0x1E6FD9, &[(8.0, 30.0), (30.0, 30.0), (30.0, 40.0)], 3.0, StitchKind::Satin),
            shape_node(3, rect(14.0, 14.0), solid(0x2A9D4B), StrokeStyle::default(), Xf::translate(36.0 * MM, 8.0 * MM), spec(0x2A9D4B, StitchKind::Cross)),
            line(0x1D1D1F, &[(4.0, 50.0), (40.0, 52.0)], 0.5, StitchKind::Run),
        ];
        let blocks: Vec<Block> = nodes.iter().flat_map(|n| blocks_of(n)).collect();
        let d = Design::from_blocks_with("Archivos", &blocks, &DesignOpts::default());
        let st = d.stats();
        let changes = |x: &Design| x.stitches.iter().filter(|s| s.2 == Cmd::Color).count();
        let count = |x: &Design| x.stitches.iter().filter(|s| s.2 == Cmd::Stitch).count();
        let mut bad: Vec<String> = vec![];
        let mut report: Vec<String> = vec![];
        for (ext, _) in stitch::FORMATS {
            let Some(back) = stitch::read(&stitch::write(&d, ext), ext) else {
                bad.push(format!("{ext}: no se lee"));
                continue;
            };
            let bs = back.stats();
            let same_size = (bs.w - st.w).abs() < 0.3 && (bs.h - st.h).abs() < 0.3;
            let thread_ok = match ext {
                "pes" | "pec" => back.colors == stitch::thread_numbers(ThreadChart::Brother, &d.colors).iter().map(|t| t.1).collect::<Vec<_>>(),
                "jef" => back.colors == stitch::thread_numbers(ThreadChart::Janome, &d.colors).iter().map(|t| t.1).collect::<Vec<_>>(),
                _ => true,
            };
            report.push(format!("{ext} {} p/{} c", count(&back), changes(&back)));
            if count(&back) != count(&d) || changes(&back) != changes(&d) || !same_size || !thread_ok || sewn(&back) != sewn(&d) {
                bad.push(format!("{ext}: {} puntadas y {} cambios (eran {} y {}), medidas {same_size}, hilos {thread_ok}", count(&back), changes(&back), count(&d), changes(&d)));
            }
        }
        let shape_ok = changes(&d) == 3 && st.colors == 4 && count(&d) > 300;
        out.push((format!("bordados: los cinco archivos se escriben y se leen con las mismas puntadas ({}), cambios de color ({}), medidas y, en PES, PEC y JEF, los hilos de su carta{}", count(&d), changes(&d), if bad.is_empty() { format!(" [{}]", report.join(" · ")) } else { format!("; fallan {}", bad.join("; ")) }), shape_ok && bad.is_empty()));
    }
    out
}
