//! Checks of the selection's box and of what works with it (src/selbox.rs): the `--selftest`
//! checks, and the window's scenarios, YADESIGN_TEST=seleccion:<name> (each prints what it found
//! as YADESIGN_SEL lines):
//! - escala: a rectangle with a thick outline scaled by its corner with ⇧⌥ (held);
//! - trazo / trazo2: a star with a thick mitred outline / a turned rectangle outlined outside,
//!   chosen (the box round the outline's outer edge);
//! - fuera: two Lienzos and an object left on the pasteboard below the second one (it belongs
//!   to the first): clicked, moved, scaled, turned and slanted by the pointer;
//! - candado: «Bloquear aspecto» closed by a click, then a width typed in An;
//! - distribuir: four objects spread by «Distribuir espacio horizontalmente»;
//! - texto: artistic text chosen (its box round its letters);
//! - guia: artistic text dragged onto a guide, its baseline snapped (held);
//! - guiatexto: a guide dragged onto artistic text's baseline (held);
//! - reglatexto: a guide dragged out of the top ruler onto artistic text's top (held).

use crate::app::{App, DocTab};
use crate::model::*;
use crate::selbox::*;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2};
use kurbo::{Affine, BezPath, Point, Rect, Vec2};
use std::cell::RefCell;

// ---------------------------------------------------------------------------------------------
// Documents

fn new_tab(title: &str, pages: usize, w: f64, h: f64) -> DocTab {
    let nd = crate::sample::NewDoc { title: title.into(), kind: DocKind::Vector, w, h, pages, facing: false, margins: 18.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
    DocTab::new(crate::sample::new_document(&nd), None)
}

fn shape(tab: &mut DocTab, name: &str, geom: Geom, fill: u32, stroke: StrokeStyle, xf: Affine) -> Node {
    let id = tab.doc.new_id();
    Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(fill)), stroke, xf: Xf::from(xf), frame: false }))
}

fn rect(w: f64, h: f64, r: f64) -> Geom {
    Geom::Rect { w, h, r, rc: None, ck: None }
}

fn star(w: f64) -> Geom {
    Geom::Polygon { w, h: w, sides: 5, star: true, inner: 0.42, round: 0.0, twist: 0.0 }
}

fn stroke(c: u32, w: f64, join: Join, align: StrokeAlign) -> StrokeStyle {
    StrokeStyle { join, align, miter: 10.0, ..StrokeStyle::solid(Rgba::hex(c), w) }
}

/// Artistic text `text` at `size` points with its frame's corner at (x, y).
fn art_text(doc: &mut Document, name: &str, text: &str, size: f64, x: f64, y: f64) -> Node {
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size, color: Rgba::hex(0x1D1D1F), ..CharFmt::default() };
    let p = Para::new(text, "[Párrafo básico]", cf, ParaFmt::default());
    let (mut n, _) = crate::sample::text_node(doc, name, x, y, 900.0, size * 1.5, vec![p], 1);
    if let Kind::Text(t) = &mut n.kind {
        t.kind = TextKind::Artistic;
    }
    n
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn near_rect(a: Rect, b: Rect, tol: f64) -> bool {
    near(a.x0, b.x0, tol) && near(a.y0, b.y0, tol) && near(a.x1, b.x1, tol) && near(a.y1, b.y1, tol)
}

fn show(r: Rect) -> String {
    format!("({:.2}, {:.2})–({:.2}, {:.2})", r.x0, r.y0, r.x1, r.y1)
}

/// What the stroker covers along `path` (its own units): the outline's outer edge as drawn.
fn drawn_box(path: &BezPath, st: &StrokeStyle) -> Option<Rect> {
    let closed = matches!(path.elements().last(), Some(kurbo::PathEl::ClosePath));
    crate::strokes::stroke_area(path, st, 8.0, closed).map(|a| kurbo::Shape::bounding_box(&a).union(kurbo::Shape::bounding_box(path)))
}

// ---------------------------------------------------------------------------------------------
// --selftest

/// The checks of `--selftest`.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // 1. The handles: ⇧⌥ keeps the proportion round the centre (by a corner and by a side), ⌥
    //    alone round the centre, ⇧ alone from the opposite corner.
    let b = Rect::new(10.0, 20.0, 110.0, 70.0);
    let both = scaled_box(b, 4, Point::new(130.0, 80.0), true, true);
    let side = scaled_box(b, 3, Point::new(135.0, 999.0), true, true);
    let alt = scaled_box(b, 4, Point::new(130.0, 60.0), false, true);
    let shift = scaled_box(b, 4, Point::new(130.0, 80.0), true, false);
    let ok = near_rect(both, Rect::new(-10.0, 10.0, 130.0, 80.0), 1e-9) && near_rect(side, Rect::new(-15.0, 7.5, 135.0, 82.5), 1e-9) && near_rect(alt, Rect::new(-10.0, 30.0, 130.0, 60.0), 1e-9) && near_rect(shift, Rect::new(10.0, 20.0, 130.0, 80.0), 1e-9);
    out.push((format!("selección: ⇧⌥ en una esquina {} y en un lado {} desde el centro, en proporción; ⌥ {} y ⇧ {}", show(both), show(side), show(alt), show(shift)), ok));

    // 2. The box out to the outline's outer edge: centred, outside and inside; open lines' ends;
    //    a mitred star and a bevelled diamond as the stroker draws them; a turned rectangle on the
    //    page; a framed rectangle's An and Al.
    let r = rect(100.0, 50.0, 0.0).to_bez();
    let centred = stroke_box(&r, &stroke(0, 10.0, Join::Miter, StrokeAlign::Center));
    let outside = stroke_box(&r, &stroke(0, 10.0, Join::Miter, StrokeAlign::Outside));
    let inside = stroke_box(&r, &stroke(0, 10.0, Join::Miter, StrokeAlign::Inside));
    let ok_rect = centred.is_some_and(|b| near_rect(b, Rect::new(-5.0, -5.0, 105.0, 55.0), 1e-9)) && outside.is_some_and(|b| near_rect(b, Rect::new(-10.0, -10.0, 110.0, 60.0), 1e-9)) && inside.is_some_and(|b| near_rect(b, Rect::new(0.0, 0.0, 100.0, 50.0), 1e-9));
    let mut line = BezPath::new();
    line.move_to((0.0, 0.0));
    line.line_to((100.0, 0.0));
    let cap = |c: Cap| stroke_box(&line, &StrokeStyle { cap: c, ..stroke(0, 10.0, Join::Miter, StrokeAlign::Center) });
    let ok_caps = cap(Cap::Butt).is_some_and(|b| near_rect(b, Rect::new(0.0, -5.0, 100.0, 5.0), 1e-9)) && cap(Cap::Round).is_some_and(|b| near_rect(b, Rect::new(-5.0, -5.0, 105.0, 5.0), 1e-9)) && cap(Cap::Square).is_some_and(|b| near_rect(b, Rect::new(-5.0, -5.0, 105.0, 5.0), 1e-9));
    let st_star = stroke(0, 14.0, Join::Miter, StrokeAlign::Center);
    let sp = star(140.0).to_bez();
    let (star_box, star_drawn) = (stroke_box(&sp, &st_star), drawn_box(&sp, &st_star));
    let ok_star = matches!((star_box, star_drawn), (Some(a), Some(b)) if near_rect(a, b, 0.05));
    let mut diamond = BezPath::new();
    diamond.move_to((50.0, 0.0));
    diamond.line_to((100.0, 60.0));
    diamond.line_to((50.0, 120.0));
    diamond.line_to((0.0, 60.0));
    diamond.close_path();
    let st_bevel = stroke(0, 16.0, Join::Bevel, StrokeAlign::Center);
    let (dia_box, dia_drawn) = (stroke_box(&diamond, &st_bevel), drawn_box(&diamond, &st_bevel));
    let ok_dia = matches!((dia_box, dia_drawn), (Some(a), Some(b)) if near_rect(a, b, 0.05));
    let mut tab = new_tab("Selección", 1, 400.0, 300.0);
    let turn = Affine::translate((200.0, 80.0)) * Affine::rotate(25f64.to_radians());
    let st_out = stroke(0xFF9F0A, 10.0, Join::Miter, StrokeAlign::Outside);
    let turned = shape(&mut tab, "Girado", rect(110.0, 60.0, 0.0), 0x0A84FF, st_out.clone(), turn);
    let turned_page = turned.box_page_bounds();
    let turned_drawn = drawn_box(&(turn * rect(110.0, 60.0, 0.0).to_bez()), &StrokeStyle { width: 10.0, ..st_out.clone() });
    let ok_turn = matches!((turned_page, turned_drawn), (Some(a), Some(b)) if near_rect(a, b, 0.05));
    let framed = shape(&mut tab, "Marco", rect(120.0, 60.0, 0.0), 0x30D158, stroke(0x1D1D1F, 12.0, Join::Miter, StrokeAlign::Center), Affine::translate((40.0, 40.0)));
    let fid = tab.insert(0, framed);
    tab.sel = vec![fid];
    let k = tab.doc.unit.pts(tab.doc.dpi);
    let fields = tab.sel_box().map(|(f, b)| ((f * Point::new(b.width(), 0.0) - f * Point::ZERO).hypot() / k, (f * Point::new(0.0, b.height()) - f * Point::ZERO).hypot() / k));
    let ok_fields = fields.is_some_and(|(w, h)| near(w * k, 132.0, 1e-6) && near(h * k, 72.0, 1e-6));
    out.push((
        format!(
            "selección: la caja llega al borde exterior del trazo (rectángulo centrado, fuera y dentro {ok_rect}; extremos plano, redondo y cuadrado {ok_caps}; estrella en inglete {} = trazada {}; rombo biselado {} = trazado {}; girado en la página {} = trazado {}; An y Al {:?} pt)",
            star_box.map(show).unwrap_or_default(),
            star_drawn.map(show).unwrap_or_default(),
            dia_box.map(show).unwrap_or_default(),
            dia_drawn.map(show).unwrap_or_default(),
            turned_page.map(show).unwrap_or_default(),
            turned_drawn.map(show).unwrap_or_default(),
            fields.map(|(w, h)| (w * k, h * k))
        ),
        ok_rect && ok_caps && ok_star && ok_dia && ok_turn && ok_fields,
    ));

    // 3. The pasteboard: an object of the first Lienzo left below the second one is found there
    //    (its Lienzo and its point), its box's handles too once chosen; inside a Lienzo, as before.
    let mut two = new_tab("Dos Lienzos", 2, 220.0, 160.0);
    let o = two.origins();
    let (p0, p1) = (o[0], o[1]);
    let at = Point::new(p1.x - p0.x + 60.0, p1.y - p0.y + 160.0 + 50.0);
    let off = shape(&mut two, "Fuera", rect(60.0, 40.0, 6.0), 0xFF9F0A, StrokeStyle::default(), Affine::translate(at.to_vec2()));
    let off_id = two.insert(0, off);
    let middle = Point::new(at.x + 30.0 + p0.x, at.y + 20.0 + p0.y);
    let found = pasteboard_page(&two, middle);
    let inside_page = pasteboard_page(&two, Point::new(p1.x + 20.0, p1.y + 20.0));
    two.sel = vec![off_id];
    let corner = Point::new(at.x + 60.0 + p0.x + 10.0, at.y + 40.0 + p0.y + 10.0);
    let by_handle = pasteboard_page(&two, corner);
    let ok = found.is_some_and(|(pg, q)| pg == 0 && near(q.x, at.x + 30.0, 1e-9) && near(q.y, at.y + 20.0, 1e-9)) && inside_page.is_none() && by_handle.is_some_and(|(pg, _)| pg == 0);
    out.push((format!("selección: un objeto fuera de los Lienzos se encuentra en su Lienzo {found:?}, también junto a sus tiradores {by_handle:?}; dentro de un Lienzo, como antes {inside_page:?}"), ok));

    // 4. «Bloquear aspecto»: a width typed sets the height in proportion, and a height the width;
    //    open, each goes on its own.
    let was = [0.0, 0.0, 100.0, 50.0];
    let w = keep_aspect(was, [0.0, 0.0, 60.0, 50.0], true);
    let h = keep_aspect(was, [0.0, 0.0, 100.0, 25.0], true);
    let free = keep_aspect(was, [0.0, 0.0, 60.0, 50.0], false);
    out.push((format!("selección: Bloquear aspecto: An 60 → Al {:.1}; Al 25 → An {:.1}; abierto, Al {:.1}", w[3], h[2], free[3]), w[3] == 30.0 && h[2] == 50.0 && free[3] == 50.0));

    // 5. Distribuir: the left and right edges, the space between, over the Lienzo too.
    let items = [(1u64, Rect::new(0.0, 0.0, 10.0, 20.0)), (2, Rect::new(30.0, 5.0, 60.0, 15.0)), (3, Rect::new(70.0, 0.0, 80.0, 30.0)), (4, Rect::new(100.0, 0.0, 140.0, 10.0))];
    let apply = |how: Spread, l: Option<Rect>| -> Vec<Rect> {
        let m = spread_moves(&items, how, l);
        items.iter().map(|(id, r)| *r + m.iter().find(|x| x.0 == *id).map(|x| x.1).unwrap_or(Vec2::ZERO)).collect()
    };
    let gaps = |v: &[Rect]| -> Vec<f64> { v.windows(2).map(|w| w[1].x0 - w[0].x1).collect() };
    let space = apply(Spread::SpaceH, None);
    let lefts = apply(Spread::Left, None);
    let rights = apply(Spread::Right, None);
    let over = apply(Spread::SpaceH, Some(Rect::new(0.0, 0.0, 200.0, 100.0)));
    let tops = spread_moves(&[(1, Rect::new(0.0, 0.0, 10.0, 10.0)), (2, Rect::new(0.0, 12.0, 10.0, 40.0)), (3, Rect::new(0.0, 60.0, 10.0, 70.0))], Spread::Top, None);
    let g = gaps(&space);
    let g2 = gaps(&over);
    let ok = g.iter().all(|x| near(*x, g[0], 1e-9))
        && near(space[0].x0, 0.0, 1e-9)
        && near(space[3].x1, 140.0, 1e-9)
        && lefts.windows(2).all(|w| near(w[1].x0 - w[0].x0, 100.0 / 3.0, 1e-9))
        && rights.windows(2).all(|w| near(w[1].x1 - w[0].x1, 130.0 / 3.0, 1e-9))
        && g2.iter().all(|x| near(*x, g2[0], 1e-9))
        && near(over[0].x0, 0.0, 1e-9)
        && near(over[3].x1, 200.0, 1e-9)
        && tops.iter().find(|m| m.0 == 2).is_some_and(|m| near(m.1.y, 18.0, 1e-9));
    out.push((format!("selección: Distribuir espacio {:?}, izquierdas, derechas, sobre el Lienzo {:?} y arriba", g.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>(), g2.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>()), ok));

    // 6. Artistic text: its box round the letters written, the tallest and the deepest (HOLA has
    //    none below its baseline; «Hgjp» reaches under it); chosen, that is its box.
    let mut tt = new_tab("Texto", 1, 600.0, 300.0);
    let hola = art_text(&mut tt.doc, "Hola", "HOLA", 100.0, 20.0, 20.0);
    let deep = art_text(&mut tt.doc, "Bajo", "Hgjp", 100.0, 20.0, 160.0);
    let (hid, did) = (tt.insert(0, hola), tt.insert(0, deep));
    tt.relayout(fonts);
    let ink = |id: u64| -> Option<(Rect, Rect, f64)> {
        let n = tt.doc.get(id)?;
        let Kind::Text(t) = &n.kind else { return None };
        let base = tt.layouts.get(&t.story).and_then(|l| l.frame(id)).and_then(|fl| fl.lines.first()).map(|l| l.baseline)?;
        Some((n.own_box()?.1, Rect::new(0.0, 0.0, t.w, t.h), base))
    };
    let (ho, de) = (ink(hid), ink(did));
    tt.sel = vec![did];
    let chosen = tt.sel_box().map(|(_, b)| b);
    // (Round letters reach a little under the baseline: O's overshoot.)
    let ok = ho.is_some_and(|(b, fr, base)| b.y0 > fr.y0 + 1.0 && near(b.y1, base, 3.0) && b.x0 >= fr.x0 && b.height() < fr.height())
        && de.is_some_and(|(b, fr, base)| b.y0 > fr.y0 + 1.0 && b.y1 > base + 10.0 && b.y1 <= fr.y1 + 1.0)
        && chosen.zip(de).is_some_and(|(c, (b, _, _))| near_rect(c, b, 1e-9));
    out.push((format!("selección: el texto artístico se elige por sus letras (HOLA {:?}, Hgjp {:?}: caja, marco, línea base)", ho.map(|(b, f, l)| (show(b), show(f), l.round())), de.map(|(b, f, l)| (show(b), show(f), l.round()))), ok));

    // 7. Guides: artistic text moved near a guide snaps its baseline onto it («Línea base ·
    //    Guía»), its box's top edge onto another («Borde · Guía»); a guide dragged near the text
    //    lands on its baseline or on its box's edge.
    let base = de.map(|x| x.2 + 160.0).unwrap_or(0.0);
    let top = tt.doc.get(did).and_then(|n| n.page_bounds()).map(|b| b.y0).unwrap_or(0.0);
    tt.doc.pages[0].guides.push(Guide::new(false, base + 2.0));
    let orig: Vec<(u64, Node)> = tt.doc.get(did).cloned().map(|n| vec![(did, n)]).unwrap_or_default();
    let bounds = orig.first().and_then(|(_, n)| n.page_bounds()).unwrap_or(Rect::ZERO);
    // (Only the guides snap here.)
    let o = crate::snapping::SnapOpts { page: false, margins: false, guides: true, ..crate::snapping::SnapOpts::default() };
    let t = crate::tools::snap_targets(&tt, 0, &[did, hid], &o, false);
    let snapped = t.moved_hit(bounds, Vec2::ZERO, 4.0);
    let (d, h) = text_onto_guides(&tt, 0, &orig, bounds, Vec2::ZERO, snapped, 4.0);
    let on_base = near(d.y, 2.0, 1e-9) && h.label().as_deref() == Some("Línea base · Guía");
    tt.doc.pages[0].guides.clear();
    tt.doc.pages[0].guides.push(Guide::new(false, top - 2.5));
    let t = crate::tools::snap_targets(&tt, 0, &[did, hid], &o, false);
    let snapped = t.moved_hit(bounds, Vec2::ZERO, 4.0);
    let (d2, h2) = text_onto_guides(&tt, 0, &orig, bounds, Vec2::ZERO, snapped, 4.0);
    let on_edge = near(d2.y, -2.5, 1e-9) && h2.label().as_deref() == Some("Borde · Guía");
    let (g1, k1) = guide_onto_text(&tt, 0, false, base + 3.0, base + 3.0, 4.0);
    let (g2, k2) = guide_onto_text(&tt, 0, false, top - 1.0, top - 1.0, 4.0);
    let guide_ok = near(g1, base, 1e-9) && k1.as_ref().and_then(|h| h.label()).as_deref() == Some("Línea base") && near(g2, top, 1e-9) && k2.as_ref().and_then(|h| h.label()).as_deref() == Some("Borde");
    out.push((format!("selección: texto artístico a una guía: línea base {:.1} «{}», borde {:.1} «{}»; guía al texto: {:.1} «{}», {:.1} «{}»", d.y, h.label().unwrap_or_default(), d2.y, h2.label().unwrap_or_default(), g1 - base, k1.and_then(|h| h.label()).unwrap_or_default(), g2 - top, k2.and_then(|h| h.label()).unwrap_or_default()), on_base && on_edge && guide_ok));
    out
}

// ---------------------------------------------------------------------------------------------
// The window's scenarios

#[derive(Default)]
struct Plan {
    /// A drag's start and end on screen.
    a: Pos2,
    b: Pos2,
    /// The objects made, in order.
    ids: Vec<u64>,
    /// A box before the change.
    before: Option<Rect>,
}

thread_local! {
    static PLAN: RefCell<Plan> = RefCell::new(Plan::default());
}

fn button(p: Pos2, down: bool, m: Modifiers) -> Event {
    Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: m }
}

/// The events of a drag from `a` to `b` begun at frame `f0` (moved over 12 frames; let go after
/// unless `hold`), with `m` held.
fn drag_events(f: u64, f0: u64, a: Pos2, b: Pos2, hold: bool, m: Modifiers) -> Vec<Event> {
    let n = 12u64;
    if f == f0 {
        vec![Event::ModifiersChanged(m), Event::PointerMoved(a)]
    } else if f == f0 + 1 {
        vec![button(a, true, m)]
    } else if f > f0 + 1 && f <= f0 + 1 + n {
        vec![Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / n as f32))]
    } else if f == f0 + 2 + n && !hold {
        vec![button(b, false, m), Event::ModifiersChanged(Modifiers::NONE)]
    } else {
        vec![]
    }
}

fn click_events(f: u64, f0: u64, p: Pos2) -> Vec<Event> {
    match f {
        _ if f == f0 => vec![Event::PointerMoved(p)],
        _ if f == f0 + 1 => vec![button(p, true, Modifiers::NONE)],
        _ if f == f0 + 2 => vec![button(p, false, Modifiers::NONE)],
        _ => vec![],
    }
}

impl App {
    /// The selection's handles on screen (nw, n, ne, e, se, s, sw, w).
    fn sel_handles(&self) -> Option<[Pos2; 8]> {
        let tab = self.tab()?;
        let (f, b) = tab.sel_box()?;
        let sp = tab.sel_page()?;
        let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, self.canvas_rect, sp) * f, b);
        Some(crate::tools::quad_handles(&corners))
    }

    /// The page box of object `id` and its page.
    fn sel_page_box(&self, id: u64) -> Option<(usize, Rect)> {
        let tab = self.tab()?;
        Some((tab.page_of(id)?, tab.doc.get(id)?.box_page_bounds()?))
    }

    fn to_screen(&self, page: usize, p: Point) -> Pos2 {
        self.tab().map(|t| crate::canvas::page_to_screen(t, self.canvas_rect, page, p)).unwrap_or_default()
    }

    /// YADESIGN_TEST=seleccion:<name> (see the top of this file).
    pub(crate) fn sel_test(&mut self, ctx: &egui::Context) {
        let test = std::env::var("YADESIGN_TEST").unwrap_or_default();
        let Some(name) = test.strip_prefix("seleccion:") else { return };
        let f = self.frame_no;
        if f == 20 {
            self.sel_test_doc(name);
        }
        if f == 30 {
            // Every Lienzo and what's on the pasteboard in view.
            let ai = self.active;
            let rect = self.canvas_rect;
            let t = &mut self.docs[ai];
            let o = t.origins();
            let mut r = t.pages().iter().enumerate().map(|(i, p)| Rect::new(o[i].x, o[i].y, o[i].x + p.w, o[i].y + p.h)).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            for (i, p) in t.pages().iter().enumerate() {
                for l in &p.layers {
                    for c in &l.children {
                        if let Some(b) = c.page_bounds() {
                            r = r.union(b + o[i].to_vec2());
                        }
                    }
                }
            }
            crate::canvas::fit_rect(t, rect, r.inflate(30.0, 30.0));
            t.need_fit = false;
        }
        let mut ev: Vec<Event> = vec![];
        let ids = PLAN.with(|p| p.borrow().ids.clone());
        let id = ids.first().copied().unwrap_or(0);
        let plan = |a: Pos2, b: Pos2| PLAN.with(|p| (p.borrow_mut().a, p.borrow_mut().b) = (a, b));
        let planned = || PLAN.with(|p| (p.borrow().a, p.borrow().b));
        let remember = |r: Option<Rect>| PLAN.with(|p| p.borrow_mut().before = r);
        let before = || PLAN.with(|p| p.borrow().before);
        match name {
            "escala" => {
                if f == 50 {
                    remember(self.sel_page_box(id).map(|x| x.1));
                    if let Some(h) = self.sel_handles() {
                        plan(h[4], h[4] + egui::vec2(90.0, 20.0));
                    }
                }
                if (50..=70).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 50, a, b, true, Modifiers::SHIFT | Modifiers::ALT));
                }
                if f == 200 {
                    if let (Some(b0), Some((_, b1))) = (before(), self.sel_page_box(id)) {
                        println!("YADESIGN_SEL: escala ⇧⌥ antes {} después {}; centro {:.3} → {:.3}; proporción {:.4} → {:.4}; aviso «{}»", show(b0), show(b1), b0.center().x, b1.center().x, b0.width() / b0.height(), b1.width() / b1.height(), self.hint);
                        println!("YADESIGN_SEL: escala_ok={}", (b0.center() - b1.center()).hypot() < 0.01 && near(b0.width() / b0.height(), b1.width() / b1.height(), 1e-3) && b1.width() > b0.width() + 10.0);
                    }
                }
            }
            "trazo" | "trazo2" if f == 200 => {
                let fields = self.box_fields();
                let tab = self.tab();
                let k = tab.map(|t| t.doc.unit.pts(t.doc.dpi)).unwrap_or(1.0);
                let want = tab.and_then(|t| t.doc.get(id)).and_then(|n| match &n.kind {
                    Kind::Shape(s) => drawn_box(&s.geom.to_bez(), &s.stroke),
                    _ => None,
                });
                if let (Some(v), Some(w)) = (fields, want) {
                    println!("YADESIGN_SEL: {name} An {:.2} Al {:.2} pt; trazado de verdad {:.2} × {:.2} pt", v[2] * k, v[3] * k, w.width(), w.height());
                    println!("YADESIGN_SEL: {name}_ok={}", near(v[2] * k, w.width(), 0.05) && near(v[3] * k, w.height(), 0.05));
                }
            }
            "fuera" => {
                let pb = self.sel_page_box(id);
                let centre = pb.map(|(pg, b)| self.to_screen(pg, b.center())).unwrap_or_default();
                if f == 40 {
                    plan(centre, centre);
                }
                if (40..=42).contains(&f) {
                    ev.extend(click_events(f, 40, planned().0));
                }
                if f == 50 {
                    let chosen = self.tab().is_some_and(|t| t.sel == vec![id]);
                    println!("YADESIGN_SEL: fuera: elegido con un clic {chosen}");
                    remember(pb.map(|x| x.1));
                    // (Off its middle: the centre point is there.)
                    let a = centre + egui::vec2(16.0, 10.0);
                    plan(a, a + egui::vec2(50.0, 10.0));
                }
                if (50..=66).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 50, a, b, false, Modifiers::NONE));
                }
                if f == 75 {
                    let moved = before().zip(pb).map(|(a, (_, b))| b.center() - a.center());
                    println!("YADESIGN_SEL: fuera: movido {moved:?} (Lienzo {:?})", pb.map(|x| x.0));
                    remember(pb.map(|x| x.1));
                    if let Some(h) = self.sel_handles() {
                        plan(h[4], h[4] + egui::vec2(30.0, 24.0));
                    }
                }
                if (75..=91).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 75, a, b, false, Modifiers::NONE));
                }
                if f == 100 {
                    let grown = before().zip(pb).map(|(a, (_, b))| (b.width() - a.width(), b.height() - a.height()));
                    println!("YADESIGN_SEL: fuera: escalado {grown:?}");
                    if let Some(h) = self.sel_handles() {
                        let c = (h[0] + h[4].to_vec2()) / 2.0;
                        let a = h[2] + (h[2] - c).normalized() * 14.0;
                        plan(a, a + egui::vec2(10.0, 46.0));
                    }
                }
                if (100..=116).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 100, a, b, false, Modifiers::NONE));
                }
                if f == 125 {
                    let turned = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.xf()).map(|a| a.as_coeffs()[1].atan2(a.as_coeffs()[0]).to_degrees());
                    println!("YADESIGN_SEL: fuera: girado {turned:?}°");
                    if let Some(h) = self.sel_handles() {
                        let c = (h[0] + h[4].to_vec2()) / 2.0;
                        let a = h[5] + (h[5] - c).normalized() * 14.0;
                        plan(a, a + egui::vec2(36.0, 0.0));
                    }
                }
                if (125..=141).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 125, a, b, false, Modifiers::NONE));
                }
                if f == 150 {
                    let tab = self.tab();
                    let xf = tab.and_then(|t| t.doc.get(id)).and_then(|n| n.xf());
                    // The slant: the angle between its sides is no longer square.
                    let square = xf.map(|a| {
                        let c = a.as_coeffs();
                        (c[0] * c[2] + c[1] * c[3]) / ((c[0].hypot(c[1])) * (c[2].hypot(c[3])))
                    });
                    let outside = pb.zip(tab).is_some_and(|((pg, b), t)| t.pages().get(pg).is_some_and(|p| !p.rect().overlaps(b)));
                    let undo = tab.map(|t| t.undo.iter().rev().take(4).map(|(l, _)| l.clone()).collect::<Vec<_>>());
                    println!("YADESIGN_SEL: fuera: inclinado (coseno entre lados {square:?}); sigue fuera de los Lienzos {outside}; pasos {undo:?}");
                }
            }
            "candado" => {
                let at = crate::selbox::LOCK_AT.with(|l| *l.borrow());
                if let Some((lock, w)) = at {
                    if f == 50 {
                        remember(self.box_fields().map(|v| Rect::new(0.0, 0.0, v[2], v[3])));
                    }
                    ev.extend(click_events(f, 50, lock.center()));
                    ev.extend(click_events(f, 70, w.center()));
                    if f == 76 {
                        ev.push(Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
                        ev.push(Event::Key { key: egui::Key::A, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::COMMAND });
                    }
                    if f == 78 {
                        ev.push(Event::Text("60".into()));
                    }
                    if f == 80 {
                        ev.push(Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                        ev.push(Event::Key { key: egui::Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
                    }
                    if f == 120 {
                        let locked = App::aspect_locked(ctx);
                        if let (Some(b0), Some(v)) = (before(), self.box_fields()) {
                            println!("YADESIGN_SEL: candado cerrado {locked}: An×Al {:.2}×{:.2} → {:.2}×{:.2}; proporción {:.4} → {:.4}; paso «{}»", b0.width(), b0.height(), v[2], v[3], b0.width() / b0.height(), v[2] / v[3], self.tab().and_then(|t| t.undo.last()).map(|x| x.0.as_str()).unwrap_or(""));
                            println!("YADESIGN_SEL: candado_ok={}", locked && near(v[2], 60.0, 0.01) && near(v[2] / v[3], b0.width() / b0.height(), 1e-3));
                        }
                    }
                }
            }
            "distribuir" => {
                if f == 45 {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), "Alinear y distribuir".to_string()));
                }
                let at = crate::selbox::SPREAD_AT.with(|s| s.borrow().iter().find(|x| x.0 == Spread::SpaceH).map(|x| x.1));
                if let Some(r) = at {
                    ev.extend(click_events(f, 80, r.center()));
                }
                if f == 120 {
                    let tab = self.tab();
                    let mut boxes: Vec<Rect> = ids.iter().filter_map(|i| tab.and_then(|t| t.doc.get(*i)).and_then(|n| n.page_bounds())).collect();
                    boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                    let gaps: Vec<f64> = boxes.windows(2).map(|w| ((w[1].x0 - w[0].x1) * 100.0).round() / 100.0).collect();
                    println!("YADESIGN_SEL: distribuir espacio: huecos {gaps:?}; paso «{}»", tab.and_then(|t| t.undo.last()).map(|x| x.0.as_str()).unwrap_or(""));
                    println!("YADESIGN_SEL: distribuir_ok={}", gaps.len() == 3 && gaps.iter().all(|g| near(*g, gaps[0], 0.02)));
                }
            }
            "texto" if f == 200 => {
                let tab = self.tab();
                let n = tab.and_then(|t| t.doc.get(id));
                let frame = n.and_then(|n| match &n.kind {
                    Kind::Text(t) => Some(Rect::new(0.0, 0.0, t.w, t.h)),
                    _ => None,
                });
                let b = tab.and_then(|t| t.sel_box()).map(|x| x.1);
                println!("YADESIGN_SEL: texto: caja {} marco {}", b.map(show).unwrap_or_default(), frame.map(show).unwrap_or_default());
            }
            "guia" => {
                if f == 50 {
                    let tab = self.tab();
                    let base = tab.and_then(|t| t.doc.get(id)).and_then(|n| tab.map(|t| baselines(t, n))).and_then(|v| v.first().copied());
                    let guide = tab.and_then(|t| t.doc.pages.first()).and_then(|p| p.guides.first()).map(|g| g.pos);
                    let pb = self.sel_page_box(id);
                    if let (Some(base), Some(g), Some((pg, b)), Some(t)) = (base, guide, pb, tab) {
                        let a = self.to_screen(pg, b.center());
                        // 3 points of the screen short of the guide.
                        let dy = (g - base) * t.zoom - 3.0;
                        plan(a, a + egui::vec2(24.0, dy as f32));
                        remember(Some(Rect::new(0.0, base, 0.0, g)));
                    }
                }
                if (50..=66).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 50, a, b, true, Modifiers::NONE));
                }
                if f == 200 {
                    let tab = self.tab();
                    let base = tab.and_then(|t| t.doc.get(id)).and_then(|n| tab.map(|t| baselines(t, n))).and_then(|v| v.first().copied());
                    let label = crate::snapping::SHOWN.lock().ok().and_then(|s| s.as_ref().map(|x| x.0.clone()));
                    let g = before().map(|r| r.y1);
                    println!("YADESIGN_SEL: guia: línea base {base:?} guía {g:?}; se ve «{}»", label.clone().unwrap_or_default());
                    println!("YADESIGN_SEL: guia_ok={}", base.zip(g).is_some_and(|(b, g)| near(b, g, 1e-6)) && label.as_deref() == Some("Línea base · Guía"));
                }
            }
            "guiatexto" | "reglatexto" => {
                if f == 50 {
                    let tab = self.tab();
                    let n = tab.and_then(|t| t.doc.get(id));
                    let base = n.and_then(|n| tab.map(|t| baselines(t, n))).and_then(|v| v.first().copied());
                    let top = n.and_then(|n| n.page_bounds()).map(|b| b.y0);
                    let guide = tab.and_then(|t| t.doc.pages.first()).and_then(|p| p.guides.first()).map(|g| g.pos);
                    if let (Some(base), Some(top)) = (base, top) {
                        let to = if name == "guiatexto" { base } else { top };
                        // 3 points of the screen short of it.
                        let target = self.to_screen(0, Point::new(360.0, to)) + egui::vec2(0.0, if name == "guiatexto" { 3.0 } else { -3.0 });
                        let start = if name == "guiatexto" { guide.map(|g| self.to_screen(0, Point::new(360.0, g))).unwrap_or_default() } else { Pos2::new(target.x, self.canvas_rect.top() - 8.0) };
                        plan(start, target);
                        remember(Some(Rect::new(0.0, to, 0.0, to)));
                    }
                }
                if (50..=66).contains(&f) {
                    let (a, b) = planned();
                    ev.extend(drag_events(f, 50, a, b, true, Modifiers::NONE));
                }
                if f == 200 {
                    let label = crate::snapping::SHOWN.lock().ok().and_then(|s| s.as_ref().map(|x| x.0.clone()));
                    let want = before().map(|r| r.y0);
                    let now = if name == "guiatexto" { self.tab().and_then(|t| t.doc.pages.first()).and_then(|p| p.guides.first()).map(|g| g.pos) } else { self.guide_drag.map(|g| g.1) };
                    println!("YADESIGN_SEL: {name}: guía en {now:?}, texto en {want:?}; se ve «{}»", label.clone().unwrap_or_default());
                    let named = if name == "guiatexto" { "Línea base" } else { "Borde" };
                    println!("YADESIGN_SEL: {name}_ok={}", now.zip(want).is_some_and(|(a, b)| near(a, b, 1e-6)) && label.as_deref() == Some(named));
                }
            }
            _ => {}
        }
        self.pending_events.extend(ev);
    }

    /// The scenario's document, its objects chosen as the picture needs.
    fn sel_test_doc(&mut self, name: &str) {
        let mut ids = vec![];
        let mut tab = match name {
            "fuera" => new_tab("Fuera de los Lienzos", 2, 220.0, 160.0),
            _ => new_tab("Selección", 1, 420.0, 260.0),
        };
        let dark = 0x1D1D1F;
        match name {
            "escala" | "candado" => {
                let n = shape(&mut tab, "Marco", rect(120.0, 70.0, 0.0), 0x0A84FF, stroke(dark, 10.0, Join::Miter, StrokeAlign::Center), Affine::translate((150.0, 95.0)));
                ids.push(tab.insert(0, n));
            }
            "trazo" | "trazo2" => {
                let s = shape(&mut tab, "Estrella", star(150.0), 0xFFD60A, stroke(dark, 16.0, Join::Miter, StrokeAlign::Center), Affine::translate((40.0, 50.0)));
                let r = shape(&mut tab, "Girado", rect(110.0, 60.0, 0.0), 0x0A84FF, stroke(0xFF9F0A, 10.0, Join::Miter, StrokeAlign::Outside), Affine::translate((260.0, 70.0)) * Affine::rotate(25f64.to_radians()));
                let (si, ri) = (tab.insert(0, s), tab.insert(0, r));
                ids = if name == "trazo" { vec![si, ri] } else { vec![ri, si] };
            }
            "fuera" => {
                let o = tab.origins();
                let a = shape(&mut tab, "Azul", rect(80.0, 60.0, 0.0), 0x0A84FF, StrokeStyle::default(), Affine::translate((60.0, 50.0)));
                let g = shape(&mut tab, "Verde", Geom::Ellipse { w: 70.0, h: 70.0 }, 0x30D158, StrokeStyle::default(), Affine::translate((70.0, 45.0)));
                // The first Lienzo's object, left below the second one.
                let at = Point::new(o[1].x - o[0].x + 70.0, o[1].y - o[0].y + 160.0 + 40.0);
                // (No outline: near a chosen line's edge a press adds a width point.)
                let off = shape(&mut tab, "Fuera", rect(70.0, 46.0, 8.0), 0xFF9F0A, StrokeStyle::default(), Affine::translate(at.to_vec2()));
                let oid = tab.insert(0, off);
                tab.insert(0, a);
                tab.insert(1, g);
                ids.push(oid);
            }
            "distribuir" => {
                for (x, w, h, c) in [(30.0, 30.0, 60.0, 0xFF375Fu32), (80.0, 70.0, 40.0, 0xFF9F0A), (215.0, 20.0, 80.0, 0x30D158), (300.0, 60.0, 50.0, 0x0A84FF)] {
                    let n = shape(&mut tab, "Pieza", rect(w, h, 4.0), c, StrokeStyle::default(), Affine::translate((x, 90.0)));
                    ids.push(tab.insert(0, n));
                }
            }
            "texto" | "guia" | "guiatexto" | "reglatexto" => {
                let y = if name == "texto" { 50.0 } else { 70.0 };
                let n = art_text(&mut tab.doc, "Texto", if name == "texto" { "Hgjpqy Á" } else { "Línea base" }, if name == "texto" { 96.0 } else { 64.0 }, 30.0, y);
                ids.push(tab.insert(0, n));
                match name {
                    "guia" => tab.doc.pages[0].guides.push(Guide::new(false, 200.0)),
                    "guiatexto" => tab.doc.pages[0].guides.push(Guide::new(false, 30.0)),
                    _ => {}
                }
            }
            _ => {}
        }
        tab.sel = match name {
            "escala" | "candado" | "trazo" | "trazo2" | "texto" => ids.first().copied().into_iter().collect(),
            "distribuir" => ids.clone(),
            _ => vec![],
        };
        PLAN.with(|p| *p.borrow_mut() = Plan { ids, ..Plan::default() });
        self.set_persona(crate::app::Persona::Vector);
        self.docs.push(tab);
        self.active = self.docs.len() - 1;
        self.set_tool(crate::tools::Tool::Move);
    }
}
