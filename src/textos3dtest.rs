//! Checks of this round (2026-12-19): Draw's own Carácter and Párrafo on Chart's and Graph's
//! texts (src/modetext.rs, src/charttext.rs) and the 3D view alike in both (src/view3dui.rs,
//! src/graph3d.rs) — the self test's (`self_checks`) and the captures' scenes,
//! `YADESIGN_TEST=tool:selección YADESIGN_TX=<scene>` (`tool:` keeps the scripted drawing session
//! away), done at frame 40:
//! - `chart-title`: Chart's sample, the columns' title written on two lines in a type of its own
//!   (Bold Italic, wider lines), chosen; its card first in the options;
//! - `chart-legend`: the same chart, the legend's second entry chosen (a Light style);
//! - `graph-node`: the org chart, a person chosen, in a subfamily of the diagram's family with
//!   lines further apart;
//! - `graph-line`: the flowchart, a labelled line chosen;
//! - `draw-text`: a text frame of Draw's chosen with the selection (to compare);
//! - `chart-3d`, `graph-3d`: a chart and a diagram in 3D with their turn control held (its turn and
//!   tilt beside it) and their «Vista 3D» card;
//!
//! adding `+estilo` opens the Estilo palette beside the options, `+parrafo` unfolds Párrafo and
//! `+texto` takes the Texto tool (what's chosen kept).

use crate::app::App;
use crate::chart::charttext::TextFmt;
use crate::chart::{Chart, ChartKind, Part, Prim};
use crate::graph::{self, DiagramKind, TextOf};
use crate::model::*;
use crate::text::FontDb;
use eframe::egui;

/// The style of `family` that's neither its regular nor its bold nor their italics (a Light, a
/// Medium…), when it has one.
fn other_style(fonts: &FontDb, family: &str) -> Option<String> {
    let styles = fonts.styles(family);
    ["Light", "Ultra Light", "Medium", "Demi Bold", "Semibold", "Thin", "Heavy"].iter().map(|s| s.to_string()).find(|s| styles.contains(s)).or_else(|| styles.iter().find(|s| !matches!(s.as_str(), "Regular" | "Bold" | "Italic" | "Bold Italic")).cloned())
}

fn texts(fonts: &FontDb, c: &Chart) -> Vec<crate::chart::TextPrim> {
    c.build(fonts).prims.into_iter().filter_map(|p| if let Prim::Text(t) = p { Some(t) } else { None }).collect()
}

/// The self test's checks of this round.
pub fn self_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    chart_checks(fonts, &mut out);
    graph_checks(fonts, &mut out);
    view3d_checks(fonts, &mut out);
    out
}

/// A chart's pieces: a style of the family and the line spacing on the chosen piece only; what
/// Párrafo keeps acting on each piece; older charts as they were.
fn chart_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    let mut c = Chart::new(ChartKind::Column);
    c.title = "Ventas\nde 2025".into();
    c.subtitle = "Primera línea\nsegunda línea".into();
    let before = texts(fonts, &c);
    let title_lines = |t: &[crate::chart::TextPrim]| -> Vec<f64> { t.iter().filter(|x| x.text == "Ventas" || x.text == "de 2025").map(|x| x.at.y).collect() };
    let sub_lines = |t: &[crate::chart::TextPrim]| -> Vec<f64> { t.iter().filter(|x| x.text == "Primera línea" || x.text == "segunda línea").map(|x| x.at.y).collect() };
    let gap = |ys: &[f64]| if ys.len() == 2 { ys[1] - ys[0] } else { 0.0 };
    let two = title_lines(&before).len() == 2 && sub_lines(&before).len() == 2;
    // Bold Italic and the line spacing on the title only.
    c.set_fmt(Some(Part::Title), &TextFmt { style: Some("Bold Italic".into()), leading: Some(Leading::Fixed(44.0)), ..TextFmt::default() });
    let now = texts(fonts, &c);
    let styled = now.iter().filter(|x| x.text == "Ventas" || x.text == "de 2025").all(|x| x.fmt.as_ref().is_some_and(|f| f.style == "Bold Italic"));
    let spaced = (gap(&title_lines(&now)) - 44.0).abs() < 1e-6;
    let sub_same = (gap(&sub_lines(&now)) - gap(&sub_lines(&before))).abs() < 1e-6 && now.iter().filter(|x| x.text.starts_with("Primera") || x.text.starts_with("segunda")).all(|x| x.fmt.is_none());
    let others = before.iter().filter(|x| !x.text.contains("Ventas") && !x.text.contains("2025") && !x.text.contains("línea")).count() == now.iter().filter(|x| !x.text.contains("Ventas") && !x.text.contains("2025") && !x.text.contains("línea")).count();
    out.push((format!("gráficos: un título de dos líneas toma «Bold Italic» y su propio interlineado (estilo {styled}, 44 pt entre líneas {spaced}, {two}); el subtítulo y el resto no cambian ({sub_same}, {others})"), two && styled && spaced && sub_same && others));
    // A Light (or another style of the family) on a legend's entry: its letters in that face.
    let sub = other_style(fonts, &c.font);
    let entry_ok = match &sub {
        Some(s) => {
            let mut d = c.clone();
            d.set_fmt(Some(Part::LegendEntry(1)), &TextFmt { style: Some(s.clone()), ..TextFmt::default() });
            let t = texts(fonts, &d);
            let name1 = d.series[1].name.clone();
            let name0 = d.series[0].name.clone();
            let want = fonts.face(&d.font, s).map(|f| f.id);
            let laid = t.iter().find(|x| x.text == name1).and_then(|x| crate::chart::charttext::laid(fonts, x)).and_then(|l| l.glyphs.first().map(|g| g.face.id));
            let other = t.iter().filter(|x| x.text == name0).all(|x| x.fmt.is_none());
            want.is_some() && laid == want && other
        }
        None => true,
    };
    out.push((format!("gráficos: una entrada de la leyenda toma otra subfamilia de su fuente ({}) en sus propias letras, la otra entrada igual ({entry_ok})", sub.clone().unwrap_or_else(|| "sin otras".into())), entry_ok));
    // The whole chart's line spacing reaches every piece (the title lets go of its own). The
    // legend's rows go as far apart as its paragraph says, inside its indents.
    let mut w = c.clone();
    w.set_fmt(None, &TextFmt { leading: Some(Leading::Fixed(30.0)), ..TextFmt::default() });
    let tw = texts(fonts, &w);
    let whole_ok = (gap(&sub_lines(&tw)) - 30.0).abs() < 1e-6 && (gap(&title_lines(&tw)) - 30.0).abs() < 1e-6;
    let mut r = Chart::new(ChartKind::Column);
    r.legend = crate::chart::LegendPos::Right;
    let rows = |c: &Chart| -> f64 {
        let t = texts(fonts, c);
        let ys: Vec<f64> = c.series.iter().filter_map(|s| t.iter().find(|x| x.text == s.name).map(|x| x.at.y)).collect();
        if ys.len() >= 2 {
            ys[1] - ys[0]
        } else {
            0.0
        }
    };
    let r0 = rows(&r);
    let x0 = texts(fonts, &r).iter().find(|x| x.text == r.series[0].name).map(|x| x.at.x).unwrap_or(0.0);
    r.set_fmt(Some(Part::Legend), &TextFmt { leading: Some(Leading::Auto(300.0)), right_indent: Some(20.0), ..TextFmt::default() });
    let r1 = rows(&r);
    let x1 = texts(fonts, &r).iter().find(|x| x.text == r.series[0].name).map(|x| x.at.x).unwrap_or(0.0);
    let legend_ok = r1 > r0 * 1.8 && (x0 - x1 - 20.0).abs() < 0.5;
    out.push((format!("gráficos: el interlineado del gráfico entero llega a sus títulos ({whole_ok}); la leyenda separa sus filas ({r0:.1} → {r1:.1}) y respeta su sangría ({:.1})", x0 - x1), whole_ok && legend_ok));
    // What Párrafo keeps acting: a title its indents and line spacing, a note its lines, a value's
    // label nothing (it shows only Carácter); older charts open with nothing new saved.
    let (_, title_rows) = Chart::para_takes(Some(Part::Title));
    let (value_aligns, value_rows) = Chart::para_takes(Some(Part::PointValue(0, 0)));
    let rows_ok = ["Interlineado", "Sangría izquierda", "Sangría derecha", "Primera línea", "Espacio antes", "Espacio después"].iter().all(|r| title_rows.contains(r)) && value_rows.is_empty() && !value_aligns.iter().any(|a| *a) && Chart::para_takes(Some(Part::Note(0))).1.contains(&"Interlineado");
    let pf = c.para_fmt(Some(Part::Title));
    let shown = pf.leading == Leading::Fixed(44.0) && c.para_fmt(Some(Part::Legend)).leading == Leading::Auto(155.0);
    let plain = serde_json::to_string(&Chart::new(ChartKind::Line)).unwrap_or_default();
    let old: Option<TextFmt> = serde_json::from_str(r#"{"size":12.0,"align":"Center"}"#).ok();
    let old_ok = !plain.contains("leading") && !plain.contains("indent") && old.is_some_and(|o| o.leading.is_none() && o.size == Some(12.0));
    let round = serde_json::to_string(&c).ok().and_then(|s| serde_json::from_str::<Chart>(&s).ok()).is_some_and(|b| b.para_fmt(Some(Part::Title)) == pf);
    out.push((format!("gráficos: Párrafo actúa en lo que cada parte conserva (filas {rows_ok}, muestra su interlineado {shown}); se guarda y se lee ({round}); los anteriores se abren igual ({old_ok})"), rows_ok && shown && round && old_ok));
    // The titles' place is the whole chart's Párrafo alignment (no copy of it in «Acabado»).
    use crate::chart::chartfinish::TitleAlign;
    let places: Vec<(&str, bool)> = TitleAlign::ALL
        .iter()
        .map(|a| {
            let al = match a {
                TitleAlign::Left => Align::Left,
                TitleAlign::Center => Align::Center,
                TitleAlign::Right => Align::Right,
            };
            let mut t = Chart::new(ChartKind::Column);
            t.set_fmt(None, &TextFmt { align: Some(al), ..TextFmt::default() });
            (a.name(), t.finish.title_align == *a && t.para_fmt(None).align == al)
        })
        .collect();
    let places_ok = places.iter().all(|p| p.1);
    out.push((format!("gráficos: el sitio de los títulos es la alineación de Párrafo del gráfico entero ({places:?})"), places_ok));
}

/// A diagram's node: another style of its family and its own line spacing, the other nodes as
/// they were.
fn graph_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    let mut d = graph::example(DiagramKind::OrgChart);
    d.relayout(fonts);
    let before = d.laid.clone().unwrap_or_default();
    let ana = d.nodes.iter().find(|n| n.text.starts_with("Ana")).map(|n| n.id).unwrap_or(0);
    let luis = d.nodes.iter().find(|n| n.text.starts_with("Luis")).map(|n| n.id).unwrap_or(0);
    let line_gap = |l: &graph::Laid, id: u32| -> f64 {
        let spans = l.node(id).and_then(|n| n.block.as_ref()).map(|b| b.line_spans()).unwrap_or_default();
        if spans.len() >= 2 {
            spans[1].5 - spans[0].5
        } else {
            0.0
        }
    };
    let faces = |l: &graph::Laid, id: u32| -> Vec<usize> {
        let mut v: Vec<usize> = l.node(id).and_then(|n| n.block.as_ref()).map(|b| b.letter_looks().iter().map(|g| g.0).collect()).unwrap_or_default();
        v.sort();
        v.dedup();
        v
    };
    let sub = other_style(fonts, &d.font).unwrap_or_else(|| "Bold".into());
    let (cf, pf) = graph::formats_of(fonts, &d, TextOf::Node(ana));
    let mut cv = cf.clone();
    cv.style = sub.clone();
    let mut pv = pf.clone();
    pv.leading = Leading::Fixed(cf.size * 3.0);
    graph::set_formats(&mut d, TextOf::Node(ana), (&cf, &cv), (&pf, &pv));
    d.relayout(fonts);
    let after = d.laid.clone().unwrap_or_default();
    let want = fonts.face(&d.font, &sub).map(|f| f.id);
    let in_sub = want.is_some_and(|w| faces(&after, ana) == vec![w]);
    let wider = line_gap(&after, ana) > line_gap(&before, ana) * 1.8;
    let others = d.nodes.iter().filter(|n| n.id != ana).all(|n| faces(&before, n.id) == faces(&after, n.id) && (line_gap(&before, n.id) - line_gap(&after, n.id)).abs() < 1e-6);
    let shown = graph::formats_of(fonts, &d, TextOf::Node(ana));
    let read = shown.0.style == sub && shown.1.leading == Leading::Fixed(cf.size * 3.0) && graph::formats_of(fonts, &d, TextOf::Node(luis)).1.leading != shown.1.leading;
    out.push((format!("diagramas: un nodo toma otra subfamilia ({sub}) y su propio interlineado (cara {in_sub}, líneas más separadas {wider}); los demás nodos no cambian ({others}); Carácter y Párrafo lo muestran ({read})"), in_sub && wider && others && read));
}

/// The 3D view alike: a diagram takes the light's looks and casts a shadow as a chart does, both
/// turn the same way per point dragged, older diagrams open as they were.
fn view3d_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    use crate::chart::chart3d::Lighting;
    let mut d = graph::example(DiagramKind::OrgChart);
    d.view3d.on = true;
    d.relayout(fonts);
    let base = d.laid.clone().unwrap_or_default();
    let fills = |l: &graph::Laid| -> Vec<[u8; 4]> { l.decor.iter().filter_map(|x| x.fill.map(|c| c.to_u8())).collect() };
    let mut differ = 0;
    for look in [Lighting::Soft, Lighting::Bright, Lighting::Metal, Lighting::Plastic, Lighting::Matte] {
        let mut e = d.clone();
        e.view3d.lighting = look;
        e.relayout(fonts);
        if e.laid.as_ref().is_some_and(|l| fills(l) != fills(&base)) {
            differ += 1;
        }
    }
    let shade = |l: &graph::Laid| l.decor.iter().filter(|x| x.node.is_none() && x.fill.is_some_and(|c| c.r == 0.0 && c.g == 0.0 && c.b == 0.0 && c.a > 0.0 && c.a < 0.6)).count();
    let mut s = d.clone();
    s.view3d.shadow = 70.0;
    s.relayout(fonts);
    let shadows = s.laid.as_ref().map(|l| shade(l)).unwrap_or(0);
    let mut lying = d.clone();
    lying.view3d = lying.view3d.preset(3);
    lying.view3d.shadow = 70.0;
    lying.relayout(fonts);
    let lying_shadows = lying.laid.as_ref().map(|l| shade(l)).unwrap_or(0);
    out.push((format!("vista 3D de los diagramas: los cinco estilos de luz de los gráficos ({differ}) y su sombra en el fondo ({shadows}) y en el suelo ({lying_shadows}), sin sombra por defecto ({})", shade(&base)), differ == 5 && shadows > 0 && lying_shadows > 0 && shade(&base) == 0));
    // The same drag turns a chart and a diagram alike; older diagrams open with the plain look.
    let chart_turn = crate::chartplus::turned(ChartKind::Column, 22.0, 18.0, 40.0, 10.0, false);
    let (yaws, pitches) = d.view3d.limits(d.kind);
    let graph_turn = crate::chartplus::view3dui::turn_by(22.0, 18.0, 40.0, 10.0, false, yaws, pitches);
    let old: Option<graph::Diagram> = serde_json::from_str(r#"{"kind":"OrgChart","nodes":[{"id":1,"text":"A"}],"view3d":{"on":true,"yaw":10.0}}"#).ok();
    let old_ok = old.is_some_and(|o| o.view3d.on && o.view3d.lighting == Lighting::Normal && o.view3d.shadow == 0.0 && (o.view3d.yaw - 10.0).abs() < 1e-9);
    out.push((format!("vista 3D: el control de giro gira igual un gráfico y un diagrama ({chart_turn:?} {graph_turn:?}); los diagramas anteriores se abren con la luz normal y sin sombra ({old_ok})"), chart_turn == graph_turn && old_ok));
}

impl App {
    /// Once a frame (src/app.rs): a diagram in 3D's turn control (graph3dui.rs) and this round's
    /// captures (YADESIGN_TX=…, see the top of this file).
    pub(crate) fn textos3d_step(&mut self, ctx: &egui::Context) {
        self.graph_turn_control(ctx);
        self.textos3d_test(ctx);
    }

    fn textos3d_test(&mut self, ctx: &egui::Context) {
        let Some(scene) = std::env::var("YADESIGN_TX").ok() else { return };
        if !std::env::var("YADESIGN_TEST").is_ok_and(|t| t.starts_with("tool:")) {
            return;
        }
        let name = scene.split('+').next().unwrap_or("").to_string();
        match self.frame_no {
            40 => self.textos3d_scene(&name, scene.contains("+estilo")),
            44 => {
                // The card the scene is about, at the top of the options.
                let card = self.textos3d_card(&name);
                if let Some(c) = card {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), c));
                }
            }
            // The 3D scenes: the turn control held and moved a little, its values beside it.
            52 | 54 | 56 if name.ends_with("-3d") => self.textos3d_turn_press(),
            // The pointer away, so no pop-up help covers what's captured (not while turning).
            100 if !name.ends_with("-3d") => self.pending_events.push(egui::Event::PointerMoved(egui::pos2(1300.0, 700.0))),
            _ => {}
        }
        if (40..=120).contains(&self.frame_no) {
            ctx.request_repaint();
        }
    }

    /// The card a scene shows first (its title).
    fn textos3d_card(&self, name: &str) -> Option<String> {
        match name {
            "chart-title" | "chart-legend" => {
                let (id, part) = self.chart.part?;
                let (c, _, _) = self.chart_of(id)?;
                Some(crate::chartplus::part_title(c, part))
            }
            "graph-node" => Some("Nodo".into()),
            "graph-line" => Some("Línea".into()),
            "draw-text" => Some("Alinear y distribuir".into()),
            "chart-3d" | "graph-3d" => Some("Vista 3D".into()),
            _ => None,
        }
    }

    fn textos3d_scene(&mut self, name: &str, estilo: bool) {
        use crate::tools::Tool;
        match name {
            "chart-title" | "chart-legend" | "chart-3d" => {
                self.set_persona(crate::app::Persona::Chart);
                let mut tab = self.chart_sample_tab();
                let first = tab.sel.first().copied();
                if let Some(id) = first {
                    if let Some(c) = crate::chartui::chart_mut(&mut tab, id) {
                        c.title = "Ventas por trimestre\nen miles de euros".into();
                        c.set_fmt(Some(Part::Title), &TextFmt { style: Some("Bold Italic".into()), leading: Some(Leading::Auto(150.0)), ..TextFmt::default() });
                        if name == "chart-legend" {
                            let light = other_style(&self.fonts, &c.font).unwrap_or_else(|| "Italic".into());
                            c.set_fmt(Some(Part::LegendEntry(1)), &TextFmt { style: Some(light), size: Some(14.0), color: Some(Rgba::hex(0x0A84FF)), ..TextFmt::default() });
                        }
                        if name == "chart-3d" {
                            c.view3d = c.view3d.turned_on(c.kind);
                            c.view3d.lighting = crate::chart::chart3d::Lighting::Plastic;
                            c.view3d.shadow = 60.0;
                        }
                    }
                }
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                self.set_tool(Tool::Move);
                if let Some(id) = first {
                    let part = match name {
                        "chart-title" => Some(Part::Title),
                        "chart-legend" => Some(Part::LegendEntry(1)),
                        _ => None,
                    };
                    self.chart.part = part.map(|p| (id, p));
                    self.chart.deep = part.map(|p| (id, p));
                }
            }
            "graph-node" | "graph-line" | "graph-3d" => {
                let kind = if name == "graph-line" { 2 } else { 1 };
                self.test_graph_show(kind);
                let Some(did) = self.tab().and_then(|t| t.sel.first().copied()) else { return };
                self.set_tool(Tool::Move);
                let fonts = &self.fonts;
                let sub = self.graph_diagram(did).and_then(|d| other_style(fonts, &d.font)).unwrap_or_else(|| "Bold".into());
                let Some(d) = self.graph_diagram(did).cloned() else { return };
                match name {
                    "graph-node" => {
                        let elena = d.nodes.iter().find(|n| n.text.starts_with("Elena")).map(|n| n.id).unwrap_or(0);
                        let (cf, pf) = graph::formats_of(&self.fonts, &d, TextOf::Node(elena));
                        let mut cv = cf.clone();
                        cv.style = sub;
                        cv.size = 14.0;
                        let mut pv = pf.clone();
                        pv.leading = Leading::Auto(170.0);
                        self.graph_change(did, "Prueba", false, |d| graph::set_formats(d, TextOf::Node(elena), (&cf, &cv), (&pf, &pv)));
                        self.graph.sel = Some((did, elena));
                        self.graph.line = None;
                    }
                    "graph-line" => {
                        let to = d.nodes.iter().find(|n| !n.label.is_empty()).map(|n| n.id).unwrap_or(0);
                        let from = d.node(to).and_then(|n| n.parent).unwrap_or(0);
                        let (cf, pf) = graph::formats_of(&self.fonts, &d, TextOf::Child(to));
                        let mut cv = cf.clone();
                        cv.style = graph::bolder(&self.fonts, &cf.family, &cf.style);
                        cv.color = Rgba::hex(0xD93B30);
                        self.graph_change(did, "Prueba", false, |d| graph::set_formats(d, TextOf::Child(to), (&cf, &cv), (&pf, &pf)));
                        self.graph.sel = None;
                        self.graph.line = Some((did, from, to, None));
                    }
                    _ => {
                        self.graph_change(did, "Prueba", false, |d| {
                            d.view3d.on = true;
                            d.view3d.lighting = crate::chart::chart3d::Lighting::Plastic;
                            d.view3d.shadow = 60.0;
                        });
                        self.graph.sel = None;
                        self.graph.line = None;
                    }
                }
            }
            "draw-text" => {
                // The sample's first text frame (else its first text) chosen.
                let id = self.tab().and_then(|t| {
                    let (mut frame, mut any) = (None, None);
                    for pg in t.pages() {
                        for l in &pg.layers {
                            for n in &l.children {
                                if let Kind::Text(x) = &n.kind {
                                    any = any.or(Some(n.id));
                                    if x.kind == TextKind::Frame {
                                        frame = frame.or(Some(n.id));
                                    }
                                }
                            }
                        }
                    }
                    frame.or(any)
                });
                self.set_tool(Tool::Move);
                if let (Some(id), Some(t)) = (id, self.tab_mut()) {
                    t.sel = vec![id];
                }
            }
            _ => {}
        }
        if estilo {
            self.settings.dock.retain(|x| *x != crate::studio::P_STYLE);
            self.spring = Some(crate::studio::P_STYLE);
            self.spring_sticky = true;
            self.spring_left = None;
        }
        // «+texto»: the Texto tool, what's chosen kept (its options are Carácter and Párrafo).
        if std::env::var("YADESIGN_TX").is_ok_and(|s| s.contains("+texto")) {
            self.set_tool(Tool::ArtText);
        }
    }

    /// The 3D scenes: the turn control pressed (frame 52), moved (54) and held (56), so its turn and
    /// tilt show beside it.
    fn textos3d_turn_press(&mut self) {
        let at = self.graph_orbit_at().or_else(|| self.turn_control_at()).map(|(_, a)| a);
        let Some(a) = at else { return };
        let ev = |e: &mut Vec<egui::Event>, pos: egui::Pos2, pressed: Option<bool>| {
            e.push(egui::Event::PointerMoved(pos));
            if let Some(p) = pressed {
                e.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: p, modifiers: egui::Modifiers::NONE });
            }
        };
        match self.frame_no {
            52 => ev(&mut self.pending_events, a, Some(true)),
            54 => ev(&mut self.pending_events, a + egui::vec2(20.0, 6.0), None),
            _ => ev(&mut self.pending_events, a + egui::vec2(30.0, 8.0), None),
        }
    }
}
