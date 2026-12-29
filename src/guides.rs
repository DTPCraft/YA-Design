//! Guides (líneas guía): lines across a Lienzo that never print — horizontal, vertical or
//! inclined (turned about their centre point), free or locked, named or not (a named one shows
//! its name beside it, in its colour). Each Lienzo's guides show on it only, never across the
//! board around it; one dragged off its Lienzo goes away. They are dragged out of the
//! rulers and moved with the selection (an inclined one parallel to itself); a double click puts
//! one in rotation mode (its centre point, and a rotation handle
//! on each side of it; ⇧ turns it in steps of 15°); a right click opens its own menu; the guides'
//! editor (a tab beside Estilos in the right bar) lists the Lienzo's guides and edits the chosen
//! one; «Crear guías a partir de objetos» lays guides along the chosen objects.

use crate::app::{App, DocTab};
use crate::menus::{Action, MItem};
use crate::model::*;
use crate::theme::Tip;
use crate::tools::{Drag, Tool};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use kurbo::{Affine, ParamCurve, Point};

/// Under this many degrees from horizontal or vertical a guide is straight.
const STRAIGHT: f64 = 1e-6;
/// The colour of a guide being edited (turned on the Lienzo, or chosen in the editor), with its
/// centre point and handles.
const EDITING: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
/// How far the rotation handles sit from the centre point (screen points).
const HANDLE_OUT: f32 = 64.0;

/// An angle in degrees brought into 0..180 (a line's angle repeats every half turn).
fn norm_deg(d: f64) -> f64 {
    let a = d.rem_euclid(180.0);
    if 180.0 - a < STRAIGHT {
        0.0
    } else {
        a
    }
}

impl Guide {
    /// A horizontal (y = `pos`) or vertical (x = `pos`) guide.
    pub fn new(vertical: bool, pos: f64) -> Guide {
        Guide { vertical, pos, angle: 0.0, at: 0.0, locked: false, name: GuideName::default() }
    }
    /// The guide through `p` (its centre point) at `deg` degrees, counter-clockwise as seen (0
    /// horizontal, 90 vertical): straight at 0 and 90, else turned from the nearer of the two.
    pub fn through(p: Point, deg: f64) -> Guide {
        let a = norm_deg(deg);
        let (vertical, angle) = if a <= 45.0 {
            (false, a)
        } else if a <= 135.0 {
            (true, a - 90.0)
        } else {
            (false, a - 180.0)
        };
        let angle = if angle.abs() < STRAIGHT { 0.0 } else { angle };
        if vertical {
            Guide { vertical, pos: p.x, angle, at: p.y, locked: false, name: GuideName::default() }
        } else {
            Guide { vertical, pos: p.y, angle, at: p.x, locked: false, name: GuideName::default() }
        }
    }
    pub fn inclined(&self) -> bool {
        self.angle != 0.0
    }
    /// 0 horizontal, 1 vertical, 2 inclined.
    pub fn kind(&self) -> usize {
        if self.inclined() {
            2
        } else {
            self.vertical as usize
        }
    }
    pub fn kind_name(&self) -> &'static str {
        ["Horizontal", "Vertical", "Inclinada"][self.kind()]
    }
    /// Its angle as seen, 0..180 (0 horizontal, 90 vertical).
    pub fn deg(&self) -> f64 {
        norm_deg(if self.vertical { 90.0 } else { 0.0 } + self.angle)
    }
    /// Its centre point on the page.
    pub fn center(&self) -> Point {
        if self.vertical {
            Point::new(self.pos, self.at)
        } else {
            Point::new(self.at, self.pos)
        }
    }
    /// Its direction on the page (y down), of length 1.
    pub fn dir(&self) -> kurbo::Vec2 {
        if !self.inclined() {
            return if self.vertical { kurbo::Vec2::new(0.0, 1.0) } else { kurbo::Vec2::new(1.0, 0.0) };
        }
        let r = self.deg().to_radians();
        kurbo::Vec2::new(r.cos(), -r.sin())
    }
    /// How far `p` is from it.
    pub fn dist(&self, p: Point) -> f64 {
        (p - self.center()).cross(self.dir()).abs()
    }
    /// Its point nearest to `p`.
    pub fn nearest(&self, p: Point) -> Point {
        let (c, d) = (self.center(), self.dir());
        c + d * (p - c).dot(d)
    }
    /// The same guide with its centre point at `p` (moved there, parallel to itself).
    pub fn moved_to(&self, p: Point) -> Guide {
        Guide { locked: self.locked, name: self.name, ..Guide::through(p, self.deg()) }
    }
    /// Whether two guides are one line (wherever their centre points are).
    pub fn same_line(&self, o: &Guide) -> bool {
        let dd = (self.deg() - o.deg()).abs();
        (dd < 1e-6 || 180.0 - dd < 1e-6) && self.dist(o.center()) < 1e-6
    }
    /// The guide where `a` (a change of the whole Lienzo: moved, scaled, cropped) puts it.
    pub fn transformed(&self, a: Affine) -> Guide {
        let c = a * self.center();
        let d = a * (self.center() + self.dir()) - c;
        Guide { locked: self.locked, name: self.name, ..Guide::through(c, (-d.y).atan2(d.x).to_degrees()) }
    }
}

/// The stretch of the line through `c` along `d` (between `t0` and `t1` along it) inside `r`.
fn clip(c: Point, d: kurbo::Vec2, r: kurbo::Rect, t0: f64, t1: f64) -> Option<(Point, Point)> {
    let (mut lo, mut hi) = (t0, t1);
    for (dv, a, b) in [(d.x, r.x0 - c.x, r.x1 - c.x), (d.y, r.y0 - c.y, r.y1 - c.y)] {
        if dv.abs() < 1e-12 {
            if a > 0.0 || b < 0.0 {
                return None;
            }
        } else {
            let (u, v) = (a / dv, b / dv);
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
        }
    }
    (lo < hi).then(|| (c + d * lo, c + d * hi))
}

/// Where the guides of Lienzo `page` show (page units): the Lienzo itself, not the board around.
pub(crate) fn guide_zone(tab: &DocTab, page: usize) -> kurbo::Rect {
    tab.pages().get(page).map_or(kurbo::Rect::ZERO, |p| kurbo::Rect::new(0.0, 0.0, p.w, p.h))
}

/// Whether guide `g` crosses the Lienzo `zone` (see `guide_zone`), so that it shows.
pub(crate) fn crosses(g: &Guide, zone: kurbo::Rect) -> bool {
    clip(g.center(), g.dir(), zone, f64::NEG_INFINITY, f64::INFINITY).is_some()
}

/// Where two guides cross (None when they run side by side).
fn meet(a: &Guide, b: &Guide) -> Option<Point> {
    let (c1, d1, c2, d2) = (a.center(), a.dir(), b.center(), b.dir());
    let cr = d1.cross(d2);
    (cr.abs() > 1e-9).then(|| c1 + d1 * ((c2 - c1).cross(d2) / cr))
}

/// The guides of Lienzo `page` (its own, but for `skip`, the one being moved, and its master's).
fn other_guides(tab: &DocTab, page: usize, skip: Option<usize>) -> Vec<Guide> {
    let Some(p) = tab.pages().get(page) else { return vec![] };
    let master = if tab.masters_view { None } else { p.master.and_then(|m| tab.doc.masters.get(m)) };
    p.guides.iter().enumerate().filter(|(i, _)| Some(*i) != skip).map(|(_, g)| *g).chain(master.into_iter().flat_map(|m| m.guides.iter().copied())).collect()
}

/// Where the guides of Lienzo `page` cross one another on it (`skip`: its guide being moved,
/// left out): the points a guide snaps to (asked for on 2026-12-28).
pub(crate) fn guide_crossings(tab: &DocTab, page: usize, skip: Option<usize>) -> Vec<Point> {
    let lines = other_guides(tab, page, skip);
    let zone = guide_zone(tab, page).inflate(0.5, 0.5);
    let mut out: Vec<Point> = vec![];
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            if let Some(x) = meet(&lines[i], &lines[j]).filter(|x| zone.contains(*x)) {
                if !out.iter().any(|q| q.distance(x) < 1e-6) {
                    out.push(x);
                }
            }
        }
    }
    out
}

/// A straight guide (vertical: at x = `raw`) near a crossing of guides: the crossing it snaps to,
/// within `tol` across, the one nearest the pointer (`along` the guide) when several line up.
pub(crate) fn crossing_for_straight(crossings: &[Point], vertical: bool, raw: f64, along: f64, tol: f64) -> Option<Point> {
    let across = |x: &Point| if vertical { x.x } else { x.y };
    let on = |x: &Point| if vertical { x.y } else { x.x };
    crossings.iter().copied().filter(|x| (across(x) - raw).abs() <= tol).min_by(|a, b| ((across(a) - raw).abs(), (on(a) - along).abs()).partial_cmp(&((across(b) - raw).abs(), (on(b) - along).abs())).unwrap_or(std::cmp::Ordering::Equal))
}

/// What a guide snapped to a crossing of guides shows on the Lienzo: the point, named
/// «Intersección · Guía».
pub(crate) fn crossing_hit(x: Point, line: Option<(bool, f64)>) -> crate::snapping::SnapHit {
    crate::snapping::SnapHit { at: x, lines: line.into_iter().collect(), node: Some(x), kind: Some(crate::snapping::SnapKind::Crossing), kind2: Some(crate::snapping::SnapKind::Guide) }
}

/// Where guide `g` shows on screen: its stretch inside `zone` (page units, see `guide_zone`)
/// through `a` (page to screen), inside `view`.
pub(crate) fn guide_on_screen(a: Affine, g: &Guide, zone: kurbo::Rect, view: Rect) -> Option<(Pos2, Pos2)> {
    let (s, e) = clip(g.center(), g.dir(), zone, f64::NEG_INFINITY, f64::INFINITY)?;
    let (s, e) = (a * s, a * e);
    let len = (e - s).hypot();
    if len < 1e-9 {
        return None;
    }
    let v = kurbo::Rect::new(view.left() as f64 - 4.0, view.top() as f64 - 4.0, view.right() as f64 + 4.0, view.bottom() as f64 + 4.0);
    let (p, q) = clip(s, (e - s) / len, v, 0.0, len)?;
    Some((Pos2::new(p.x as f32, p.y as f32), Pos2::new(q.x as f32, q.y as f32)))
}

/// Where the name of guide `g` goes, its stretch on screen being `s`–`e` (see `guide_on_screen`)
/// and the text `size` big: the text's top left corner and its turn (radians, clockwise as seen).
/// A horizontal guide's name sits above it from its left end; a vertical one's on its left, read
/// from the bottom up; an inclined one's from its left end, read along it, always above it.
pub(crate) fn name_place(g: &Guide, s: Pos2, e: Pos2, size: Vec2) -> (Pos2, f32) {
    let (start, u) = match g.kind() {
        0 => (if s.x <= e.x { s } else { e }, Vec2::X),
        1 => (if s.y >= e.y { s } else { e }, -Vec2::Y),
        _ => {
            let (l, r) = if s.x <= e.x { (s, e) } else { (e, s) };
            (l, (r - l).normalized())
        }
    };
    // The side the text's top faces: above the guide (a vertical guide's left).
    let up = Vec2::new(u.y, -u.x);
    (start + u * 5.0 + up * (2.0 + size.y), u.y.atan2(u.x))
}

/// A guide's `name` laid out to go beside its stretch on screen `s`–`e`, in `col`: never past the
/// stretch (cut short with «…»), and nothing where even that wouldn't fit (a Lienzo almost out of
/// the view).
pub(crate) fn name_galley(painter: &egui::Painter, name: &str, s: Pos2, e: Pos2, col: Color32) -> Option<std::sync::Arc<egui::Galley>> {
    let room = (e - s).length() - 10.0;
    if name.is_empty() || room < 24.0 {
        return None;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), FontId::proportional(11.0), col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    Some(painter.layout_job(job))
}

/// The corners of a name placed by `name_place` (top left, top right, bottom right, bottom left
/// of the text, as read).
pub(crate) fn name_corners(pos: Pos2, angle: f32, size: Vec2) -> [Pos2; 4] {
    let r = |x: f32, y: f32| pos + Vec2::new(x * angle.cos() - y * angle.sin(), x * angle.sin() + y * angle.cos());
    [r(0.0, 0.0), r(size.x, 0.0), r(size.x, size.y), r(0.0, size.y)]
}

/// How far `p` is from the segment `a`–`b` (screen points).
pub(crate) fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let l2 = d.length_sq();
    let t = if l2 < 1e-9 { 0.0 } else { ((p - a).dot(d) / l2).clamp(0.0, 1.0) };
    p.distance(a + d * t)
}

/// A number for the editor's list: up to two decimals, without trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

/// The guides a chosen object gives: a straight line its own (through its middle, at its angle);
/// anything else one along each edge of its box (left, right, top, bottom).
pub(crate) fn guides_for(n: &Node) -> Vec<Guide> {
    if let Some((a, b)) = straight_line(n) {
        let d = b - a;
        return vec![Guide::through(a.midpoint(b), (-d.y).atan2(d.x).to_degrees())];
    }
    let Some(r) = n.box_page_bounds() else { return vec![] };
    let (cx, cy) = (r.center().x, r.center().y);
    vec![Guide { at: cy, ..Guide::new(true, r.x0) }, Guide { at: cy, ..Guide::new(true, r.x1) }, Guide { at: cx, ..Guide::new(false, r.y0) }, Guide { at: cx, ..Guide::new(false, r.y1) }]
}

/// A path of one straight stretch (a line), as its two ends on the page in the order drawn.
fn straight_line(n: &Node) -> Option<(Point, Point)> {
    let Kind::Shape(s) = &n.kind else { return None };
    if !matches!(s.geom, Geom::Path(_)) {
        return None;
    }
    let b = s.xf.a() * s.geom.to_bez();
    let moves = b.elements().iter().filter(|el| matches!(el, kurbo::PathEl::MoveTo(_))).count();
    // A closing stretch of no length (a path closed on itself) doesn't count.
    let segs: Vec<kurbo::PathSeg> = b.segments().filter(|sg| sg.start().distance(sg.end()) > 1e-9 || !matches!(sg, kurbo::PathSeg::Line(_))).collect();
    if moves != 1 || segs.len() != 1 {
        return None;
    }
    let (a, z) = (segs[0].start(), segs[0].end());
    let len = a.distance(z);
    if len < 1e-6 {
        return None;
    }
    let dir = (z - a) / len;
    let off = |p: Point| (p - a).cross(dir).abs();
    let tol = 1e-6 * len.max(1.0);
    let straight = match segs[0] {
        kurbo::PathSeg::Line(_) => true,
        kurbo::PathSeg::Quad(q) => off(q.p1) < tol,
        kurbo::PathSeg::Cubic(c) => off(c.p1) < tol && off(c.p2) < tol,
    };
    straight.then_some((a, z))
}

/// What a guide's own menu does (Lienzo, guide).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideCmd {
    Edit,
    Delete,
    Lock,
    Unlock,
}

/// A guide in rotation mode: its Lienzo, its place in the Lienzo's list, the guide as it was
/// last seen (the mode ends when the guide changes some other way) and its centre point.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    pub page: usize,
    pub index: usize,
    pub g: Guide,
    pub pivot: Point,
}

/// The guides' editor and the guide being turned on the Lienzo.
#[derive(Default)]
pub struct GuideUi {
    /// The editor is open: its tab shows beside Estilos.
    pub editor: bool,
    /// The guide chosen in the editor (Lienzo, guide).
    pub chosen: Option<(usize, usize)>,
    pub turn: Option<Turn>,
    /// The guide under the pointer when the Lienzo's menu was asked for.
    pub menu: Option<(usize, usize)>,
    /// The document in front and its chosen objects when the guide was chosen: when they change,
    /// the guide is let go (see `guide_watch`).
    pub sel: (usize, Vec<u64>),
}

impl GuideUi {
    /// Chooses guide `c` (Lienzo, guide) along with what is chosen now: document `active`'s
    /// objects `sel`.
    pub fn choose(&mut self, c: Option<(usize, usize)>, active: usize, sel: &[u64]) {
        self.chosen = c;
        self.sel = (active, sel.to_vec());
    }
    /// What is chosen now: other objects, or another document in front, let the chosen guide go
    /// and end its rotation mode.
    pub fn watch(&mut self, active: usize, sel: &[u64]) {
        if self.sel.0 != active || self.sel.1 != sel {
            self.sel = (active, sel.to_vec());
            self.chosen = None;
            self.turn = None;
        }
    }
    /// A press on the Lienzo: anywhere but on a guide it moves (`on_guide`), the chosen guide is
    /// let go.
    pub fn pressed(&mut self, on_guide: bool) {
        if !on_guide {
            self.chosen = None;
        }
    }
    /// Whether guide `at` (Lienzo, guide) shows in the editing colour: chosen while the editor
    /// shows (`editor`), or in rotation mode (`turning`); else it shows in its own colour.
    pub fn edited(&self, at: (usize, usize), editor: bool, turning: Option<(usize, usize)>) -> bool {
        turning == Some(at) || (editor && self.chosen == Some(at))
    }
}

/// Puts `new` in place of guide `index` of Lienzo `page` (it keeps its lock and its name), and
/// with `all` in place of the same guide (`old`) on the other Lienzos.
fn set_guide(t: &mut DocTab, page: usize, index: usize, old: Guide, new: Guide, all: bool) {
    for (pi, pg) in t.pages_mut().iter_mut().enumerate() {
        if pi == page {
            if let Some(g) = pg.guides.get_mut(index) {
                *g = Guide { locked: g.locked, name: g.name, ..new };
            }
        } else if all {
            for g in pg.guides.iter_mut().filter(|g| !g.locked && g.same_line(&old)) {
                *g = Guide { locked: false, name: g.name, ..new };
            }
        }
    }
}

/// Names guide `index` of Lienzo `page` (with `all`, the same guide on the other Lienzos too).
fn name_guide(t: &mut DocTab, page: usize, index: usize, old: Guide, name: GuideName, all: bool) {
    for (pi, pg) in t.pages_mut().iter_mut().enumerate() {
        for (i, g) in pg.guides.iter_mut().enumerate() {
            if (pi == page && i == index) || (all && pi != page && g.same_line(&old)) {
                g.name = name;
            }
        }
    }
}

/// Takes guide `index` of Lienzo `page` away (with `all`, the same guide on every Lienzo).
fn remove_guide(t: &mut DocTab, page: usize, index: usize, all: bool) {
    let Some(old) = t.pages().get(page).and_then(|p| p.guides.get(index)).copied() else { return };
    for (pi, pg) in t.pages_mut().iter_mut().enumerate() {
        if pi == page {
            if index < pg.guides.len() {
                pg.guides.remove(index);
            }
        } else if all {
            pg.guides.retain(|g| !g.same_line(&old));
        }
    }
}

impl App {
    /// The guide of Lienzo `page` at `index`.
    fn guide(&self, page: usize, index: usize) -> Option<Guide> {
        self.tab()?.pages().get(page)?.guides.get(index).copied()
    }

    /// The guide in rotation mode, while it can be turned (with the selection, guides shown,
    /// unlocked and as it was).
    pub(crate) fn turn_active(&self) -> Option<Turn> {
        let t = self.guide_ui.turn?;
        if !self.settings.guides || self.tool() != Tool::Move {
            return None;
        }
        let g = self.guide(t.page, t.index)?;
        (g.same_line(&t.g) && !g.locked).then_some(t)
    }

    /// Chooses guide `c` (Lienzo, guide) along with the objects chosen now.
    fn choose_guide(&mut self, c: Option<(usize, usize)>) {
        let sel = self.docs.get(self.active).map(|t| t.sel.as_slice()).unwrap_or(&[]);
        self.guide_ui.choose(c, self.active, sel);
    }

    /// Once a frame: other objects chosen (on the Lienzo, in the layers, from a menu) or another
    /// document let the chosen guide go and end its rotation mode, so it shows in its own colour.
    pub(crate) fn guide_watch(&mut self) {
        let sel = self.docs.get(self.active).map(|t| t.sel.as_slice()).unwrap_or(&[]);
        self.guide_ui.watch(self.active, sel);
    }

    /// A guide that a press with the selection would move is under `pos` (shown and unlocked).
    pub(crate) fn movable_guide_at(&self, pos: Pos2) -> bool {
        self.guide_at(pos).and_then(|(p, i)| self.guide(p, i)).is_some_and(|g| !g.locked)
    }

    /// The guides' editor shows (its tab, in the open left bar).
    fn editor_shown(&self) -> bool {
        self.guide_ui.editor && self.left_tab == 3 && self.settings.left_open
    }

    /// The guides of every Lienzo (and of their masters) in dashes, each on its own Lienzo only;
    /// the one being edited in the editing colour; a named one with its name beside it, in its
    /// colour.
    pub(crate) fn paint_guides(&self, painter: &egui::Painter, view: Rect, color: Color32) {
        let Some(tab) = self.tab() else { return };
        let turning = self.turn_active().map(|t| (t.page, t.index));
        let shown = self.editor_shown();
        let v = kurbo::Rect::new(view.left() as f64, view.top() as f64, view.right() as f64, view.bottom() as f64);
        for (pi, p) in tab.pages().iter().enumerate() {
            let a = crate::canvas::xf_to_screen(tab, view, pi);
            let zone = guide_zone(tab, pi);
            if a.transform_rect_bbox(zone).intersect(v).area() <= 0.0 {
                continue;
            }
            let master = if tab.masters_view { None } else { p.master.and_then(|m| tab.doc.masters.get(m)) };
            let own = p.guides.iter().enumerate().map(|(i, g)| (Some(i), g));
            for (i, g) in own.chain(master.into_iter().flat_map(|m| m.guides.iter()).map(|g| (None, g))) {
                let Some((s, e)) = guide_on_screen(a, g, zone, view) else { continue };
                let hot = i.is_some_and(|i| self.guide_ui.edited((pi, i), shown, turning));
                // The dashes keep their place on the page while the view scrolls.
                let anchor = a * g.nearest(Point::ZERO);
                let u = (e - s).normalized();
                let along = (s.x - anchor.x as f32) * u.x + (s.y - anchor.y as f32) * u.y;
                let off = (-along).rem_euclid(10.0);
                let col = if hot { EDITING } else { color };
                painter.extend(Shape::dashed_line_with_offset(&[s, e], Stroke::new(if hot { 1.5 } else { 1.0 }, col), &[6.0], &[4.0], off));
                if let Some(galley) = name_galley(painter, g.name.as_str(), s, e, col) {
                    let (pos, angle) = name_place(g, s, e, galley.size());
                    painter.add(egui::epaint::TextShape::new(pos, galley, col).with_angle(angle));
                }
            }
        }
    }

    /// The centre point and the two rotation handles of the guide in rotation mode (screen).
    fn turn_points(&self, t: &Turn) -> Option<(Pos2, [Pos2; 2])> {
        let tab = self.tab()?;
        let a = crate::canvas::xf_to_screen(tab, self.canvas_rect, t.page);
        let c = a * t.pivot;
        let d = a * (t.pivot + t.g.dir()) - c;
        let u = d / d.hypot().max(1e-9);
        let cp = Pos2::new(c.x as f32, c.y as f32);
        let uv = Vec2::new(u.x as f32, u.y as f32);
        Some((cp, [cp + uv * HANDLE_OUT, cp - uv * HANDLE_OUT]))
    }

    /// Rotation mode on the Lienzo: the guide's centre point (its centre of rotation) and
    /// a rotation handle on the guide on each side of it.
    pub(crate) fn paint_guide_turn(&self, painter: &egui::Painter) {
        let Some(t) = self.turn_active() else { return };
        let Some((c, hs)) = self.turn_points(&t) else { return };
        let white = Color32::WHITE;
        painter.circle_filled(c, 6.5, white.gamma_multiply(0.9));
        painter.circle_stroke(c, 5.0, Stroke::new(1.5, EDITING));
        painter.circle_filled(c, 1.6, EDITING);
        let u = (hs[0] - c).normalized();
        let n = Vec2::new(-u.y, u.x);
        for d in [u, n] {
            painter.line_segment([c - d * 9.5, c - d * 5.0], Stroke::new(1.2, EDITING));
            painter.line_segment([c + d * 5.0, c + d * 9.5], Stroke::new(1.2, EDITING));
        }
        for h in hs {
            painter.circle_filled(h, 7.5, white);
            painter.circle_stroke(h, 7.5, Stroke::new(1.5, EDITING));
            turn_glyph(painter, h, n, 4.2, EDITING);
        }
        // Over a handle (or turning) the pointer is a turning arrow; over the centre point, a move.
        let hover = painter.ctx().input(|i| i.pointer.hover_pos());
        if let Some(p) = hover.filter(|p| self.canvas_rect.contains(*p)) {
            if matches!(self.drag, Drag::GuideTurn { .. }) || hs.iter().any(|h| h.distance(p) <= 10.0) {
                painter.ctx().set_cursor_icon(egui::CursorIcon::None);
                let out = (p - c).normalized();
                turn_glyph(painter, p, if out.length() > 0.5 { out } else { n }, 8.5, EDITING);
            } else if c.distance(p) <= 8.0 || matches!(self.drag, Drag::GuidePivot { .. }) {
                painter.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
        }
    }

    /// A press while a guide is in rotation mode: on its centre point it slides it along the
    /// guide, on a handle it turns the guide; on the guide itself it lets the press move it; any
    /// other press ends the rotation mode. True when the press was taken.
    pub(crate) fn guide_turn_press(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        if self.guide_ui.turn.is_none() {
            return false;
        }
        let Some(t) = self.turn_active() else {
            self.guide_ui.turn = None;
            return false;
        };
        let Some((c, hs)) = self.turn_points(&t) else { return false };
        if c.distance(pos) <= 8.0 {
            self.drag = Drag::GuidePivot { page: t.page, index: t.index };
            return true;
        }
        if hs.iter().any(|h| h.distance(pos) <= 10.0) {
            let p = self.to_page(t.page, pos);
            let start = (-(p.y - t.pivot.y)).atan2(p.x - t.pivot.x).to_degrees();
            let all = mods.alt || self.tab().is_some_and(|tab| tab.doc.look.guides_all);
            self.drag = Drag::GuideTurn { page: t.page, index: t.index, pivot: t.pivot, cur: t.g, from: t.g.deg(), start, all, moved: false };
            return true;
        }
        if self.guide_at(pos) == Some((t.page, t.index)) {
            return false;
        }
        self.guide_ui.turn = None;
        false
    }

    /// A press with the selection on a guide: it is moved (on every Lienzo with ⌥ or when the
    /// page options link them); a locked guide stays (the press goes to what's under it).
    pub(crate) fn guide_press(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some((page, index)) = self.guide_at(pos) else { return false };
        let Some(g) = self.guide(page, index) else { return false };
        if g.locked {
            return false;
        }
        let all = mods.alt || self.tab().is_some_and(|t| t.doc.look.guides_all);
        let grab = self.to_page(page, pos);
        self.choose_guide(Some((page, index)));
        self.drag = Drag::Guide { page, index, cur: g, grab, all, moved: false };
        true
    }

    /// A double click on a guide with the selection: its rotation mode (its centre point where
    /// it was clicked). True when a guide was there.
    pub(crate) fn guide_double_click(&mut self, pos: Pos2) -> bool {
        let Some((page, index)) = self.guide_at(pos) else { return false };
        let Some(g) = self.guide(page, index) else { return false };
        if g.locked {
            let now = self.graph.now;
            self.notify("Esta guía está bloqueada: desbloquéala con su menú (clic derecho) o en el editor de guías.", now);
            return true;
        }
        let p = self.to_page(page, pos);
        self.guide_ui.turn = Some(Turn { page, index, g, pivot: g.nearest(p) });
        self.choose_guide(Some((page, index)));
        true
    }

    /// The drags of guides: moved (parallel), turned by a handle, or the centre point slid along
    /// the guide. True when the drag is one of them.
    pub(crate) fn guide_drag_to(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let ai = self.active;
        match self.drag {
            Drag::Guide { page, index, cur, grab, all, moved } => {
                let p = self.to_page(page, pos);
                let tab = &self.docs[ai];
                let tol = 6.0 / tab.zoom;
                let mut shown = None;
                // Where the other guides cross, which it snaps to too (2026-12-28).
                let o = self.settings.snap_to;
                let to_crossings = self.settings.snap && !mods.command && o.guides;
                let crossings = if to_crossings { guide_crossings(tab, page, Some(index)) } else { vec![] };
                let new = if cur.inclined() {
                    // Parallel to itself, through the point it was taken by (snapped as the rulers'
                    // zero is), or through a crossing of guides near it.
                    let (q, _) = crate::tools::snap_point(tab, page, p, tol, &[]);
                    let cand = cur.moved_to(cur.center() + (q - grab));
                    let reach = o.radius as f64 / tab.zoom;
                    match crossings.iter().copied().filter(|x| cand.dist(*x) <= reach).min_by(|a, b| cand.dist(*a).total_cmp(&cand.dist(*b))) {
                        Some(x) => {
                            // Moved across itself only, onto the crossing.
                            let d = cand.dir();
                            let n = kurbo::Vec2::new(-d.y, d.x);
                            shown = Some(crossing_hit(x, None));
                            cand.moved_to(cand.center() + n * (x - cand.center()).dot(n))
                        }
                        None => cand,
                    }
                } else {
                    // It snaps as everything else does (2026-12-26): to what the magnet's list has
                    // on — edges, margins, other guides, the grid, and the nodes of every kind,
                    // corners and centres — not to itself, nor with ⌘ or «Ajustar» off; and it
                    // shows where, and to what.
                    let raw = if cur.vertical { p.x } else { p.y };
                    let along = if cur.vertical { p.y } else { p.x };
                    let tolv = o.radius as f64 / tab.zoom;
                    let snapping = self.settings.snap && !mods.command;
                    let targets = crate::snapping::snap_targets(tab, page, &[], &o, self.settings.grid);
                    let found = snapping.then(|| targets.snap_axis(cur.vertical, raw, tolv, cur.pos, along)).flatten();
                    // A crossing of guides as near as what else it found (or nearer) wins.
                    let cross = crossing_for_straight(&crossings, cur.vertical, raw, along, tolv).filter(|x| {
                        let v = if cur.vertical { x.x } else { x.y };
                        found.is_none_or(|(f, ..)| (v - raw).abs() <= (f - raw).abs() + 1e-9)
                    });
                    let pos = match cross {
                        Some(x) => if cur.vertical { x.x } else { x.y },
                        None => found.map(|(v, ..)| v).unwrap_or(raw),
                    };
                    // Shown on the Lienzo: the line, the point it lines up with (a node, a corner,
                    // where it touches a path or two guides cross) and what that is (2026-12-27).
                    let mut hit = match cross {
                        Some(x) => Some(crossing_hit(x, Some((cur.vertical, pos)))),
                        None => found.map(|(v, k, at)| crate::snapping::SnapHit { at: at.unwrap_or(if cur.vertical { kurbo::Point::new(v, p.y) } else { kurbo::Point::new(p.x, v) }), lines: vec![(cur.vertical, v)], node: at, kind: Some(k), kind2: None }),
                    };
                    // Artistic text's box edges and baselines too, shown (src/selbox.rs).
                    let (pos, text_hit) = crate::selbox::guide_onto_text(tab, page, cur.vertical, raw, pos, tol);
                    if text_hit.is_some() {
                        hit = text_hit;
                    }
                    shown = hit;
                    Guide { pos, ..cur }
                };
                self.show_snap(page, shown.as_ref());
                let mut moved = moved;
                let mut grab = grab;
                let mut cur = cur;
                if !new.same_line(&cur) {
                    let tab = &mut self.docs[ai];
                    if !moved {
                        tab.snapshot("Mover guía");
                        moved = true;
                    }
                    set_guide(tab, page, index, cur, new, all);
                    tab.touch();
                    if let Some(t) = self.guide_ui.turn.as_mut().filter(|t| t.page == page && t.index == index) {
                        t.pivot = new.nearest(t.pivot);
                        t.g = new;
                    }
                    if cur.inclined() {
                        grab += new.center() - cur.center();
                    }
                    cur = new;
                }
                self.drag = Drag::Guide { page, index, cur, grab, all, moved };
                true
            }
            Drag::GuideTurn { page, index, pivot, cur, from, start, all, moved } => {
                let p = self.to_page(page, pos);
                let ang = (-(p.y - pivot.y)).atan2(p.x - pivot.x).to_degrees();
                let mut deg = from + (ang - start);
                let mut hit = None;
                if mods.shift {
                    deg = (deg / 15.0).round() * 15.0;
                } else if self.settings.snap && !mods.command && self.settings.snap_to.guides {
                    // Turned through a crossing of the other guides near the line (2026-12-28).
                    let tab = &self.docs[ai];
                    let reach = self.settings.snap_to.radius as f64 / tab.zoom;
                    let line = Guide::through(pivot, deg);
                    let near = guide_crossings(tab, page, Some(index)).into_iter().filter(|x| x.distance(pivot) > reach * 2.0 && line.dist(*x) <= reach).min_by(|a, b| line.dist(*a).total_cmp(&line.dist(*b)));
                    if let Some(x) = near {
                        deg = (-(x.y - pivot.y)).atan2(x.x - pivot.x).to_degrees();
                        hit = Some(crossing_hit(x, None));
                    }
                }
                self.show_snap(page, hit.as_ref());
                let new = Guide::through(pivot, deg);
                let mut moved = moved;
                let mut cur = cur;
                if !new.same_line(&cur) {
                    let tab = &mut self.docs[ai];
                    if !moved {
                        tab.snapshot("Girar guía");
                        moved = true;
                    }
                    set_guide(tab, page, index, cur, new, all);
                    tab.touch();
                    if let Some(t) = self.guide_ui.turn.as_mut().filter(|t| t.page == page && t.index == index) {
                        t.g = new;
                        t.pivot = pivot;
                    }
                    cur = new;
                }
                self.hint = format!("Ángulo {}°", num(cur.deg()));
                self.drag = Drag::GuideTurn { page, index, pivot, cur, from, start, all, moved };
                true
            }
            Drag::GuidePivot { page, index } => {
                let p = self.to_page(page, pos);
                let Some(g) = self.guide(page, index) else { return true };
                let tab = &self.docs[ai];
                // Snapped (objects, guides, the Lienzo's edges and margins), then onto the guide:
                // where the line across or down it snapped to meets the guide, else the guide's
                // point nearest the pointer.
                let (_, lines) = crate::tools::snap_point(tab, page, p, 6.0 / tab.zoom, &[]);
                let (c, d) = (g.center(), g.dir());
                let mut at = g.nearest(p);
                for (across, v) in lines {
                    let dv = if across { d.x } else { d.y };
                    if dv.abs() > 1e-9 {
                        at = c + d * ((v - if across { c.x } else { c.y }) / dv);
                        break;
                    }
                }
                // Onto where another guide crosses it, near the pointer (2026-12-28).
                let mut hit = None;
                if self.settings.snap && !mods.command && self.settings.snap_to.guides {
                    let reach = self.settings.snap_to.radius as f64 / tab.zoom;
                    let on = g.nearest(p);
                    let near = other_guides(tab, page, Some(index)).iter().filter_map(|o| meet(&g, o)).filter(|x| x.distance(on) <= reach).min_by(|a, b| a.distance(on).total_cmp(&b.distance(on)));
                    if let Some(x) = near {
                        at = x;
                        hit = Some(crossing_hit(x, None));
                    }
                }
                self.show_snap(page, hit.as_ref());
                if let Some(t) = self.guide_ui.turn.as_mut() {
                    t.pivot = at;
                }
                true
            }
            _ => false,
        }
    }

    /// The end of a guide's drag: a guide dropped outside the Lienzo's view (on a ruler), or off
    /// its Lienzo (where it wouldn't show), goes away. True when the drag was a guide's.
    pub(crate) fn guide_release(&mut self, pos: Pos2) -> bool {
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Guide { page, index, cur, all, moved, .. } => {
                let off = self.tab().is_some_and(|t| !crosses(&cur, guide_zone(t, page)));
                if !self.canvas_rect.contains(pos) || off {
                    let tab = &mut self.docs[self.active];
                    if !moved {
                        tab.snapshot("Mover guía");
                    }
                    if tab.pages().get(page).and_then(|p| p.guides.get(index)).is_some_and(|g| g.same_line(&cur)) {
                        remove_guide(tab, page, index, all);
                    }
                    tab.touch();
                    self.guide_removed(page, index);
                }
                true
            }
            Drag::GuideTurn { page, .. } => {
                self.hint.clear();
                self.show_snap(page, None);
                true
            }
            Drag::GuidePivot { page, .. } => {
                self.show_snap(page, None);
                true
            }
            other => {
                self.drag = other;
                false
            }
        }
    }

    /// After guide `index` of Lienzo `page` went away: the editor's choice follows the guides
    /// after it, and the rotation mode ends.
    fn guide_removed(&mut self, page: usize, index: usize) {
        match self.guide_ui.chosen {
            Some((p, i)) if p == page && i == index => self.guide_ui.chosen = None,
            Some((p, i)) if p == page && i > index => self.guide_ui.chosen = Some((p, i - 1)),
            _ => {}
        }
        if self.guide_ui.turn.is_some_and(|t| t.page == page && t.index >= index) {
            self.guide_ui.turn = None;
        }
    }

    /// A guide's own menu (a right click on it): edit it in the guides' editor, delete it, lock or
    /// unlock it (each dimmed when it can't act). True when the menu was for a guide.
    pub(crate) fn guide_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let Some((page, index)) = self.guide_ui.menu else { return false };
        let Some(g) = self.guide(page, index) else { return false };
        let item = |label: &str, cmd: GuideCmd, enabled: bool| MItem::Act { label: label.into(), act: Action::GuideCmd(page, index, cmd), key: None, checked: None, enabled };
        let items = vec![item("Editar guía", GuideCmd::Edit, true), MItem::Sep, item("Borrar", GuideCmd::Delete, true), item("Bloquear", GuideCmd::Lock, !g.locked), item("Desbloquear", GuideCmd::Unlock, g.locked)];
        let mut chosen = None;
        crate::menus::draw_menu_items(ui, &items, &mut chosen);
        if let Some(act) = chosen {
            let ctx = ui.ctx().clone();
            self.action(act, &ctx);
        }
        true
    }

    /// What a guide's menu (or the editor) asks of guide `index` of Lienzo `page`.
    pub(crate) fn guide_cmd(&mut self, page: usize, index: usize, cmd: GuideCmd) {
        let Some(old) = self.guide(page, index) else { return };
        let all = self.tab().is_some_and(|t| t.doc.look.guides_all);
        match cmd {
            GuideCmd::Edit => {
                if let Some(t) = self.tab_mut() {
                    t.page = page;
                }
                self.open_guide_editor(Some((page, index)));
            }
            GuideCmd::Delete => {
                self.edit("Borrar guía", |t| remove_guide(t, page, index, all));
                self.guide_removed(page, index);
            }
            GuideCmd::Lock | GuideCmd::Unlock => {
                let lock = cmd == GuideCmd::Lock;
                self.edit(if lock { "Bloquear guía" } else { "Desbloquear guía" }, |t| {
                    for (pi, pg) in t.pages_mut().iter_mut().enumerate() {
                        for (i, g) in pg.guides.iter_mut().enumerate() {
                            if (pi == page && i == index) || (all && pi != page && g.same_line(&old)) {
                                g.locked = lock;
                            }
                        }
                    }
                });
            }
        }
    }

    /// The Lienzo's guides as the bottom layer «Guías» of the Layers palette: its eye shows or
    /// hides the guides, its lock locks or unlocks every guide of this Lienzo, and opened it lists
    /// them (a click chooses one on the Lienzo, a double click opens it in the guides' editor, its
    /// lock locks it alone).
    pub(crate) fn guides_layer(&mut self, ui: &mut egui::Ui, page: usize) {
        let pal = self.pal;
        let Some(guides) = self.tab().and_then(|t| t.pages().get(page)).map(|p| p.guides.clone()) else { return };
        let shown = self.settings.guides;
        let all_locked = !guides.is_empty() && guides.iter().all(|g| g.locked);
        let open_key = egui::Id::unique(("guides-layer-open", self.active, page));
        let open = ui.data(|d| d.get_temp::<bool>(open_key)).unwrap_or(false);
        let chosen = self.guide_ui.chosen;
        let (unit, k) = self.tab().map(|t| (t.doc.unit, t.doc.unit.pts(t.doc.dpi))).unwrap_or((Unit::Pt, 1.0));
        let label = |g: &Guide| -> String {
            if !g.name.is_empty() {
                g.name.as_str().to_string()
            } else if g.kind() == 2 {
                format!("Inclinada · {:.0}°", g.deg())
            } else {
                format!("{} · {:.1} {}", g.kind_name(), g.pos / k, unit.short())
            }
        };
        // Each row: the guide (None: the layer), its name and whether it's locked.
        let mut rows: Vec<(Option<usize>, String, bool)> = vec![(None, "Guías".to_string(), all_locked)];
        if open {
            rows.extend(guides.iter().enumerate().map(|(i, g)| (Some(i), label(g), g.locked)));
        }
        // What was asked: of a guide (or the layer) — 0 open or choose, 1 eye, 2 lock, 3 edit.
        let mut ask: Option<(Option<usize>, u8)> = None;
        for (gi, name, locked) in rows {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
            if gi.is_some() && chosen == gi.map(|i| (page, i)) {
                ui.painter().rect_filled(r, CornerRadius::same(5), pal.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover);
            }
            let x0 = r.left() + 4.0 + if gi.is_some() { 14.0 } else { 0.0 };
            let ink = if shown { pal.ink } else { pal.faint };
            let ir = Rect::from_center_size(egui::pos2(x0 + 24.0, r.center().y), Vec2::splat(14.0));
            match gi {
                None => {
                    if !guides.is_empty() {
                        let cr = Rect::from_center_size(egui::pos2(x0 + 6.0, r.center().y), Vec2::splat(12.0));
                        crate::theme::chevron(ui.painter(), cr.center(), 8.0, if open { crate::theme::Dir::Down } else { crate::theme::Dir::Right }, pal.muted);
                        if ui.interact(cr.expand(3.0), ui.scope_id().with(("guides-exp", page)), Sense::click()).clicked() {
                            ask = Some((None, 0));
                        }
                    }
                    crate::icons::paint(ui, "ruler", ir, ink);
                }
                // A guide: a little line the way it runs, in the guides' colour.
                Some(i) => {
                    let c = egui::Color32::from_rgba_unmultiplied(self.tab().map(|t| t.doc.look.guide[0]).unwrap_or(0), self.tab().map(|t| t.doc.look.guide[1]).unwrap_or(180), self.tab().map(|t| t.doc.look.guide[2]).unwrap_or(230), 255);
                    let (a, b) = match guides[i].kind() {
                        0 => (ir.left_center(), ir.right_center()),
                        1 => (ir.center_top(), ir.center_bottom()),
                        _ => (ir.left_bottom(), ir.right_top()),
                    };
                    ui.painter().line_segment([a, b], Stroke::new(1.5, c));
                }
            }
            ui.painter().text(egui::pos2(x0 + 38.0, r.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(12.5), ink);
            let er = Rect::from_center_size(egui::pos2(r.right() - 34.0, r.center().y), Vec2::splat(14.0));
            let lr = Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), Vec2::splat(13.0));
            if gi.is_none() {
                crate::icons::paint(ui, if shown { "eye" } else { "eye-off" }, er, pal.muted);
            }
            crate::icons::paint(ui, if locked { "lock" } else { "lock-open" }, lr, if locked { pal.ink } else { pal.faint });
            if gi.is_none() && ui.interact(er.expand(3.0), ui.scope_id().with(("guides-eye", page)), Sense::click()).on_hover_text("Mostrar u ocultar las guías").clicked() {
                ask = Some((None, 1));
            } else if ui.interact(lr.expand(3.0), ui.scope_id().with(("guides-lock", page, gi)), Sense::click()).on_hover_text(if gi.is_none() { "Bloquear o desbloquear las guías de este Lienzo" } else { "Bloquear o desbloquear esta guía" }).clicked() {
                ask = Some((gi, 2));
            } else if resp.double_clicked() && gi.is_some() {
                ask = Some((gi, 3));
            } else if resp.clicked() {
                ask = Some((gi, 0));
            }
        }
        match ask {
            Some((None, 0)) => {
                ui.data_mut(|d| d.insert_temp(open_key, !open));
            }
            Some((None, 1)) => self.settings.guides = !shown,
            Some((None, 2)) => {
                let lock = !all_locked;
                self.edit(if lock { "Bloquear guías" } else { "Desbloquear guías" }, |t| {
                    if let Some(pg) = t.pages_mut().get_mut(page) {
                        for g in &mut pg.guides {
                            g.locked = lock;
                        }
                    }
                });
            }
            Some((Some(i), 0)) => {
                if let Some(t) = self.tab_mut() {
                    t.page = page;
                }
                self.choose_guide(Some((page, i)));
            }
            Some((Some(i), 2)) => self.guide_cmd(page, i, if guides[i].locked { GuideCmd::Unlock } else { GuideCmd::Lock }),
            Some((Some(i), 3)) => self.guide_cmd(page, i, GuideCmd::Edit),
            _ => {}
        }
    }

    /// «Editar líneas guía»: the guides' editor, in its tab beside Estilos (with `chosen` picked).
    pub(crate) fn open_guide_editor(&mut self, chosen: Option<(usize, usize)>) {
        self.guide_ui.editor = true;
        if chosen.is_some() {
            self.choose_guide(chosen);
        }
        self.left_tab = 3;
        self.settings.left_open = true;
    }

    /// «Crear guías a partir de objetos»: a straight line gives a guide along it (at its angle);
    /// any other object one along each edge of its box.
    pub(crate) fn guides_from_objects(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let mut made: Vec<(usize, Guide)> = vec![];
        for n in tab.selected() {
            let Some(page) = tab.page_of(n.id) else { continue };
            for g in guides_for(n) {
                if !made.iter().any(|(p, h)| *p == page && h.same_line(&g)) {
                    made.push((page, g));
                }
            }
        }
        if made.is_empty() {
            self.notify("Elige un objeto: sus guías siguen una línea recta o los bordes de su caja.", now);
            return;
        }
        let all = tab.doc.look.guides_all;
        let mut last = None;
        self.edit("Crear guías a partir de objetos", |t| {
            let n = t.pages().len();
            for (page, g) in &made {
                for pi in (0..n).filter(|pi| all || pi == page) {
                    let pg = &mut t.pages_mut()[pi];
                    if !pg.guides.iter().any(|h| h.same_line(g)) {
                        pg.guides.push(*g);
                        if pi == *page {
                            last = Some((pi, pg.guides.len() - 1));
                        }
                    }
                }
            }
        });
        if last.is_some() {
            self.choose_guide(last);
        }
    }

    /// The guides' editor (its tab beside Estilos): the Lienzo's guides, the chosen one's place
    /// and angle, adding, deleting and locking them, their colour and whether they go to every
    /// Lienzo.
    pub(crate) fn guide_editor(&mut self, ui: &mut egui::Ui) {
        use crate::theme::section;
        let pal = self.pal;
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Líneas guía").font(crate::theme::semibold(13.0)).color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The close button: a small circle with ×.
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                let fill = if resp.hovered() {
                    pal.hover
                } else if pal.dark {
                    Color32::from_white_alpha(18)
                } else {
                    Color32::from_black_alpha(14)
                };
                ui.painter().circle_filled(r.center(), 8.0, fill);
                crate::icons::paint(ui, "x", Rect::from_center_size(r.center(), Vec2::splat(10.0)), if resp.hovered() { pal.ink } else { pal.muted });
                close = resp.tip("Cerrar el editor de guías").clicked();
            });
        });
        if close {
            self.guide_ui.editor = false;
            self.left_tab = 0;
            return;
        }
        let Some(tab) = self.tab() else {
            crate::theme::empty_state(ui, &pal, "Ningún documento abierto", "Abre o crea un documento para ver sus guías");
            return;
        };
        let page = tab.page;
        let Some(pg) = tab.pages().get(page).cloned() else { return };
        let (unit, dpi) = (tab.doc.unit, tab.doc.dpi);
        let k = unit.pts(dpi);
        let z = pg.zero();
        let look0 = tab.doc.look;
        let all = look0.guides_all;
        let n_pages = tab.pages().len();
        let title = if tab.masters_view {
            format!("Guías del maestro «{}»", pg.name)
        } else if n_pages > 1 {
            format!("Guías del Lienzo {}", page + 1)
        } else {
            "Guías del Lienzo".to_string()
        };
        let mut chosen = self.guide_ui.chosen.filter(|(p, i)| *p == page && *i < pg.guides.len()).map(|(_, i)| i);
        let mut toggle_lock: Option<usize> = None;
        let mut add: Option<usize> = None;
        let (mut delete, mut delete_all) = (false, false);
        let mut lock: Option<bool> = None;
        let pos_text = |g: &Guide| {
            let c = g.center();
            let (x, y) = (num((c.x - z.x) / k), num((c.y - z.y) / k));
            match g.kind() {
                0 => format!("Y {y} {}", unit.short()),
                1 => format!("X {x} {}", unit.short()),
                _ => format!("X {x} · Y {y} {}", unit.short()),
            }
        };
        section(ui, &pal, &title, None, |ui| {
            if pg.guides.is_empty() {
                crate::theme::empty_state(ui, &pal, "Este Lienzo no tiene guías", "Arrástralas desde las reglas o añádelas aquí");
            }
            for (i, g) in pg.guides.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                let on = chosen == Some(i);
                if on {
                    ui.painter().rect_filled(r, CornerRadius::same(5), pal.accent_soft);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover);
                }
                // Its kind, drawn as a short line at its own angle.
                let c = egui::pos2(r.left() + 11.0, r.center().y);
                let d = g.dir();
                let dv = Vec2::new(d.x as f32, d.y as f32) * 6.5;
                ui.painter().line_segment([c - dv, c + dv], Stroke::new(1.6, if on { pal.ink } else { pal.muted }));
                let title = if g.name.is_empty() { g.kind_name() } else { g.name.as_str() };
                ui.painter().text(egui::pos2(r.left() + 24.0, r.top() + 10.0), Align2::LEFT_CENTER, title, FontId::proportional(12.5), pal.ink);
                ui.painter().text(egui::pos2(r.left() + 24.0, r.top() + 23.0), Align2::LEFT_CENTER, pos_text(g), FontId::proportional(11.0), pal.muted);
                ui.painter().text(egui::pos2(r.right() - 28.0, r.center().y), Align2::RIGHT_CENTER, format!("{}°", num(g.deg())), FontId::proportional(12.0), pal.muted);
                let lr = Rect::from_center_size(egui::pos2(r.right() - 13.0, r.center().y), Vec2::splat(13.0));
                crate::icons::paint(ui, if g.locked { "lock" } else { "lock-open" }, lr, if g.locked { pal.ink } else { pal.faint });
                let lresp = ui.interact(lr.expand(3.0), ui.scope_id().with(("guide-lock", i)), Sense::click()).tip(if g.locked { "Bloqueada: clic para desbloquearla" } else { "Clic para bloquearla" });
                if lresp.clicked() {
                    toggle_lock = Some(i);
                } else if resp.clicked() {
                    chosen = Some(i);
                }
            }
            ui.add_space(4.0);
            crate::theme::section_title(ui, &pal, "Añadir");
            add = row_buttons(ui, &[("Horizontal", true, "Una guía horizontal por el medio del Lienzo"), ("Vertical", true, "Una guía vertical por el medio del Lienzo"), ("Inclinada", true, "Una guía a 45° por el medio del Lienzo")]);
            ui.add_space(2.0);
            match row_buttons(ui, &[("Eliminar", chosen.is_some(), "Elimina la guía elegida"), ("Eliminar todas", !pg.guides.is_empty(), "Elimina todas las guías de este Lienzo")]) {
                Some(0) => delete = true,
                Some(1) => delete_all = true,
                _ => {}
            }
        });
        let cur = chosen.and_then(|i| pg.guides.get(i).copied());
        let mut rename: Option<GuideName> = None;
        section(ui, &pal, "Guía elegida", None, |ui| {
            // Its name, typed here (kept while it is typed; another guide chosen, or the name
            // changed some other way, shows its own).
            let key = ui.scope_id().with("guide-name");
            let field_id = key.with("field");
            let mut buf: (Option<(usize, usize)>, String) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let now_name = cur.map(|g| g.name.as_str()).unwrap_or("");
            let typing = ui.memory(|m| m.has_focus(field_id));
            let which = chosen.map(|i| (page, i));
            if buf.0 != which || (!typing && buf.1.trim() != now_name) {
                buf = (which, now_name.to_string());
            }
            ui.horizontal(|ui| {
                ui.label("Nombre");
                let field = egui::TextEdit::singleline(&mut buf.1).id(field_id).desired_width(ui.available_width()).hint_text(if cur.is_some() { "Sin nombre" } else { "—" });
                if ui.add_enabled(cur.is_some(), field).tip("Se ve junto a la guía, en su color").changed() {
                    rename = Some(GuideName::new(&buf.1));
                }
            });
            ui.data_mut(|d| d.insert_temp(key, buf));
            let c = cur.map(|g| g.center()).unwrap_or(Point::ZERO);
            let (mut x, mut y, mut deg) = ((c.x - z.x) / k, (c.y - z.y) / k, cur.map(|g| g.deg()).unwrap_or(0.0));
            let suffix = format!(" {}", unit.short());
            let none = cur.is_none();
            let field = |ui: &mut egui::Ui, v: &mut f64, sfx: &str, tip: &str| {
                let n = crate::units::Num::new(v).speed(0.5).max_decimals(2).suffix(sfx);
                let n = if none { n.custom_formatter(|_, _| "—".into()) } else { n };
                crate::theme::num_field!(ui, v, ui.add(n)).tip(tip).changed()
            };
            // A locked guide stays where it is until it's unlocked.
            let fixed = cur.is_some_and(|g| g.locked);
            let changed = ui
                .add_enabled_ui(!none && !fixed, |ui| {
                    let place = "Su punto central, medido desde el punto cero de las reglas";
                    let a = ui
                        .horizontal(|ui| {
                            ui.label("X");
                            let a = field(ui, &mut x, &suffix, place);
                            ui.label("Y");
                            a | field(ui, &mut y, &suffix, place)
                        })
                        .inner;
                    let b = ui
                        .horizontal(|ui| {
                            ui.label("Ángulo");
                            field(ui, &mut deg, "°", "En grados, en sentido contrario a las agujas del reloj: 0° horizontal, 90° vertical")
                        })
                        .inner;
                    a | b
                })
                .inner;
            if let (true, Some(g), Some(i)) = (changed, cur, chosen) {
                let p = Point::new(x * k + z.x, y * k + z.y);
                let new = Guide { locked: g.locked, ..Guide::through(p, deg) };
                self.live_edit("Guía", |t| set_guide(t, page, i, g, new, all));
            }
            ui.add_space(2.0);
            match row_buttons(ui, &[("Bloquear", cur.is_some_and(|g| !g.locked), "No se puede mover ni girar"), ("Desbloquear", cur.is_some_and(|g| g.locked), "Se puede mover y girar otra vez")]) {
                Some(0) => lock = Some(true),
                Some(1) => lock = Some(false),
                _ => {}
            }
        });
        if let (Some(name), Some(g), Some(i)) = (rename, cur, chosen) {
            if name != g.name {
                self.live_edit("Nombre de la guía", |t| name_guide(t, page, i, g, name, all));
            }
        }
        let mut look = look0;
        section(ui, &pal, "Opciones", None, |ui| {
            ui.horizontal(|ui| {
                let mut col = Rgba::from_u8(look.guide);
                if crate::colorui::edit(ui, &mut col) {
                    look.guide = col.to_u8();
                }
                ui.add(egui::Label::new("Color de las guías").wrap());
            });
            crate::theme::checkbox(ui, &mut look.guides_all, "Guías a todos los Lienzos").tip(crate::keys::os("Las que crees, muevas o borres en un Lienzo lo hacen en todos (también con ⌥)"));
        });
        if look != look0 {
            self.live_edit(if look.guides_all != look0.guides_all { "Guías a todos los Lienzos" } else { "Color de las guías" }, |t| t.doc.look = look);
        }
        // A guide chosen in the list (not one kept from before) is chosen along with the objects
        // chosen now.
        let was = self.guide_ui.chosen;
        if chosen.map(|i| (page, i)) != was && chosen.is_some() {
            self.choose_guide(chosen.map(|i| (page, i)));
        } else {
            self.guide_ui.chosen = chosen.map(|i| (page, i));
        }
        if let Some(i) = toggle_lock {
            let locked = pg.guides.get(i).is_some_and(|g| g.locked);
            self.guide_cmd(page, i, if locked { GuideCmd::Unlock } else { GuideCmd::Lock });
        }
        if let (Some(l), Some(i)) = (lock, chosen) {
            self.guide_cmd(page, i, if l { GuideCmd::Lock } else { GuideCmd::Unlock });
        }
        if let (true, Some(i)) = (delete, chosen) {
            self.edit("Eliminar guía", |t| remove_guide(t, page, i, all));
            self.guide_removed(page, i);
        }
        if delete_all {
            self.edit("Eliminar todas las guías", |t| {
                for (pi, p) in t.pages_mut().iter_mut().enumerate() {
                    if all || pi == page {
                        p.guides.clear();
                    }
                }
            });
            self.guide_ui.chosen = None;
            self.guide_ui.turn = None;
        }
        if let Some(kind) = add {
            // Through the middle of the Lienzo, a step further on while that place is taken.
            let mid = Point::new(pg.w / 2.0, pg.h / 2.0);
            // A whole number of the document's units, about 10 points.
            let step = (10.0 / k).round().max(1.0) * k;
            let mut g = Guide::through(mid, [0.0, 90.0, 45.0][kind.min(2)]);
            for _ in 0..200 {
                if !pg.guides.iter().any(|h| h.same_line(&g)) {
                    break;
                }
                g = g.moved_to(g.center() + if kind == 1 { kurbo::Vec2::new(step, 0.0) } else { kurbo::Vec2::new(0.0, step) });
            }
            let mut idx = None;
            self.edit("Añadir guía", |t| {
                for (pi, p) in t.pages_mut().iter_mut().enumerate() {
                    if pi == page {
                        p.guides.push(g);
                        idx = Some(p.guides.len() - 1);
                    } else if all && !p.guides.iter().any(|h| h.same_line(&g)) {
                        p.guides.push(g);
                    }
                }
            });
            if let Some(i) = idx {
                self.choose_guide(Some((page, i)));
            }
        }
    }
}

/// Buttons of equal width side by side (label, whether it can act, pop-up help): the one clicked.
fn row_buttons(ui: &mut egui::Ui, items: &[(&str, bool, &str)]) -> Option<usize> {
    let gap = 4.0;
    let n = items.len().max(1) as f32;
    let w = ((ui.available_width() - gap * (n - 1.0)) / n).floor().max(40.0);
    let mut hit = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, (label, on, tip)) in items.iter().enumerate() {
            let b = egui::Button::new(RichText::new(*label).size(12.0)).min_size(Vec2::new(w, 22.0));
            if ui.add_enabled(*on, b).tip(*tip).clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}

/// The turning arrow (an arc with an arrow at each end) across `n`: a rotation handle's, and the
/// pointer's while it turns a guide.
fn turn_glyph(painter: &egui::Painter, c: Pos2, n: Vec2, r: f32, col: Color32) {
    let a0 = n.y.atan2(n.x);
    let arc: Vec<Pos2> = (0..=12).map(|k| a0 - 0.95 + 1.9 * k as f32 / 12.0).map(|a| c + Vec2::new(a.cos(), a.sin()) * r).collect();
    let s = Stroke::new(1.5, col);
    let k = r / 8.5;
    for (tip, a, dir) in [(arc[0], a0 - 0.95, -1.0f32), (arc[12], a0 + 0.95, 1.0)] {
        // The arrow points along the arc, away from its middle.
        let t = Vec2::new(-a.sin(), a.cos()) * dir;
        let nn = Vec2::new(a.cos(), a.sin());
        painter.add(Shape::line(vec![tip - t * 4.0 * k + nn * 3.0 * k, tip, tip - t * 4.0 * k - nn * 3.0 * k], s));
    }
    painter.add(Shape::line(arc, s));
}

impl App {
    /// Checks shown in pictures: YADESIGN_TEST=guiderot (a guide double-clicked, then turned by
    /// a handle), =guidemenu (a guide's menu), =guideeditor (the editor, an inclined guide chosen),
    /// =guideline (a guide made from a slanted line), =guidefont (Font mode's glyphs side by side
    /// with their guides), =guideobjmenu (the Objeto menu as drawn in the window, nothing chosen),
    /// =guidectx (the menu of a chosen object), =guidenames (named guides, one of them chosen in
    /// the editor) and =guidedeselect (the inclined guide chosen in the editor, then a click on an
    /// empty spot of the Lienzo).
    pub(crate) fn guide_test_step(&mut self, ctx: &egui::Context) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        if !matches!(test.as_str(), "guiderot" | "guidemenu" | "guideeditor" | "guideline" | "guidefont" | "guideobjmenu" | "guidectx" | "guidenames" | "guidedeselect") {
            return;
        }
        use egui::{Event, Modifiers, PointerButton};
        let f = self.frame_no;
        let button = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        if test == "guidefont" {
            if f == 10 {
                self.open_sample(crate::app::Persona::Font);
                self.set_persona(crate::app::Persona::Font);
            }
            if f == 30 {
                // A few glyphs side by side, with their guides.
                if let Some(t) = self.tab_mut() {
                    t.page = 7.min(t.pages().len().saturating_sub(1));
                    let (r, p) = (t.view_rect, t.page);
                    crate::canvas::fit_page(t, r, p);
                    let z = t.zoom * 0.42;
                    crate::canvas::set_zoom_center(t, z);
                }
            }
            return;
        }
        if f == 15 {
            self.set_tool(Tool::Move);
            if let Some(t) = self.tab_mut() {
                let page = t.page;
                if let Some(p) = t.pages_mut().get_mut(page) {
                    let (w, h) = (p.w, p.h);
                    p.guides.push(Guide { at: h * 0.5, ..Guide::new(true, w * 0.3) });
                    p.guides.push(Guide { at: w * 0.5, ..Guide::new(false, h * 0.18) });
                    p.guides.push(Guide::through(Point::new(w * 0.55, h * 0.55), 30.0));
                    p.guides.push(Guide { locked: true, at: w * 0.5, ..Guide::new(false, h * 0.9) });
                }
                t.touch();
            }
        }
        let Some(page) = self.tab().map(|t| t.page) else { return };
        let screen = |app: &App, p: Point| app.tab().map(|t| crate::canvas::page_to_screen(t, app.canvas_rect, page, p)).unwrap_or(Pos2::ZERO);
        let slanted = self.tab().and_then(|t| t.pages().get(page)).and_then(|p| p.guides.iter().position(|g| g.inclined()));
        match test.as_str() {
            "guiderot" => {
                // A double click on the inclined guide, then its first handle turned 25° further.
                let Some(g) = slanted.and_then(|i| self.guide(page, i)) else { return };
                let at = screen(self, g.center() + g.dir() * 40.0);
                match f {
                    40 => self.pending_events.push(Event::PointerMoved(at)),
                    42 => self.pending_events.push(button(at, PointerButton::Primary, true)),
                    43 => self.pending_events.extend([button(at, PointerButton::Primary, false), button(at, PointerButton::Primary, true), button(at, PointerButton::Primary, false)]),
                    _ => {}
                }
                let Some((c, hs)) = self.guide_ui.turn.and_then(|t| self.turn_points(&t)) else { return };
                let from = ctx.data(|d| d.get_temp::<Pos2>(egui::Id::unique("guide-test-handle"))).unwrap_or(hs[0]);
                let arc = |k: f32| {
                    let a = -(25f32.to_radians()) * k;
                    let v = from - c;
                    c + Vec2::new(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos())
                };
                match f {
                    60 => {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("guide-test-handle"), hs[0]));
                        self.pending_events.push(Event::PointerMoved(hs[0]));
                    }
                    62 => self.pending_events.push(button(from, PointerButton::Primary, true)),
                    63..=90 => self.pending_events.push(Event::PointerMoved(arc((f - 62) as f32 / 28.0))),
                    92 => self.pending_events.push(button(arc(1.0), PointerButton::Primary, false)),
                    _ => {}
                }
            }
            "guidemenu" => {
                // A right click on the vertical guide.
                let Some(g) = self.guide(page, 0) else { return };
                let at = screen(self, Point::new(g.pos, g.at * 0.7));
                match f {
                    40 => self.pending_events.push(Event::PointerMoved(at)),
                    42 => self.pending_events.push(button(at, PointerButton::Secondary, true)),
                    43 => self.pending_events.push(button(at, PointerButton::Secondary, false)),
                    _ => {}
                }
            }
            "guideeditor" if f == 20 => self.open_guide_editor(slanted.map(|i| (page, i))),
            "guidenames" if f == 20 => {
                // Each guide named, and one more inclined the other way; the vertical one chosen.
                if let Some(t) = self.tab_mut() {
                    if let Some(p) = t.pages_mut().get_mut(page) {
                        let (w, h) = (p.w, p.h);
                        p.guides.push(Guide::through(Point::new(w * 0.5, h * 0.62), 125.0));
                        let names = ["Columna", "Cabecera", "Diagonal", "Pie", "Contradiagonal"];
                        for (g, n) in p.guides.iter_mut().zip(names) {
                            g.name = GuideName::new(n);
                        }
                    }
                    t.touch();
                }
                self.open_guide_editor(Some((page, 0)));
            }
            "guidedeselect" => {
                let Some((w, h)) = self.tab().and_then(|t| t.pages().get(page)).map(|p| (p.w, p.h)) else { return };
                let empty = screen(self, Point::new(w * 0.18, h * 0.975));
                match f {
                    20 => self.open_guide_editor(slanted.map(|i| (page, i))),
                    40 => self.pending_events.push(Event::PointerMoved(empty)),
                    42 => self.pending_events.push(button(empty, PointerButton::Primary, true)),
                    43 => self.pending_events.push(button(empty, PointerButton::Primary, false)),
                    _ => {}
                }
            }
            "guideobjmenu" => {
                // Nothing chosen: «Crear guías a partir de objetos» dimmed, «Editar líneas guía» last.
                if f == 20 {
                    if let Some(t) = self.tab_mut() {
                        t.sel.clear();
                    }
                }
                if f >= 30 {
                    let model = self.menu_model();
                    if let Some((_, items)) = model.iter().find(|(t, _)| t == "Objeto") {
                        let mut chosen = None;
                        egui::Area::new(egui::Id::unique("guide-test-menu")).order(egui::Order::Foreground).fixed_pos(egui::pos2(470.0, 40.0)).show(ctx, |ui| {
                            egui::Frame::menu(ui.style()).show(ui, |ui| {
                                ui.set_width(290.0);
                                crate::menus::draw_menu_items(ui, items, &mut chosen);
                            });
                        });
                    }
                }
            }
            "guidectx" => {
                // A right click on the chosen object (its menu ends with «Crear guías a partir de
                // objetos»).
                let Some(at) = self.tab().and_then(|t| t.selected().first().and_then(|n| n.box_page_bounds())).map(|r| screen(self, r.center())) else { return };
                match f {
                    40 => self.pending_events.push(Event::PointerMoved(at)),
                    42 => self.pending_events.push(button(at, PointerButton::Secondary, true)),
                    43 => self.pending_events.push(button(at, PointerButton::Secondary, false)),
                    _ => {}
                }
            }
            "guideline" if f == 20 => {
                // A straight line drawn at a slant and chosen: «Crear guías a partir de objetos».
                let Some(t) = self.tab_mut() else { return };
                let (w, h) = t.pages().get(page).map(|p| (p.w, p.h)).unwrap_or((595.0, 842.0));
                if let Some(p) = t.pages_mut().get_mut(page) {
                    p.guides.retain(|g| !g.inclined());
                }
                let id = t.doc.new_id();
                let line = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(w * 0.12, h * 0.66), PNode::corner(w * 0.78, h * 0.42)], closed: false }] };
                t.insert(page, Node::new(id, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(line), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0xE4007C), 3.0), xf: Xf::default(), frame: false })));
                t.sel = vec![id];
                self.action(Action::GuidesFromObjects, ctx);
                let chosen = self.guide_ui.chosen;
                self.open_guide_editor(chosen);
            }
            _ => {}
        }
    }
}

/// The checks of --selftest: inclined guides found and snapped to, older documents' guides,
/// guides made from objects, and each glyph's guides once in Font mode.
pub fn self_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    // Geometry: a guide at 30° through (100, 100).
    let g = Guide::through(Point::new(100.0, 100.0), 30.0);
    let along = Point::new(100.0, 100.0) + g.dir() * 50.0;
    let off = along + kurbo::Vec2::new(-g.dir().y, g.dir().x) * 5.0;
    let geom = g.inclined() && (g.deg() - 30.0).abs() < 1e-9 && g.dist(along) < 1e-9 && (g.dist(off) - 5.0).abs() < 1e-9 && g.nearest(off).distance(along) < 1e-9;
    let v = Guide::through(Point::new(5.0, 7.0), 90.0);
    let straight = !v.inclined() && v.vertical && v.pos == 5.0 && Guide::through(Point::new(5.0, 7.0), 180.0) == Guide { at: 5.0, ..Guide::new(false, 7.0) } && (Guide::through(Point::ZERO, 135.0).angle - 45.0).abs() < 1e-9;
    let moved = g.transformed(Affine::translate((10.0, -20.0)));
    let kept = (moved.deg() - 30.0).abs() < 1e-9 && moved.dist(Point::new(110.0, 80.0)) < 1e-9 && g.same_line(&g.moved_to(along)) && !g.same_line(&moved);
    // On the Lienzo: a click beside the guide finds it, and a point or a box near it snaps onto it.
    let mut doc = crate::sample::sample_document();
    doc.pages[0].guides = vec![g, Guide::new(true, 50.0)];
    let mut tab = DocTab::new(doc, None);
    tab.zoom = 1.0;
    tab.pan = Vec2::ZERO;
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 900.0));
    let a = crate::canvas::xf_to_screen(&tab, view, 0);
    let click = a * off.midpoint(along);
    let hit = guide_on_screen(a, &g, guide_zone(&tab, 0), view).is_some_and(|(s, e)| seg_dist(Pos2::new(click.x as f32, click.y as f32), s, e) <= 3.0);
    let opts = crate::tools::SnapOpts { nodes: false, smooth: false, bounds: false, corners: false, centers: false, paths: false, crossings: false, align: false, page: false, margins: false, ..Default::default() };
    let targets = crate::tools::snap_targets(&tab, 0, &[], &opts, false);
    let snapped = targets.snap(along + kurbo::Vec2::new(0.0, 3.0), 6.0, None);
    let snap_ok = g.dist(snapped.at) < 1e-6 && snapped.kind == Some(crate::snapping::SnapKind::Guide);
    let moving = kurbo::Rect::from_center_size(along + kurbo::Vec2::new(0.0, 4.0), (10.0, 10.0));
    let (dv, _, _, kind) = targets.moved_ex(moving, kurbo::Vec2::ZERO, 6.0);
    let m = moving + dv;
    let box_ok = kind == Some(crate::snapping::SnapKind::Guide) && [Point::new(m.x0, m.y0), Point::new(m.x1, m.y0), Point::new(m.x1, m.y1), Point::new(m.x0, m.y1), m.center()].iter().any(|p| g.dist(*p) < 1e-6);
    out.push((format!("guías inclinadas: ángulo y distancia {geom}, rectas a 0° y 90° {straight}, movidas con el Lienzo {kept}, un clic al lado la encuentra {hit}, un punto cerca se ajusta a ella {snap_ok} y una caja también {box_ok}"), geom && straight && kept && hit && snap_ok && box_ok));
    // Documents saved before: guides of only `vertical` and `pos` open as they were; the new ones
    // keep their angle, centre point and lock; straight ones are written as before.
    let old: Option<Page> = serde_json::from_str(r#"{"id":1,"name":"P","w":100.0,"h":80.0,"layers":[],"master":null,"bg":null,"margins":[0.0,0.0,0.0,0.0],"columns":1,"gutter":0.0,"guides":[{"vertical":true,"pos":150.0},{"vertical":false,"pos":40.0}]}"#).ok();
    let old_ok = old.is_some_and(|p| p.guides == vec![Guide::new(true, 150.0), Guide::new(false, 40.0)]);
    let new = Guide { locked: true, ..g };
    let back: Option<Guide> = serde_json::to_string(&new).ok().and_then(|s| serde_json::from_str(&s).ok());
    let plain = serde_json::to_string(&Guide::new(false, 3.0)).unwrap_or_default();
    let same = back == Some(new) && plain == r#"{"vertical":false,"pos":3.0}"#;
    out.push((format!("guías de documentos anteriores: se abren igual {old_ok}; las inclinadas y bloqueadas se guardan y las rectas como antes {same}"), old_ok && same));
    // Guides from objects: a slanted line gives one along it; a rectangle the edges of its box.
    let line = Node::new(1, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: vec![SubPath { nodes: vec![PNode::corner(10.0, 110.0), PNode::corner(110.0, 10.0)], closed: false }] }), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 1.0), xf: Xf::default(), frame: false }));
    let lg = guides_for(&line);
    let line_ok = lg.len() == 1 && (lg[0].deg() - 45.0).abs() < 1e-9 && lg[0].dist(Point::new(10.0, 110.0)) < 1e-9;
    let rect = Node::new(2, "R", Kind::Shape(ShapeData { geom: Geom::Rect { w: 40.0, h: 20.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(10.0, 30.0), frame: false }));
    let rg = guides_for(&rect);
    let xs: Vec<f64> = rg.iter().filter(|g| g.vertical).map(|g| g.pos).collect();
    let ys: Vec<f64> = rg.iter().filter(|g| !g.vertical).map(|g| g.pos).collect();
    let rect_ok = rg.len() == 4 && rg.iter().all(|g| !g.inclined()) && xs == vec![10.0, 50.0] && ys == vec![30.0, 50.0];
    out.push((format!("guías a partir de objetos: una línea da su guía inclinada {line_ok}; un rectángulo, los bordes de su caja {rect_ok} ({xs:?} {ys:?})"), line_ok && rect_ok));
    // Font mode: each glyph's guides once, however often they're put right, with the metrics
    // changed, with copies left over and with two metrics at one height.
    let mut font = crate::fontmode::new_font_document("Prueba", "ABx");
    let count = |d: &Document| d.pages.iter().map(|p| p.guides.len()).collect::<Vec<_>>();
    let first = count(&font);
    for _ in 0..5 {
        crate::fontmode::sync_guides(&mut font, None);
    }
    let steady = count(&font) == first && first.iter().all(|n| *n == 5);
    let before = font.font.as_deref().cloned().unwrap_or_default();
    if let Some(fp) = font.font.as_deref_mut() {
        fp.x_height = 520.0;
    }
    crate::fontmode::sync_guides(&mut font, Some(&before));
    crate::fontmode::sync_guides(&mut font, Some(&before));
    let asc = font.font.as_deref().map(|f| f.ascender).unwrap_or(0.0);
    let moved_ok = count(&font) == first && font.pages[0].guides.iter().any(|g| (g.pos - (asc - 520.0)).abs() < 1e-9) && !font.pages[0].guides.iter().any(|g| (g.pos - (asc - 500.0)).abs() < 1e-9);
    let copy = font.pages[1].guides[0];
    font.pages[1].guides.push(copy);
    font.pages[1].guides.push(Guide::new(false, 77.0));
    crate::fontmode::sync_guides(&mut font, None);
    let copies_ok = font.pages[1].guides.len() == 6 && font.pages[1].guides.iter().filter(|g| g.same_line(&copy)).count() == 1;
    let was = font.font.as_deref().cloned().unwrap_or_default();
    if let Some(f) = font.font.as_deref_mut() {
        f.x_height = 0.0;
    }
    crate::fontmode::sync_guides(&mut font, Some(&was));
    let shared_ok = font.pages[0].guides.len() == 4;
    out.push((format!("Font: las guías de cada glifo una sola vez al ponerlas al día {steady}, al cambiar las métricas {moved_ok}, sin copias {copies_ok} y con dos métricas a la misma altura {shared_ok} ({first:?})"), steady && moved_ok && copies_ok && shared_ok));
    out.push(font_guide_names());
    out.push(deselect_check());
    out.push(name_label_check());
    out
}

/// Font mode's metric guides are named, from the top, Ascendente, Altura de mayúsculas, Altura de
/// X, Línea base and Descendente, at their heights, each once; they follow the metrics; an older
/// document's unnamed ones get their names.
fn font_guide_names() -> (String, bool) {
    let named = |p: &Page| p.guides.iter().map(|g| (g.name.as_str(), g.pos)).collect::<Vec<_>>();
    let mut font = crate::fontmode::new_font_document("Prueba", "ABx");
    let fp = font.font.as_deref().cloned().unwrap_or_default();
    let (asc, h) = (fp.ascender, fp.ascender - fp.descender);
    let want = vec![("Ascendente", 0.0), ("Altura de mayúsculas", asc - fp.cap_height), ("Altura de X", asc - fp.x_height), ("Línea base", asc), ("Descendente", h)];
    let new_ok = font.pages.iter().all(|p| named(p) == want);
    // An older document: its three unnamed guides (baseline, x-height, cap height) and one of the
    // person's own, at 77.
    for p in &mut font.pages {
        p.guides = vec![Guide::new(false, asc), Guide::new(false, asc - fp.x_height), Guide::new(false, asc - fp.cap_height), Guide::new(false, 77.0)];
    }
    crate::fontmode::sync_guides(&mut font, None);
    crate::fontmode::sync_guides(&mut font, None);
    let mut with_own = want.clone();
    with_own.push(("", 77.0));
    let old_ok = font.pages.iter().all(|p| named(p) == with_own);
    // The x-height changes: its guide follows, once, with its name.
    let before = font.font.as_deref().cloned().unwrap_or_default();
    if let Some(f) = font.font.as_deref_mut() {
        f.x_height = 450.0;
    }
    crate::fontmode::sync_guides(&mut font, Some(&before));
    let follows = font.pages.iter().all(|p| p.guides.iter().filter(|g| g.name.as_str() == "Altura de X").map(|g| g.pos).collect::<Vec<_>>() == vec![asc - 450.0] && p.guides.len() == 6);
    let ok = new_ok && old_ok && follows;
    (format!("Font: las guías Ascendente, Altura de mayúsculas, Altura de X, Línea base y Descendente con su nombre y su altura {new_ok}; las de un documento anterior reciben su nombre una sola vez {old_ok}; siguen a las métricas {follows}"), ok)
}

/// A chosen guide shows in the editing colour while the guides' editor shows; a press elsewhere
/// on the Lienzo, other objects chosen or another document in front let it go, back to its own
/// colour.
fn deselect_check() -> (String, bool) {
    let mut gu = GuideUi::default();
    gu.choose(Some((0, 1)), 0, &[]);
    let chosen = gu.edited((0, 1), true, None) && !gu.edited((0, 0), true, None) && !gu.edited((0, 1), false, None);
    gu.pressed(true);
    let pressed_on_it = gu.edited((0, 1), true, None);
    gu.pressed(false);
    let press_elsewhere = !gu.edited((0, 1), true, None);
    gu.choose(Some((0, 1)), 0, &[]);
    gu.watch(0, &[]);
    let kept = gu.edited((0, 1), true, None);
    gu.watch(0, &[42]);
    let other_object = !gu.edited((0, 1), true, None);
    gu.choose(Some((0, 1)), 0, &[42]);
    gu.turn = Some(Turn { page: 0, index: 1, g: Guide::new(true, 10.0), pivot: Point::ZERO });
    gu.watch(1, &[42]);
    let other_doc = !gu.edited((0, 1), true, gu.turn.map(|t| (t.page, t.index)));
    let ok = chosen && pressed_on_it && press_elsewhere && kept && other_object && other_doc;
    (format!("guía elegida en el color de edición {chosen}; vuelve a su color con un clic en el Lienzo {press_elsewhere} (no en ella {pressed_on_it}), al elegir otro objeto {other_object} u otro documento {other_doc}, y no sin motivo {kept}"), ok)
}

/// A named guide's name: above a horizontal guide from its left end; on a vertical one's left,
/// read from the bottom up; above an inclined one from its left end, read along it (leaning
/// either way). Guides show on their Lienzo only: their stretch on screen stays on it, and one off
/// it doesn't show.
fn name_label_check() -> (String, bool) {
    let mut doc = crate::sample::sample_document();
    let (w, h) = (doc.pages[0].w, doc.pages[0].h);
    let named = |g: Guide, n: &str| Guide { name: GuideName::new(n), ..g };
    doc.pages[0].guides = vec![
        named(Guide { at: w / 2.0, ..Guide::new(false, h * 0.3) }, "Horizontal"),
        named(Guide { at: h / 2.0, ..Guide::new(true, w * 0.4) }, "Vertical"),
        named(Guide::through(Point::new(w * 0.5, h * 0.5), 30.0), "Diagonal"),
        named(Guide::through(Point::new(w * 0.5, h * 0.6), 120.0), "Diagonal izquierda"),
        named(Guide::new(false, -40.0), "Fuera"),
    ];
    let mut tab = DocTab::new(doc, None);
    tab.zoom = 0.5;
    tab.pan = Vec2::ZERO;
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1000.0));
    let a = crate::canvas::xf_to_screen(&tab, view, 0);
    let zone = guide_zone(&tab, 0);
    let page = a.transform_rect_bbox(zone);
    let inside = |p: Pos2| p.x as f64 >= page.x0 - 0.5 && p.x as f64 <= page.x1 + 0.5 && p.y as f64 >= page.y0 - 0.5 && p.y as f64 <= page.y1 + 0.5;
    let size = Vec2::new(60.0, 13.0);
    let guides = tab.pages()[0].guides.clone();
    let mut wrong = vec![];
    for g in &guides {
        let Some((s, e)) = guide_on_screen(a, g, zone, view) else {
            if g.name.as_str() != "Fuera" {
                wrong.push(format!("{} no se ve", g.name.as_str()));
            }
            continue;
        };
        if g.name.as_str() == "Fuera" || !inside(s) || !inside(e) {
            wrong.push(format!("{} fuera del Lienzo", g.name.as_str()));
        }
        let (pos, angle) = name_place(g, s, e, size);
        let c = name_corners(pos, angle, size);
        // The guide's height on screen where `p` is across it (y at p.x), and its x where p is
        // (x at p.y).
        let y_at = |p: Pos2| s.y + (e.y - s.y) * (p.x - s.x) / (e.x - s.x);
        let good = match g.kind() {
            0 => c.iter().all(|p| p.y < s.y - 1.0) && (c[0].x - s.x.min(e.x) - 5.0).abs() < 0.5 && angle == 0.0,
            1 => c.iter().all(|p| p.x < s.x - 1.0) && c[1].y < c[0].y && (c[3].y - s.y.max(e.y) + 5.0).abs() < 0.5,
            _ => {
                let left = if s.x <= e.x { s } else { e };
                c.iter().all(|p| p.y < y_at(*p) - 1.0) && c[1].x > c[0].x && c[3].distance(left) < 8.0
            }
        };
        if !good {
            wrong.push(format!("{} mal puesto", g.name.as_str()));
        }
    }
    let off = !crosses(&guides[4], zone) && crosses(&guides[0], zone);
    // A name never goes past its guide's stretch (in a real egui, without a window): whole on a
    // long one, cut short on a short one, left out on a sliver.
    let fits = {
        let ctx = egui::Context::default();
        let mut widths = (0.0, 0.0, false);
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let at = |len: f32| name_galley(ui.painter(), "Altura de mayúsculas", Pos2::ZERO, Pos2::new(len, 0.0), Color32::WHITE);
                widths = (at(400.0).map_or(0.0, |g| g.size().x), at(60.0).map_or(0.0, |g| g.size().x), at(20.0).is_none());
            });
            // No window takes the font textures: they are let go on purpose.
            out.textures_delta.clear();
        }
        let (whole, short, sliver) = widths;
        whole > 60.0 && short > 0.0 && short <= 50.5 && sliver
    };
    let ok = wrong.is_empty() && off && fits;
    (format!("guías con nombre: sobre la horizontal, a la izquierda de la vertical de abajo arriba, sobre las inclinadas desde su izquierda; las guías solo en su Lienzo {off}; el nombre no pasa de lo que se ve de su guía {fits} ({})", if wrong.is_empty() { "bien".to_string() } else { wrong.join(", ") }), ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_turn_and_stay_straight() {
        let g = Guide::through(Point::new(10.0, 20.0), 60.0);
        assert!(g.inclined() && g.vertical);
        assert!((g.deg() - 60.0).abs() < 1e-9);
        assert!(g.dist(Point::new(10.0, 20.0)) < 1e-9);
        let h = Guide::through(g.nearest(Point::new(10.0, 20.0)), 0.0);
        assert!(!h.inclined() && !h.vertical && (h.pos - 20.0).abs() < 1e-9);
        assert!(Guide::new(true, 5.0).same_line(&Guide { at: 99.0, ..Guide::new(true, 5.0) }));
        let z = clip(Point::new(0.0, 5.0), kurbo::Vec2::new(1.0, 0.0), kurbo::Rect::new(-10.0, 0.0, 10.0, 10.0), f64::NEG_INFINITY, f64::INFINITY);
        assert_eq!(z, Some((Point::new(-10.0, 5.0), Point::new(10.0, 5.0))));
    }

    #[test]
    fn checks_pass() {
        for (name, ok) in self_checks() {
            assert!(ok, "{name}");
        }
    }
}
