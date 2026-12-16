//! Objetos en trazado: copies of the chosen objects laid along a path, live. The objects and the
//! path go into a group of their own whose other members are the copies, made again whenever the
//! path, the objects or the settings change (as Mezclar's steps are, src/blends.rs). The objects
//! themselves sit where the first copy goes, so moving, turning, reshaping or colouring them
//! changes every copy, and reshaping or moving the path takes them all along it. The tool drags
//! from the chosen objects onto a path (or clicks the path); its options set how many go (or how
//! far apart), whether they turn with the path or stay upright, how far from it they sit, where
//! along it they start and end and which way they go; on the Lienzo the path's handles set the
//! start, the end and the spacing. «Convertir en objetos» leaves them as plain objects.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::strokes::Track;
use crate::text::StoryLayout;
use crate::theme::{num_field, section, segmented, Tip};
use crate::tools::Drag;
use eframe::egui::{self, RichText};
use kurbo::{Affine, Point, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The most copies one path takes.
const MOST: usize = 500;

/// Objects on a path, set on the group that holds them: its path and its objects (members of the
/// group by id), the copies made of them (its other members) and how they go along the path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnPath {
    pub path: u64,
    pub items: Vec<u64>,
    pub made: Vec<u64>,
    /// How many go along the path (`count`), or as many as fit `spacing` points apart.
    pub by_count: bool,
    pub count: u32,
    pub spacing: f64,
    /// Turned with the path, or upright.
    pub turn: bool,
    /// How far from the path they sit (points, to the left of its way: above a path going right).
    pub offset: f64,
    /// Where along the path they start and end (percent of its length).
    pub start: f64,
    pub end: f64,
    /// They go the other way along the path.
    pub reverse: bool,
    /// Where the objects were laid the last time (the first copy's place, page units): what the
    /// copies are made from, so a change made to the objects reaches every copy.
    pub placed: [f64; 6],
}

impl Default for OnPath {
    fn default() -> Self {
        OnPath { path: 0, items: vec![], made: vec![], by_count: true, count: 8, spacing: 40.0, turn: true, offset: 0.0, start: 0.0, end: 100.0, reverse: false, placed: Affine::IDENTITY.as_coeffs() }
    }
}

impl OnPath {
    /// Its settings alone: what the next one is made with.
    pub fn settings(&self) -> OnPath {
        OnPath { path: 0, items: vec![], made: vec![], placed: Affine::IDENTITY.as_coeffs(), ..self.clone() }
    }
    /// The whole group moved, turned, sized or flipped by `a`: its objects' place goes with it,
    /// moved and turned only (as the copies' places are), so the objects keep the size and the
    /// flip they were given with it.
    pub fn moved_by(&mut self, a: Affine) {
        let c = (a * Affine::new(self.placed)).as_coeffs();
        self.placed = (Affine::translate((c[4], c[5])) * Affine::rotate(c[1].atan2(c[0]))).as_coeffs();
    }
}

/// A path's first outline in page units, flattened, and whether it is closed.
fn track_of(n: &Node) -> Option<(Track, bool)> {
    if !matches!(n.kind, Kind::Shape(_)) {
        return None;
    }
    let outline = crate::booleans::node_outline(n)?;
    let t = Track::of(&outline, 0.02).into_iter().next()?;
    let closed = t.pts.len() > 2 && t.pts[0].distance(t.pts[t.pts.len() - 1]) < 1e-6;
    (t.len() > 1e-6).then_some((t, closed))
}

/// Where along a path `l` long each copy goes (the first one: where the objects sit).
fn layout(spec: &OnPath, l: f64, closed: bool) -> Vec<f64> {
    let (x, y) = (spec.start.clamp(0.0, 100.0) / 100.0 * l, spec.end.clamp(0.0, 100.0) / 100.0 * l);
    let (a, b) = (x.min(y), x.max(y));
    let span = b - a;
    // Round a whole closed path the last copy doesn't land on the first.
    let round = closed && span >= l - 1e-6;
    let (n, step) = if spec.by_count {
        let n = (spec.count as usize).clamp(1, MOST);
        let step = if n <= 1 {
            0.0
        } else if round {
            span / n as f64
        } else {
            span / (n - 1) as f64
        };
        (n, step)
    } else {
        let step = spec.spacing.clamp(0.5, 100_000.0);
        let fit = (span / step + 1e-9).floor() as usize;
        ((if round { fit } else { fit + 1 }).clamp(1, MOST), step)
    };
    (0..n).map(|i| if spec.reverse { b - step * i as f64 } else { a + step * i as f64 }).collect()
}

/// The point at `s` along the path and its way there (smoothed over a little of it; the other
/// way when reversed).
fn frame(t: &Track, closed: bool, s: f64, reverse: bool) -> (Point, Vec2) {
    let l = t.len();
    let at = |x: f64| if closed { x.rem_euclid(l) } else { x.clamp(0.0, l) };
    let w = (l * 0.002).clamp(0.02, 1.0);
    let p = t.point(at(s)).0;
    let d = t.point(at(s + w)).0 - t.point(at(s - w)).0;
    let d = if d.hypot() > 1e-12 { d.normalize() } else { t.point(at(s)).1 };
    (p, if reverse { -d } else { d })
}

/// Each copy's place on the path, as the transform that takes the objects there from where they
/// would sit centred on the page's origin (the first: the objects' own place).
pub(crate) fn slots(spec: &OnPath, path: &Node) -> Vec<Affine> {
    let Some((t, closed)) = track_of(path) else { return vec![] };
    layout(spec, t.len(), closed)
        .into_iter()
        .map(|s| {
            let (p, d) = frame(&t, closed, s, spec.reverse);
            let at = p + Vec2::new(d.y, -d.x) * spec.offset;
            if spec.turn {
                Affine::translate(at.to_vec2()) * Affine::rotate(d.y.atan2(d.x))
            } else {
                Affine::translate(at.to_vec2())
            }
        })
        .collect()
}

/// How far along the path (`t`) its point nearest `p` is.
fn along(t: &Track, p: Point) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for i in 1..t.pts.len() {
        let (a, b) = (t.pts[i - 1], t.pts[i]);
        let d = b - a;
        let l2 = d.hypot2();
        let u = if l2 > 1e-24 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let dist = (a + d * u).distance(p);
        if dist < best.0 {
            best = (dist, t.at[i - 1] + (t.at[i] - t.at[i - 1]) * u);
        }
    }
    best.1
}

fn near_identity(a: Affine) -> bool {
    a.as_coeffs().iter().zip(Affine::IDENTITY.as_coeffs()).all(|(x, y)| (x - y).abs() < 1e-9)
}

/// Gives new copies the ids of the ones they replace (in order, down through what they hold),
/// and new ids where there were none.
fn give_ids(fresh: &mut [Node], old: &[Node], doc: &mut Document) {
    for (i, n) in fresh.iter_mut().enumerate() {
        let mut pool: Vec<u64> = vec![];
        if let Some(o) = old.get(i) {
            o.walk(&mut |m| pool.push(m.id));
        }
        let mut k = 0;
        n.walk_mut(&mut |m| {
            m.id = pool.get(k).copied().unwrap_or(0);
            k += 1;
        });
        n.walk_mut(&mut |m| {
            if m.id == 0 {
                m.id = doc.new_id();
            }
        });
    }
}

/// Lays one group's objects along its path again: the objects go where the first copy goes and
/// the copies are made again from them. One that lost its path or its objects loses its copies
/// too, and a group left with one object gives way to it.
fn rebuild_one(doc: &mut Document, id: u64, layouts: &HashMap<u64, StoryLayout>) {
    let Some(g) = doc.get(id) else { return };
    let Some(spec) = g.on_path.as_deref().cloned() else { return };
    let path = g.children.iter().find(|c| c.id == spec.path).cloned();
    let items: Vec<Node> = spec.items.iter().filter_map(|i| g.children.iter().find(|c| c.id == *i).cloned()).collect();
    let old: Vec<Node> = g.children.iter().filter(|c| spec.made.contains(&c.id)).cloned().collect();
    let others: Vec<Node> = g.children.iter().filter(|c| c.id != spec.path && !spec.items.contains(&c.id) && !spec.made.contains(&c.id)).cloned().collect();
    let places = path.as_ref().map(|p| slots(&spec, p)).unwrap_or_default();
    let (Some(path), false, Some(&first)) = (path, items.is_empty(), places.first()) else {
        let Some(p) = doc.find(id) else { return };
        let Some(g) = doc.node_mut(&p) else { return };
        g.children.retain(|c| !spec.made.contains(&c.id));
        g.on_path = None;
        if g.children.len() <= 1 && p.idx.len() > 1 {
            let kids = std::mem::take(&mut g.children);
            if let Some((list, i)) = doc.siblings_mut(&p) {
                list.remove(i);
                for (k, c) in kids.into_iter().enumerate() {
                    list.insert(i + k, c);
                }
            }
        }
        return;
    };
    // The objects to the first place, when it moved (they keep how they were moved, turned or
    // sized there).
    let shift = first * Affine::new(spec.placed).inverse();
    let moved = !near_identity(shift);
    let items: Vec<Node> = items
        .into_iter()
        .map(|mut it| {
            if moved {
                it.transform_by(shift);
            }
            it
        })
        .collect();
    // The copies: the objects taken from the first place to each of the others (texts as the
    // outlines of their letters, so they don't share the objects' stories).
    let back = first.inverse();
    let mut fresh: Vec<Node> = vec![];
    for (k, at) in places.iter().enumerate().skip(1) {
        for it in &items {
            let mut c = it.clone();
            crate::blends::outline_texts(&mut c, layouts);
            c.walk_mut(&mut |x| {
                x.blend_spec = None;
                x.on_path = None;
            });
            c.transform_by(*at * back);
            c.name = format!("{} {}", it.name, k + 1);
            fresh.push(c);
        }
    }
    give_ids(&mut fresh, &old, doc);
    let made: Vec<u64> = fresh.iter().map(|n| n.id).collect();
    let mut children = vec![path];
    children.extend(items);
    children.extend(fresh);
    children.extend(others);
    if let Some(g) = doc.get_mut(id) {
        if g.children != children {
            g.children = children;
        }
        if let Some(s) = g.on_path.as_deref_mut() {
            if s.made != made {
                s.made = made;
            }
            if moved {
                s.placed = first.as_coeffs();
            }
        }
    }
}

/// Every group of objects on a path laid again (inner ones first).
pub fn rebuild_doc(doc: &mut Document, layouts: &HashMap<u64, StoryLayout>) {
    let mut ids: Vec<u64> = vec![];
    doc.all_nodes(&mut |n| {
        if n.on_path.is_some() && n.is_group() {
            ids.push(n.id);
        }
    });
    for id in ids.into_iter().rev() {
        rebuild_one(doc, id, layouts);
    }
}

/// «Convertir en objetos»: the group keeps its path, its objects and its copies, as objects of
/// their own.
pub fn convert(doc: &mut Document, id: u64) {
    if let Some(n) = doc.get_mut(id).filter(|n| n.on_path.is_some()) {
        n.on_path = None;
        if n.name == "Objetos en trazado" {
            n.name = "Grupo".into();
        }
    }
}

/// The object or the path of objects on a path under `pt`, when it is the one on top there: they
/// are taken on their own; its copies belong to the whole group.
pub fn own_at(n: &Node, pt: Point, tol: f64) -> Option<&Node> {
    let s = n.on_path.as_deref()?;
    let top = n.children.iter().rev().find(|c| c.visible && crate::tools::node_hit(c, pt, tol))?;
    (!top.locked && (top.id == s.path || s.items.contains(&top.id))).then_some(top)
}

/// The group of objects on a path a node is, or is the path or an object of.
pub fn group_of(doc: &Document, id: u64) -> Option<u64> {
    let n = doc.get(id)?;
    if n.on_path.is_some() && n.is_group() {
        return Some(id);
    }
    let p = doc.find(id)?;
    if p.idx.len() < 2 {
        return None;
    }
    let parent = NodePath { master: p.master, page: p.page, idx: p.idx[..p.idx.len() - 1].to_vec() };
    doc.node(&parent).filter(|g| g.on_path.is_some() && g.is_group()).map(|g| g.id)
}

/// A path the chosen objects can go along under `p`: a shape or a line (inside a group too) that
/// isn't chosen, nor part of a blend or of other objects on a path. Inside a picture being edited
/// (Pixel): one of its layers (src/picture.rs).
fn path_at(tab: &DocTab, page: usize, p: Point, tol: f64) -> Option<u64> {
    let id = match tab.open_picture() {
        Some(pic) => tab.open_hit_deep(page, p, tol).filter(|id| *id != pic)?,
        None => tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, p, tol, true))?,
    };
    let n = tab.doc.get(id)?;
    let shape = matches!(&n.kind, Kind::Shape(s) if !s.frame && n.children.is_empty() && !matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_) | Geom::Code(_) | Geom::Math(_) | Geom::Dim(_)));
    let held = tab.doc.find(id).filter(|q| q.idx.len() >= 2).and_then(|q| tab.doc.node(&NodePath { master: q.master, page: q.page, idx: q.idx[..q.idx.len() - 1].to_vec() })).is_some_and(|g| g.on_path.is_some() || g.blend_spec.is_some());
    (shape && !held && !crate::cutting::within_chosen(tab, id) && track_of(n).is_some()).then_some(id)
}

/// Whether `items` can go along `path`: all on the path's page, none of them the path nor a group
/// of objects on a path.
fn can_make(tab: &DocTab, items: &[u64], path: u64) -> bool {
    let Some(pp) = tab.doc.find(path) else { return false };
    !items.is_empty()
        && !items.contains(&path)
        && items.iter().all(|i| tab.doc.find(*i).is_some_and(|q| q.page == pp.page && q.master == pp.master) && tab.doc.get(*i).is_some_and(|n| n.on_path.is_none()))
}

/// The objects' box, as laid out.
fn items_box(doc: &Document, items: &[u64]) -> Option<Rect> {
    items.iter().filter_map(|i| doc.get(*i)).filter_map(|n| n.box_page_bounds().or_else(|| n.page_bounds())).reduce(|a, b| a.union(b))
}

/// `items` laid along `path` (all on one page's layers): a group holding the path, the objects
/// and their copies where the uppermost of them was; laid at once.
pub fn make(tab: &mut DocTab, items: &[u64], path: u64, spec: &OnPath) -> Option<u64> {
    if !can_make(tab, items, path) {
        return None;
    }
    let centre = items_box(&tab.doc, items)?.center();
    // Where the group goes once they are all out: the uppermost one's place, less the ones taken
    // from before it in the same list.
    let mut all: Vec<NodePath> = items.iter().chain([&path]).filter_map(|i| tab.doc.find(*i)).collect();
    all.sort_by(|a, b| a.idx.cmp(&b.idx));
    let mut at = all.last()?.clone();
    let k = at.idx.len();
    let before = all.iter().filter(|q| q.idx.len() == k && q.idx[..k - 1] == at.idx[..k - 1] && q.idx[k - 1] < at.idx[k - 1]).count();
    at.idx[k - 1] -= before;
    let p = tab.doc.remove(path)?;
    let mut members = vec![p];
    for i in items {
        members.extend(tab.doc.remove(*i));
    }
    let gid = tab.doc.new_id();
    let mut g = Node::new(gid, "Objetos en trazado", Kind::Group);
    g.expanded = false;
    g.children = members;
    g.on_path = Some(Box::new(OnPath { path, items: items.to_vec(), made: vec![], placed: Affine::translate(centre.to_vec2()).as_coeffs(), ..spec.settings() }));
    let page = at.page;
    match tab.doc.siblings_mut(&at) {
        Some((list, i)) => {
            let i = i.min(list.len());
            list.insert(i, g);
        }
        None => {
            tab.insert(page, g);
        }
    }
    rebuild_doc(&mut tab.doc, &tab.layouts);
    Some(gid)
}

/// YADESIGN_TEST=corteobjetos…: a curve with a corner (the path) and a triangle with a dot beside
/// it (both chosen, to lay along it); where to drag them from and to, on the page.
pub(crate) fn sample(tab: &mut DocTab) -> (Vec<u64>, Point, Point) {
    let curve = kurbo::BezPath::from_svg("M70 420 C150 250 300 250 330 420 S470 600 520 420 L470 690").unwrap_or_default();
    let pid = tab.doc.new_id();
    tab.insert(0, Node::new(pid, "Trazado", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&curve)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0x8E8E93), 1.5), xf: Xf::default(), frame: false })));
    let tri = tab.doc.new_id();
    tab.insert(0, Node::new(tri, "Triángulo", Kind::Shape(ShapeData { geom: Geom::Polygon { w: 30.0, h: 26.0, sides: 3, star: false, inner: 0.5, round: 0.0, twist: 0.0 }, fill: Paint::Solid(Rgba::hex(0xFF9F0A)), stroke: StrokeStyle::solid(Rgba::hex(0x7A3B00), 1.5), xf: Xf::translate(110.0, 130.0), frame: false })));
    let dot = tab.doc.new_id();
    tab.insert(0, Node::new(dot, "Punto", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 12.0, h: 12.0 }, fill: Paint::Solid(Rgba::hex(0x0A84FF)), stroke: StrokeStyle::default(), xf: Xf::translate(146.0, 137.0), frame: false })));
    // From the objects' middle to the middle of the curve's first arc.
    (vec![tri, dot], Point::new(132.0, 143.0), Point::new(218.75, 292.5))
}

impl App {
    /// YADESIGN_TEST=corteobjetosesp: where the chosen group's spacing handle is and where it is
    /// dragged to (30 pt further along the path), on the screen.
    pub(crate) fn onpath_test_spacing(&self) -> Option<(egui::Pos2, egui::Pos2)> {
        let (g, page, _, p) = self.onpath_handles().into_iter().find(|h| h.2 == 2)?;
        let tab = self.tab()?;
        let n = tab.doc.get(g)?;
        let (t, closed) = n.children.iter().find(|c| n.on_path.as_deref().is_some_and(|s| s.path == c.id)).and_then(track_of)?;
        let to = frame(&t, closed, along(&t, p) + 30.0, false).0;
        let s = |q: Point| crate::canvas::page_to_screen(tab, self.canvas_rect, page, q);
        Some((s(p), s(to)))
    }

    /// The group of objects on a path chosen (or the one whose path or object is chosen).
    pub(crate) fn onpath_target(&self) -> Option<u64> {
        let tab = self.tab()?;
        let [id] = tab.sel.as_slice() else { return None };
        group_of(&tab.doc, *id)
    }

    /// The handles of the chosen group on its path: where they start (0), end (1) and the
    /// spacing (2, on the second copy), with the group and its page.
    fn onpath_handles(&self) -> Vec<(u64, usize, u8, Point)> {
        let Some(g) = self.onpath_target() else { return vec![] };
        let Some(tab) = self.tab() else { return vec![] };
        let (Some(n), Some(page)) = (tab.doc.get(g), tab.doc.find(g).map(|p| p.page)) else { return vec![] };
        let Some(spec) = n.on_path.as_deref() else { return vec![] };
        let Some((t, closed)) = n.children.iter().find(|c| c.id == spec.path).and_then(track_of) else { return vec![] };
        let l = t.len();
        let at = |s: f64| frame(&t, closed, s, false).0;
        let mut out = vec![(g, page, 0, at(spec.start.clamp(0.0, 100.0) / 100.0 * l)), (g, page, 1, at(spec.end.clamp(0.0, 100.0) / 100.0 * l))];
        if let Some(s) = layout(spec, l, closed).get(1) {
            out.push((g, page, 2, at(*s)));
        }
        out
    }

    /// A press on one of the chosen group's handles: it is dragged.
    pub(crate) fn onpath_press_handle(&mut self, pos: egui::Pos2) -> bool {
        let Some(tab) = self.tab() else { return false };
        let hit = self.onpath_handles().into_iter().rev().find(|(_, page, _, p)| crate::canvas::page_to_screen(tab, self.canvas_rect, *page, *p).distance(pos) <= 8.0);
        let Some((group, page, which, _)) = hit else { return false };
        self.drag = Drag::OnPathHandle { page, group, which };
        true
    }

    /// A press with Objetos en trazado: on one of the chosen objects, a drag towards a path
    /// begins; on a path, the chosen objects go along it.
    pub(crate) fn onpath_press(&mut self, page: usize, p: Point, tol: f64) -> bool {
        let Some(tab) = self.tab() else { return false };
        // Inside a picture being edited (Pixel): its layers.
        let hit = match tab.open_picture() {
            Some(pic) => tab.open_hit(page, p, tol).filter(|id| *id != pic),
            None => tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, p, tol, false)),
        };
        if hit.is_some_and(|id| crate::cutting::within_chosen(tab, id)) {
            self.drag = Drag::OnPathDraw { page, start: p, cur: p };
            return true;
        }
        if let Some(path) = path_at(tab, page, p, tol) {
            self.onpath_make(page, path);
        }
        true
    }

    /// The chosen objects on `page` laid along `path` (the group chosen).
    fn onpath_make(&mut self, page: usize, path: u64) {
        let Some(tab) = self.tab() else { return };
        let items = crate::cutting::chosen_on(tab, page);
        let now = self.graph.now;
        if items.is_empty() {
            self.notify("Elige primero los objetos que quieras poner en un trazado.", now);
            return;
        }
        if !can_make(tab, &items, path) {
            self.notify("Esos objetos ya están en un trazado.", now);
            return;
        }
        let spec = self.onpath_draft.clone();
        self.edit("Objetos en trazado", |t| {
            if let Some(g) = make(t, &items, path, &spec) {
                t.sel = vec![g];
                t.page = page;
            }
        });
    }

    /// Let go after dragging from the objects: over a path they go along it.
    pub(crate) fn onpath_release(&mut self, page: usize, start: Point, end: Point) {
        let Some(tab) = self.tab() else { return };
        let zoom = tab.zoom;
        if end.distance(start) * zoom < 3.0 {
            return;
        }
        match path_at(tab, page, end, 4.0 / zoom) {
            Some(path) => self.onpath_make(page, path),
            None => {
                let now = self.graph.now;
                self.notify("Suelta los objetos sobre un trazado.", now);
            }
        }
    }

    /// A handle dragged to `pos`: where they start or end, or the spacing (they go by spacing
    /// from then on), changed as it moves.
    pub(crate) fn onpath_handle_drag(&mut self, page: usize, group: u64, which: u8, pos: egui::Pos2) {
        let p = self.to_page(page, pos);
        let Some(tab) = self.tab() else { return };
        let Some(g) = tab.doc.get(group) else { return };
        let Some(spec) = g.on_path.as_deref().cloned() else { return };
        let Some((t, closed)) = g.children.iter().find(|c| c.id == spec.path).and_then(track_of) else { return };
        let (l, s) = (t.len(), along(&t, p));
        let mut ns = spec.clone();
        match which {
            0 => ns.start = (s / l * 100.0).clamp(0.0, 100.0),
            1 => ns.end = (s / l * 100.0).clamp(0.0, 100.0),
            _ => {
                let first = layout(&spec, l, closed).first().copied().unwrap_or(0.0);
                ns.by_count = false;
                ns.spacing = (s - first).abs().max(1.0);
            }
        }
        if ns != spec {
            self.onpath_draft = ns.settings();
            self.live_edit("Objetos en trazado", |t| {
                if let Some(n) = t.doc.get_mut(group) {
                    n.on_path = Some(Box::new(ns));
                }
                rebuild_doc(&mut t.doc, &t.layouts);
            });
        }
    }

    /// While the objects are dragged towards a path: a line to the pointer and, over a path, the
    /// boxes of the copies it would take; with the tool, the chosen group's path and handles.
    pub(crate) fn paint_onpath(&self, painter: &egui::Painter) {
        let Some(tab) = self.tab() else { return };
        let accent = self.pal.accent;
        if let Drag::OnPathDraw { page, start, cur } = &self.drag {
            let xf = crate::canvas::xf_to_screen(tab, self.canvas_rect, *page);
            let items = crate::cutting::chosen_on(tab, *page);
            if let (Some(path), Some(b)) = (path_at(tab, *page, *cur, 4.0 / tab.zoom), items_box(&tab.doc, &items)) {
                if let Some(n) = tab.doc.get(path) {
                    let ink = egui::Stroke::new(1.0, accent.gamma_multiply(0.85));
                    let local = b.with_origin(Point::new(-b.width() / 2.0, -b.height() / 2.0));
                    for at in slots(&self.onpath_draft, n).into_iter().take(MOST) {
                        let a = xf * at;
                        let c = [Point::new(local.x0, local.y0), Point::new(local.x1, local.y0), Point::new(local.x1, local.y1), Point::new(local.x0, local.y1)].map(|q| crate::canvas::pt(a * q));
                        painter.add(egui::Shape::closed_line(c.to_vec(), ink));
                    }
                }
            }
            let (p, q) = (crate::canvas::pt(xf * *start), crate::canvas::pt(xf * *cur));
            painter.line_segment([p, q], egui::Stroke::new(2.0, egui::Color32::WHITE));
            painter.line_segment([p, q], egui::Stroke::new(1.0, accent));
            painter.circle_filled(p, 3.5, accent);
            painter.circle_filled(q, 3.0, accent);
            return;
        }
        if self.tool() != crate::tools::Tool::OnPath {
            return;
        }
        let handles = self.onpath_handles();
        let Some((g, page, _, _)) = handles.first().copied() else { return };
        let xf = crate::canvas::xf_to_screen(tab, self.canvas_rect, page);
        // The path, picked out.
        if let Some(path) = tab.doc.get(g).and_then(|n| n.on_path.as_deref().and_then(|s| n.children.iter().find(|c| c.id == s.path))).and_then(crate::booleans::node_outline) {
            for line in crate::canvas::bez_to_screen(xf, &path) {
                painter.add(egui::Shape::line(line, egui::Stroke::new(1.0, accent)));
            }
        }
        let hover = painter.ctx().input(|i| i.pointer.hover_pos());
        let dragged = if let Drag::OnPathHandle { which, .. } = &self.drag { Some(*which) } else { None };
        for (_, _, which, p) in handles {
            let s = crate::canvas::pt(xf * p);
            let hot = dragged == Some(which) || hover.is_some_and(|h| h.distance(s) <= 8.0);
            let fill = if hot { accent } else { egui::Color32::WHITE };
            if which == 2 {
                // The spacing: a diamond on the second copy.
                let r = if hot { 6.5 } else { 5.5 };
                let pts = vec![s + egui::vec2(0.0, -r), s + egui::vec2(r, 0.0), s + egui::vec2(0.0, r), s + egui::vec2(-r, 0.0)];
                painter.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(1.3, accent)));
            } else {
                painter.circle(s, if hot { 5.5 } else { 4.5 }, fill, egui::Stroke::new(1.3, accent));
            }
        }
    }

    /// The tool's options: how many go or how far apart, their alignment, how far from the path
    /// they sit, where along it they start and end and which way; they apply to the chosen group
    /// as they change (or to the next one). «Convertir en objetos» acts on the chosen group.
    pub(crate) fn onpath_options(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let target = self.onpath_target();
        let current = target.and_then(|id| self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.on_path.as_deref().cloned()));
        // What the other way of spacing them gives now (shown dimmed).
        let laid = target.and_then(|id| {
            let n = self.tab()?.doc.get(id)?;
            let s = n.on_path.as_deref()?;
            let (t, closed) = n.children.iter().find(|c| c.id == s.path).and_then(track_of)?;
            let pos = layout(s, t.len(), closed);
            Some((pos.len(), if pos.len() > 1 { (pos[1] - pos[0]).abs() } else { 0.0 }))
        });
        let mut s = current.clone().unwrap_or_else(|| self.onpath_draft.clone());
        let before = s.clone();
        let mut convert_now = false;
        section(ui, &pal, "Objetos en trazado", None, |ui| {
            let w = ui.available_width();
            segmented(ui, &pal, &mut s.by_count, &[(true, "Cantidad"), (false, "Espaciado")], w);
            // Switched over: the value shown dimmed until now is the one kept (nothing jumps).
            if let (true, Some((n, step))) = (s.by_count != before.by_count, laid) {
                if s.by_count {
                    s.count = (n as u32).clamp(1, MOST as u32);
                } else if step > 0.0 {
                    s.spacing = step.clamp(0.5, 10000.0);
                }
            }
            egui::Grid::new("onpath-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Cantidad").tip("Cuántos objetos van a lo largo del trazado");
                ui.add_enabled_ui(s.by_count, |ui| {
                    if s.by_count {
                        num_field!(ui, &mut s.count, 1..=500, ui.add(crate::units::Num::new(&mut s.count).range(1..=500)));
                    } else {
                        let mut shown = laid.map(|l| l.0 as u32).unwrap_or(s.count);
                        ui.add(crate::units::Num::new(&mut shown));
                    }
                });
                ui.end_row();
                ui.label("Espaciado").tip("La distancia entre un objeto y el siguiente, a lo largo del trazado");
                ui.add_enabled_ui(!s.by_count, |ui| {
                    if s.by_count {
                        let mut shown = laid.map(|l| l.1).unwrap_or(s.spacing);
                        ui.add(crate::units::Num::new(&mut shown).max_decimals(1).suffix(" pt"));
                    } else {
                        num_field!(ui, &mut s.spacing, 0.5..=10000.0, ui.add(crate::units::Num::new(&mut s.spacing).range(0.5..=10000.0).speed(0.5).max_decimals(1).suffix(" pt")));
                    }
                });
                ui.end_row();
                ui.label("Desplazamiento").tip("Lo lejos del trazado que van, a un lado o al otro");
                num_field!(ui, &mut s.offset, -1000.0..=1000.0, ui.add(crate::units::Num::new(&mut s.offset).range(-1000.0..=1000.0).speed(0.5).max_decimals(1).suffix(" pt")));
                ui.end_row();
                ui.label("Inicio").tip("Dónde empiezan, a lo largo del trazado");
                num_field!(ui, &mut s.start, 0.0..=100.0, ui.add(crate::units::Num::new(&mut s.start).range(0.0..=100.0).speed(0.5).max_decimals(1).suffix(" %")));
                ui.end_row();
                ui.label("Final").tip("Dónde terminan, a lo largo del trazado");
                num_field!(ui, &mut s.end, 0.0..=100.0, ui.add(crate::units::Num::new(&mut s.end).range(0.0..=100.0).speed(0.5).max_decimals(1).suffix(" %")));
                ui.end_row();
            });
            ui.label(RichText::new("Alineación").size(11.5).color(pal.muted)).tip("Girados como el trazado en cada punto, o derechos");
            segmented(ui, &pal, &mut s.turn, &[(true, "Con el trazado"), (false, "Verticales")], w);
            ui.add_space(2.0);
            crate::theme::checkbox(ui, &mut s.reverse, "Invertir dirección").tip("Recorren el trazado del final al principio");
            ui.add_space(4.0);
            let full = ui.available_width();
            convert_now = ui.add_enabled(current.is_some(), egui::Button::new("Convertir en objetos").min_size(egui::vec2(full, 22.0))).tip("Deja las copias como objetos independientes").clicked();
            crate::theme::note(ui, "Elige los objetos y arrástralos hasta un trazado, o haz clic en él: sus copias se reparten a lo largo del trazado. Arrastra sus tiradores para cambiar el inicio, el final y el espaciado.");
        });
        if s != before {
            self.onpath_draft = s.settings();
            if let (Some(id), true) = (target, current.is_some()) {
                let ss = s.clone();
                self.live_edit("Objetos en trazado", |t| {
                    if let Some(n) = t.doc.get_mut(id) {
                        n.on_path = Some(Box::new(ss));
                    }
                    rebuild_doc(&mut t.doc, &t.layouts);
                });
            }
        }
        if let (true, Some(id)) = (convert_now, target.filter(|_| current.is_some())) {
            self.edit("Convertir en objetos", |t| {
                convert(&mut t.doc, id);
                t.sel = vec![id];
            });
        }
    }
}
