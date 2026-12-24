//! Artistic text in node editing (the Node tool with one artistic text chosen): a node under each
//! of its characters. A click on one chooses it (⇧ adds it or takes it out), a box drawn from off
//! them chooses those in it, a drag moves the chosen ones (⇧: in steps of 5°), and a double click
//! on one's node shows its own box, whose handles scale it, turn it (beside a corner) and slant it
//! (beside a side's middle): that character alone. Where each character went is kept in its format
//! (`CharFmt::place`, set by src/compose.rs), so the text stays text — drawn, exported and edited
//! with its characters where they were put.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::tools::{HandleZone, Tool};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use kurbo::{Affine, Point};
use std::cell::RefCell;

/// A character of the text: its paragraph and where it is in it.
pub type CharKey = (usize, usize);

/// What a press on the text's characters holds while the button is down.
#[derive(Clone, Debug)]
enum Grab {
    /// The chosen characters moved from `start` (page units), with their places when it began;
    /// `moved` once they went anywhere (one step to undo). `click`: the character pressed, chosen
    /// alone (or, with ⇧, taken out) when the button is let go where it went down.
    Move { page: usize, start: Point, orig: Vec<(CharKey, Option<[f64; 6]>)>, moved: bool, click: Option<(CharKey, bool)> },
    /// A handle of the boxed character's box, from `start`, with its place then.
    Handle { page: usize, zone: HandleZone, start: Point, orig: Option<[f64; 6]>, moved: bool },
    /// A box choosing characters (page units); with ⇧ they're added to those chosen.
    Marquee { page: usize, start: Point, cur: Point, add: bool },
}

#[derive(Default)]
struct State {
    /// The text whose characters these are.
    text: u64,
    chosen: Vec<CharKey>,
    /// The character whose box shows (a double click on its node).
    boxed: Option<CharKey>,
    grab: Option<Grab>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// A character as its text sets it: its key, where it starts on its baseline (the text's units),
/// how it's placed about there, and its box before that (across its advance, up and down its
/// line).
#[derive(Clone, Copy, Debug)]
struct Spot {
    key: CharKey,
    origin: Point,
    place: Affine,
    b: kurbo::Rect,
}

impl Spot {
    /// The character's own units (its box's) → the text's.
    fn frame(&self) -> Affine {
        Affine::translate(self.origin.to_vec2()) * self.place
    }
}

/// How far under where a character starts its node shows (screen points).
const NODE_DROP: f64 = 7.0;

/// The characters of text `id` as its layout sets them (those that show: no spaces or breaks).
fn spots(tab: &DocTab, id: u64) -> Vec<Spot> {
    let Some(Node { kind: Kind::Text(t), .. }) = tab.doc.get(id) else { return vec![] };
    let (Some(story), Some(fl)) = (tab.doc.story(t.story), tab.layouts.get(&t.story).and_then(|l| l.frame(id))) else { return vec![] };
    let mut out = vec![];
    for l in &fl.lines {
        let Some(p) = story.paras.get(l.para) else { continue };
        let chars: Vec<char> = p.text.chars().collect();
        for k in l.start..l.end.min(chars.len()) {
            if chars[k].is_whitespace() || chars[k].is_control() {
                continue;
            }
            let (Some(&x0), Some(&x1)) = (l.carets.get(k - l.start), l.carets.get(k - l.start + 1)) else { continue };
            let place = p.fmt_at(k).place.map(Affine::new).unwrap_or(Affine::IDENTITY);
            out.push(Spot { key: (l.para, k), origin: Point::new(x0, l.baseline), place, b: kurbo::Rect::new(0.0, l.top - l.baseline, (x1 - x0).max(1.0), l.bottom - l.baseline) });
        }
    }
    out
}

/// The text edited by its characters: one artistic text chosen alone with the Node tool, set in
/// lines (not on a path, nor bent) — its id, its page and its units → the page.
fn edited(app: &App) -> Option<(u64, usize, Affine)> {
    if app.tool() != Tool::Node {
        return None;
    }
    let tab = app.tab()?;
    let [id] = *tab.sel.as_slice() else { return None };
    let n = tab.doc.get(id)?;
    let Kind::Text(t) = &n.kind else { return None };
    if !matches!(t.kind, TextKind::Artistic) || t.opts.path.is_some() || n.vfx.warps() || n.locked {
        return None;
    }
    Some((id, tab.page_of(id)?, t.xf.a()))
}

/// Where a character's node shows (`s2p`: the text's units → the screen): a little under where it
/// starts on its baseline, moved and turned with it.
fn node_pos(s2p: Affine, sp: &Spot) -> Pos2 {
    let f = s2p * sp.frame();
    let o = f * Point::ZERO;
    let down = f * Point::new(0.0, 1.0) - o;
    let d = if down.hypot() > 1e-9 { down / down.hypot() } else { kurbo::Vec2::new(0.0, 1.0) };
    let p = o + d * NODE_DROP;
    Pos2::new(p.x as f32, p.y as f32)
}

/// The character whose node is under `pos` (the nearest).
fn node_at(all: &[Spot], s2p: Affine, pos: Pos2) -> Option<CharKey> {
    all.iter().map(|s| (s.key, node_pos(s2p, s).distance(pos))).filter(|(_, d)| *d <= 7.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
}

/// The place of character `key` of text `id`.
fn place_of(tab: &DocTab, id: u64, key: CharKey) -> Option<[f64; 6]> {
    let Some(Node { kind: Kind::Text(t), .. }) = tab.doc.get(id) else { return None };
    let p = tab.doc.story(t.story)?.paras.get(key.0)?;
    (key.1 < p.len()).then(|| p.fmt_at(key.1).place).flatten()
}

/// Puts `place` on character `key` of text `id` (none: where the text sets it).
fn set_place(tab: &mut DocTab, id: u64, key: CharKey, place: Option<[f64; 6]>) {
    let Some(story) = tab.doc.get(id).and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None }) else { return };
    let Some(p) = tab.doc.story_mut(story).and_then(|s| s.paras.get_mut(key.0)) else { return };
    if key.1 < p.len() {
        p.format_range(key.1, key.1 + 1, &|f| f.place = place);
    }
}

/// A place as it's kept: none where the text sets the character.
fn kept(m: Affine) -> Option<[f64; 6]> {
    let c = m.as_coeffs();
    let id = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    c.iter().zip(id).any(|(a, b)| (a - b).abs() > 1e-9).then_some(c)
}

/// The pointer for slanting: two arrows side by side, pointing opposite ways along the side.
fn skew_glyph(painter: &egui::Painter, c: Pos2, along: Vec2, col: Color32) {
    let across = Vec2::new(-along.y, along.x);
    for (w, k) in [(3.2, Color32::WHITE), (1.4, col)] {
        for s in [-1.0f32, 1.0] {
            let base = c + across * 3.0 * s;
            let (a, b) = (base - along * 7.0, base + along * 7.0);
            let tip = if s < 0.0 { b } else { a };
            let back = if s < 0.0 { -along } else { along };
            painter.line_segment([a, b], Stroke::new(w, k));
            painter.line_segment([tip + back * 3.5 + across * 2.5 * s, tip], Stroke::new(w, k));
        }
    }
}

impl App {
    /// Each frame (src/app.rs): the characters chosen go when the text isn't edited by them any
    /// more, and those it no longer has.
    pub(crate) fn char_nodes_frame(&mut self) {
        let now = edited(self).map(|e| e.0);
        let keys: Vec<CharKey> = match (now, self.tab()) {
            (Some(id), Some(tab)) => spots(tab, id).iter().map(|s| s.key).collect(),
            _ => vec![],
        };
        with(|s| {
            if now != Some(s.text) {
                *s = State { text: now.unwrap_or(0), ..State::default() };
            } else if s.grab.is_none() {
                s.chosen.retain(|k| keys.contains(k));
                if s.boxed.is_some_and(|b| !keys.contains(&b)) {
                    s.boxed = None;
                }
            }
        });
    }

    /// A press with the Node tool (src/interact.rs) while an artistic text is edited by its
    /// characters: on the boxed character's handles, on a character's node (chosen, ready to
    /// move), or anywhere else (a box to choose characters; a click lets them go). True when the
    /// press is theirs.
    pub(crate) fn char_nodes_press(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some((id, page, xf)) = edited(self) else { return false };
        self.drag = crate::tools::Drag::None;
        let Some(tab) = self.tab() else { return false };
        let s2p = crate::canvas::xf_to_screen(tab, self.canvas_rect, page) * xf;
        let all = spots(tab, id);
        let start = self.to_page(page, pos);
        let (chosen, boxed) = with(|s| (s.chosen.clone(), s.boxed));
        // The boxed character's handles.
        if let Some(sp) = boxed.and_then(|k| all.iter().find(|s| s.key == k)) {
            let corners = crate::tools::box_corners(s2p * sp.frame(), sp.b);
            if let Some(zone) = crate::tools::handle_zone(&corners, pos) {
                let orig = place_of(tab, id, sp.key);
                with(|s| s.grab = Some(Grab::Handle { page, zone, start, orig, moved: false }));
                return true;
            }
        }
        if let Some(key) = node_at(&all, s2p, pos) {
            let on = chosen.contains(&key);
            let mut now = chosen;
            let mut click = None;
            if mods.shift {
                // ⇧ on a chosen one: a click takes it out, a drag moves it with the others.
                if on {
                    click = Some((key, true));
                } else {
                    now.push(key);
                }
            } else if on {
                click = Some((key, false));
            } else {
                now = vec![key];
            }
            let orig: Vec<(CharKey, Option<[f64; 6]>)> = now.iter().map(|k| (*k, place_of(tab, id, *k))).collect();
            with(|s| {
                s.chosen = now;
                if s.boxed.is_some_and(|b| b != key) {
                    s.boxed = None;
                }
                s.grab = Some(Grab::Move { page, start, orig, moved: false, click });
            });
            return true;
        }
        with(|s| s.grab = Some(Grab::Marquee { page, start, cur: start, add: mods.shift }));
        true
    }

    /// The pointer dragged after a press on the characters (src/pennodes.rs): the chosen ones
    /// move (⇧: in steps of 5°), the boxed one scales, turns or slants, or the box to choose them
    /// grows. True when the drag is theirs.
    pub(crate) fn char_nodes_drag(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some(grab) = with(|s| s.grab.clone()) else { return false };
        let Some((id, _, xf)) = edited(self) else {
            with(|s| s.grab = None);
            return false;
        };
        match grab {
            Grab::Move { page, start, orig, moved, .. } => {
                let p = self.to_page(page, pos);
                if !moved && p == start {
                    return true;
                }
                let p = if mods.shift { crate::pennodes::in_steps_of_5(start, p) } else { p };
                let inv = xf.inverse();
                let d = inv * p - inv * start;
                let Some(tab) = self.tab_mut() else { return true };
                if !moved {
                    tab.snapshot("Mover letras");
                }
                for (k, m) in &orig {
                    let a = m.map(Affine::new).unwrap_or(Affine::IDENTITY);
                    set_place(tab, id, *k, kept(Affine::translate(d) * a));
                }
                tab.touch();
                let k = tab.doc.unit.pts(tab.doc.dpi);
                let unit = tab.doc.unit.short();
                let v = p - start;
                self.hint = format!("Δ {:.1}, {:.1} {unit}  {:.1}°", v.x / k, v.y / k, (-v.y).atan2(v.x).to_degrees());
                with(|s| {
                    if let Some(Grab::Move { moved, .. }) = &mut s.grab {
                        *moved = true;
                    }
                });
            }
            Grab::Handle { page, zone, start, orig, moved } => {
                let p = self.to_page(page, pos);
                if !moved && p == start {
                    return true;
                }
                let Some(key) = with(|s| s.boxed) else { return true };
                let Some(sp) = self.tab().and_then(|t| spots(t, id).into_iter().find(|s| s.key == key)) else { return true };
                let a0 = orig.map(Affine::new).unwrap_or(Affine::IDENTITY);
                // The character's units before it's placed → the page, and its box's → the page
                // as it was.
                let at = xf * Affine::translate(sp.origin.to_vec2());
                let cf = at * a0;
                let inv = cf.inverse();
                let (u0, u) = (inv * start, inv * p);
                let (m, hint, label) = match zone {
                    HandleZone::Scale(h) => {
                        let (m, sx, sy) = crate::pennodes::box_scale(sp.b, h, u, mods.alt.then(|| sp.b.center()), mods.shift);
                        (a0 * m, format!("An {:.0} %  Al {:.0} %", sx * 100.0, sy * 100.0), "Escalar letra")
                    }
                    HandleZone::Rotate(_) => {
                        let (r, deg) = crate::pennodes::box_turn(cf * sp.b.center(), start, p, mods.shift);
                        (at.inverse() * r * cf, format!("Rotación {deg:.1}°"), "Rotar letra")
                    }
                    HandleZone::Skew(h) => {
                        let (k, deg) = crate::tools::skew_affine(sp.b, h, u0, u, mods.alt.then(|| sp.b.center()), mods.shift);
                        (a0 * k, format!("Inclinación {deg:.1}°"), "Inclinar letra")
                    }
                };
                let Some(tab) = self.tab_mut() else { return true };
                if !moved {
                    tab.snapshot(label);
                }
                set_place(tab, id, key, kept(m));
                tab.touch();
                self.hint = hint;
                with(|s| {
                    if let Some(Grab::Handle { moved, .. }) = &mut s.grab {
                        *moved = true;
                    }
                });
            }
            Grab::Marquee { page, .. } => {
                let p = self.to_page(page, pos);
                with(|s| {
                    if let Some(Grab::Marquee { cur, .. }) = &mut s.grab {
                        *cur = p;
                    }
                });
            }
        }
        true
    }

    /// The button let go after a press on the characters (src/pennodes.rs): a click on a chosen
    /// one chooses it alone (with ⇧, takes it out); the box chooses those whose nodes are in it,
    /// a click off them lets them go. True when the press was theirs.
    pub(crate) fn char_nodes_release(&mut self) -> bool {
        let Some(grab) = with(|s| s.grab.take()) else { return false };
        self.hint.clear();
        match grab {
            Grab::Move { moved: false, click: Some((key, out)), .. } => with(|s| {
                if out {
                    s.chosen.retain(|k| *k != key);
                    if s.boxed == Some(key) {
                        s.boxed = None;
                    }
                } else {
                    s.chosen = vec![key];
                }
            }),
            Grab::Marquee { start, cur, add, .. } => {
                let Some((id, _, xf)) = edited(self) else { return true };
                let Some(tab) = self.tab() else { return true };
                let r = kurbo::Rect::from_points(start, cur);
                if r.width().max(r.height()) * tab.zoom < 3.0 {
                    if !add {
                        with(|s| {
                            s.chosen.clear();
                            s.boxed = None;
                        });
                    }
                } else {
                    let found: Vec<CharKey> = spots(tab, id).iter().filter(|s| r.contains(xf * s.frame() * Point::ZERO)).map(|s| s.key).collect();
                    with(|s| {
                        if !add {
                            s.chosen.clear();
                        }
                        for k in found {
                            if !s.chosen.contains(&k) {
                                s.chosen.push(k);
                            }
                        }
                        if s.boxed.is_some_and(|b| !s.chosen.contains(&b)) {
                            s.boxed = None;
                        }
                    });
                }
            }
            _ => {}
        }
        true
    }

    /// A double click with the Node tool (src/interact.rs) on a character's node: its box shows
    /// (on the one that has it, it goes). True when it was on one.
    pub(crate) fn char_nodes_double(&mut self, pos: Pos2) -> bool {
        let Some((id, page, xf)) = edited(self) else { return false };
        let Some(tab) = self.tab() else { return false };
        let s2p = crate::canvas::xf_to_screen(tab, self.canvas_rect, page) * xf;
        let Some(key) = node_at(&spots(tab, id), s2p, pos) else { return false };
        with(|s| {
            s.boxed = if s.boxed == Some(key) { None } else { Some(key) };
            s.chosen = vec![key];
            s.grab = None;
        });
        true
    }

    /// The characters' nodes (the chosen ones filled), the box being drawn to choose them, and
    /// the boxed character's box: its handles, beside its corners those that turn it and beside
    /// its sides' middles those that slant it; the pointer shows what each does (src/pennodes.rs,
    /// with the Node tool).
    pub(crate) fn paint_char_nodes(&self, ui: &egui::Ui, painter: &egui::Painter, view: Rect) {
        let Some((id, page, xf)) = edited(self) else { return };
        let Some(tab) = self.tab() else { return };
        let (sel_c, _, _) = crate::app::overlay_colors(&self.pal);
        let s2p = crate::canvas::xf_to_screen(tab, view, page) * xf;
        let all = spots(tab, id);
        let (chosen, boxed, grab) = with(|s| (s.chosen.clone(), s.boxed, s.grab.clone()));
        for sp in &all {
            let r = Rect::from_center_size(node_pos(s2p, sp), Vec2::splat(7.0));
            painter.rect_filled(r, 0.0, if chosen.contains(&sp.key) { sel_c } else { Color32::WHITE });
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, sel_c), egui::StrokeKind::Inside);
        }
        if let Some(Grab::Marquee { page, start, cur, .. }) = &grab {
            let r = Rect::from_two_pos(crate::canvas::page_to_screen(tab, view, *page, *start), crate::canvas::page_to_screen(tab, view, *page, *cur));
            painter.rect_filled(r, 0.0, sel_c.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, sel_c), egui::StrokeKind::Middle);
        }
        let Some(sp) = boxed.and_then(|k| all.iter().find(|s| s.key == k)) else { return };
        let corners = crate::tools::box_corners(s2p * sp.frame(), sp.b);
        for i in 0..4 {
            painter.extend(egui::Shape::dashed_line(&[corners[i], corners[(i + 1) % 4]], Stroke::new(1.0, sel_c), 4.0, 3.0));
        }
        let hs = crate::tools::quad_handles(&corners);
        let mid = crate::tools::quad_center(&corners);
        let out = |i: usize| {
            let d = hs[i] - mid;
            if d.length() > 1e-3 {
                d.normalized()
            } else {
                Vec2::new(0.0, -1.0)
            }
        };
        // Along the side a middle handle slants (turned with the character).
        let along = |i: usize| {
            let (a, z) = if matches!(i, 1 | 5) { (corners[0], corners[1]) } else { (corners[1], corners[2]) };
            if (z - a).length() > 1e-3 {
                (z - a).normalized()
            } else {
                Vec2::new(1.0, 0.0)
            }
        };
        for i in [0, 2, 4, 6] {
            let at = hs[i] + out(i) * crate::tools::ZONE_OUT;
            painter.circle_filled(at, 4.0, Color32::WHITE);
            painter.circle_stroke(at, 4.0, Stroke::new(1.4, sel_c));
        }
        for i in [1, 3, 5, 7] {
            let at = hs[i] + out(i) * crate::tools::ZONE_OUT;
            let (s, t) = (along(i) * 5.0, along(i) * 1.5 + out(i) * 3.0);
            let quad = vec![at - s - t, at + s - t, at + s + t, at - s + t];
            painter.add(egui::Shape::convex_polygon(quad, Color32::WHITE, Stroke::new(1.4, sel_c)));
        }
        for h in hs {
            painter.rect_filled(Rect::from_center_size(h, Vec2::splat(7.0)), egui::CornerRadius::same(2), sel_c);
        }
        let hover = ui.ctx().input(|i| i.pointer.hover_pos()).filter(|p| view.contains(*p));
        let zone = match &grab {
            Some(Grab::Handle { zone, .. }) => Some(*zone),
            None => hover.and_then(|p| crate::tools::handle_zone(&corners, p)),
            _ => None,
        };
        if let (Some(z), Some(p)) = (zone, hover) {
            match z {
                HandleZone::Scale(i) => ui.ctx().set_cursor_icon(crate::tools::resize_cursor(out(i))),
                HandleZone::Rotate(i) => {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                    crate::canvas::rotate_glyph(painter, p, out(i), sel_c);
                }
                HandleZone::Skew(i) => {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
                    skew_glyph(painter, p, along(i), sel_c);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The window checks, YADESIGN_TEST=…:
// - `pluma:letras`: «Letras» (artistic text) in node editing: a click on the «e» node, ⇧ click on
//   the «r», the «e» dragged up (both go); a box round «L», «e» and «t»; a click off them; a
//   double click on the «a» node (its box), turned from beside a corner, widened by its right
//   handle, slanted from beside its top's middle; the box shows for the picture.
// - `pluma:extruir`: extrusions of objects with strokes — a shape with a thick centred stroke,
//   one with a stroke of two lines, one with an outside stroke, a text whose letters have a
//   stroke extruded behind them and one in front — with its PDF and SVG next to the picture.

thread_local! {
    /// The drag being played: its first frame, from and to (screen).
    static TEST_AT: RefCell<(u64, Pos2, Pos2)> = const { RefCell::new((0, Pos2::ZERO, Pos2::ZERO)) };
}

fn test_name() -> String {
    std::env::var("YADESIGN_TEST").ok().filter(|t| t == "pluma:letras" || t == "pluma:extruir").unwrap_or_default()
}

/// A place's turn (degrees), its widths across and down, and its slant (degrees).
fn parts_of(m: Option<[f64; 6]>) -> (f64, f64, f64, f64) {
    let m = m.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let (x, y) = (kurbo::Vec2::new(m[0], m[1]), kurbo::Vec2::new(m[2], m[3]));
    let turn = x.y.atan2(x.x).to_degrees();
    let between = (x.cross(y) / (x.hypot() * y.hypot()).max(1e-12)).clamp(-1.0, 1.0).asin().to_degrees();
    (turn, x.hypot(), y.hypot(), 90.0 - between)
}

impl App {
    /// The pointer of `pluma:letras` (frames of a sixtieth of a second). True for these checks.
    pub(crate) fn char_test_input(&mut self, raw: &mut egui::RawInput) -> bool {
        use egui::Modifiers as M;
        let test = test_name();
        if test.is_empty() {
            return false;
        }
        raw.time = Some(self.frame_no as f64 / 60.0);
        if test != "pluma:letras" {
            return true;
        }
        let f = self.frame_no;
        let Some((id, page, xf)) = edited(self) else { return true };
        let Some(tab) = self.tab() else { return true };
        let rect = self.canvas_rect;
        let s2p = crate::canvas::xf_to_screen(tab, rect, page) * xf;
        let all = spots(tab, id);
        let spot = |k: usize| all.iter().find(|s| s.key == (0, k)).copied();
        // A character's node where the text sets it, and where it is now.
        let node0 = |k: usize| spot(k).map(|s| node_pos(s2p, &Spot { place: Affine::IDENTITY, ..s })).unwrap_or_default();
        let node = |k: usize| spot(k).map(|s| node_pos(s2p, &s)).unwrap_or_default();
        let to_screen = |p: Point| crate::canvas::page_to_screen(tab, rect, page, p);
        // The «a» box's handles now, and the way out of each.
        let handles = || {
            let s = spot(4).unwrap_or(Spot { key: (0, 4), origin: Point::ZERO, place: Affine::IDENTITY, b: kurbo::Rect::ZERO });
            let c = crate::tools::box_corners(s2p * s.frame(), s.b);
            let hs = crate::tools::quad_handles(&c);
            let mid = crate::tools::quad_center(&c);
            (hs, hs.map(|h| (h - mid).normalized()), c)
        };
        let mut ev: Vec<egui::Event> = vec![];
        let mut mods = M::NONE;
        let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: M::NONE };
        // A click (two with `double`) at `a` from frame f0.
        let click = |f0: u64, a: Pos2, double: bool, ev: &mut Vec<egui::Event>| {
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 || (double && f == f0 + 4) {
                ev.push(button(a, true));
            } else if f == f0 + 2 || (double && f == f0 + 5) {
                ev.push(button(a, false));
            }
        };
        // A drag from frame f0, planned then (from, to), let go 12 frames on.
        let drag = |f0: u64, plan: &dyn Fn() -> (Pos2, Pos2), ev: &mut Vec<egui::Event>| {
            if f < f0 || f > f0 + 12 {
                return;
            }
            if f == f0 {
                let (a, b) = plan();
                TEST_AT.with(|t| *t.borrow_mut() = (f0, a, b));
            }
            let (_, a, b) = TEST_AT.with(|t| *t.borrow());
            if f == f0 {
                ev.push(egui::Event::PointerMoved(a));
            } else if f == f0 + 1 {
                ev.push(button(a, true));
            } else if f <= f0 + 11 {
                ev.push(egui::Event::PointerMoved(a + (b - a) * ((f - f0 - 1) as f32 / 10.0)));
            } else {
                ev.push(egui::Event::PointerMoved(b));
                ev.push(button(b, false));
            }
        };
        click(40, node0(1), false, &mut ev);
        if (50..=53).contains(&f) {
            mods = M::SHIFT;
        }
        click(50, node0(3), false, &mut ev);
        drag(60, &|| (node0(1), node0(1) + (to_screen(Point::new(0.0, -40.0)) - to_screen(Point::ZERO))), &mut ev);
        // A box from above the text's left round «L», «e» (moved up) and «t».
        drag(
            85,
            &|| {
                let (l, t) = (node0(0), node0(2));
                (l + Vec2::new(-14.0, -150.0), Pos2::new((t.x + node0(3).x) / 2.0, t.y + 12.0))
            },
            &mut ev,
        );
        click(104, to_screen(Point::new(380.0, 280.0)), false, &mut ev);
        // (Well after that click: three quick clicks would count as a triple click.)
        click(125, node(4), true, &mut ev);
        // Turned from beside its top right corner, 30° about its middle.
        drag(
            140,
            &|| {
                let (hs, out, c) = handles();
                let a = hs[2] + out[2] * 14.0;
                let mid = crate::tools::quad_center(&c);
                let (s, k) = 30f32.to_radians().sin_cos();
                let v = a - mid;
                (a, mid + Vec2::new(v.x * k - v.y * s, v.x * s + v.y * k))
            },
            &mut ev,
        );
        // Widened by its right handle; slanted from beside its top's middle.
        drag(
            165,
            &|| {
                let (hs, out, _) = handles();
                (hs[3], hs[3] + out[3] * 30.0)
            },
            &mut ev,
        );
        drag(
            185,
            &|| {
                let (hs, out, c) = handles();
                let along = (c[1] - c[0]).normalized();
                let a = hs[1] + out[1] * 14.0;
                (a, a + along * 25.0)
            },
            &mut ev,
        );
        for e in &mut ev {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                *modifiers = mods;
            }
        }
        raw.events.push(egui::Event::ModifiersChanged(mods));
        raw.events.extend(ev);
        true
    }

    /// The documents and reports (PLUMA_LETRAS, PLUMA_EXTRUIR) of these checks. True for them.
    pub(crate) fn char_test_step(&mut self) -> bool {
        let test = test_name();
        if test.is_empty() {
            return false;
        }
        let f = self.frame_no;
        let yes = |b: bool| if b { "sí" } else { "no" };
        if f == 20 {
            let tab = if test == "pluma:letras" { letras_tab(&self.fonts) } else { extrusion_tab(&self.fonts) };
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(if test == "pluma:letras" { Tool::Node } else { Tool::Move });
            return true;
        }
        if test == "pluma:extruir" {
            if f == 60 {
                let (Some(tab), Some(shot)) = (self.tab(), self.screenshot.clone()) else { return true };
                let _ = std::fs::write(shot.with_extension("pdf"), crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None));
                let _ = std::fs::write(shot.with_extension("svg"), crate::export::svg_page(tab, 0));
                println!("PLUMA_EXTRUIR: PDF y SVG escritos junto a la captura");
            }
            return true;
        }
        let Some(tab) = self.tab() else { return true };
        let Some(id) = tab.sel.first().copied() else { return true };
        let place = |k: usize| place_of(tab, id, (0, k));
        let (chosen, boxed) = with(|s| (s.chosen.iter().map(|k| k.1.to_string()).collect::<Vec<_>>().join(", "), s.boxed));
        let k = |m: Option<[f64; 6]>| m.map_or("ninguno".to_string(), |m| format!("({:.1}, {:.1})", m[4], m[5]));
        match f {
            80 => println!("PLUMA_LETRAS: clic en «e», ⇧ clic en «r» y arrastre hacia arriba: elegidas [{chosen}], «e» movida {}, «r» movida {}, «L», «t», «a», «s» en su sitio {}", k(place(1)), k(place(3)), yes([0, 2, 4, 5].iter().all(|i| place(*i).is_none()))),
            100 => println!("PLUMA_LETRAS: recuadro: elegidas [{chosen}]"),
            108 => println!("PLUMA_LETRAS: clic fuera: elegidas [{chosen}], herramienta {}", crate::tools::info(self.tool()).name),
            136 => println!("PLUMA_LETRAS: doble clic en el nodo de «a»: su caja {}", yes(boxed == Some((0, 4)))),
            158 | 182 | 205 => {
                let (turn, sx, sy, slant) = parts_of(place(4));
                let what = match f {
                    158 => "girada",
                    182 => "ensanchada",
                    _ => "inclinada",
                };
                let text: String = tab.doc.get(id).and_then(|n| if let Kind::Text(t) = &n.kind { tab.doc.story(t.story) } else { None }).map(|s| s.paras.iter().map(|p| p.text.clone()).collect()).unwrap_or_default();
                let steps: Vec<String> = tab.undo.iter().rev().take(5).map(|(l, _)| l.clone()).collect();
                println!("PLUMA_LETRAS: «a» {what}: giro {turn:.1}°, ancho ×{sx:.2}, alto ×{sy:.2}, inclinación {slant:.1}°; el texto sigue siendo «{text}»; pasos para deshacer: {}", steps.join(" · "));
            }
            _ => {}
        }
        true
    }
}

/// The page of `pluma:letras`: «Letras», artistic text, chosen.
fn letras_tab(fonts: &crate::text::FontDb) -> DocTab {
    let mut tab = crate::pennodes::check_tab();
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size: 96.0, color: Rgba::hex(0x0A84FF), ..CharFmt::default() };
    let (mut n, _) = crate::sample::text_node(&mut tab.doc, "Letras", 50.0, 90.0, 300.0, 130.0, vec![Para::new("Letras", "[Párrafo básico]", cf, ParaFmt::default())], 1);
    if let Kind::Text(t) = &mut n.kind {
        t.kind = TextKind::Artistic;
    }
    let id = n.id;
    tab.insert(0, n);
    tab.sel = vec![id];
    tab.relayout(fonts);
    tab
}

/// The page of `pluma:extruir` (and of the self checks): extruded objects with strokes.
fn extrusion_tab(fonts: &crate::text::FontDb) -> DocTab {
    let nd = crate::sample::NewDoc { title: "Extrusión y trazo".into(), kind: DocKind::Vector, w: 620.0, h: 440.0, pages: 1, facing: false, margins: 0.0, columns: 1, gutter: 0.0, bleed: 0.0, dpi: 300.0, unit: Unit::Pt, color: ColorMode::Rgb, profile: None, transparent: false };
    let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
    let ex = |front: bool, depth: f64, angle: f64| Extrude { front, depth, angle, ..Extrude::default() };
    let shape = |tab: &mut DocTab, name: &str, geom: Geom, fill: u32, stroke: StrokeStyle, at: (f64, f64), e: Extrude| {
        let mut n = Node::new(tab.doc.new_id(), name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(fill)), stroke, xf: Xf::translate(at.0, at.1), frame: false }));
        n.vfx.extrude = Some(e);
        tab.insert(0, n);
    };
    let thick = StrokeStyle { join: Join::Miter, ..StrokeStyle::solid(Rgba::hex(0x1D1D1F), 14.0) };
    shape(&mut tab, "Trazo centrado", Geom::Ellipse { w: 120.0, h: 90.0 }, 0xFFD60A, thick, (40.0, 40.0), ex(false, 36.0, 45.0));
    let two = StrokeStyle { lines: vec![StrokeLine { color: Rgba::hex(0xFF375F), width: 6.0, dash: vec![], gap: 3.0 }], line_gap: 3.0, ..StrokeStyle::solid(Rgba::hex(0x0A84FF), 6.0) };
    shape(&mut tab, "Dos líneas", Geom::Rect { w: 120.0, h: 80.0, r: 0.0, rc: None, ck: None }, 0xC9E8C0, two, (230.0, 45.0), ex(false, 30.0, 135.0));
    let outside = StrokeStyle { align: StrokeAlign::Outside, join: Join::Round, ..StrokeStyle::solid(Rgba::hex(0xAF52DE), 10.0) };
    shape(&mut tab, "Trazo fuera", Geom::Rect { w: 110.0, h: 80.0, r: 18.0, rc: None, ck: None }, 0xF5D9A9, outside, (440.0, 50.0), ex(true, 40.0, 300.0));
    // Letters with a stroke of their own (Trazado on text), extruded behind and in front.
    let stroke = TextStroke { style: StrokeStyle { join: Join::Round, ..StrokeStyle::solid(Rgba::hex(0x1D1D1F), 6.0) }, mix: Mix::default() };
    for (name, at, e) in [("Detrás", (40.0, 200.0), ex(false, 26.0, 45.0)), ("Delante", (330.0, 200.0), ex(true, 50.0, 300.0))] {
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size: 84.0, color: Rgba::hex(0xFF9F0A), stroke: Some(Box::new(stroke.clone())), ..CharFmt::default() };
        let (mut n, _) = crate::sample::text_node(&mut tab.doc, name, at.0, at.1, 270.0, 120.0, vec![Para::new("Ojo", "[Párrafo básico]", cf, ParaFmt::default())], 1);
        if let Kind::Text(t) = &mut n.kind {
            t.kind = TextKind::Artistic;
        }
        n.vfx.extrude = Some(e);
        tab.insert(0, n);
    }
    tab.relayout(fonts);
    tab
}

/// The checks of `--selftest`: a character's place moves, turns, scales and slants it alone (the
/// others stay), on the Lienzo and in SVG; typing and deleting keep each place with its character
/// and what's typed has none; saved and read back. Extrusions follow strokes: a shape's (one line
/// or two), a text's letters' (theirs when they have one, else the letters), and «Crear
/// contornos» of it.
pub(crate) fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut tab = letras_tab(fonts);
    let id = tab.sel[0];
    let story = |tab: &DocTab| match tab.doc.get(id).map(|n| &n.kind) {
        Some(Kind::Text(t)) => t.story,
        _ => 0,
    };
    let glyphs = |tab: &DocTab| tab.layouts.get(&story(tab)).and_then(|l| l.frame(id)).map(|fl| fl.glyphs.iter().map(|g| (g.x, g.y, g.turn)).collect::<Vec<_>>()).unwrap_or_default();
    let before = glyphs(&tab);
    let all = spots(&tab, id);
    // «e» moved by (12, −80), up out of its line; «a» turned 90° about its box's middle.
    let up_by = [1.0, 0.0, 0.0, 1.0, 12.0, -80.0];
    let c = all.iter().find(|s| s.key == (0, 4)).map(|s| s.b.center()).unwrap_or_default();
    let turn = Affine::translate(c.to_vec2()) * Affine::rotate(std::f64::consts::FRAC_PI_2) * Affine::translate(-c.to_vec2());
    set_place(&mut tab, id, (0, 1), Some(up_by));
    set_place(&mut tab, id, (0, 4), kept(turn));
    tab.touch();
    tab.relayout(fonts);
    let after = glyphs(&tab);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let moved = before.len() == 6 && after.len() == 6 && near(after[1].0, before[1].0 + 12.0) && near(after[1].1, before[1].1 - 80.0) && after[1].2 == crate::compose::NO_TURN;
    let turned = after.get(4).is_some_and(|g| near(g.2[0], 0.0) && near(g.2[1], 1.0) && near(g.2[2], -1.0) && near(g.2[3], 0.0));
    let still = [0, 2, 3, 5].iter().all(|i| before.get(*i) == after.get(*i));
    out.push((format!("letras: una letra movida y otra girada 90° solas, las demás en su sitio (movida {moved}, girada {turned}, quietas {still})"), moved && turned && still));
    // On the Lienzo: ink where «e» went (above the line, empty before); the SVG places «a» turned.
    let ink = |tab: &DocTab, r: kurbo::Rect| -> usize {
        let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
        let Some(pm) = crate::render::render_page_image(&ctx, &tab.doc.pages[0], 2.0, false) else { return 0 };
        let mut n = 0;
        for y in (r.y0.max(0.0) * 2.0) as u32..(r.y1.max(0.0) * 2.0) as u32 {
            for x in (r.x0.max(0.0) * 2.0) as u32..(r.x1.max(0.0) * 2.0) as u32 {
                if pm.pixel(x, y).is_some_and(|p| p.demultiply().blue() > 200 && p.demultiply().red() < 80) {
                    n += 1;
                }
            }
        }
        n
    };
    let xf = match tab.doc.get(id).map(|n| &n.kind) {
        Some(Kind::Text(t)) => t.xf.a(),
        _ => Affine::IDENTITY,
    };
    let e = all.iter().find(|s| s.key == (0, 1)).map(|s| xf.transform_rect_bbox(s.b + s.origin.to_vec2())).unwrap_or_default();
    let up = e + kurbo::Vec2::new(12.0, -80.0);
    let gone = kurbo::Rect::new(up.x0, up.y0, up.x1, e.y0);
    let plain = letras_tab(fonts);
    let (ink_now, ink_was) = (ink(&tab, gone), ink(&plain, gone));
    let svg = crate::export::svg_page(&tab, 0);
    let g = tab.layouts.get(&story(&tab)).and_then(|l| l.frame(id)).and_then(|fl| fl.glyphs.get(4).map(|g| crate::text::glyph_affine(xf, g).as_coeffs()));
    let svg_ok = g.is_some_and(|c| svg.contains(&format!("matrix({:.4} {:.4} {:.4} {:.4} {:.4} {:.4})", c[0], c[1], c[2], c[3], c[4], c[5])));
    out.push((format!("letras: en el Lienzo la «e» movida se ve arriba ({ink_now} px; antes {ink_was}) y en SVG la «a» girada ({svg_ok})"), ink_now > 200 && ink_was == 0 && svg_ok));
    // Typing before them and deleting keep each place with its character; what's typed has none.
    let sid = story(&tab);
    let mut kept_ok = false;
    if let Some(p) = tab.doc.story_mut(sid).and_then(|s| s.paras.get_mut(0)) {
        let fmt = p.typing_fmt(2);
        let first = p.typing_fmt(0);
        p.insert(0, "¡", first);
        p.insert(3, "x", fmt);
        // «¡Lextras»: «e» at 2, the typed «x» at 3, «a» at 6; then «extras».
        let typed = p.fmt_at(0).place.is_none() && p.fmt_at(3).place.is_none();
        let e_ok = p.fmt_at(2).place == Some(up_by);
        let a_ok = p.fmt_at(6).place == kept(turn);
        p.delete(0, 2);
        kept_ok = typed && e_ok && a_ok && p.text == "extras" && p.fmt_at(0).place == Some(up_by) && p.fmt_at(4).place == kept(turn) && p.fmt_at(1).place.is_none();
    }
    let json = tab.doc.story(sid).and_then(|s| serde_json::to_string(&s.paras).ok()).unwrap_or_default();
    let back: Option<Vec<Para>> = serde_json::from_str(&json).ok();
    let saved = back.as_ref() == tab.doc.story(sid).map(|s| &s.paras) && json.contains("\"place\"");
    let older: Option<CharFmt> = serde_json::to_string(&CharFmt::default()).ok().and_then(|j| serde_json::from_str(&j).ok());
    let old_ok = older.is_some_and(|c| c.place.is_none());
    out.push((format!("letras: al escribir y borrar cada letra guarda su sitio y lo escrito no tiene ({kept_ok}); se guarda y se lee ({saved}, sin sitio {old_ok})"), kept_ok && saved && old_ok));
    out.extend(extrusion_checks(fonts));
    out
}

/// Extrusions that follow strokes (see `selftest_checks`).
fn extrusion_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let tab = extrusion_tab(fonts);
    let node = |name: &str| tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == name);
    // Shapes: the outline reaches the stroke's outer edge — half of a centred one, all of an
    // outside one, half the band of two lines.
    let reach = |name: &str| -> f64 {
        let Some(Node { kind: Kind::Shape(s), .. }) = node(name) else { return -1.0 };
        let local = s.geom.to_bez();
        let b = kurbo::Shape::bounding_box(&local);
        let outer = crate::vfx::extrusion_outline(&local, Some(&s.stroke), true, 0.05).into_iter().filter(|(_, hole)| !hole).flat_map(|(p, _)| p).fold(None::<kurbo::Rect>, |r, p| Some(r.map_or(kurbo::Rect::from_points(p, p), |r| r.union_pt(p))));
        outer.map_or(-1.0, |o| ((b.x0 - o.x0) + (o.x1 - b.x1) + (b.y0 - o.y0) + (o.y1 - b.y1)) / 4.0)
    };
    let (centred, two, outside) = (reach("Trazo centrado"), reach("Dos líneas"), reach("Trazo fuera"));
    let shapes = (centred - 7.0).abs() < 0.3 && (two - 7.5).abs() < 0.3 && (outside - 10.0).abs() < 0.3;
    out.push((format!("extrusión: sigue el borde de fuera del trazo (centrado {centred:.2} de 7, dos líneas {two:.2} de 7,5, fuera {outside:.2} de 10)"), shapes));
    // Letters with a stroke of 6: their outline reaches 3 past the letters; without one, the
    // letters themselves.
    let letters = |tab: &DocTab, name: &str| -> Option<(kurbo::BezPath, kurbo::BezPath)> {
        let n = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == name)?;
        let Kind::Text(t) = &n.kind else { return None };
        let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
        let rect = kurbo::Rect::new(0.0, 0.0, t.w, t.h);
        Some((crate::textfx::letters(fl, n, rect), crate::textfx::extruded_letters(fl, n, rect, 0.05)))
    };
    let bb = |p: &kurbo::BezPath| kurbo::Shape::bounding_box(p);
    let text_ok = letters(&tab, "Detrás").is_some_and(|(l, ex)| {
        let (l, ex) = (bb(&l), bb(&ex));
        [l.x0 - ex.x0, ex.x1 - l.x1, l.y0 - ex.y0, ex.y1 - l.y1].iter().all(|d| (d - 3.0).abs() < 0.4)
    });
    let mut plain = extrusion_tab(fonts);
    let sid = plain.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Detrás").and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None }).unwrap_or(0);
    if let Some(s) = plain.doc.story_mut(sid) {
        for p in &mut s.paras {
            let len = p.len();
            p.format_range(0, len, &|f| f.stroke = None);
        }
    }
    plain.touch();
    plain.relayout(fonts);
    let plain_ok = letters(&plain, "Detrás").is_some_and(|(l, ex)| l == ex);
    // «Crear contornos»: the sides run from the stroke's outer edge, 26 deep at 45° (to the
    // right and down), so they end 3 + 18.4 past the letters.
    let outlined = node("Detrás").and_then(|n| {
        let g = crate::textfx::extrusion_outlined(&tab, n, n.clone())?;
        let faces = g.children.iter().filter(|c| c.name.starts_with("Cara")).filter_map(|c| if let Kind::Shape(s) = &c.kind { Some(bb(&s.geom.to_bez())) } else { None }).reduce(|a, b| a.union(b))?;
        let (l, _) = letters(&tab, "Detrás")?;
        let (l, d) = (bb(&l), 26.0 * std::f64::consts::FRAC_1_SQRT_2);
        Some((faces.x1 - (l.x1 + d) - 3.0).abs() < 0.5 && (faces.y1 - (l.y1 + d) - 3.0).abs() < 0.5)
    }) == Some(true);
    out.push((format!("extrusión de un texto: sigue el trazo de sus letras ({text_ok}), sin trazo sus letras ({plain_ok}); «Crear contornos» igual ({outlined})"), text_ok && plain_ok && outlined));
    out
}
