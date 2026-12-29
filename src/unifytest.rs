//! Checks of Draw's text, colour and shape options in every mode (src/unify.rs): the self-test's
//! (`selftest_checks`) and the captures' setups, `YADESIGN_TEST=tool:<a tool>
//! YADESIGN_UNIFY=<steps>` (no scripted clicks with `tool:`), the steps separated by commas, done
//! at frame 40 on the sample `--studio` opened:
//! - a tool: `texto`, `marco`, `rect`, `estrella`, `linea`, `relleno`, `trazado`, `cuentagotas`;
//! - what's chosen: `primero` (the page's first object), `parte` (a chart's title, the chart
//!   chosen), `nodo` (a diagram's second node), `celdas` (Board's sample, cells chosen with
//!   Celdas), `formula` (the first formula);
//! - a palette opened: `color`, `estilo`;
//! - `aplicar`: Carácter's size and colour changed on the chosen mode object's text, then undone,
//!   each state printed (`YADESIGN_UNIFY: …`);
//! - `bajar=<points>`: the options scrolled down.

use crate::app::{App, Persona};
use crate::model::*;
use crate::tools::{groups_for, info, shared_groups, tools_for, Tool, FORMS};
use crate::unify::*;
use eframe::egui;

/// The self-test's checks: every mode has Draw's text, shape and colour tools (its own first,
/// then those in Draw's order) and the Color and Estilo palettes; Carácter and Párrafo reach
/// the modes' objects (charts, diagrams, tables, formulas) as far as they keep such things.
pub fn selftest_checks(_fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let needed = [Tool::Move, Tool::ArtText, Tool::Line, Tool::Pen, Tool::Gradient, Tool::Outline, Tool::Eyedropper, Tool::Hand];
    let shared: Vec<&str> = shared_groups().into_iter().flatten().map(|g| g.name).collect();
    let draw_order: Vec<&str> = groups_for(Persona::Vector).into_iter().flatten().map(|g| g.name).filter(|n| shared.contains(n)).collect();
    for p in Persona::ALL {
        let tools = tools_for(p);
        // Deck has four tools only (asked for on 2026-12-24): Selección, Vistas, Mano and Zoom.
        if p == Persona::Deck {
            let ok = tools == [Tool::Move, Tool::Deck, Tool::Hand, Tool::Zoom];
            out.push((format!("Deck: solo Selección, Vistas, Mano y Zoom ({:?})", tools.iter().map(|t| info(*t).name).collect::<Vec<_>>()), ok));
            continue;
        }
        // Code too (asked for on 2026-12-26): Selección, Código, and Mano with Zoom.
        if p == Persona::Code {
            let ok = tools == [Tool::Move, Tool::Code, Tool::Hand, Tool::Zoom];
            out.push((format!("Code: solo Selección, Código, Mano y Zoom ({:?})", tools.iter().map(|t| info(*t).name).collect::<Vec<_>>()), ok));
            continue;
        }
        // Graph, Chart, Math, Pack and Trace too (asked for on 2026-12-28): Selección, their own
        // tools, and Mano with Zoom; their own tool chosen to begin with.
        let only: Option<&[Tool]> = match p {
            Persona::Graph => Some(&[Tool::Move, Tool::Diagram, Tool::GraphLink, Tool::Hand, Tool::Zoom]),
            Persona::Chart => Some(&[Tool::Move, Tool::Chart, Tool::Hand, Tool::Zoom]),
            Persona::Math => Some(&[Tool::Move, Tool::Formula, Tool::Hand, Tool::Zoom]),
            Persona::Pack => Some(&[Tool::Move, Tool::Pack, Tool::Hand, Tool::Zoom]),
            Persona::Trace => Some(&[Tool::Move, Tool::Trace, Tool::Hand, Tool::Zoom]),
            _ => None,
        };
        if let Some(want) = only {
            let first = crate::app::default_tool(p);
            let ok = tools == want && first == want[1];
            out.push((format!("{}: solo {:?}, con {} elegida al empezar", p.name(), tools.iter().map(|t| info(*t).name).collect::<Vec<_>>(), info(first).name), ok));
            continue;
        }
        let missing: Vec<&str> = needed.iter().chain(FORMS.tools.iter()).filter(|t| !tools.contains(t)).map(|t| info(*t).name).collect();
        let names: Vec<&str> = groups_for(p).into_iter().flatten().map(|g| g.name).collect();
        let mine: Vec<&str> = names.iter().copied().filter(|n| shared.contains(n)).collect();
        // Its own tools (not Draw's, nor the selection, the view or the Lienzo) before Draw's.
        let first_shared = names.iter().position(|n| shared.contains(n)).unwrap_or(0);
        let own_first = matches!(p, Persona::Vector | Persona::Layout | Persona::Pixel | Persona::Font) || names.iter().enumerate().all(|(i, n)| shared.contains(n) || matches!(*n, "Selección" | "Mano" | "Lienzo") || i < first_shared);
        let palettes = crate::sidebar::palettes(p);
        let pals_ok = palettes.first() == Some(&crate::studio::P_COLOR) && palettes.contains(&crate::studio::P_STYLE);
        let ok = missing.is_empty() && mine == draw_order && own_first && pals_ok;
        let why = if ok {
            String::new()
        } else {
            format!(" (faltan {missing:?}; orden {mine:?}; propias primero {own_first}; Color y Estilo {pals_ok})")
        };
        out.push((format!("{}: Texto, las {} Formas y figuras, Línea, Relleno, Trazado y Cuentagotas tras sus herramientas, en el orden de Draw, y las paletas Color y Estilo{why}", p.name(), FORMS.tools.len()), ok));
    }
    // What a mode's object keeps of Carácter is all that acts while its fields show; a chart's
    // title keeps everything of Carácter and its alignment (src/charttext.rs).
    let chart_takes = chart_fmt(&crate::chart::Chart::new(crate::chart::ChartKind::Column), Some(crate::chart::Part::Title)).1;
    let inside = keeping(chart_takes, || (takes("Tamaño"), takes("Color"), takes("Estilo"), takes_align(Align::Left), takes_align(Align::Justify)));
    let formula_takes = formula_fmt(&crate::mathobj::Formula::default(), &Paint::Solid(Rgba::BLACK), "Times".into()).1;
    let dimmed = keeping(formula_takes, || (takes("Interletraje"), takes("Línea base"), takes_align(Align::Left)));
    let outside = (takes("Tamaño"), takes("Interletraje"), takes_align(Align::Justify));
    out.push((format!("Carácter en el título de un gráfico: tamaño, color, estilo y alineación activos ({inside:?}); en una fórmula, interletraje, línea base y alineación atenuados ({dimmed:?}); en un texto, todo activo ({outside:?})"), inside == (true, true, true, true, false) && dimmed == (false, false, false) && outside == (true, true, true)));
    // A chart's title: its family, style, size and colour its own; the whole chart's size for all
    // its labels.
    {
        use crate::chart::{Chart, ChartKind, Part};
        let mut c = Chart::new(ChartKind::Column);
        let (f0, _) = chart_fmt(&c, Some(Part::Title));
        let red = Rgba::hex(0xD93B30);
        let ch = Change { family: Some("Georgia".into()), style: Some("Italic".into()), size: Some(30.0), color: Some(red), align: None };
        chart_set(&mut c, Some(Part::Title), &ch);
        let (ft, _) = chart_fmt(&c, Some(Part::Title));
        let (fl, _) = chart_fmt(&c, Some(Part::Legend));
        let part_ok = (f0.size - c.size * 1.45).abs() < 1e-9 && f0.style == "Bold" && ft.size == 30.0 && ft.color == red && ft.family == "Georgia" && ft.style == "Italic" && c.font != "Georgia" && fl.family == c.font && c.look(Part::Legend).is_plain();
        chart_set(&mut c, None, &Change { size: Some(9.0), ..Change::default() });
        let (f1, _) = chart_fmt(&c, Some(Part::Legend));
        out.push((format!("Carácter en un gráfico: su título toma fuente, estilo, tamaño y color propios y el resto no cambia ({part_ok}); el gráfico entero, el tamaño de sus etiquetas ({:.2})", f1.size), part_ok && (c.size - 9.0).abs() < 1e-9 && (f1.size - 9.0 * 0.95).abs() < 1e-9));
    }
    // A diagram: one node's type and alignment; the whole diagram's family for every node.
    {
        use crate::graph::{Diagram, DiagramKind};
        let mut d = Diagram::new(DiagramKind::MindMap);
        let root = d.nodes.first().map(|n| n.id).unwrap_or(0);
        let kid = d.add_child(root);
        let blue = Rgba::hex(0x007AFF);
        diagram_set(&mut d, Some(kid), false, &Change { size: Some(20.0), color: Some(blue), style: Some("Bold Italic".into()), align: Some(Align::Left), ..Change::default() });
        let (f, p, _) = diagram_fmt(&d, Some(kid), false);
        let node_ok = f.size == 20.0 && f.color == blue && style_flags(&f.style) == (true, true) && p.align == Align::Left && d.node(root).is_some_and(|n| n.font_size.is_none() && n.ink.is_none());
        diagram_set(&mut d, None, false, &Change { family: Some("Georgia".into()), size: Some(15.0), ..Change::default() });
        let all_ok = d.font == "Georgia" && d.size == 15.0 && d.nodes.iter().all(|n| n.font.is_none() && n.font_size.is_none());
        diagram_set(&mut d, None, true, &Change { size: Some(11.0), color: Some(blue), ..Change::default() });
        let line_ok = d.size == 11.0;
        out.push((format!("Carácter y Párrafo en un diagrama: un nodo toma tamaño, color, negrita, cursiva y alineación ({node_ok}); el diagrama entero, su fuente y tamaño en todos los nodos ({all_ok}); una línea, el tipo del diagrama ({line_ok})"), node_ok && all_ok && line_ok));
    }
    // A table: the chosen cells only; the whole table's type in every cell.
    {
        let mut t = TableData::new(300.0, 90.0, 3, 3);
        let green = Rgba::hex(0x2E9E5B);
        table_set(&mut t, Some((0, 0, 1, 1)), &Change { size: Some(20.0), color: Some(green), align: Some(Align::Right), ..Change::default() });
        let cells_ok = t.cell_font(1, 1).2 == 20.0 && t.cell_font(0, 0).3 == green && t.cell_align(1, 0).0 == Align::Right && t.cell_font(2, 2).2 != 20.0 && t.cell_align(2, 2).0 != Align::Right;
        let (f, p, _) = table_fmt(&t, Some((1, 1, 1, 1)));
        let read_ok = f.size == 20.0 && p.align == Align::Right;
        table_set(&mut t, None, &Change { size: Some(9.0), align: Some(Align::Center), ..Change::default() });
        let whole_ok = (0..3).all(|r| (0..3).all(|c| t.cell_font(r, c).2 == 9.0 && t.cell_align(r, c).0 == Align::Center)) && t.cell_font(0, 0).3 == green;
        out.push((format!("Carácter y Párrafo en una tabla: las celdas elegidas toman tamaño, color y alineación ({cells_ok}, {read_ok}); la tabla entera, en todas sus celdas ({whole_ok})"), cells_ok && read_ok && whole_ok));
    }
    // A formula: its family and size (its colour is its fill).
    {
        let mut g = crate::mathobj::Formula::default();
        formula_set(&mut g, &Change { family: Some("Georgia".into()), size: Some(36.0), ..Change::default() });
        let (f, t) = formula_fmt(&g, &Paint::Solid(Rgba::hex(0x5856D6)), "Times".into());
        out.push((format!("Carácter en una fórmula: fuente {}, tamaño {:.0}, color de su relleno; sin estilo ni párrafos", f.family, f.size), f.family == "Georgia" && f.size == 36.0 && f.color == Rgba::hex(0x5856D6) && !t.style && !t.paragraphs() && g.built.is_none()));
    }
    out
}

impl App {
    /// `YADESIGN_UNIFY=<steps>`: the captures' setups (see the top of this file).
    pub(crate) fn unify_test(&mut self, ctx: &egui::Context) {
        let Ok(steps) = std::env::var("YADESIGN_UNIFY") else { return };
        if !std::env::var("YADESIGN_TEST").is_ok_and(|t| t.starts_with("tool:")) {
            return;
        }
        let steps: Vec<String> = steps.split(',').map(|s| s.trim().to_lowercase()).collect();
        let has = |s: &str| steps.iter().any(|x| x == s);
        match self.frame_no {
            40 => {
                for s in &steps {
                    self.unify_step(s);
                }
            }
            55 if has("aplicar") => self.unify_apply_check(),
            80 => {
                if let Some(down) = steps.iter().find_map(|s| s.strip_prefix("bajar=").and_then(|v| v.parse::<f32>().ok())) {
                    self.pending_events.push(egui::Event::PointerMoved(egui::pos2(200.0, 420.0)));
                    self.pending_events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -down), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
                }
            }
            // The pointer away, so no pop-up help covers what's captured.
            100 => self.pending_events.push(egui::Event::PointerMoved(egui::pos2(1300.0, 700.0))),
            _ => {}
        }
        if (40..=120).contains(&self.frame_no) {
            ctx.request_repaint();
        }
    }

    fn unify_step(&mut self, s: &str) {
        let tool = match s {
            "texto" => Some(Tool::ArtText),
            "marco" => Some(Tool::FrameText),
            "rect" => Some(Tool::Rect),
            "estrella" => Some(Tool::Star),
            "linea" => Some(Tool::Line),
            "relleno" => Some(Tool::Gradient),
            "trazado" => Some(Tool::Outline),
            "cuentagotas" => Some(Tool::Eyedropper),
            "seleccion" => Some(Tool::Move),
            _ => None,
        };
        if let Some(t) = tool {
            self.set_tool(t);
            return;
        }
        let page_objects = |app: &App| -> Vec<u64> { app.tab().and_then(|t| t.pages().get(t.page)).map(|pg| pg.layers.iter().flat_map(|l| l.children.iter().map(|n| n.id)).collect()).unwrap_or_default() };
        let geom_of = |app: &App, id: u64| app.tab().and_then(|t| t.doc.get(id)).and_then(|n| if let Kind::Shape(s) = &n.kind { Some(s.geom.clone()) } else { None });
        let choose = |app: &mut App, id: u64| {
            if let Some(t) = app.tab_mut() {
                t.sel = vec![id];
            }
        };
        match s {
            "primero" => {
                if let Some(id) = page_objects(self).first().copied() {
                    choose(self, id);
                }
            }
            "parte" => {
                // The chart with a title (else the first), its title chosen.
                let charts: Vec<u64> = page_objects(self).into_iter().filter(|id| matches!(geom_of(self, *id), Some(Geom::Chart(_)))).collect();
                let titled = charts.iter().copied().find(|id| matches!(geom_of(self, *id), Some(Geom::Chart(c)) if !c.title.is_empty()));
                if let Some(id) = titled.or(charts.first().copied()) {
                    choose(self, id);
                    self.chart.part = Some((id, crate::chart::Part::Title));
                }
            }
            "nodo" => {
                let found = page_objects(self).into_iter().find_map(|id| match geom_of(self, id) {
                    Some(Geom::Diagram(d)) => d.nodes.get(1).or(d.nodes.first()).map(|n| (id, n.id)),
                    _ => None,
                });
                if let Some((id, n)) = found {
                    choose(self, id);
                    self.graph.sel = Some((id, n));
                }
            }
            "celdas" => self.test_table_mode(),
            "formula" => {
                if let Some(id) = page_objects(self).into_iter().find(|id| matches!(geom_of(self, *id), Some(Geom::Math(_)))) {
                    choose(self, id);
                }
            }
            "color" => self.unify_palette(crate::studio::P_COLOR),
            "estilo" => self.unify_palette(crate::studio::P_STYLE),
            _ => {}
        }
    }

    fn unify_palette(&mut self, id: u8) {
        self.settings.dock.retain(|x| *x != id);
        self.spring = Some(id);
        self.spring_sticky = true;
        self.spring_left = None;
    }

    /// Carácter's size and colour on the chosen mode object's text, then undone: each state
    /// printed.
    fn unify_apply_check(&mut self) {
        let Some(h) = self.text_host() else {
            println!("YADESIGN_UNIFY: ningún objeto de modo con texto elegido");
            return;
        };
        let Some((f0, _, t)) = self.host_formats(h) else { return };
        let red = Rgba::hex(0xD93B30);
        self.host_apply(h, "Carácter", &Change { size: Some(f0.size + 6.0), color: t.color.then_some(red), ..Change::default() });
        let f1 = self.host_formats(h).map(|f| f.0).unwrap_or_default();
        let ai = self.active;
        if let Some(tab) = self.docs.get_mut(ai) {
            tab.undo();
        }
        let f2 = self.host_formats(h).map(|f| f.0).unwrap_or_default();
        let applied = (f1.size - f0.size - 6.0).abs() < 1e-6 && (!t.color || f1.color == red);
        let undone = f2.size == f0.size && f2.color == f0.color;
        println!("YADESIGN_UNIFY: {} · {} {:.1} pt → {:.1} pt, deshecho {:.1} pt · aplicado {applied}, deshecho {undone}", h.title(), f0.family, f0.size, f1.size, f2.size);
    }
}
