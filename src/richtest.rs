//! Checks of Graph's and Chart's texts typed in on the Lienzo and formatted by parts
//! (src/richedit.rs, src/richruns.rs): the `--selftest` checks, and the window's scenarios
//! (each prints what it found as YADESIGN_RICO lines):
//! - `rico:graph`: an org chart; typing begins in Ana Ruiz's node, a sweep chooses the post and it
//!   takes Georgia Italic, a sweep chooses the name and it takes Futura Bold, a click at the end of
//!   the post and « y más» typed (it takes the post's type); the post chosen again for the picture;
//! - `rico:chart`: Chart's sample; a double click on the first chart's title begins typing in it,
//!   a sweep chooses «2026» and it takes red and bold; it stays chosen for the picture.

use crate::app::App;
use crate::chart::{self, Chart, ChartKind, Part};
use crate::graph::{self, DiagramKind, TextOf};
use crate::model::Rgba;
use crate::richruns::{Buf, Patch, Rich};
use eframe::egui::{self, Event, Pos2};
use serde_json::Value;
use std::collections::HashSet;

fn patch(pairs: &[(&str, Value)]) -> Patch {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn colour(c: Rgba) -> Value {
    serde_json::to_value(c).unwrap_or(Value::Null)
}

/// The text prims of a built chart.
fn texts(b: &chart::Built) -> Vec<&chart::TextPrim> {
    b.prims.iter().filter_map(|p| if let chart::Prim::Text(t) = p { Some(t) } else { None }).collect()
}

/// The `--selftest` checks: a node's name and post in types of their own (and the other nodes as
/// they were), laid out in two fonts; the whole node given a family lets its parts go of theirs;
/// saved and read back; a chart's title by parts set as runs one after another, its line kept for
/// the caret; a title without parts set as before.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = crate::richruns::self_checks();
    // A node: «Ana Ruiz⏎Dirección general».
    let mut d = graph::example(DiagramKind::OrgChart);
    let Some(nid) = d.nodes.iter().find(|n| n.text.contains('\n')).map(|n| n.id) else {
        out.push(("texto por partes en Graph: el organigrama de ejemplo tiene un nodo de dos líneas".into(), false));
        return out;
    };
    let text = d.node(nid).map(|n| n.text.clone()).unwrap_or_default();
    let cut = text.chars().position(|c| c == '\n').unwrap_or(0);
    let total = text.chars().count();
    let mut buf = Buf::new(&text, &Rich::default());
    buf.format(0, cut, &patch(&[("family", "Georgia".into()), ("style", "Bold".into())]));
    buf.format(cut + 1, total, &patch(&[("style", "Italic".into()), ("size", 9.0.into())]));
    if let Some(n) = d.node_mut(nid) {
        n.rich = buf.rich();
    }
    let paras = graph::paras_of(fonts, &d, TextOf::Node(nid));
    let name = paras.first().map(|p| p.fmt_at(0).clone()).unwrap_or_default();
    let post = paras.get(1).map(|p| p.fmt_at(0).clone()).unwrap_or_default();
    let name_ok = name.family == "Georgia" && name.style == "Bold";
    let post_ok = post.style == "Italic" && (post.size - 9.0).abs() < 1e-9 && post.family != "Georgia";
    let other = d.nodes.iter().find(|m| m.id != nid && !m.text.is_empty()).map(|m| graph::paras_of(fonts, &d, TextOf::Node(m.id)));
    let others_ok = other.as_ref().and_then(|p| p.first()).is_some_and(|p| p.fmt_at(0).family != "Georgia" && p.fmt_at(0).style != "Italic");
    let laid = graph::layout(&d, fonts);
    let faces = laid.node(nid).and_then(|l| l.block.as_ref()).map(|b| b.letter_looks().iter().map(|x| x.0).collect::<HashSet<_>>().len()).unwrap_or(0);
    out.push((format!("texto por partes en Graph: el nombre en Georgia Bold ({name_ok}), el cargo en cursiva de 9 pt ({post_ok}), los demás nodos igual ({others_ok}); compuesto con {faces} fuentes"), name_ok && post_ok && others_ok && faces >= 2));
    // Saved and read back.
    let back: Option<graph::Diagram> = serde_json::to_string(&d).ok().and_then(|s| serde_json::from_str(&s).ok());
    let kept = back.as_ref().and_then(|b| b.node(nid)).is_some_and(|n| Some(&n.rich) == d.node(nid).map(|m| &m.rich));
    // An older diagram (no parts) reads the same.
    let plain = graph::example(DiagramKind::OrgChart);
    let old: Option<graph::Diagram> = serde_json::to_string(&plain).ok().and_then(|s| serde_json::from_str(&s).ok());
    let old_ok = old.is_some_and(|o| o.nodes.iter().all(|n| n.rich.is_empty()));
    out.push((format!("texto por partes en Graph: se guarda y se lee ({kept}); los diagramas sin partes se leen igual ({old_ok})"), kept && old_ok));
    // The whole node given a family: its parts let go of theirs, the post keeps its italics.
    let (cf, pf) = graph::formats_of(fonts, &d, TextOf::Node(nid));
    let mut v = cf.clone();
    v.family = "Helvetica".into();
    graph::set_formats(&mut d, TextOf::Node(nid), (&cf, &v), (&pf, &pf));
    let rich = d.node(nid).map(|n| n.rich.clone()).unwrap_or_default();
    let forgot = rich.pieces.iter().all(|p| !p.fmt.contains_key("family"));
    let italic = rich.pieces.iter().any(|p| p.fmt.get("style") == Some(&Value::from("Italic")));
    out.push((format!("texto por partes en Graph: una familia para todo el nodo quita la de sus partes ({forgot}) y el cargo sigue en cursiva ({italic})"), forgot && italic));

    // A chart's title: «Ventas del año 2026» with «2026» red and bold.
    let red = Rgba::hex(0xD62828);
    let mut c = Chart::new(ChartKind::Column);
    c.title = "Ventas del año 2026".into();
    let n = c.title.chars().count();
    let plain_built = c.build(fonts);
    let plain_title = texts(&plain_built).iter().filter(|t| t.text.contains("Ventas")).count();
    let mut b = Buf::new(&c.title, &Rich::default());
    b.format(n - 4, n, &patch(&[("color", colour(red)), ("style", "Bold".into())]));
    c.set_rich(Part::Title, b.rich());
    let built = c.build(fonts);
    let runs: Vec<&chart::TextPrim> = texts(&built).into_iter().filter(|t| t.fmt.is_some() && (t.text.contains("Ventas") || t.text.contains("2026"))).collect();
    let split = runs.len() == 2 && runs.iter().any(|t| t.text.trim() == "2026" && t.color == red && t.fmt.as_ref().is_some_and(|f| f.style == "Bold"));
    // One after another on the same baseline.
    let along = runs.len() == 2 && (runs[0].at.y - runs[1].at.y).abs() < 1e-6 && (runs[0].at.x + runs[0].width - runs[1].at.x).abs() < 0.5;
    let spot = built.spots.iter().any(|s| s.part == Part::Title && s.from == 0 && s.len == n);
    let shown: Vec<String> = runs.iter().map(|t| format!("«{}» {:?} {}", t.text, t.color, t.fmt.as_ref().map(|f| f.style.as_str()).unwrap_or("-"))).collect();
    out.push((format!("texto por partes en Chart: el título en dos tramos ({split}), seguidos en la misma línea ({along}), su línea guardada para el cursor ({spot}); sin partes, un solo texto como antes ({plain_title}) [{}]", shown.join(" · ")), split && along && spot && plain_title == 1));
    // The whole title given a style: its parts let go of theirs, the red stays.
    c.set_fmt(Some(Part::Title), &chart::charttext::TextFmt { style: Some("Italic".into()), ..Default::default() });
    let r = c.rich_of(Part::Title).cloned().unwrap_or_default();
    let ok = r.pieces.iter().all(|p| !p.fmt.contains_key("style")) && r.pieces.iter().any(|p| p.fmt.get("color") == Some(&colour(red)));
    out.push((format!("texto por partes en Chart: un estilo para todo el título quita el de sus partes y el rojo sigue ({ok})"), ok));
    out
}

// ---------------------------------------------------------------------------------------------
// The window's scenarios

/// A sweep from `a` to `b` in frames f0..=f0+12 of frame `f` (the button let go at the end).
fn sweep(f: u64, f0: u64, a: Pos2, b: Pos2, ev: &mut Vec<Event>) {
    let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    if f == f0 {
        ev.push(Event::PointerMoved(a));
    } else if f == f0 + 1 {
        ev.push(button(a, true));
    } else if f > f0 + 1 && f < f0 + 12 {
        ev.push(Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / 10.0)));
    } else if f == f0 + 12 {
        ev.push(Event::PointerMoved(b));
        ev.push(button(b, false));
    }
}

/// A click (two with `double`) at `a` from frame f0.
fn click(f: u64, f0: u64, a: Pos2, double: bool, ev: &mut Vec<Event>) {
    let button = |pressed: bool| Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    if f == f0 {
        ev.push(Event::PointerMoved(a));
    } else if f == f0 + 1 || (double && f == f0 + 4) {
        ev.push(button(true));
    } else if f == f0 + 2 || (double && f == f0 + 5) {
        ev.push(button(false));
    }
}

thread_local! {
    /// The scenario's planned sweep (from, to on the screen) and its object.
    static PLAN: std::cell::RefCell<(Pos2, Pos2, u64, u32)> = const { std::cell::RefCell::new((Pos2::ZERO, Pos2::ZERO, 0, 0)) };
}

impl App {
    /// YADESIGN_TEST=rico:… (see the top of this file); once a frame (src/app.rs).
    pub(crate) fn rich_test(&mut self) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        let Some(name) = test.strip_prefix("rico:") else { return };
        // A clock of its own: a sixtieth of a second a frame (src/app.rs reads it for the checks).
        let f = self.frame_no;
        let mut ev: Vec<Event> = vec![];
        match name {
            "graph" => self.rich_test_graph(f, &mut ev),
            "chart" => self.rich_test_chart(f, &mut ev),
            _ => {}
        }
        self.pending_events.extend(ev);
    }

    fn rich_test_graph(&mut self, f: u64, ev: &mut Vec<Event>) {
        let plan = |a: Pos2, b: Pos2| PLAN.with(|p| (p.borrow_mut().0, p.borrow_mut().1) = (a, b));
        let planned = || PLAN.with(|p| (p.borrow().0, p.borrow().1));
        let (did, nid) = PLAN.with(|p| (p.borrow().2, p.borrow().3));
        // Where letter `i` of the node's text is on the screen.
        let at = |app: &App, i: usize| app.rich_caret_screen(i).unwrap_or_default();
        let text = || self.diagram_of(did).and_then(|(d, _, _)| d.node(nid)).map(|n| n.text.clone()).unwrap_or_default();
        let cut = text().chars().position(|c| c == '\n').unwrap_or(0);
        let total = text().chars().count();
        match f {
            20 => {
                self.set_persona(crate::app::Persona::Graph);
                let mut tab = self.graph_sample_tab();
                let d = graph::example(DiagramKind::OrgChart);
                let nid = d.nodes.iter().find(|n| n.text.contains('\n')).map(|n| n.id).unwrap_or(0);
                let id = tab.doc.new_id();
                let node = self.diagram_node(id, d, kurbo::Point::new(421.0, 297.0), kurbo::Size::new(780.0, 520.0));
                if let Some(l) = tab.doc.pages[0].layers.first_mut() {
                    l.children = vec![node];
                }
                tab.sel = vec![id];
                tab.doc.title = "Organigrama".into();
                tab.need_fit = true;
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                PLAN.with(|p| (p.borrow_mut().2, p.borrow_mut().3) = (id, nid));
            }
            40 => self.graph_type(did, nid, None),
            45 => {
                let all = crate::richedit::state().is_some_and(|e| e.caret.max(e.anchor) == total && e.caret.min(e.anchor) == 0);
                println!("YADESIGN_RICO: graph: escribiendo en «{}» con todo elegido {all}", text().replace('\n', "⏎"));
                plan(at(self, cut + 1), at(self, total));
            }
            66 => {
                println!("YADESIGN_RICO: graph: barrido del cargo: elegido {:?}", crate::richedit::state().map(|e| (e.caret.min(e.anchor), e.caret.max(e.anchor))));
                self.rich_format(patch(&[("family", "Georgia".into()), ("style", "Italic".into())]), Patch::new());
            }
            68 => plan(at(self, 0), at(self, cut)),
            86 => {
                println!("YADESIGN_RICO: graph: barrido del nombre: elegido {:?}", crate::richedit::state().map(|e| (e.caret.min(e.anchor), e.caret.max(e.anchor))));
                self.rich_format(patch(&[("family", "Futura".into()), ("style", "Bold".into())]), Patch::new());
            }
            88 => plan(at(self, total), at(self, total)),
            96 => ev.push(Event::Text(" y más".into())),
            100 => {
                let total = text().chars().count();
                plan(at(self, cut + 1), at(self, total));
            }
            200 => {
                let n = self.diagram_of(did).and_then(|(d, _, _)| d.node(nid).cloned());
                let pieces: Vec<String> = n.as_ref().map(|n| n.rich.pieces.iter().map(|p| format!("«{}» {:?}", p.text.replace('\n', "⏎"), p.fmt.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>())).collect()).unwrap_or_default();
                println!("YADESIGN_RICO: graph: tramos {}", pieces.join(" · "));
                let paras = self.diagram_of(did).map(|(d, _, _)| graph::paras_of(&self.fonts, d, TextOf::Node(nid))).unwrap_or_default();
                let name = paras.first().map(|p| p.fmt_at(0).clone()).unwrap_or_default();
                let post = paras.get(1).map(|p| p.fmt_at(0).clone()).unwrap_or_default();
                let more = paras.get(1).map(|p| p.fmt_at(p.len().saturating_sub(1)).clone()).unwrap_or_default();
                let words = text();
                let ok = name.family == "Futura" && name.style == "Bold" && post.family == "Georgia" && post.style == "Italic" && more.family == "Georgia" && words.ends_with(" y más");
                println!("YADESIGN_RICO: graph: nombre {} {}, cargo {} {}, lo escrito {} {}; texto «{}»", name.family, name.style, post.family, post.style, more.family, more.style, words.replace('\n', "⏎"));
                println!("YADESIGN_RICO: graph_ok={ok}");
            }
            _ => {}
        }
        // The sweeps and the click at the end of the post planned above.
        for f0 in [50u64, 70, 102] {
            if (f0..=f0 + 12).contains(&f) {
                let (a, b) = planned();
                sweep(f, f0, a, b, ev);
            }
        }
        if (88..=90).contains(&f) {
            let (a, _) = planned();
            click(f, 88, a, false, ev);
        }
    }

    fn rich_test_chart(&mut self, f: u64, ev: &mut Vec<Event>) {
        let plan = |a: Pos2, b: Pos2| PLAN.with(|p| (p.borrow_mut().0, p.borrow_mut().1) = (a, b));
        let planned = || PLAN.with(|p| (p.borrow().0, p.borrow().1));
        let id = PLAN.with(|p| p.borrow().2);
        match f {
            20 => {
                self.set_persona(crate::app::Persona::Chart);
                let mut tab = self.chart_sample_tab();
                let first = tab.sel.first().copied().unwrap_or(0);
                if let Some(c) = crate::chartui::chart_mut(&mut tab, first) {
                    c.title = "Ventas del año 2026".into();
                }
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                self.set_tool(crate::tools::Tool::Move);
                PLAN.with(|p| p.borrow_mut().2 = first);
            }
            38 => {
                // The title's middle on the screen.
                let mid = self.chart_of(id).and_then(|(c, xf, page)| {
                    let r = c.built.as_ref()?.regions.iter().find(|r| r.part == Part::Title)?.rect;
                    let tab = self.tab()?;
                    Some(crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * r.center()))
                });
                plan(mid.unwrap_or_default(), mid.unwrap_or_default());
            }
            56 => {
                let words = self.chart_of(id).map(|(c, _, _)| c.title.clone()).unwrap_or_default();
                let n = words.chars().count();
                println!("YADESIGN_RICO: chart: escribiendo en el título {:?}", crate::richedit::target());
                let a = self.rich_caret_screen(n - 4).unwrap_or_default();
                let b = self.rich_caret_screen(n).unwrap_or_default();
                plan(a, b);
            }
            76 => {
                println!("YADESIGN_RICO: chart: barrido de «2026»: elegido {:?}", crate::richedit::state().map(|e| (e.caret.min(e.anchor), e.caret.max(e.anchor))));
                self.rich_format(patch(&[("color", colour(Rgba::hex(0xD62828))), ("style", "Bold".into())]), Patch::new());
            }
            200 => {
                let Some((c, _, _)) = self.chart_of(id) else { return };
                let red = Rgba::hex(0xD62828);
                let runs: Vec<String> = c.built.as_ref().map(|b| texts(b).into_iter().filter(|t| t.fmt.is_some() && (t.text.contains("Ventas") || t.text.contains("2026"))).map(|t| format!("«{}»{}", t.text, if t.color == red { " rojo" } else { "" })).collect()).unwrap_or_default();
                let ok = runs.len() == 2 && runs.iter().any(|r| r.contains("2026") && r.ends_with("rojo")) && c.title == "Ventas del año 2026";
                println!("YADESIGN_RICO: chart: el título en tramos {}", runs.join(" · "));
                println!("YADESIGN_RICO: chart_ok={ok}");
            }
            _ => {}
        }
        if (40..=45).contains(&f) {
            let (a, _) = planned();
            click(f, 40, a, true, ev);
        }
        if (60..=72).contains(&f) {
            let (a, b) = planned();
            sweep(f, 60, a, b, ev);
        }
    }
}
