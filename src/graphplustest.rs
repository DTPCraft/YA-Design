//! Checks of graphplus.rs and of what it shows: the self test's (`selftest_checks`) and the
//! captures' scenes, `YADESIGN_TEST=tool:selección YADESIGN_G2=<scene>` with `--studio graph
//! --screenshot <file.png>` (`tool:` keeps the scripted drawing session away):
//! - `org-node`: the org chart, a person chosen with the selection, given a subfamily, a size,
//!   a colour, tracking and an underline of its own; the Estilo palette open on its Carácter;
//! - `org-all`: the same org chart chosen whole, its whole text in another style.

use crate::app::App;
use crate::graph::{self, Diagram, DiagramKind, TextOf};
use crate::model::*;
use crate::text::FontDb;
use eframe::egui;
use kurbo::{Point, Shape as _};

/// The style of `family` that's neither its regular nor its bold (a «subfamily»: Medium, Demi
/// Bold, Light…), when it has one.
fn subfamily(fonts: &FontDb, family: &str) -> Option<String> {
    let styles = fonts.styles(family);
    ["Demi Bold", "Medium", "Semibold", "Light", "Ultra Light", "Heavy", "Thin"].iter().map(|s| s.to_string()).find(|s| styles.contains(s)).or_else(|| styles.iter().find(|s| !matches!(s.as_str(), "Regular" | "Bold" | "Italic" | "Bold Italic")).cloned())
}

/// The faces a node's letters are set in (their fonts' ids).
fn faces_of(l: &graph::Laid, id: u32) -> Vec<usize> {
    let mut v: Vec<usize> = l.node(id).and_then(|n| n.block.as_ref()).map(|b| b.letter_looks().iter().map(|g| g.0).collect()).unwrap_or_default();
    v.sort();
    v.dedup();
    v
}

fn node_by(d: &Diagram, start: &str) -> u32 {
    d.nodes.iter().find(|n| n.text.starts_with(start)).map(|n| n.id).unwrap_or(0)
}

/// The self test's checks.
pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    text_checks(fonts, &mut out);
    gantt_checks(fonts, &mut out);
    view3d_checks(fonts, &mut out);
    symbol_checks(fonts, &mut out);
    out
}

/// A symbol on a node: its box takes the symbol above the text, «Sin fondo» leaves the box out
/// (and the text dark, on the page), both are saved and read back, and a document from before
/// has no trace of them.
fn symbol_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    let mut d = graph::example(DiagramKind::OrgChart);
    d.relayout(fonts);
    let id = node_by(&d, "Marta");
    let before = d.laid.as_ref().and_then(|l| l.node(id)).map(|n| n.rect).unwrap_or(kurbo::Rect::ZERO);
    let old_json = serde_json::to_string(&d).unwrap_or_default();
    if let Some(n) = d.node_mut(id) {
        n.symbol = Some(7);
    }
    d.relayout(fonts);
    let with = d.laid.as_ref().and_then(|l| l.node(id)).cloned();
    let taller = with.as_ref().is_some_and(|n| n.rect.height() > before.height() + 20.0);
    let above = with.as_ref().is_some_and(|n| match (n.symbol_area, n.text_rect) {
        (Some(a), Some(t)) => n.symbol == Some(7) && !n.bare && a.y1 <= t.y0 + 1.0 && a.y0 >= n.rect.y0 && a.x0 >= n.rect.x0 && a.x1 <= n.rect.x1 && a.width() > 20.0,
        _ => false,
    });
    out.push((format!("símbolo en un nodo: la caja da sitio al símbolo sobre el texto (más alta {taller}, símbolo sobre el texto {above})"), taller && above));
    if let Some(n) = d.node_mut(id) {
        n.no_box = true;
    }
    d.relayout(fonts);
    let bare = d.laid.as_ref().and_then(|l| l.node(id)).cloned();
    let hidden = bare.as_ref().is_some_and(|n| n.bare && n.fill.a == 0.0 && n.ink.r < 0.3 && n.symbol_area.is_some());
    let same_place = bare.as_ref().zip(with.as_ref()).is_some_and(|(a, b)| a.rect == b.rect);
    out.push((format!("símbolo en un nodo: «Sin fondo» deja solo el símbolo y el texto oscuro, en el mismo sitio (sin caja {hidden}, mismo sitio {same_place})"), hidden && same_place));
    // Without the symbol, «Sin fondo» does nothing.
    if let Some(n) = d.node_mut(id) {
        n.symbol = None;
    }
    d.relayout(fonts);
    let back_to_box = d.laid.as_ref().and_then(|l| l.node(id)).is_some_and(|n| !n.bare && n.symbol_area.is_none() && n.rect == before);
    if let Some(n) = d.node_mut(id) {
        n.symbol = Some(7);
    }
    let kept = serde_json::to_string(&d).ok().and_then(|s| serde_json::from_str::<Diagram>(&s).ok()).and_then(|b| b.node(id).map(|n| (n.symbol, n.no_box)));
    let old = !old_json.contains("\"symbol\"") && !old_json.contains("no_box") && serde_json::from_str::<Diagram>(&old_json).ok().is_some_and(|b| b.nodes.iter().all(|n| n.symbol.is_none() && !n.no_box));
    out.push((format!("símbolo en un nodo: sin símbolo vuelve la caja de antes ({back_to_box}), se guarda y se lee ({kept:?}) y un documento anterior no lo tiene ({old})"), back_to_box && kept == Some((Some(7), true)) && old));
}

/// «Vista 3D»: solids with their faces back to front, texts on their faces, lines on the plane,
/// pyramids as pyramids, the camera turning, the flat view untouched, older documents as they were.
fn view3d_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    let mut d = graph::example(DiagramKind::OrgChart);
    d.relayout(fonts);
    let flat = d.laid.clone().unwrap_or_default();
    d.view3d.on = true;
    d.relayout(fonts);
    let l = d.laid.clone().unwrap_or_default();
    let faces = |l: &graph::Laid, id: u32| l.decor.iter().filter(|x| x.node == Some(id) && x.fill.is_some()).count();
    let solids = d.nodes.iter().all(|n| faces(&l, n.id) >= 3);
    let painted = l.nodes.iter().all(|n| n.text_xf.is_some() && n.shape == graph::NodeShape::Plain);
    let lines = !l.edges.is_empty() && l.edges.iter().all(|e| e.color.a == 0.0 && e.path.segments().count() > 0);
    let inside = l.decor.iter().all(|x| l.bounds.inflate(1.0, 1.0).contains_rect(x.path.bounding_box()));
    out.push((format!("vista 3D: cada nodo es un sólido con sus caras ({solids}), su texto pintado en su cara ({painted}), las líneas en el plano y aún se eligen ({lines}), todo dentro de su caja ({inside})"), solids && painted && lines && inside));
    // Seen from the right, the nearer (right) block goes after the farther (left) one.
    let mut r = d.clone();
    r.view3d.yaw = 40.0;
    r.view3d.perspective = 0.0;
    r.relayout(fonts);
    let lr = r.laid.clone().unwrap_or_default();
    let first = |id: u32| lr.decor.iter().position(|x| x.node == Some(id));
    let (left, right) = (node_by(&r, "Marta"), node_by(&r, "Jorge"));
    let order = matches!((first(left), first(right)), (Some(a), Some(b)) if a < b);
    let turned = lr.decor != l.decor;
    // Off: the flat diagram as it was.
    let mut back = r.clone();
    back.view3d.on = false;
    back.relayout(fonts);
    let flat_again = back.laid.as_ref().is_some_and(|b| b.decor == flat.decor && b.nodes.iter().zip(&flat.nodes).all(|(a, b)| a.rect == b.rect && a.text_xf.is_none()));
    out.push((format!("vista 3D: de atrás adelante (lo de la izquierda antes al verlo desde la derecha: {order}), al girar la cámara cambia ({turned}) y apagada vuelve el diagrama plano ({flat_again})"), order && turned && flat_again));
    // A pyramid: each level a solid, the top one with a point.
    let mut p = graph::example(DiagramKind::Pyramid);
    p.view3d.on = true;
    p.relayout(fonts);
    let lp = p.laid.clone().unwrap_or_default();
    let top = node_by(&p, "Autorrealización");
    let levels = p.nodes.iter().filter(|n| n.parent.is_some() || n.id == top).all(|n| faces(&lp, n.id) >= 3);
    let point = lp.decor.iter().filter(|x| x.node == Some(top) && x.fill.is_some()).any(|x| x.path.elements().iter().filter(|e| matches!(e, kurbo::PathEl::LineTo(_))).count() == 2);
    // Not for a Gantt (it stays flat); older documents open flat and save nothing new.
    let mut g = graph::example(DiagramKind::Gantt);
    g.relayout(fonts);
    let g_flat = g.laid.clone().unwrap_or_default();
    g.view3d.on = true;
    g.relayout(fonts);
    let gantt_flat = g.laid.as_ref().is_some_and(|x| x.decor == g_flat.decor);
    let old: Option<Diagram> = serde_json::from_str(r#"{"kind":"OrgChart","nodes":[{"id":1,"text":"A"}]}"#).ok();
    let old_ok = old.is_some_and(|o| !o.view3d.on) && !serde_json::to_string(&graph::example(DiagramKind::OrgChart)).unwrap_or_default().contains("view3d");
    let saved = serde_json::to_string(&d).ok().and_then(|s| serde_json::from_str::<Diagram>(&s).ok()).is_some_and(|x| x.view3d == d.view3d);
    out.push((format!("vista 3D: la pirámide es una pirámide (niveles {levels}, punta {point}); un Gantt sigue plano ({gantt_flat}); los anteriores se abren planos ({old_ok}) y la vista se guarda ({saved})"), levels && point && gantt_flat && old_ok && saved));
}

/// Gantt: its bars and calendar, the «Tareas» card's buttons, a name dragged, the outline
/// written again and the dates typed.
fn gantt_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    use crate::graphplus::gantt::{apply_drop, apply_op, parse_date, RowDrop, TaskOp};
    use graph::GanttScale;
    let iso = |v: i64| {
        let (y, m, d) = graph::civil_from_days(v);
        format!("{y:04}-{m:02}-{d:02}")
    };
    let mut d = graph::example(DiagramKind::Gantt);
    d.relayout(fonts);
    let l = d.laid.clone().unwrap_or_default();
    let (sketch, mock, design) = (node_by(&d, "Bocetos"), node_by(&d, "Maquetas"), node_by(&d, "Diseño"));
    // Every row has its bar (a milestone a diamond), taken all the way up and down its row.
    let all = d.nodes.iter().all(|n| l.bars.contains_key(&n.id));
    let diamond = l.bars.get(&node_by(&d, "Publicación")).is_some_and(|r| (r.width() - r.height()).abs() < 0.01);
    let picked = match (l.bars.get(&sketch), l.node(sketch)) {
        (Some(b), Some(n)) => graph::node_at(&l, kurbo::Point::new(b.center().x, n.rect.y0 + 1.0), 0.5) == Some(sketch),
        _ => false,
    };
    out.push((format!("gantt: cada fila tiene su barra ({all}), el hito su rombo ({diamond}) y una barra se toma en toda su fila ({picked})"), all && diamond && picked));
    // The calendar: weeks (their first days under their months), months (their names under
    // their years), today's line, weekends shaded or not.
    let monday = graph::days_from_civil(2026, 11, 2);
    let mut w = d.clone();
    w.day0 = iso(monday);
    w.gantt.scale = GanttScale::Weeks;
    w.level_gap = GanttScale::Weeks.day_w();
    w.relayout(fonts);
    let lw = w.laid.clone().unwrap_or_default();
    let weeks = ["2", "9", "16"].iter().all(|t| lw.labels.iter().any(|x| x.text == *t)) && lw.labels.iter().any(|x| x.text.contains("2026") && x.text.starts_with("nov"));
    let mut m = w.clone();
    if let Some(n) = m.node_mut(node_by(&d, "Programación")) {
        n.days = Some(60.0);
    }
    m.gantt.scale = GanttScale::Months;
    m.level_gap = GanttScale::Months.day_w();
    m.relayout(fonts);
    let lm = m.laid.clone().unwrap_or_default();
    let months = ["nov", "dic", "ene", "2026", "2027"].iter().all(|t| lm.labels.iter().any(|x| x.text == *t));
    let red = Rgba::hex(0xFF3B30);
    let mut t = d.clone();
    t.day0 = iso(graph::today_day() - 5);
    t.gantt.today = true;
    t.relayout(fonts);
    let reds = |l: &graph::Laid| l.decor.iter().filter(|x| x.stroke.is_some_and(|s| s.0 == red)).count();
    let shade = |l: &graph::Laid| l.decor.iter().filter(|x| x.fill.is_some_and(|c| (c.a - 0.045).abs() < 1e-6)).count();
    let lt = t.laid.clone().unwrap_or_default();
    t.gantt.today = false;
    t.gantt.plain_weekends = true;
    t.relayout(fonts);
    let lp = t.laid.clone().unwrap_or_default();
    let today = reds(&lt) == 1 && reds(&lp) == 0;
    let weekends = shade(&lt) > 0 && shade(&lp) == 0;
    out.push((format!("gantt: calendario por semanas ({weeks}) y por meses ({months}), línea de hoy ({today}), fines de semana sombreados o no ({weekends})"), weeks && months && today && weekends));
    // The «Tareas» card's buttons.
    let mut e = graph::example(DiagramKind::Gantt);
    let new = apply_op(&mut e, TaskOp::Task, Some(sketch));
    let added = new.is_some_and(|n| e.kids(design) == vec![sketch, n, mock] && e.node(n).is_some_and(|x| x.days == Some(3.0)));
    apply_op(&mut e, TaskOp::Up, new);
    let up = e.kids(design).first().copied() == new;
    apply_op(&mut e, TaskOp::In, Some(mock));
    let into = e.node(mock).and_then(|n| n.parent) == Some(sketch);
    apply_op(&mut e, TaskOp::Out, Some(mock));
    let back = new.is_some_and(|n| e.kids(design) == vec![n, sketch, mock]);
    let hito = apply_op(&mut e, TaskOp::Milestone, Some(mock)).and_then(|h| e.node(h)).is_some_and(|h| h.days == Some(0.0) && h.parent == Some(design));
    let phase = apply_op(&mut e, TaskOp::Phase, Some(mock)).is_some_and(|p| e.kids(p).len() == 1 && e.node(p).and_then(|n| n.parent) == e.roots().first().copied());
    let gone = new.is_some_and(|n| apply_op(&mut e, TaskOp::Remove, Some(n)) == Some(design) && e.node(n).is_none());
    out.push((format!("gantt: «Tareas» añade una tarea tras la elegida ({added}), la sube ({up}), la mete en la fase de arriba ({into}) y la saca ({back}), añade hitos ({hito}) y fases ({phase}) y quita ({gone})"), added && up && into && back && hito && phase && gone));
    // A task's name dragged: before another row, into a phase, after a row.
    let mut r = graph::example(DiagramKind::Gantt);
    let (dev, prog, tests) = (node_by(&r, "Desarrollo"), node_by(&r, "Programación"), node_by(&r, "Pruebas"));
    let before = apply_drop(&mut r, mock, RowDrop::Before(sketch)) && r.kids(design) == vec![mock, sketch];
    let inside = apply_drop(&mut r, mock, RowDrop::Into(dev)) && r.kids(dev) == vec![prog, tests, mock];
    let after = apply_drop(&mut r, mock, RowDrop::After(prog)) && r.kids(dev) == vec![prog, mock, tests];
    out.push((format!("gantt: el nombre de una tarea arrastrado la pone antes de otra ({before}), dentro de una fase ({inside}) o después ({after})"), before && inside && after));
    // «Desde texto» written again keeps each task's start, progress and colour, and the lines.
    let mut o = graph::example(DiagramKind::Gantt);
    if let Some(n) = o.node_mut(sketch) {
        n.start = Some(6.0);
        n.fill = Some(red);
    }
    let text = graph::to_outline(&o);
    graph::apply_outline(&mut o, &text);
    let s2 = node_by(&o, "Bocetos");
    let kept = o.node(s2).is_some_and(|n| n.start == Some(6.0) && n.done == 0.6 && n.fill == Some(red) && n.days == Some(4.0)) && o.links.len() == 1;
    out.push((format!("diagramas: «Desde texto» escrito de nuevo conserva lo que tenía cada nodo y sus líneas ({kept})"), kept));
    // Dates typed in any usual way; older Gantts open as they were.
    let day = graph::days_from_civil(2026, 12, 19);
    let dates = ["19 dic", "19/12/2026", "2026-12-19", "19 de diciembre de 2026", "19", "19/12"].iter().all(|t| parse_date(t, day - 3) == Some(day));
    let old: Option<Diagram> = serde_json::from_str(r#"{"kind":"Gantt","nodes":[{"id":1,"text":"Proyecto"}],"day0":"2026-12-01"}"#).ok();
    let old_ok = old.is_some_and(|o| o.gantt == graph::GanttOpts::default() && o.level_gap > 0.0);
    let fresh = Diagram::new(DiagramKind::Gantt);
    let saved = serde_json::to_string(&fresh).unwrap_or_default();
    let new_ok = fresh.gantt.today && saved.contains("\"today\":true") && !serde_json::to_string(&Diagram::new(DiagramKind::MindMap)).unwrap_or_default().contains("gantt");
    out.push((format!("gantt: fechas escritas de cualquier forma ({dates}); los anteriores se abren igual ({old_ok}) y los nuevos traen la línea de hoy ({new_ok})"), dates && old_ok && new_ok));
}

/// Every node and line label with its own text format.
fn text_checks(fonts: &FontDb, out: &mut Vec<(String, bool)>) {
    // An org chart's person chosen: a subfamily of the diagram's family changes that node only,
    // and its letters are set in that very face (not in bold).
    let mut d = graph::example(DiagramKind::OrgChart);
    d.relayout(fonts);
    let before = d.laid.clone().unwrap_or_default();
    let elena = node_by(&d, "Elena");
    let luis = node_by(&d, "Luis");
    let (cf, pf) = graph::formats_of(fonts, &d, TextOf::Node(elena));
    let sub = subfamily(fonts, &d.font).unwrap_or_else(|| "Bold".into());
    let mut v = cf.clone();
    v.style = sub.clone();
    graph::set_formats(&mut d, TextOf::Node(elena), (&cf, &v), (&pf, &pf));
    d.relayout(fonts);
    let after = d.laid.clone().unwrap_or_default();
    let want = fonts.face(&d.font, &sub).map(|f| f.id);
    let bold = fonts.face(&d.font, "Bold").map(|f| f.id);
    let elena_faces = faces_of(&after, elena);
    let in_sub = want.is_some() && elena_faces == vec![want.unwrap_or(0)] && (sub == "Bold" || want != bold);
    let others_same = d.nodes.iter().filter(|n| n.id != elena).all(|n| faces_of(&before, n.id) == faces_of(&after, n.id));
    let shown = graph::formats_of(fonts, &d, TextOf::Node(elena)).0.style == sub;
    out.push((format!("organigrama: un nodo elegido toma una subfamilia de su fuente ({sub}) en todas sus líneas y solo él cambia (cara {in_sub}, los demás igual {others_same}, Carácter la muestra {shown})"), in_sub && others_same && shown));
    // Draw's whole Carácter on one node: size, colour, tracking, capitals and underline.
    let (cf, pf) = graph::formats_of(fonts, &d, TextOf::Node(luis));
    let red = Rgba::hex(0xD93B30);
    let w0 = after.node(luis).and_then(|n| n.block.as_ref()).map(|b| b.ink.width()).unwrap_or(0.0);
    let mut v = cf.clone();
    v.size = 16.0;
    v.color = red;
    v.tracking = 120.0;
    v.caps = Caps::All;
    v.underline = true;
    graph::set_formats(&mut d, TextOf::Node(luis), (&cf, &v), (&pf, &pf));
    d.relayout(fonts);
    let l = d.laid.clone().unwrap_or_default();
    let b = l.node(luis).and_then(|n| n.block.clone());
    let sized = b.as_ref().is_some_and(|b| b.letter_looks().iter().all(|g| (g.1 - 16.0).abs() < 0.01 && g.2 == red));
    let wider = b.as_ref().is_some_and(|b| b.ink.width() > w0 * 1.3);
    let underlined = b.as_ref().is_some_and(|b| b.rule_count() > 0);
    let others = faces_of(&l, elena) == elena_faces && l.node(node_by(&d, "Ana")).and_then(|n| n.block.as_ref()).is_some_and(|b| b.rule_count() == 0);
    out.push((format!("diagramas: Carácter completo en un nodo — tamaño y color ({sized}), espaciado y mayúsculas ({wider}), subrayado ({underlined}); los demás nodos no cambian ({others})"), sized && wider && underlined && others));
    // Párrafo on one node of its own size: left, with an indent.
    let mut p = graph::example(DiagramKind::Flow);
    let step = node_by(&p, "Recibir");
    if let Some(n) = p.node_mut(step) {
        n.size = Some([220.0, 60.0]);
    }
    let (cf, pf) = graph::formats_of(fonts, &p, TextOf::Node(step));
    let mut pv = pf.clone();
    pv.align = Align::Left;
    pv.left_indent = 12.0;
    graph::set_formats(&mut p, TextOf::Node(step), (&cf, &cf), (&pf, &pv));
    p.relayout(fonts);
    let lp = p.laid.clone().unwrap_or_default();
    let left_ok = lp.node(step).is_some_and(|n| {
        let places = graph::line_places(n);
        let pad = n.lines.first().map(|l| l.size * 0.9).unwrap_or(8.0);
        places.first().is_some_and(|at| (at.x - (n.rect.x0 + pad + 12.0)).abs() < 1.0)
    });
    out.push((format!("diagramas: Párrafo en un nodo — alineado a la izquierda con su sangría dentro de su caja ({left_ok})"), left_ok));
    // The whole diagram: a style for all; a node's own colour stays until the whole diagram's
    // colour changes too.
    let mut all = graph::example(DiagramKind::OrgChart);
    let carmen = node_by(&all, "Carmen");
    let (cf, pf) = graph::formats_of(fonts, &all, TextOf::Node(carmen));
    let mut v = cf.clone();
    v.color = red;
    graph::set_formats(&mut all, TextOf::Node(carmen), (&cf, &v), (&pf, &pf));
    let (ca, pa) = graph::formats_of(fonts, &all, TextOf::All);
    let mut va = ca.clone();
    va.style = sub.clone();
    graph::set_formats(&mut all, TextOf::All, (&ca, &va), (&pa, &pa));
    all.relayout(fonts);
    let la = all.laid.clone().unwrap_or_default();
    let kept_red = la.node(carmen).and_then(|n| n.block.as_ref()).is_some_and(|b| b.letter_looks().iter().all(|g| g.2 == red));
    let all_sub = all.nodes.iter().all(|n| graph::formats_of(fonts, &all, TextOf::Node(n.id)).0.style == sub);
    let blue = Rgba::hex(0x0A84FF);
    let (ca, pa) = graph::formats_of(fonts, &all, TextOf::All);
    let mut vb = ca.clone();
    vb.color = blue;
    graph::set_formats(&mut all, TextOf::All, (&ca, &vb), (&pa, &pa));
    all.relayout(fonts);
    let lb = all.laid.clone().unwrap_or_default();
    let all_blue = lb.nodes.iter().all(|n| n.block.as_ref().is_some_and(|b| b.letter_looks().iter().all(|g| g.2 == blue)));
    out.push((format!("diagramas: el diagrama entero da su estilo a todos sus nodos ({all_sub}); un nodo con color propio lo conserva ({kept_red}) hasta que el diagrama entero cambia de color ({all_blue})"), all_sub && kept_red && all_blue));
    // A line's label: its own size and colour; the other labels as they were.
    let mut f = graph::example(DiagramKind::Flow);
    f.relayout(fonts);
    let labelled: Vec<u32> = f.nodes.iter().filter(|n| !n.label.is_empty()).map(|n| n.id).collect();
    let (first, second) = (labelled.first().copied().unwrap_or(0), labelled.get(1).copied().unwrap_or(0));
    let (cf, pf) = graph::formats_of(fonts, &f, TextOf::Child(first));
    let mut v = cf.clone();
    v.size = 15.0;
    v.color = red;
    v.style = graph::bolder(fonts, &cf.family, &cf.style);
    graph::set_formats(&mut f, TextOf::Child(first), (&cf, &v), (&pf, &pf));
    f.relayout(fonts);
    let lf = f.laid.clone().unwrap_or_default();
    let label_of = |id: u32| lf.edges.iter().find(|e| e.to == id && e.link.is_none()).and_then(|e| e.label_block.clone());
    let own = label_of(first).is_some_and(|b| b.letter_looks().iter().all(|g| (g.1 - 15.0).abs() < 0.01 && g.2 == red));
    let other = label_of(second).is_some_and(|b| b.letter_looks().iter().all(|g| (g.1 - f.size * 0.85).abs() < 0.01 && g.2 != red));
    out.push((format!("diagramas: la etiqueta de una línea toma su propio tamaño, color y estilo ({own}); las demás siguen igual ({other})"), own && other));
    // Older documents: a node's family, size, bold, colour and alignment as they were kept.
    let json = r##"{"kind":"OrgChart","dir":"Down","nodes":[{"id":1,"text":"Ana\nDirección","font_size":20.0,"bold":true,"ink":{"r":1.0,"g":0.0,"b":0.0,"a":1.0},"align":1,"size":[200.0,60.0]},{"id":2,"text":"Luis","parent":1}],"links":[],"theme":0,"shape":"Auto","links_as":"Auto","link_width":1.5,"arrows":false,"gap":16.0,"level_gap":38.0,"font":"Avenir Next","size":12.0,"max_w":150.0,"next":3}"##;
    let old: Option<Diagram> = serde_json::from_str(json).ok();
    let old_ok = old.is_some_and(|mut o| {
        o.relayout(fonts);
        let l = o.laid.clone().unwrap_or_default();
        let b = l.node(1).and_then(|n| n.block.clone());
        let bold_face = fonts.face(&o.font, "Bold").map(|f| f.id);
        let red_big = b.as_ref().is_some_and(|b| b.letter_looks().iter().all(|g| (g.1 - 20.0).abs() < 0.01 && g.2 == Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 } && Some(g.0) == bold_face));
        let left = l.node(1).is_some_and(|n| graph::line_places(n).iter().all(|p| p.x < n.rect.center().x - 20.0));
        let saved = serde_json::to_string(&o).unwrap_or_default();
        red_big && left && !saved.contains("\"fmt\"") && !saved.contains("label_fmt")
    });
    out.push((format!("diagramas: los documentos anteriores conservan la fuente, el tamaño, la negrita, el color y la alineación de cada nodo, y no guardan formatos vacíos ({old_ok})"), old_ok));
    // Undo-safe: the format is part of the diagram (saved and read back).
    let saved = serde_json::to_string(&d).ok().and_then(|s| serde_json::from_str::<Diagram>(&s).ok());
    let round = saved.is_some_and(|b| graph::formats_of(fonts, &b, TextOf::Node(elena)).0.style == sub && graph::formats_of(fonts, &b, TextOf::Node(luis)).0.tracking == 120.0);
    out.push((format!("diagramas: el formato propio de cada nodo se guarda y se vuelve a leer ({round})"), round));
}

impl App {
    /// YADESIGN_G2=<scene> (with YADESIGN_TEST=tool:…): the captures' scenes (see the top of
    /// this file).
    pub(crate) fn graph_plus_test(&mut self, ctx: &egui::Context) {
        let Some(scene) = std::env::var("YADESIGN_G2").ok() else { return };
        if !std::env::var("YADESIGN_TEST").is_ok_and(|t| t.starts_with("tool:")) {
            return;
        }
        match self.frame_no {
            30 => self.graph_plus_scene(&scene),
            // The card the scene is about, open and scrolled to.
            34 => {
                let card = match scene.as_str() {
                    "gantt" => Some("Tareas"),
                    "gantt-weeks" | "gantt-months" => Some("Calendario"),
                    s if s.starts_with("3d-") => Some("Vista 3D"),
                    _ => None,
                };
                if let Some(c) = card {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), c.to_string()));
                    // What doesn't fit in the options (as the overflow check notes it).
                    if let Ok(mut at) = crate::theme::OVERFLOW_AT.lock() {
                        *at = format!("Graph · {c}");
                    }
                }
            }
            240 => {
                let over = crate::theme::OVERFLOWS.lock().map(|v| v.clone()).unwrap_or_default();
                println!("YADESIGN_G2 {scene}: {} cosas no caben", over.len());
                for (at, what, by) in over {
                    println!("YADESIGN_G2 {scene}: no cabe {at} · {what} · {by:.1} pt");
                }
            }
            // The pointer away, so no pop-up help covers what's captured.
            100 => self.pending_events.push(egui::Event::PointerMoved(egui::pos2(1300.0, 700.0))),
            _ => {}
        }
        if matches!(scene.as_str(), "gantt-drag" | "gantt-drag-d" | "gantt-end" | "gantt-start" | "gantt-phase" | "gantt-row") {
            self.gantt_drag_script(&scene);
        }
        if scene == "3d-orbit" {
            self.orbit_script();
        }
        if (30..=120).contains(&self.frame_no) {
            ctx.request_repaint();
        }
    }

    /// The org chart in 3D: its round handle dragged 80 points right and 40 up as a person would
    /// (frames 40–61), and the camera before and after, printed.
    fn orbit_script(&mut self) {
        let f = self.frame_no;
        let ev = |e: &mut Vec<egui::Event>, pos: egui::Pos2, button: Option<bool>| {
            e.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = button {
                e.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
        };
        let way = WAY.with(|w| w.get());
        let camera = |app: &App| {
            let tab = app.tab();
            let did = tab.and_then(|t| t.doc.pages.first()).and_then(|p| p.layers.first()).and_then(|l| l.children.first()).map(|n| n.id).unwrap_or(0);
            let v = app.graph_diagram(did).map(|d| (d.view3d.yaw, d.view3d.pitch)).unwrap_or_default();
            format!("giro {:.0}°, inclinación {:.0}°, deshacer {} {:?}", v.0, v.1, tab.map(|t| t.undo.len()).unwrap_or(0), tab.and_then(|t| t.undo.last()).map(|u| u.0.clone()))
        };
        match f {
            40 => {
                let Some((_, a)) = self.graph_orbit_at() else {
                    println!("YADESIGN_G2 3d-orbit: sin asa");
                    return;
                };
                println!("YADESIGN_G2 3d-orbit: antes {}", camera(self));
                WAY.with(|w| w.set(Some((a, a + egui::vec2(80.0, -40.0)))));
                ev(&mut self.pending_events, a, None);
            }
            42 => {
                if let Some((a, _)) = way {
                    ev(&mut self.pending_events, a, Some(true));
                }
            }
            43..=60 => {
                if let Some((a, z)) = way {
                    ev(&mut self.pending_events, a + (z - a) * ((f - 42) as f32 / 18.0), None);
                }
            }
            61 => {
                if let Some((_, z)) = way {
                    ev(&mut self.pending_events, z, Some(false));
                }
            }
            70 => println!("YADESIGN_G2 3d-orbit: después {}", camera(self)),
            _ => {}
        }
    }

    /// A Gantt example's bar or name dragged as a person would (frames 40–61), and what it did,
    /// printed (frames 40 and 70): `gantt-drag` «Bocetos» three days later (`-d`: with the
    /// Diagram tool), `gantt-end` its end two days later, `gantt-start` its start a day sooner,
    /// `gantt-phase` the «Diseño» phase two days later, `gantt-row` «Maquetas»'s name above
    /// «Bocetos».
    fn gantt_drag_script(&mut self, scene: &str) {
        let f = self.frame_no;
        let Some(tab) = self.tab() else { return };
        let Some(did) = tab.doc.pages.first().and_then(|p| p.layers.first()).and_then(|l| l.children.first()).map(|n| n.id) else { return };
        let Some(d) = self.graph_diagram(did) else { return };
        let (sketch, mock, design) = (node_by(d, "Bocetos"), node_by(d, "Maquetas"), node_by(d, "Diseño"));
        let ev = |e: &mut Vec<egui::Event>, pos: egui::Pos2, button: Option<bool>| {
            e.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = button {
                e.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
        };
        let way = WAY.with(|w| w.get());
        let state = |d: &Diagram, tab: &crate::app::DocTab| {
            let span = graph::gantt_days(d);
            let of = |id: u32| (span.get(&id).copied(), d.node(id).map(|n| (n.start, n.days)));
            format!("Bocetos {:?}, Maquetas {:?}, Diseño {:?}, orden en Diseño {:?}, deshacer {} {:?}", of(sketch), of(mock), span.get(&design), d.kids(design).iter().filter_map(|k| d.node(*k).map(|n| n.text.clone())).collect::<Vec<_>>(), tab.undo.len(), tab.undo.last().map(|u| u.0.clone()))
        };
        match f {
            40 => {
                let Some(l) = d.laid.clone() else { return };
                let dw = d.level_gap;
                let bar = |id: u32| l.bars.get(&id).copied().unwrap_or_default();
                let (a, z) = match scene {
                    "gantt-end" => {
                        let b = bar(sketch);
                        (Point::new(b.x1 - 1.0, b.center().y), Point::new(b.x1 - 1.0 + dw * 2.0, b.center().y))
                    }
                    "gantt-start" => {
                        let b = bar(sketch);
                        (Point::new(b.x0 + 1.0, b.center().y), Point::new(b.x0 + 1.0 - dw, b.center().y))
                    }
                    "gantt-phase" => (bar(design).center(), bar(design).center() + kurbo::Vec2::new(dw * 2.0, 0.0)),
                    "gantt-row" => {
                        let (m, b) = (l.node(mock).map(|n| n.rect).unwrap_or_default(), l.node(sketch).map(|n| n.rect).unwrap_or_default());
                        (m.center(), Point::new(b.center().x, b.y0 + b.height() * 0.15))
                    }
                    _ => (bar(sketch).center(), bar(sketch).center() + kurbo::Vec2::new(dw * 3.0, 0.0)),
                };
                let Some(Kind::Shape(s)) = tab.doc.get(did).map(|n| &n.kind) else { return };
                let (xf, page) = (s.xf.a(), tab.page_of(did).unwrap_or(0));
                let (a, z) = (crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * a), crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * z));
                println!("YADESIGN_G2 {scene}: antes {}, herramienta {:?}", state(d, tab), self.tool());
                WAY.with(|w| w.set(Some((a, z))));
                ev(&mut self.pending_events, a, None);
            }
            42 => {
                if let Some((a, _)) = way {
                    ev(&mut self.pending_events, a, Some(true));
                }
            }
            43..=60 => {
                if let Some((a, z)) = way {
                    ev(&mut self.pending_events, a + (z - a) * ((f - 42) as f32 / 18.0), None);
                }
            }
            61 => {
                if let Some((_, z)) = way {
                    ev(&mut self.pending_events, z, Some(false));
                }
            }
            70 => {
                println!("YADESIGN_G2 {scene}: después {}, elegido {:?} / {:?}", state(d, tab), self.graph.sel, tab.sel);
            }
            _ => {}
        }
    }

    fn graph_plus_scene(&mut self, scene: &str) {
        match scene {
            "org-node" | "org-all" => {
                self.test_graph_show(1);
                let Some(did) = self.tab().and_then(|t| t.sel.first().copied()) else { return };
                self.set_tool(crate::tools::Tool::Move);
                let fonts = &self.fonts;
                let sub = self.graph_diagram(did).and_then(|d| subfamily(fonts, &d.font)).unwrap_or_else(|| "Bold".into());
                let Some(d) = self.graph_diagram(did).cloned() else { return };
                let elena = node_by(&d, "Elena");
                let of = if scene == "org-all" { TextOf::All } else { TextOf::Node(elena) };
                let (cf, pf) = graph::formats_of(&self.fonts, &d, of);
                let mut v = cf.clone();
                v.style = sub;
                if scene == "org-node" {
                    v.size = 15.0;
                    v.color = Rgba::hex(0xFFD60A);
                    v.tracking = 60.0;
                    v.underline = true;
                }
                self.graph_change(did, "Prueba", false, |d| graph::set_formats(d, of, (&cf, &v), (&pf, &pf)));
                if scene == "org-node" {
                    self.graph.sel = Some((did, elena));
                } else {
                    self.graph.sel = None;
                }
                self.graph.line = None;
                // The Estilo palette open beside the options.
                self.settings.dock.retain(|x| *x != crate::studio::P_STYLE);
                self.spring = Some(crate::studio::P_STYLE);
                self.spring_sticky = true;
                self.spring_left = None;
            }
            s if s.starts_with("3d-") => {
                let kind = match s {
                    "3d-mind" => 0,
                    "3d-flow" => 2,
                    "3d-network" => 5,
                    "3d-pyramid" => 10,
                    "3d-funnel" => 11,
                    "3d-venn" => 12,
                    _ => 1,
                };
                self.test_graph_show(kind);
                let Some(did) = self.tab().and_then(|t| t.sel.first().copied()) else { return };
                self.set_tool(crate::tools::Tool::Move);
                let preset = match s {
                    "3d-iso" | "3d-venn" | "3d-network" => Some(0),
                    "3d-table" => Some(3),
                    _ => None,
                };
                self.graph_change(did, "Prueba", false, |d| {
                    if let Some(i) = preset {
                        d.view3d = d.view3d.preset(i);
                    }
                    d.view3d.on = true;
                });
                self.graph.sel = None;
                self.graph.line = None;
            }
            s if s.starts_with("gantt") => {
                self.test_graph_show(15);
                let Some(did) = self.tab().and_then(|t| t.sel.first().copied()) else { return };
                if scene != "gantt-drag-d" {
                    self.set_tool(crate::tools::Tool::Move);
                }
                // With dates: the project began five days ago (today's line shows).
                let (y, m, dd) = graph::civil_from_days(graph::today_day() - 5);
                let scale = match scene {
                    "gantt-weeks" => graph::GanttScale::Weeks,
                    "gantt-months" => graph::GanttScale::Months,
                    _ => graph::GanttScale::Days,
                };
                self.graph_change(did, "Prueba", false, |d| {
                    d.day0 = format!("{y:04}-{m:02}-{dd:02}");
                    d.gantt.scale = scale;
                    d.level_gap = scale.day_w();
                });
                let task = self.graph_diagram(did).map(|d| node_by(d, "Bocetos")).unwrap_or(0);
                self.graph.sel = matches!(scene, "gantt" | "gantt-weeks" | "gantt-months").then_some((did, task));
                self.graph.line = None;
            }
            _ => {}
        }
    }
}

thread_local! {
    /// A scripted drag's two ends on screen (the captures' scenes).
    static WAY: std::cell::Cell<Option<(egui::Pos2, egui::Pos2)>> = const { std::cell::Cell::new(None) };
}
