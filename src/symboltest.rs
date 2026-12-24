//! Checks of the symbols, «Crear contornos» on charts and diagrams, and «Máxima compatibilidad»,
//! for captures and the console (`YADESIGN_TEST=tool:selección YADESIGN_SIMBOLOS=<what>`, with
//! `--studio draw`, `graph` or `chart`; the scripted session doesn't start):
//! - `panel`: two symbols made from the sample's shapes, then «Objeto ▸ Panel Símbolos».
//! - `copia`: as `panel`, after «Crear copia» of the first one.
//! - `editar`: «Editar» on the first symbol, one of its objects chosen in the window.
//! - `guardar`: «Editar», an object recoloured, «Guardar» (and what the copies look like after,
//!   undone and redone), all printed.
//! - `contexto`: a symbol's copy right-clicked on the Lienzo (the menu has «Crear símbolo»).
//! - `contornos` (`--studio chart` or `graph`): «Crear contornos» on the chosen object, undone
//!   and redone, what it makes printed.
//! - `sinfondo` / `confondo` (`--studio chart`): the first series filled with a symbol, without
//!   or with the faint bar behind it.
//! - `nodo` / `nodosinfondo` (`--studio graph`): a symbol on the first three nodes of the
//!   diagram, the second and third without their box in `nodosinfondo`; the second chosen.
//!   `nodoexportar` is `nodosinfondo` followed by the `exportar` checks (how many times the
//!   star is in the SVG, in the converted one and in a PDF).
//! - `exportar` (`--studio graph` or `chart`): «Máxima compatibilidad» on an EPS and an SVG of
//!   the Lienzo, what changes printed.

use crate::app::{App, DocTab};
use crate::dialogs::{Dialog, ExportState};
use crate::menus::{Action, ExportKind};
use crate::model::*;
use eframe::egui;

/// What a node holds, by kind: (groups, shapes, texts, charts and diagrams).
fn kinds(n: &Node) -> (usize, usize, usize, usize) {
    let mut k = (0, 0, 0, 0);
    n.walk(&mut |c| match &c.kind {
        Kind::Group => k.0 += 1,
        Kind::Shape(s) => {
            if matches!(s.geom, Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_)) {
                k.3 += 1;
            } else {
                k.1 += 1;
            }
        }
        Kind::Text(_) => k.2 += 1,
        _ => {}
    });
    k
}

impl App {
    /// The shapes on the first Lienzo's first layer (top level), in order.
    fn test_shapes(&self) -> Vec<u64> {
        let Some(t) = self.tab() else { return vec![] };
        t.pages().get(t.page).map(|p| p.layers.iter().flat_map(|l| l.children.iter()).filter(|n| matches!(&n.kind, Kind::Shape(s) if matches!(s.geom, Geom::Rect { .. } | Geom::Ellipse { .. } | Geom::Polygon { .. } | Geom::Preset { .. } | Geom::Path(_)))).map(|n| n.id).collect()).unwrap_or_default()
    }

    /// Two symbols made of the sample's shapes (the last copy stays chosen).
    fn test_make_symbols(&mut self, now: f64) {
        let shapes = self.test_shapes();
        println!("YADESIGN_SIMBOLOS: {} formas en el Lienzo", shapes.len());
        for chunk in [shapes.iter().take(2).copied().collect::<Vec<_>>(), shapes.iter().skip(2).take(1).copied().collect::<Vec<_>>()] {
            if chunk.is_empty() {
                continue;
            }
            if let Some(t) = self.tab_mut() {
                t.sel = chunk;
            }
            self.symbol_from_selection(now);
        }
        let n = self.tab().map(|t| t.doc.symbols.len()).unwrap_or(0);
        println!("YADESIGN_SIMBOLOS: {n} símbolos");
    }

    fn test_first_symbol(&self) -> Option<u64> {
        self.tab().and_then(|t| t.doc.symbols.first().map(|s| s.id))
    }

    /// The first fill colour of each copy of the first symbol, as a short text.
    fn test_copies(&self) -> String {
        let Some(t) = self.tab() else { return String::new() };
        let Some(sid) = self.test_first_symbol() else { return String::new() };
        let mut out = vec![];
        for p in &t.doc.pages {
            for l in &p.layers {
                l.walk(&mut |n| {
                    if n.symbol.is_some_and(|s| s.id == sid) {
                        let fills: Vec<String> = n.children.iter().filter_map(|c| if let Kind::Shape(s) = &c.kind { s.fill.main_color().map(|c| c.to_hex()) } else { None }).collect();
                        let at = n.box_page_bounds().map(|b| format!("{:.0},{:.0}", b.x0, b.y0)).unwrap_or_default();
                        out.push(format!("[{}] en {at}", fills.join(" ")));
                    }
                });
            }
        }
        format!("{} copias: {}", out.len(), out.join(" · "))
    }

    /// One frame of these checks.
    pub(crate) fn symbol_test_step(&mut self, ctx: &egui::Context) {
        let Ok(what) = std::env::var("YADESIGN_SIMBOLOS") else { return };
        let f = self.frame_no;
        let now = ctx.input(|i| i.time);
        let tag = |s: &str| println!("YADESIGN_SIMBOLOS: {s}");
        match (what.as_str(), f) {
            ("panel" | "copia" | "editar" | "guardar" | "contexto", 40) => self.test_make_symbols(now),
            ("panel" | "copia", 70) => {
                if what == "copia" {
                    if let Some(sid) = self.test_first_symbol() {
                        self.duplicate_symbol(sid, now);
                    }
                }
                self.action(Action::ShowTab(0, crate::studio::P_SYMBOLS), ctx);
                tag(&format!("panel abierto: {:?}", self.spring));
            }
            ("editar" | "guardar", 60) => {
                if let Some(sid) = self.test_first_symbol() {
                    self.edit_symbol(sid, now);
                }
            }
            ("editar", 140) => {
                if let Some(Dialog::Symbol(ed)) = &mut self.dialog {
                    let first = ed.tab.doc.pages[0].layers[0].children.first().map(|n| n.id);
                    ed.tab.sel = first.into_iter().collect();
                    tag(&format!("ventana abierta: {} objetos, margen {:.0}", ed.tab.doc.pages[0].layers[0].children.len(), ed.margin));
                }
            }
            ("guardar", 100) => {
                tag(&format!("antes: {}", self.test_copies()));
                if let Some(Dialog::Symbol(ed)) = &mut self.dialog {
                    ed.tab.snapshot("Color");
                    let first = ed.tab.doc.pages[0].layers[0].children.first().map(|n| n.id);
                    if let Some(Node { kind: Kind::Shape(s), .. }) = first.and_then(|id| ed.tab.doc.get_mut(id)) {
                        s.fill = Paint::Solid(Rgba { r: 0.1, g: 0.8, b: 0.2, a: 1.0 });
                    }
                    ed.tab.touch();
                    // And one more object, drawn in the window.
                    ed.name = "Símbolo editado".into();
                }
            }
            ("guardar", 130) => {
                let undo0 = self.tab().map(|t| t.undo.len()).unwrap_or(0);
                if let Some(Dialog::Symbol(ed)) = self.dialog.take() {
                    let r = self.symbol_save(&ed, now);
                    tag(&format!("guardar: {r:?}"));
                    drop(ed);
                }
                let undo1 = self.tab().map(|t| t.undo.len()).unwrap_or(0);
                tag(&format!("después: {}", self.test_copies()));
                tag(&format!("pasos de deshacer: +{}", undo1 as isize - undo0 as isize));
            }
            ("guardar", 160) => {
                self.action(Action::Undo, ctx);
                tag(&format!("deshecho: {}", self.test_copies()));
            }
            ("guardar", 190) => {
                self.action(Action::Redo, ctx);
                tag(&format!("rehecho: {}", self.test_copies()));
            }
            ("contexto", 70) => {
                // The first copy right-clicked.
                let at = self.tab().and_then(|t| {
                    let n = t.doc.pages.get(t.page)?.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.symbol.is_some())?;
                    let c = n.box_page_bounds()?.center();
                    Some(crate::canvas::page_to_screen(t, self.canvas_rect, t.page, c))
                });
                if let Some(pos) = at {
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                    self.pending_events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
                    self.pending_events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
                    tag(&format!("clic derecho en {pos:?}"));
                }
            }
            ("contornos", 40) => {
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                let before = self.tab().map(|t| sel.iter().filter_map(|id| t.doc.get(*id)).map(kinds).fold((0, 0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3))).unwrap_or_default();
                tag(&format!("antes: elegido {sel:?} (grupos, formas, textos, gráficos/diagramas) {before:?}"));
                self.action(Action::CreateOutlines, ctx);
            }
            ("contornos", 80) => {
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                let after = self.tab().map(|t| sel.iter().filter_map(|id| t.doc.get(*id)).map(kinds).fold((0, 0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3))).unwrap_or_default();
                tag(&format!("después: elegido {sel:?} {after:?}; pasos de deshacer {}", self.tab().map(|t| t.undo.len()).unwrap_or(0)));
            }
            ("contornos-deshacer", 100) | ("contornos", 100) => {
                self.action(Action::Undo, ctx);
                let n = self.tab().map(|t| t.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).filter(|n| matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Chart(_) | Geom::Diagram(_), .. }))).count()).unwrap_or(0);
                tag(&format!("deshecho: {n} gráficos/diagramas en el Lienzo"));
            }
            ("contornos", 130) => {
                self.action(Action::Redo, ctx);
                let n = self.tab().map(|t| t.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).filter(|n| matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Chart(_) | Geom::Diagram(_), .. }))).count()).unwrap_or(0);
                tag(&format!("rehecho: {n} gráficos/diagramas en el Lienzo"));
            }
            ("sinfondo" | "confondo", 40) => {
                // A star as a symbol, and the chosen chart's first series filled with it.
                let id = self.tab().and_then(|t| t.sel.first().copied());
                let star = crate::sample::shape_node(&mut self.docs[self.active].doc, "Estrella", Geom::Polygon { w: 30.0, h: 30.0, sides: 5, star: true, inner: 0.45, round: 0.0, twist: 0.0 }, 10.0, 10.0, Paint::Solid(Rgba { r: 0.95, g: 0.6, b: 0.1, a: 1.0 }), StrokeStyle::solid(Rgba { r: 0.5, g: 0.2, b: 0.0, a: 1.0 }, 1.0));
                let sid = self.docs[self.active].doc.new_id();
                self.docs[self.active].doc.symbols.push(Symbol { id: sid, name: "Estrella".into(), nodes: vec![star], w: 30.0, h: 30.0 });
                let bare = what == "sinfondo";
                if let Some(id) = id {
                    self.edit("Símbolo en la serie", |t| {
                        if let Some(c) = crate::chartui::chart_mut(t, id) {
                            if let Some(s) = c.series.first_mut() {
                                s.symbol = Some(sid);
                                s.symbol_bare = bare;
                            }
                        }
                    });
                }
                tag(&format!("serie con símbolo {sid}, sin fondo {bare}"));
            }
            ("nodo" | "nodosinfondo" | "nodoexportar", 40) => {
                // A star as a symbol on the first three nodes of the chosen diagram; with
                // `nodosinfondo` the second and third show only the star (no box). The second
                // stays chosen, the Graph options showing its «Símbolo» and «Sin fondo».
                let Some(id) = self.tab().and_then(|t| t.sel.first().copied()) else { return };
                let star = crate::sample::shape_node(&mut self.docs[self.active].doc, "Estrella", Geom::Polygon { w: 30.0, h: 30.0, sides: 5, star: true, inner: 0.45, round: 0.0, twist: 0.0 }, 10.0, 10.0, Paint::Solid(Rgba { r: 0.95, g: 0.6, b: 0.1, a: 1.0 }), StrokeStyle::solid(Rgba { r: 0.5, g: 0.2, b: 0.0, a: 1.0 }, 1.0));
                let sid = self.docs[self.active].doc.new_id();
                self.docs[self.active].doc.symbols.push(Symbol { id: sid, name: "Estrella".into(), nodes: vec![star], w: 30.0, h: 30.0 });
                let bare = what != "nodo";
                let ids: Vec<u32> = self.graph_diagram(id).map(|d| d.nodes.iter().take(3).map(|n| n.id).collect()).unwrap_or_default();
                self.graph_change(id, "Símbolo en los nodos", false, |d| {
                    for (i, nid) in ids.iter().enumerate() {
                        if let Some(m) = d.node_mut(*nid) {
                            m.symbol = Some(sid);
                            m.no_box = bare && i > 0;
                        }
                    }
                });
                self.set_tool(crate::tools::Tool::Move);
                self.graph.sel = ids.get(1).map(|n| (id, *n));
                self.graph.line = None;
                tag(&format!("nodos {ids:?} con el símbolo {sid}, sin fondo {bare}"));
            }
            ("exportar" | "nodoexportar", 60) => {
                let Some(tab) = self.tab() else { return };
                let mut st = ExportState::new(tab);
                st.kind = ExportKind::Eps;
                let before = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).map(kinds).fold((0, 0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3));
                let svg0 = crate::export::svg_page(tab, 0);
                tag(&format!("SVG sin compatibilidad: {} trazados, {} textos; objetos {before:?}", svg0.matches("<path").count(), svg0.matches("<text").count()));
                let Some(c) = self.compat_tab(&st) else {
                    tag("compat_tab: nada que convertir");
                    return;
                };
                let after = c.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).map(kinds).fold((0, 0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3));
                let svg1 = crate::export::svg_page(&c, 0);
                tag(&format!("SVG con compatibilidad: {} trazados, {} textos; objetos {after:?}", svg1.matches("<path").count(), svg1.matches("<text").count()));
                // The star (orange F2991A) of a diagram's symbols, in the SVG as it is, in the one
                // with compatibility and in a PDF.
                let pdf = crate::pdfwrite::vector_pdf(self.tab().unwrap_or(&c), &self.fonts, &[0], None, None);
                tag(&format!("la estrella de los símbolos: {} veces en el SVG, {} con compatibilidad; PDF de {} bytes", svg0.matches("F2991A").count(), svg1.matches("F2991A").count(), pdf.len()));
                let dir = std::path::Path::new("/tmp/simbolos");
                let _ = std::fs::create_dir_all(dir);
                let mut sv = st.clone();
                for (kind, name) in [(ExportKind::Eps, "compat.eps"), (ExportKind::Svg, "compat.svg"), (ExportKind::Cdr, "compat.cdr")] {
                    sv.kind = kind;
                    let r = crate::export::export(&c, &self.fonts, &sv, &dir.join(name));
                    tag(&format!("{name}: {r:?}"));
                }
                let _: &DocTab = &c;
            }
            _ => {}
        }
    }
}
