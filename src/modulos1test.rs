//! Checks of this round's additions to Graph, Board, Code, Math and Trace: the self test's
//! (`--selftest`) and the captures' (`YADESIGN_TEST=m1:<scene>`, with `--studio <mode>`
//! `--screenshot <file.png>`).
//!
//! Scenes: board-format, board-cond, board-data, code-logo, code-check, code-series,
//! graph-timeline, graph-swimlane, graph-lines.

use crate::app::{App, Persona};
use crate::model::*;
use eframe::egui;

/// The self test's checks of this round.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut v = vec![];
    v.extend(crate::boardfmt::self_checks());
    v.extend(crate::boardfilter::self_checks());
    v.extend(crate::formulas2::self_checks());
    v.extend(crate::codeplus::self_checks(fonts));
    v.extend(crate::mathplus::self_checks(fonts));
    v.extend(crate::trace::self_checks());
    v.extend(graph_checks(fonts));
    v
}

/// Whether a path goes through the inside of a box.
fn goes_through(path: &kurbo::BezPath, r: kurbo::Rect) -> bool {
    use kurbo::ParamCurve;
    let inner = r.inflate(-1.0, -1.0);
    path.segments().any(|s| (0..=60).any(|k| inner.contains(s.eval(k as f64 / 60.0))))
}

/// Graph's timelines, swimlanes and finished lines.
fn graph_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::graph::{self, Diagram, DiagramKind, Dir, LinkStyle};
    let mut v = vec![];
    // A timeline: its events alternate above and below the axis, each with its marker on it.
    let d = graph::example(DiagramKind::Timeline);
    let l = graph::layout(&d, fonts);
    let root = d.roots()[0];
    let events = d.kids(root);
    let axis = l.node(root).map(|n| n.rect.center()).unwrap_or_default();
    let alternate = events.iter().enumerate().all(|(i, e)| l.node(*e).is_some_and(|n| (n.rect.center().y < axis.y) == (i % 2 == 0)));
    let markers = l.decor.iter().filter(|dc| dc.fill.is_some() && dc.node.is_some_and(|n| events.contains(&n))).count();
    v.push((format!("diagramas: la línea de tiempo reparte {} hitos arriba y abajo del eje, cada uno con su marca ({markers} marcas)", events.len()), alternate && markers == events.len() && l.nodes.len() == d.nodes.len()));
    // Down, its events alternate left and right.
    let mut dv = d.clone();
    dv.dir = Dir::Down;
    let lv = graph::layout(&dv, fonts);
    let axis_v = lv.node(root).map(|n| n.rect.center()).unwrap_or_default();
    let side = events.iter().enumerate().all(|(i, e)| lv.node(*e).is_some_and(|n| (n.rect.center().x < axis_v.x) == (i % 2 == 0)));
    let down = events.windows(2).all(|p| matches!((lv.node(p[0]), lv.node(p[1])), (Some(a), Some(b)) if b.rect.center().y > a.rect.center().y));
    v.push(("diagramas: la línea de tiempo vertical baja con sus hitos a izquierda y derecha".to_string(), side && down));
    // A swimlane diagram: each step in its lane, after what leads to it.
    let d = graph::example(DiagramKind::Swimlane);
    let l = graph::layout(&d, fonts);
    let root = d.roots()[0];
    let in_lanes = d.kids(root).iter().all(|lane| {
        let band = l.node(*lane).map(|n| n.rect);
        let mut steps = d.kids(*lane);
        steps.extend(steps.clone().iter().flat_map(|s| d.kids(*s)));
        !steps.is_empty() && steps.iter().all(|s| matches!((band, l.node(*s)), (Some(b), Some(n)) if n.rect.center().y > b.y0 && n.rect.center().y < b.y1 && n.rect.x0 > b.x1))
    });
    let after = d.links.iter().all(|k| matches!((l.node(k.from), l.node(k.to)), (Some(a), Some(b)) if b.rect.x0 >= a.rect.x1));
    let lines = l.edges.iter().filter(|e| e.link.is_some() && e.arrow.is_some()).count();
    v.push((format!("diagramas: carriles con cada paso en su carril y después de lo que lleva a él ({lines} flechas)"), in_lanes && after && lines == d.links.len()));
    // Corners rounded: the same ends, curves in between.
    let mut r = d.clone();
    r.round = 10.0;
    let lr = graph::layout(&r, fonts);
    let ends = |l: &graph::Laid| l.edges.iter().map(|e| (e.path.segments().next().map(|s| kurbo::ParamCurve::eval(&s, 0.0)), e.path.segments().last().map(|s| kurbo::ParamCurve::eval(&s, 1.0)))).collect::<Vec<_>>();
    let curves = lr.edges.iter().filter(|e| e.path.elements().iter().any(|el| matches!(el, kurbo::PathEl::QuadTo(..)))).count();
    v.push((format!("diagramas: las esquinas redondeadas dejan los extremos de cada línea donde estaban ({curves} líneas con curvas)"), ends(&l) == ends(&lr) && curves > 0));
    // A line that would go through a node goes round it when asked.
    let mut n = Diagram::new(DiagramKind::Network);
    n.nodes.clear();
    let (a, c, b) = (n.add_root("A"), n.add_root("C"), n.add_root("B"));
    for (id, x) in [(a, 0.0), (c, 170.0), (b, 340.0)] {
        if let Some(m) = n.node_mut(id) {
            m.pin = Some([x, 0.0]);
        }
    }
    n.add_link(a, b);
    n.links[0].look.route = Some(LinkStyle::Elbow);
    let through = |d: &Diagram| {
        let l = graph::layout(d, fonts);
        let mid = l.node(c).map(|m| m.rect).unwrap_or_default();
        l.edges.first().map(|e| (goes_through(&e.path, mid), e.path.elements().len())).unwrap_or((false, 0))
    };
    let before = through(&n);
    n.avoid = true;
    let after = through(&n);
    v.push((format!("diagramas: «esquivar los nodos» rodea el nodo del medio (antes cruza {}, después {} y tiene {} puntos)", before.0, after.0, after.1), before.0 && !after.0 && after.1 > 3));
    v
}

impl App {
    /// Once a frame: the answers of the file windows, and the scene a capture asked for.
    pub(crate) fn modulos1_test(&mut self, ctx: &egui::Context) {
        self.modulos1_step(ctx);
        let Some(scene) = std::env::var("YADESIGN_TEST").ok().and_then(|t| t.strip_prefix("m1:").map(str::to_string)) else { return };
        if self.frame_no == 8 {
            self.m1_scene(&scene);
        }
        // A section in view once the scene is set up.
        if self.frame_no == 30 {
            let title = match scene.as_str() {
                "board-format" => Some("Formato de número"),
                "board-cond" => Some("Formato condicional"),
                "board-data" => Some("Datos y resumen"),
                "board-filter" => Some("Ordenar y filtrar"),
                "code-logo" => Some("Logotipo y marco"),
                "code-check" => Some("Comprobar lectura"),
                "code-series" => Some("Serie de códigos"),
                "graph-lines" => Some("Estilo"),
                "math-templates" => Some("Plantillas"),
                "math-gallery" => Some("Fórmulas conocidas"),
                "math-number" => Some("Numeración"),
                "math-values" => Some("Tabla de valores"),
                "trace-prepare" => Some("Preparar la imagen"),
                "trace-mine" => Some("Mis ajustes"),
                _ => None,
            };
            if let Some(t) = title {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), t.to_string()));
            }
        }
    }

    fn m1_scene(&mut self, scene: &str) {
        match scene.split('-').next().unwrap_or("") {
            "board" => self.m1_board_scene(scene),
            "code" => self.m1_code_scene(scene),
            "graph" => self.test_graph_m1(scene),
            "math" => self.m1_math_scene(scene),
            "trace" => self.test_trace_m1(scene),
            _ => {}
        }
    }

    /// Formulas (one, or two numbered) and a graph with its table of values.
    fn m1_math_scene(&mut self, scene: &str) {
        use crate::plot::{Plot, PlotFn, COLORS};
        self.set_persona(Persona::Math);
        self.set_tool(crate::tools::Tool::Formula);
        if scene == "math-values" {
            let p = Plot {
                functions: vec![PlotFn { expr: "x^2 - 2".into(), ..Default::default() }, PlotFn { expr: "2*sin(x)".into(), color: COLORS[1], ..Default::default() }],
                x: [-4.0, 4.0],
                y: [-3.0, 6.0],
                ..Plot::default()
            };
            self.plot_insert(0, kurbo::Point::new(130.0, 120.0), p);
            self.math_kb = crate::mathedit::KEYBOARDS.len();
            return;
        }
        self.formula_draft.size = 28.0;
        self.formula_draft.src = "E = mc^{2}".into();
        if scene == "math-number" {
            self.formula_draft.tag = "1".into();
            self.formula_draft.tag_at = 420.0;
        }
        self.insert_formula(Some((0, kurbo::Point::new(297.0, 160.0))));
        if scene == "math-number" {
            self.formula_draft.src = "\\int_{0}^{1} x^{2} \\, dx = \\frac{1}{3}".into();
            self.formula_draft.tag = "2".into();
            self.insert_formula(Some((0, kurbo::Point::new(297.0, 260.0))));
        }
    }

    /// The Ventas table with money, percentages, rules and chosen cells.
    fn m1_board_scene(&mut self, _scene: &str) {
        self.set_persona(Persona::Table);
        self.test_table_mode();
        let Some(id) = self.table_target() else { return };
        use crate::boardfmt::*;
        self.table_edit(id, "Prueba de Tabla", |tb| {
            let money = NumFmt::of(NumKind::Currency);
            for r in 2..5 {
                tb.look_mut(r, 2).num = Some(money.clone());
                tb.look_mut(r, 3).num = Some(money.clone());
                tb.look_mut(r, 1).num = Some(NumFmt { decimals: 0, ..NumFmt::of(NumKind::Number) });
            }
            tb.look_mut(5, 3).num = Some(money.clone());
            tb.cond.push(CondRule { range: [2, 3, 4, 3], kind: CondKind::Scale(Rgba::hex(0xFF8F86), Some(Rgba::hex(0xFFE27A)), Rgba::hex(0x7BDC8E)), fill: None, ink: None, bold: false });
            tb.cond.push(CondRule { range: [2, 1, 4, 1], kind: CondKind::Bars(Rgba::hex(0x7FB6FF)), fill: None, ink: None, bold: false });
            tb.cond.push(CondRule { range: [2, 2, 4, 2], kind: CondKind::Greater(3.6), fill: Some(Rgba::hex(0xFFD6D1)), ink: Some(Rgba::hex(0xB3261E)), bold: true });
            tb.tidy_looks();
        });
        self.table_cell = Some((id, 2, 2));
        self.table_cell_end = Some((4, 3));
    }

    /// A QR with a clear area for a logo, a text under it and a frame, placed and chosen.
    fn m1_code_scene(&mut self, _scene: &str) {
        use crate::codes::{Code, CodeKind};
        self.set_persona(Persona::Code);
        self.set_tool(crate::tools::Tool::Code);
        let mut c = Code::new(CodeKind::Qr);
        c.data = "https://ya.design/hola-mundo".into();
        c.fields = vec![c.data.clone()];
        c.ecc = 3;
        c.hole = 22;
        c.hole_shape = 1;
        c.centre = "YA!".into();
        c.caption = "Escanéame".into();
        c.frame = true;
        c.dots = 2;
        c.eyes = 1;
        self.code_draft = c;
        self.code_ink = Rgba::hex(0x1D3557);
        self.insert_code(Some((0, kurbo::Point::new(297.0, 300.0))));
    }
}
