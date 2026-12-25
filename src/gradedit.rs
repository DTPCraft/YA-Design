//! The interactive fill on the canvas: with the Gradient
//! tool, the chosen object's gradient shows its line, its two ends and its colour stops. The ends
//! and the stops are dragged; a double click on the line adds a stop; a colour dropped on a stop
//! changes it and on the line adds one. It edits the fill chosen in Appearance (the object's own
//! fill or one added over it), so every fill is edited on the canvas as in the palette.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::palettes::LookPick;
use eframe::egui::{self, Color32, Pos2, Stroke};
use kurbo::{Affine, Point, Rect};

/// The fill the interactive fill edits: an object, which of its fills (None: its own), the paint,
/// the box the paint spreads over and where that box is on the page.
#[derive(Clone, Debug)]
pub struct EditedFill {
    pub id: u64,
    pub extra: Option<usize>,
    pub paint: Paint,
    pub bbox: Rect,
    pub xf: Affine,
}

/// A handle of the gradient on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradPart {
    Start,
    End,
    /// A stop between the ends (its index in the gradient).
    Stop(usize),
    /// The whole line, grabbed at `at` (box units) with its ends where they were.
    Line { at: [f64; 2], s0: [f64; 2], e0: [f64; 2] },
    /// The midpoint between colour `i` and the next: how far each one's ink reaches.
    Mid(usize),
}

impl EditedFill {
    /// A point of the box (0..1 across it) on the page.
    pub fn to_page(&self, q: [f64; 2]) -> Point {
        self.xf * Point::new(self.bbox.x0 + q[0] * self.bbox.width(), self.bbox.y0 + q[1] * self.bbox.height())
    }

    /// A page point in the box's units.
    pub fn from_page(&self, p: Point) -> [f64; 2] {
        let l = self.xf.inverse() * p;
        [(l.x - self.bbox.x0) / self.bbox.width().max(1e-6), (l.y - self.bbox.y0) / self.bbox.height().max(1e-6)]
    }

    /// The gradient's ends on the page and its stops (position, colour, point on the line).
    pub fn handles(&self) -> Option<(Point, Point, Vec<(f64, Rgba, Point)>)> {
        let g = self.paint.gradient()?;
        let (s, e) = (self.to_page(g.start), self.to_page(g.end));
        let stops = g.stops.iter().map(|(t, c)| (*t as f64, *c, s.lerp(e, *t as f64))).collect();
        Some((s, e, stops))
    }
}

/// The fill of the first selected object that the interactive fill edits.
pub fn edited_fill(tab: &DocTab, pick: Option<(u64, LookPick)>) -> Option<EditedFill> {
    let n = tab.first_selected()?;
    // The box a text's letters fill (bent as they're drawn).
    let letters_box = |t: &TextData| -> Rect {
        let rect = Rect::new(0.0, 0.0, t.w, t.h);
        tab.layouts
            .get(&t.story)
            .and_then(|l| l.frame(n.id))
            .map(|fl| crate::textfx::letters(fl, n, rect))
            .filter(|b| !b.elements().is_empty())
            .map(|b| kurbo::Shape::bounding_box(&b))
            .unwrap_or(rect)
    };
    // «Relleno texto 1»: its own paint over the letters (a gradient…), edited on the Lienzo too;
    // their colour alone has nothing to edit there.
    if matches!(pick, Some((id, LookPick::TextInk)) if id == n.id) {
        let Kind::Text(t) = &n.kind else { return None };
        let p = t.opts.letters_paint.clone()?;
        return Some(EditedFill { id: n.id, extra: Some(LETTERS), paint: p, bbox: letters_box(t), xf: t.xf.a() });
    }
    // One of a text frame's other backgrounds («Fondo marco 2»…): over the frame.
    if let (Some((id, LookPick::Back(k))), Kind::Text(t)) = (pick, &n.kind) {
        if id == n.id {
            if let Some(p) = t.opts.backs.get(k) {
                return Some(EditedFill { id: n.id, extra: Some(BACKS + k), paint: p.clone(), bbox: Rect::new(0.0, 0.0, t.w, t.h), xf: t.xf.a() });
            }
        }
    }
    let extra = match pick {
        Some((id, LookPick::Extra(k))) if id == n.id && n.appearance.get(k).is_some_and(|a| a.is_fill()) => Some(k),
        _ => None,
    };
    let extra_paint = extra.and_then(|k| match &n.appearance[k] {
        Appearance::Fill(p) => Some(p.clone()),
        _ => None,
    });
    match &n.kind {
        Kind::Shape(s) => {
            if matches!(s.geom, Geom::Table(_)) {
                return None;
            }
            let lb = s.local_bounds();
            let bbox = if n.vfx.warps() { n.vfx.warped_box(lb) } else { lb };
            Some(EditedFill { id: n.id, extra, paint: extra_paint.unwrap_or_else(|| s.fill.clone()), bbox, xf: s.xf.a() })
        }
        Kind::Text(t) => {
            let rect = Rect::new(0.0, 0.0, t.w, t.h);
            // A fill added to a text goes on its letters: their box (bent as they're drawn).
            let bbox = match extra {
                Some(_) => letters_box(t),
                None => rect,
            };
            Some(EditedFill { id: n.id, extra, paint: extra_paint.unwrap_or_else(|| t.fill.clone()), bbox, xf: t.xf.a() })
        }
        _ => None,
    }
}

/// Where a text frame's other backgrounds start among the fills `EditedFill::extra` names (those
/// below are the fills added over the object).
pub const BACKS: usize = 1 << 24;

/// The `EditedFill::extra` of a text's «Relleno texto 1» when it's a paint of its own.
pub const LETTERS: usize = BACKS - 1;

/// Gives an object's fill (its own, one added, a text's letters' own paint, or a text frame's
/// other background) a new paint.
pub fn set_paint(doc: &mut Document, id: u64, extra: Option<usize>, p: Paint) {
    let Some(n) = doc.get_mut(id) else { return };
    match extra {
        Some(LETTERS) => {
            if let Kind::Text(t) = &mut n.kind {
                t.opts.letters_paint = Some(p);
            }
        }
        Some(k) if k >= BACKS => {
            if let Some(b) = match &mut n.kind {
                Kind::Text(t) => t.opts.backs.get_mut(k - BACKS),
                _ => None,
            } {
                *b = p;
            }
        }
        Some(k) => {
            if let Some(a) = n.appearance.get_mut(k) {
                *a = Appearance::Fill(p);
            }
        }
        None => match &mut n.kind {
            Kind::Shape(s) => s.fill = p,
            Kind::Text(t) => t.fill = p,
            _ => {}
        },
    }
}

/// Where a point falls on the gradient's line: its position (0..1) and how far it is from it, in
/// screen points.
pub fn on_line(s: Pos2, e: Pos2, p: Pos2) -> (f64, f32) {
    let d = e - s;
    let len2 = d.length_sq().max(1e-6);
    let t = ((p - s).dot(d) / len2).clamp(0.0, 1.0);
    let q = s + d * t;
    (t as f64, q.distance(p))
}

impl App {
    /// The gradient the Gradient tool shows on the canvas (in screen points): its ends, stops and
    /// the page it's on.
    pub(crate) fn grad_screen(&self) -> Option<(EditedFill, Pos2, Pos2, Vec<(f64, Rgba, Pos2)>)> {
        let tab = self.docs.get(self.active)?;
        let ef = edited_fill(tab, self.look_sel)?;
        let (s, e, stops) = ef.handles()?;
        let page = tab.sel_page()?;
        let sc = |p: Point| crate::canvas::page_to_screen(tab, self.canvas_rect, page, p);
        let stops = stops.into_iter().map(|(t, c, p)| (t, c, sc(p))).collect();
        Some((ef.clone(), sc(s), sc(e), stops))
    }

    /// The gradient handle under the pointer (stops between the ends first, then the ends).
    pub(crate) fn grad_hit(&self, pos: Pos2) -> Option<GradPart> {
        let (_, s, e, stops) = self.grad_screen()?;
        let last = stops.len().saturating_sub(1);
        for (i, (_, _, p)) in stops.iter().enumerate() {
            if i != 0 && i != last && p.distance(pos) <= 7.0 {
                return Some(GradPart::Stop(i));
            }
        }
        if s.distance(pos) <= 8.0 {
            return Some(GradPart::Start);
        }
        if e.distance(pos) <= 8.0 {
            return Some(GradPart::End);
        }
        // The diamonds between colours: their midpoints.
        for (i, p) in self.grad_mid_points().into_iter().enumerate() {
            if p.distance(pos) <= 6.5 {
                return Some(GradPart::Mid(i));
            }
        }
        None
    }

    /// Where the midpoint between each colour and the next is, on the screen.
    fn grad_mid_points(&self) -> Vec<Pos2> {
        let Some((ef, s, e, stops)) = self.grad_screen() else { return vec![] };
        let Some(g) = ef.paint.gradient() else { return vec![] };
        stops
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let t = w[0].0 + (w[1].0 - w[0].0) * g.mid(i) as f64;
                s + (e - s) * t as f32
            })
            .collect()
    }

    /// A stop of the gradient under `pos` (the ends count as its first and last stops), or the
    /// place on its line: what a colour dropped there changes.
    pub(crate) fn grad_drop_at(&self, pos: Pos2) -> Option<(u64, Option<usize>, Result<usize, f64>)> {
        let (ef, s, e, stops) = self.grad_screen()?;
        let last = stops.len().saturating_sub(1);
        let hit = match self.grad_hit(pos)? {
            GradPart::Start => Ok(0),
            GradPart::End => Ok(last),
            GradPart::Stop(i) => Ok(i),
            GradPart::Line { .. } | GradPart::Mid(_) => return None,
        };
        let _ = (s, e);
        Some((ef.id, ef.extra, hit))
    }

    /// The gradient's line under `pos` (for adding a stop): the position on it.
    pub(crate) fn grad_line_at(&self, pos: Pos2) -> Option<(u64, Option<usize>, f64)> {
        let (ef, s, e, _) = self.grad_screen()?;
        let (t, d) = on_line(s, e, pos);
        (d <= 6.0 && t > 0.0 && t < 1.0).then_some((ef.id, ef.extra, t))
    }

    /// Where the «+» that adds a colour shows: beside the gradient's line, at the point nearest
    /// the pointer, on the pointer's side (as the width points' «+»): the position on the line and
    /// the «+» on the screen.
    pub(crate) fn grad_add_ghost(&self, pos: Pos2) -> Option<(f64, Pos2)> {
        if !matches!(self.drag, crate::tools::Drag::None) {
            return None;
        }
        let (_, s, e, stops) = self.grad_screen()?;
        let (t, d) = on_line(s, e, pos);
        if !(0.03..=0.97).contains(&t) || !(5.0..=30.0).contains(&d) || self.grad_hit(pos).is_some() {
            return None;
        }
        let at = s + (e - s) * t as f32;
        // Not over a colour already there.
        if stops.iter().any(|(_, _, p)| p.distance(at) < 12.0) {
            return None;
        }
        let dir = (e - s).normalized();
        let nrm = egui::vec2(-dir.y, dir.x);
        let side = if (pos - at).dot(nrm) >= 0.0 { 1.0 } else { -1.0 };
        Some((t, at + nrm * side * 16.0))
    }

    /// Starts dragging a gradient handle (the press of the Gradient tool on one). A press on the
    /// «+» beside the line adds a colour there and chooses it.
    pub(crate) fn press_grad_handle(&mut self, pos: Pos2) -> bool {
        if let Some((t, ghost)) = self.grad_add_ghost(pos) {
            if ghost.distance(pos) <= 7.5 {
                if let Some(ef) = self.docs.get(self.active).and_then(|tb| edited_fill(tb, self.look_sel)) {
                    let mut paint = ef.paint.clone();
                    if let Some(g) = paint.gradient_mut() {
                        let c = g.color_at(t as f32);
                        g.stops.push((t as f32, c));
                        g.mids.clear();
                        g.stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                        let k = g.stops.iter().position(|s| (s.0 - t as f32).abs() < 1e-6).unwrap_or(0);
                        let (id, extra) = (ef.id, ef.extra);
                        self.edit("Añadir color al degradado", |tb| set_paint(&mut tb.doc, id, extra, paint));
                        self.grad_stop = Some((id, extra, k));
                        self.grad_bind = true;
                        return true;
                    }
                }
            }
        }
        let Some(ef) = self.docs.get(self.active).and_then(|t| edited_fill(t, self.look_sel)) else { return false };
        let Some(page) = self.docs.get(self.active).and_then(|t| t.sel_page()) else { return false };
        // With the Gradient tool the line itself moves the whole gradient (with the selection
        // tool a drag there moves the object, so only the ends and stops are taken).
        let line = || {
            let (_, s, e, _) = self.grad_screen()?;
            let g = ef.paint.gradient()?;
            let (_, d) = on_line(s, e, pos);
            (self.tool() == crate::tools::Tool::Gradient && d <= 5.0).then(|| GradPart::Line { at: ef.from_page(self.to_page(page, pos)), s0: g.start, e0: g.end })
        };
        let Some(part) = self.grad_hit(pos).or_else(line) else { return false };
        // The undo step comes with the first move (a click only chooses the colour).
        self.grad_moved = false;
        self.drag = crate::tools::Drag::GradHandle { page, part, id: ef.id, extra: ef.extra };
        true
    }

    /// Moves a gradient handle to a page point (an end goes there; a stop slides along the line).
    pub(crate) fn drag_grad_handle(&mut self, page: usize, part: GradPart, p: Point) {
        let Some(tab) = self.docs.get(self.active) else { return };
        let Some(ef) = edited_fill(tab, self.look_sel) else { return };
        let mut paint = ef.paint.clone();
        let (s, e) = match ef.handles() {
            Some((s, e, _)) => (s, e),
            None => return,
        };
        let q = ef.from_page(p);
        if !self.grad_moved {
            self.docs[self.active].snapshot("Degradado");
            self.grad_moved = true;
        }
        let Some(g) = paint.gradient_mut() else { return };
        match part {
            GradPart::Start => g.start = q,
            GradPart::End => g.end = q,
            GradPart::Line { at, s0, e0 } => {
                let (dx, dy) = (q[0] - at[0], q[1] - at[1]);
                g.start = [s0[0] + dx, s0[1] + dy];
                g.end = [e0[0] + dx, e0[1] + dy];
            }
            GradPart::Stop(i) => {
                let d = e - s;
                let t = ((p - s).dot(d) / d.hypot2().max(1e-9)).clamp(0.001, 0.999);
                if let Some(st) = g.stops.get_mut(i) {
                    st.0 = t as f32;
                }
            }
            GradPart::Mid(i) => {
                // Along the line between its two colours.
                let d = e - s;
                let t = ((p - s).dot(d) / d.hypot2().max(1e-9)) as f32;
                if let (Some(a), Some(b)) = (g.stops.get(i).map(|x| x.0), g.stops.get(i + 1).map(|x| x.0)) {
                    if b - a > 1e-4 {
                        g.set_mid(i, (t - a) / (b - a));
                    }
                }
            }
        }
        let (id, extra) = (ef.id, ef.extra);
        let _ = page;
        let tab = &mut self.docs[self.active];
        set_paint(&mut tab.doc, id, extra, paint);
        tab.dirty = true;
        tab.touch();
    }

    /// Ends a handle drag: the stops back in order. A click (no move) on an end or a colour
    /// chooses that colour: the Color palette opens with it.
    pub(crate) fn release_grad_handle(&mut self, part: GradPart, id: u64, extra: Option<usize>) {
        if !self.grad_moved {
            let n = self.docs.get(self.active).and_then(|t| edited_fill(t, self.look_sel)).and_then(|ef| ef.paint.gradient().map(|g| g.stops.len())).unwrap_or(0);
            let before = self.grad_stop;
            self.grad_stop = match part {
                GradPart::Start => Some((id, extra, 0)),
                GradPart::End => Some((id, extra, n.saturating_sub(1))),
                GradPart::Stop(i) => Some((id, extra, i)),
                _ => self.grad_stop,
            };
            if self.grad_stop != before || matches!(part, GradPart::Start | GradPart::End | GradPart::Stop(_)) {
                self.grad_bind = true;
            }
            return;
        }
        let Some(tab) = self.docs.get(self.active) else { return };
        let Some(ef) = edited_fill(tab, self.look_sel) else { return };
        let mut paint = ef.paint.clone();
        if let Some(g) = paint.gradient_mut() {
            g.stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        }
        if paint != ef.paint {
            let tab = &mut self.docs[self.active];
            set_paint(&mut tab.doc, ef.id, ef.extra, paint);
            tab.touch();
        }
    }

    /// A double click on the gradient's line adds a stop there, with the colour it had.
    pub(crate) fn add_grad_stop(&mut self, pos: Pos2, color: Option<Rgba>) -> bool {
        let Some((id, extra, t)) = self.grad_line_at(pos) else { return false };
        let Some(ef) = self.docs.get(self.active).and_then(|tb| edited_fill(tb, self.look_sel)) else { return false };
        let mut paint = ef.paint.clone();
        let Some(g) = paint.gradient_mut() else { return false };
        let c = color.unwrap_or_else(|| g.color_at(t as f32));
        g.stops.push((t as f32, c));
        g.mids.clear();
        g.stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        self.edit("Añadir color al degradado", |tb| set_paint(&mut tb.doc, id, extra, paint));
        true
    }

    /// Gives a stop of the gradient a colour (a colour dropped on it).
    pub(crate) fn set_grad_stop(&mut self, id: u64, extra: Option<usize>, i: usize, c: Rgba) {
        let Some(ef) = self.docs.get(self.active).and_then(|tb| edited_fill(tb, self.look_sel)).filter(|e| e.id == id && e.extra == extra) else { return };
        let mut paint = ef.paint.clone();
        let Some(g) = paint.gradient_mut() else { return };
        if let Some(s) = g.stops.get_mut(i) {
            s.1 = c;
        }
        self.edit("Color del degradado", |tb| set_paint(&mut tb.doc, id, extra, paint));
    }

    /// Draws the gradient's line, ends and stops over the canvas (Gradient tool).
    pub(crate) fn paint_grad_handles(&self, painter: &egui::Painter, hover: Option<Pos2>) {
        let Some((_, s, e, stops)) = self.grad_screen() else { return };
        let hot = hover.and_then(|p| self.grad_hit(p));
        let dark = Color32::from_rgb(0x1D, 0x1D, 0x1F);
        painter.line_segment([s, e], Stroke::new(3.0, Color32::WHITE));
        painter.line_segment([s, e], Stroke::new(1.0, dark));
        let c32 = |c: Rgba| {
            let [r, g, b, _] = c.to_u8();
            Color32::from_rgb(r, g, b)
        };
        let last = stops.len().saturating_sub(1);
        for (i, (_, c, p)) in stops.iter().enumerate() {
            if i == 0 || i == last {
                continue;
            }
            let on = hot == Some(GradPart::Stop(i));
            painter.circle_filled(*p, if on { 6.5 } else { 5.5 }, Color32::WHITE);
            painter.circle_filled(*p, if on { 5.0 } else { 4.0 }, c32(*c));
            painter.circle_stroke(*p, if on { 6.5 } else { 5.5 }, Stroke::new(1.0, dark));
        }
        let first = stops.first().map(|x| x.1).unwrap_or(Rgba::BLACK);
        let lastc = stops.last().map(|x| x.1).unwrap_or(Rgba::WHITE);
        for (p, c, part) in [(s, first, GradPart::Start), (e, lastc, GradPart::End)] {
            let on = hot == Some(part);
            let r = egui::Rect::from_center_size(p, egui::vec2(if on { 13.0 } else { 11.0 }, if on { 13.0 } else { 11.0 }));
            painter.rect_filled(r, 2.0, Color32::WHITE);
            painter.rect_filled(r.shrink(2.0), 1.0, c32(c));
            painter.rect_stroke(r, 2.0, Stroke::new(1.0, dark), egui::StrokeKind::Outside);
        }
        // The midpoints between colours: small diamonds on the line.
        for (i, p) in self.grad_mid_points().into_iter().enumerate() {
            let on = hot == Some(GradPart::Mid(i));
            let k = if on { 5.5 } else { 4.5 };
            let pts = vec![p + egui::vec2(0.0, -k), p + egui::vec2(k, 0.0), p + egui::vec2(0.0, k), p + egui::vec2(-k, 0.0)];
            painter.add(egui::Shape::convex_polygon(pts, Color32::WHITE, Stroke::new(1.0, dark)));
        }
        // The «+» beside the line that adds a colour where the pointer is.
        if let Some((_, ghost)) = hover.and_then(|p| self.grad_add_ghost(p)) {
            crate::interact2::plus_button(painter, ghost, self.pal.accent);
        }
        // The colour chosen: a ring round it.
        if let (Some((cid, cextra, k)), Some(ef)) = (self.grad_stop, self.docs.get(self.active).and_then(|t| edited_fill(t, self.look_sel))) {
            if ef.id == cid && ef.extra == cextra {
                let at = if k == 0 { Some(s) } else if k == last { Some(e) } else { stops.get(k).map(|x| x.2) };
                if let Some(p) = at {
                    painter.circle_stroke(p, 10.0, Stroke::new(2.0, Color32::from_rgb(0x0A, 0x84, 0xFF)));
                }
            }
        }
    }

    /// Every pass: the colour chosen on a gradient (a click on its end or its circle) is edited in
    /// the Color palette itself, which opens with that colour when it's chosen (no card of its
    /// own); where it sits and Quitar are in Relleno's list of colours. Esc lets it go.
    pub(crate) fn grad_stop_sync(&mut self, ctx: &egui::Context) {
        let Some((cid, cextra, k)) = self.grad_stop else { return };
        let shows = self.tool() == crate::tools::Tool::Gradient || (self.tool() == crate::tools::Tool::Move && self.docs.get(self.active).is_some_and(|t| t.sel.len() == 1));
        let Some((ef, _, _, stops)) = self.grad_screen() else {
            self.grad_stop = None;
            return;
        };
        if ef.id != cid || ef.extra != cextra || k >= stops.len() {
            self.grad_stop = None;
            return;
        }
        if !shows {
            return;
        }
        let Some(g) = ef.paint.gradient() else { return };
        let col = g.stops[k].1;
        let key = egui::Id::unique(("grad-stop", cid, cextra, k));
        if std::mem::take(&mut self.grad_bind) {
            crate::colorui::bind_value(ctx, key, col, true);
            return;
        }
        if let Some(new) = crate::colorui::take_bound_value(ctx, key, col) {
            let mut paint = ef.paint.clone();
            if let Some(s) = paint.gradient_mut().and_then(|pg| pg.stops.get_mut(k)) {
                s.1 = new;
            }
            let (id, extra) = (ef.id, ef.extra);
            self.live_edit("Color del degradado", |t| set_paint(&mut t.doc, id, extra, paint));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && matches!(self.drag, crate::tools::Drag::None) {
            self.grad_stop = None;
            if crate::colorui::bound(ctx).is_some_and(|b| b.id == key) {
                crate::colorui::unbind(ctx);
            }
        }
    }
}
