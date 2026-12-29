//! Stitch's newer option cards (2026-12-16): small controls shared by the cards, and the cards
//! themselves: the design's review (and its density over the Lienzo), the threads with their
//! charts, the hoop, the machine's settings, the production sheet, and the stitches made
//! editable.

use crate::app::App;
use crate::model::*;
use crate::stitch::{self, Block, Design, MM};
use crate::stitchcheck::{self, Limits, Problem, Review};
use crate::stitchlib::{self, ThreadChart};
use crate::theme::Tip;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Vec2};
use kurbo::Point;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// A checkbox with a number field at its right that counts only while it is on (dimmed
/// otherwise): `v` in millimetres between `lo` and `hi`. Returns whether anything changed.
pub fn opt_mm(ui: &mut egui::Ui, on: &mut bool, name: &str, tip: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let c = crate::theme::checkbox(ui, on, name).tip(tip);
        changed |= c.changed();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(*on, |ui| {
                let r = crate::theme::fit_num(ui, 78.0, |ui| crate::theme::num_field!(ui, v, lo..=hi, ui.add(crate::units::Num::new(v).range(lo..=hi).speed(0.02).max_decimals(2).suffix(" mm"))));
                changed |= r.changed();
            });
        });
    });
    changed
}

/// The usual cloths (colour, name) the Tela row offers.
const FABRICS: [(u32, &str); 6] = [(0xEFEAE0, "Lino"), (0xFFFFFF, "Blanco"), (0x1D1D1F, "Negro"), (0x1F2A44, "Azul marino"), (0x7A1F2B, "Vino"), (0x2F5D3A, "Verde")];

/// A text in `size`-point type at `at`, cut short with «…» to fit in `room`.
fn clipped(ui: &egui::Ui, at: Pos2, text: &str, size: f32, color: Color32, bold: bool, room: f32) {
    let font = if bold { crate::theme::semibold(size) } else { egui::FontId::proportional(size) };
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(8.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(Pos2::new(at.x, at.y - galley.size().y / 2.0), galley, color);
}

// ---------------------------------------------------------------------------------------------
// What is kept between frames: the options are drawn every frame, the design only changes now
// and then.

/// A fingerprint of the page's stitches: which objects, how many stitches, and where they go.
pub fn blocks_key(blocks: &[(u64, Arc<Vec<Block>>)]) -> u64 {
    let mut h = DefaultHasher::new();
    for (id, bs) in blocks {
        id.hash(&mut h);
        bs.len().hash(&mut h);
        for b in bs.iter() {
            b.pts.len().hash(&mut h);
            b.color.to_u8().hash(&mut h);
            b.stop.hash(&mut h);
            let mut acc = 0u64;
            for (p, j) in &b.pts {
                acc = acc.wrapping_mul(31).wrapping_add(p.x.to_bits() ^ p.y.to_bits().rotate_left(21) ^ u64::from(*j));
            }
            acc.hash(&mut h);
        }
    }
    h.finish()
}

/// The key of the machine design: the stitches (their key), the name and how it is made.
pub fn design_key(blocks: u64, name: &str, s: &crate::stitchui::StitchState) -> u64 {
    let mut h = DefaultHasher::new();
    blocks.hash(&mut h);
    name.hash(&mut h);
    s.optimize.hash(&mut h);
    let o = s.design_opts();
    (o.trim_over.to_bits(), o.join_under.to_bits(), o.min_stitch.to_bits()).hash(&mut h);
    h.finish()
}

static DESIGN: Mutex<Option<(u64, Arc<Design>)>> = Mutex::new(None);
static REVIEW: Mutex<Option<(u64, Arc<Review>)>> = Mutex::new(None);
/// The order the blocks of a page are sewn in: (the page's blocks' key, whether optimised, the
/// order as (object's number in the page's list, block's number in the object)).
type Sewn = Arc<Vec<(usize, usize)>>;
static SEWN: Mutex<Option<(u64, bool, Sewn)>> = Mutex::new(None);

/// The order the page's blocks are sewn in: the layers' order, or, when `optimize`, the one
/// with fewer thread changes and shorter travel (the machine design is made in this order too).
pub fn sewn_order(page: &[(u64, Arc<Vec<Block>>)], key: u64, optimize: bool) -> Sewn {
    if let Some(s) = SEWN.lock().ok().and_then(|g| g.as_ref().filter(|(k, o, _)| *k == key && *o == optimize).map(|(_, _, s)| s.clone())) {
        return s;
    }
    let mut flat: Vec<(usize, usize)> = vec![];
    for (i, (_, bs)) in page.iter().enumerate() {
        for bi in 0..bs.len() {
            flat.push((i, bi));
        }
    }
    if optimize {
        let refs: Vec<&Block> = flat.iter().map(|(i, b)| &page[*i].1[*b]).collect();
        let order = crate::stitchmore::sew_order_idx(&refs);
        flat = order.into_iter().map(|j| flat[j]).collect();
    }
    let s = Arc::new(flat);
    if let Ok(mut g) = SEWN.lock() {
        *g = Some((key, optimize, s.clone()));
    }
    s
}

/// The page's blocks entered as they're sewn: kept while they and the order don't change.
type PageBlocks = Vec<(u64, Arc<Vec<Block>>)>;
static ENTERED: Mutex<Option<(u64, bool, Arc<PageBlocks>)>> = Mutex::new(None);

/// The page's blocks (as the layers give them) with each closed loop entered at its point nearest
/// where the needle is when its turn comes, in the order they're sewn (`optimize`: the optimised
/// one): the thread travels less from object to object, so fewer hops are jumps (2026-12-28).
pub fn entered(page: PageBlocks, optimize: bool) -> PageBlocks {
    if page.len() < 2 && page.iter().all(|(_, bs)| bs.len() < 2) {
        return page;
    }
    let key = blocks_key(&page);
    if let Some(s) = ENTERED.lock().ok().and_then(|g| g.as_ref().filter(|(k, o, _)| *k == key && *o == optimize).map(|(_, _, s)| s.clone())) {
        return (*s).clone();
    }
    // The order (worked out here, so the order of what comes out stays the one kept).
    let mut flat: Vec<(usize, usize)> = vec![];
    for (i, (_, bs)) in page.iter().enumerate() {
        for bi in 0..bs.len() {
            flat.push((i, bi));
        }
    }
    if optimize {
        let refs: Vec<&Block> = flat.iter().map(|(i, b)| &page[*i].1[*b]).collect();
        let order = crate::stitchmore::sew_order_idx(&refs);
        flat = order.into_iter().map(|j| flat[j]).collect();
    }
    let out = crate::stitchmore::with_entries(&page, &flat);
    if let Ok(mut g) = ENTERED.lock() {
        *g = Some((key, optimize, Arc::new(out.clone())));
    }
    out
}

pub fn kept_design(key: u64) -> Option<Arc<Design>> {
    DESIGN.lock().ok().and_then(|g| g.as_ref().filter(|(k, _)| *k == key).map(|(_, d)| d.clone()))
}

pub fn keep_design(key: u64, d: &Design) {
    if let Ok(mut g) = DESIGN.lock() {
        *g = Some((key, Arc::new(d.clone())));
    }
}

/// One path of manual stitches for each of these blocks (one for each thread): its nodes are the
/// needle points, and a jump starts the next piece of the path.
pub fn manual_nodes(blocks: &[Block], next_id: &mut dyn FnMut() -> u64) -> Vec<Node> {
    let mut children: Vec<Node> = vec![];
    for (k, b) in blocks.iter().enumerate() {
        let mut subs: Vec<SubPath> = vec![];
        let mut cur: Vec<PNode> = vec![];
        for (p, jump) in &b.pts {
            if *jump && cur.len() > 1 {
                subs.push(SubPath { nodes: std::mem::take(&mut cur), closed: false });
            } else if *jump {
                cur.clear();
            }
            cur.push(PNode::corner(p.x, p.y));
        }
        if cur.len() > 1 {
            subs.push(SubPath { nodes: cur, closed: false });
        }
        if subs.is_empty() {
            continue;
        }
        let mut n = Node::new(next_id(), &format!("Puntadas {}", k + 1), Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs }), fill: Paint::None, stroke: StrokeStyle::solid(b.color, 0.4), xf: Xf::default(), frame: false }));
        n.stitch = Some(Box::new(stitch::StitchSpec { kind: stitch::StitchKind::Manual, color: Some(b.color), lock: false, underlay: false, ..stitch::StitchSpec::default() }));
        children.push(n);
    }
    children
}

/// A row of a list of problems: an icon, what and where, the whole row a button.
fn issue_row(ui: &mut egui::Ui, pal: &crate::theme::Pal, title: &str, detail: &str, marked: bool, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    if marked {
        // The warning marked on the Lienzo.
        ui.painter().rect_filled(r, 6.0, pal.warn.gamma_multiply(0.16));
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, pal.hover);
    }
    crate::icons::paint(ui, "stitch-alert", Rect::from_center_size(r.left_center() + Vec2::new(11.0, 0.0), Vec2::splat(14.0)), pal.warn);
    let x = r.left() + 26.0;
    let room = r.right() - x - 4.0;
    clipped(ui, Pos2::new(x, r.top() + 11.0), title, 12.0, pal.ink, true, room);
    clipped(ui, Pos2::new(x, r.top() + 24.5), detail, 10.5, pal.muted, false, room);
    resp.tip(tip)
}

impl App {
    /// The page's size (mm).
    fn stitch_page_mm(&self) -> (f64, f64) {
        self.tab().and_then(|t| t.pages().get(t.page).map(|p| (p.w / MM, p.h / MM))).unwrap_or((100.0, 100.0))
    }

    // --- The review ---

    /// The cloth's colour: the page's own.
    fn stitch_fabric(&self) -> Option<Rgba> {
        self.tab().and_then(|t| t.pages().get(t.page).and_then(|p| p.bg)).filter(|c| c.a > 0.5)
    }

    /// What the review finds in the page's stitches (kept while nothing changes).
    pub(crate) fn stitch_review(&self) -> Arc<Review> {
        let blocks = self.stitch_blocks();
        let (w, h) = self.stitch_page_mm();
        let fabric = self.stitch_fabric();
        let mut hs = DefaultHasher::new();
        blocks_key(&blocks).hash(&mut hs);
        (w.to_bits(), h.to_bits()).hash(&mut hs);
        fabric.map(|c| c.to_u8()).hash(&mut hs);
        let key = hs.finish();
        if let Some(r) = REVIEW.lock().ok().and_then(|g| g.as_ref().filter(|(k, _)| *k == key).map(|(_, r)| r.clone())) {
            return r;
        }
        let mut r = stitchcheck::review(&blocks, (w * MM, h * MM), &Limits { fabric, ..Limits::default() });
        if let Some(t) = self.tab() {
            if let Some(pg) = t.pages().get(t.page) {
                r.overlaps = crate::stitchknock::overlapped(pg, &t.doc, &t.layouts);
            }
        }
        let r = Arc::new(r);
        if let Ok(mut g) = REVIEW.lock() {
            *g = Some((key, r.clone()));
        }
        r
    }

    /// These fills leave no thread where a fill above them covers them.
    pub(crate) fn stitch_knockout(&mut self, ids: &[u64]) {
        let now = self.stitch.now;
        let ids = ids.to_vec();
        let n = ids.len();
        self.edit("Quitar solapes", |t| {
            for id in &ids {
                if let Some(node) = t.doc.get_mut(*id) {
                    if let Some(spec) = &mut node.stitch {
                        spec.knockout = true;
                    }
                }
            }
        });
        self.notify(format!("{n} relleno{} sin hilo bajo los de encima.", if n == 1 { "" } else { "s" }), now);
    }

    /// The Revisión card: what to look at before sewing, each problem a click away from its
    /// object, and the density of thread over the Lienzo.
    pub(crate) fn stitch_review_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let rv = self.stitch_review();
        let name_of = |id: u64| self.tab().and_then(|t| t.doc.get(id)).map(|n| n.name.clone()).unwrap_or_else(|| "Objeto".into());
        let rows: Vec<(String, String, u64, Problem)> = rv
            .issues
            .iter()
            .take(8)
            .map(|i| {
                let what = match i.problem {
                    Problem::Short => format!("{} · {}", i.problem.name(), i.count),
                    Problem::Long => format!("{} · {}", i.problem.name(), i.count),
                    Problem::Dense => format!("{} · {} mm²", i.problem.name(), i.count),
                    Problem::Outside => format!("{} · {} puntadas", i.problem.name(), i.count),
                    Problem::Blend => format!("{} · {} puntadas", i.problem.name(), i.count),
                };
                let detail = match i.problem {
                    Problem::Short => format!("{} · la más corta {} mm", name_of(i.node), crate::stitchui::dec(i.worst)),
                    Problem::Long => format!("{} · la más larga {} mm", name_of(i.node), crate::stitchui::dec(i.worst)),
                    Problem::Dense => format!("{} · hasta {}× de hilo", name_of(i.node), crate::stitchui::dec(i.worst)),
                    Problem::Outside => name_of(i.node),
                    Problem::Blend => format!("{} · casi no se verá", name_of(i.node)),
                };
                (what, detail, i.node, i.problem)
            })
            .collect();
        let more = rv.issues.len().saturating_sub(rows.len());
        let (count, peak, stitches) = (rv.issues.len(), rv.peak, rv.stitches);
        let overlapped = rv.overlaps.clone();
        let flag = self.stitch.flag;
        let mut pick: Option<(u64, Problem)> = None;
        let mut knock = false;
        let mut density = self.stitch.show_density;
        crate::theme::fold_section(ui, &pal, "stitch-review", "Revisión", true, |ui| {            if stitches == 0 {
                ui.label(RichText::new("Nada que revisar todavía.").size(11.0).color(pal.muted));
                return;
            }
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                if count == 0 {
                    crate::icons::paint(ui, "circle-check", r, pal.ok);
                    ui.label(RichText::new("Sin avisos").font(crate::theme::semibold(12.0)).color(pal.ink));
                } else {
                    crate::icons::paint(ui, "stitch-alert", r, pal.warn);
                    ui.label(RichText::new(format!("{count} aviso{}", if count == 1 { "" } else { "s" })).font(crate::theme::semibold(12.0)).color(pal.ink));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("Hilo hasta {}×", crate::stitchui::dec(peak as f64))).size(11.0).color(pal.muted)).tip("Cuántas veces cubre el hilo la tela en el sitio con más hilo");
                });
            });
            for (what, detail, node, problem) in &rows {
                let marked = flag == Some((*node, *problem));
                if issue_row(ui, &pal, what, detail, marked, "Elige el objeto y marca en el Lienzo dónde está el aviso").clicked() {
                    pick = Some((*node, *problem));
                }
            }
            if more > 0 {
                ui.label(RichText::new(format!("y {more} más")).size(11.0).color(pal.muted));
            }
            if !overlapped.is_empty() {
                let n = overlapped.len();
                if ui.button(format!("Quitar solapes ({n})")).tip("Los rellenos que otro relleno tapa dejan de coserse debajo de él: menos hilo, sin bultos y menos agujas rotas").clicked() {
                    knock = true;
                }
            }
            crate::theme::checkbox(ui, &mut density, "Ver la densidad del hilo").tip("Colorea el Lienzo según el hilo que lleva cada sitio: verde normal, amarillo denso, naranja muy denso y rojo demasiado");
            if density {
                ui.horizontal_wrapped(|ui| {
                    for (c, name) in [(Color32::from_rgb(52, 199, 89), "Normal"), (Color32::from_rgb(255, 204, 0), "Denso"), (Color32::from_rgb(255, 149, 0), "Mucho"), (Color32::from_rgb(255, 59, 48), "Exceso")] {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, c);
                        ui.label(RichText::new(name).size(10.5).color(pal.muted));
                    }
                });
            }
        });
        if density != self.stitch.show_density {
            self.stitch.show_density = density;
        }
        if let Some((id, problem)) = pick {
            // A second click on the same warning takes its mark off the Lienzo.
            self.stitch.flag = if flag == Some((id, problem)) { None } else { Some((id, problem)) };
            if let Some(t) = self.tab_mut() {
                t.sel = vec![id];
            }
        }
        if knock {
            self.stitch_knockout(&overlapped);
        }
    }

    /// The mark of the warning chosen in the Revisión card, on the Lienzo: two rings round
    /// where it is.
    pub(crate) fn paint_flag(&self, painter: &egui::Painter, view: egui::Rect) {
        let Some((node, problem)) = self.stitch.flag else { return };
        if self.persona != crate::app::Persona::Stitch {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let rv = self.stitch_review();
        let Some(issue) = rv.issues.iter().find(|i| i.node == node && i.problem == problem) else { return };
        let at = crate::canvas::page_to_screen(tab, view, tab.page, issue.at);
        let pal = self.pal;
        painter.circle_stroke(at, 12.0, egui::Stroke::new(2.4, pal.warn));
        painter.circle_stroke(at, 19.0, egui::Stroke::new(1.2, pal.warn.gamma_multiply(0.55)));
    }

    /// The density of thread seen over the page, when it is on.
    pub(crate) fn paint_density(&self, painter: &egui::Painter, view: egui::Rect) {
        if !self.stitch.show_density || self.persona != crate::app::Persona::Stitch {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let rv = self.stitch_review();
        let m = &rv.map;
        if m.cols == 0 || m.rows == 0 {
            return;
        }
        let at = |i: usize, j: usize| crate::canvas::page_to_screen(tab, view, page, Point::new(m.x0 + i as f64 * m.cell, m.y0 + j as f64 * m.cell));
        for j in 0..m.rows {
            let mut i = 0;
            while i < m.cols {
                let Some(c) = stitchcheck::level_color(m.at(i, j)) else {
                    i += 1;
                    continue;
                };
                let start = i;
                while i < m.cols && stitchcheck::level_color(m.at(i, j)) == Some(c) {
                    i += 1;
                }
                let r = Rect::from_two_pos(at(start, j), at(i, j + 1));
                painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
            }
        }
    }

    // --- The threads ---

    /// The Hilos card: each colour stop in the order it is sewn with its thread in a chart; the
    /// colours can be fitted to the chart, and a click on a stop chooses its objects.
    pub(crate) fn stitch_threads_card(&mut self, ui: &mut egui::Ui, d: &Design) {
        let pal = self.pal;
        let chart = self.stitch.chart;
        let stops = crate::stitchsheet::color_stops(d, chart);
        let mismatch = chart != ThreadChart::None && stops.iter().any(|s| s.thread.is_some_and(|(_, c)| ThreadChart::distance(s.color, c) > 0.8));
        let mut new_chart = chart;
        let mut snap = false;
        let mut select: Option<Rgba> = None;
        crate::theme::fold_section(ui, &pal, "stitch-threads", "Hilos", true, |ui| {            ui.horizontal(|ui| {
                ui.label("Carta");
                crate::theme::combo("stitch-chart").width(ui.available_width()).selected_text(chart.name()).show_ui(ui, |ui| {
                    for c in ThreadChart::ALL {
                        ui.selectable_value(&mut new_chart, c, c.name());
                    }
                });
            });
            if d.colors.is_empty() {
                ui.label(RichText::new("Sin hilos todavía.").size(11.0).color(pal.muted));
            }
            for s in &stops {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 6.0, pal.hover);
                }
                let chip = Rect::from_min_size(r.left_center() + Vec2::new(2.0, -7.0), Vec2::new(26.0, 14.0));
                let paint = |c: Rgba| {
                    let [cr, cg, cb, _] = c.to_u8();
                    Color32::from_rgb(cr, cg, cb)
                };
                let thread = s.thread.filter(|_| chart != ThreadChart::None);
                match thread {
                    Some((_, tc)) => {
                        let (a, b) = (Rect::from_min_size(chip.min, Vec2::new(13.0, 14.0)), Rect::from_min_size(chip.min + Vec2::new(13.0, 0.0), Vec2::new(13.0, 14.0)));
                        ui.painter().rect_filled(a, egui::CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 }, paint(s.color));
                        ui.painter().rect_filled(b, egui::CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }, paint(tc));
                    }
                    None => {
                        ui.painter().rect_filled(chip, 3.0, paint(s.color));
                    }
                }
                ui.painter().rect_stroke(chip, 3.0, egui::Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                let count = crate::stitchui::thousands(s.stitches);
                let cw = crate::theme::text_w(ui, &count, 11.0);
                let x = chip.right() + 8.0;
                let label = match thread {
                    Some((n, _)) => format!("{}. {} {} · {}", s.step, chart.maker(), n, stitchlib::color_name(s.color)),
                    None => format!("{}. {} · #{}", s.step, stitchlib::color_name(s.color), s.color.to_hex()),
                };
                clipped(ui, Pos2::new(x, r.center().y), &label, 12.0, pal.ink, false, r.right() - x - cw - 10.0);
                clipped(ui, Pos2::new(r.right() - cw - 4.0, r.center().y), &count, 11.0, pal.muted, false, cw + 2.0);
                let tip = match thread {
                    Some((n, tc)) => format!("#{} → {} {n} (#{})\n{} m de hilo", s.color.to_hex(), chart.maker(), tc.to_hex(), crate::stitchui::dec(s.meters)),
                    None => format!("#{}\n{} m de hilo", s.color.to_hex(), crate::stitchui::dec(s.meters)),
                };
                if resp.tip(tip).clicked() {
                    select = Some(s.color);
                }
            }
            if mismatch && ui.button("Ajustar a la carta").tip("Cambia el hilo de cada objeto por el de la carta que más se le parece: el Lienzo muestra lo que se coserá").clicked() {
                snap = true;
            }
        });
        self.stitch.chart = new_chart;
        if snap {
            self.stitch_snap_threads();
        }
        if let Some(c) = select {
            let ids: Vec<u64> = self.stitch_blocks().iter().filter(|(_, bs)| bs.iter().any(|b| b.color == c)).map(|(id, _)| *id).collect();
            if let Some(t) = self.tab_mut() {
                t.sel = ids;
            }
        }
    }

    /// Every embroidered object of the page takes the thread of the chart nearest its colour.
    pub(crate) fn stitch_snap_threads(&mut self) {
        let chart = self.stitch.chart;
        let now = self.stitch.now;
        if chart == ThreadChart::None {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let Some(pg) = tab.pages().get(tab.page) else { return };
        let mut changes: Vec<(u64, Rgba)> = vec![];
        fn walk(n: &Node, doc: &Document, chart: ThreadChart, out: &mut Vec<(u64, Rgba)>) {
            if let Some(spec) = &n.stitch {
                if let Some(cur) = spec.color.or_else(|| stitch::own_color(n, doc)) {
                    if let Some((_, tc)) = chart.nearest(cur) {
                        if spec.color != Some(tc) {
                            out.push((n.id, tc));
                        }
                    }
                }
            }
            for c in &n.children {
                walk(c, doc, chart, out);
            }
        }
        for l in &pg.layers {
            walk(l, &tab.doc, chart, &mut changes);
        }
        if changes.is_empty() {
            return;
        }
        let n = changes.len();
        self.edit("Ajustar a la carta de hilos", |t| {
            for (id, c) in changes {
                if let Some(node) = t.doc.get_mut(id) {
                    if let Some(spec) = &mut node.stitch {
                        spec.color = Some(c);
                    }
                }
            }
        });
        self.notify(format!("{n} objeto{} con el hilo de la carta.", if n == 1 { "" } else { "s" }), now);
    }

    // --- The cloth ---

    /// The cloth's row in the Diseño card: the usual cloths and a colour of its own. It is the
    /// page's own colour, which the Lienzo shows and the review compares the threads with.
    pub(crate) fn stitch_fabric_row(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let cur = self.stitch_fabric();
        let mut pick: Option<(Rgba, bool)> = None;
        ui.horizontal(|ui| {
            ui.label("Tela");
            for (hex, name) in FABRICS {
                let c = Rgba::hex(hex);
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                let [cr, cg, cb, _] = c.to_u8();
                ui.painter().rect_filled(r, 8.0, Color32::from_rgb(cr, cg, cb));
                ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                if cur.is_some_and(|f| f.to_u8() == c.to_u8()) {
                    ui.painter().rect_stroke(r.expand(2.5), 10.0, egui::Stroke::new(1.6, pal.accent), egui::StrokeKind::Outside);
                }
                if resp.tip(name).clicked() {
                    pick = Some((c, false));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut own = cur.unwrap_or(Rgba::hex(0xEFEAE0));
                if crate::colorui::edit(ui, &mut own) {
                    pick = Some((own, true));
                }
            });
        });
        fn set_cloth(t: &mut crate::app::DocTab, c: Rgba) {
            let page = t.page;
            if let Some(p) = t.pages_mut().get_mut(page) {
                p.bg = Some(c);
            }
            t.canvas.key = None;
        }
        if let Some((c, live)) = pick {
            if live {
                self.live_edit("Tela", |t| set_cloth(t, c));
            } else {
                self.edit("Tela", |t| set_cloth(t, c));
            }
        }
    }

    /// How many stitches these objects have and how much thread they use (m, the bobbin's
    /// third included), as the page sews them.
    pub(crate) fn stitch_objects_stats(&self, ids: &[u64]) -> (usize, f64) {
        let Some(tab) = self.tab() else { return (0, 0.0) };
        let (mut n, mut len) = (0usize, 0.0f64);
        for id in ids {
            let Some(node) = tab.doc.get(*id) else { continue };
            let blocks = match crate::stitchknock::cut_blocks_of(node, &tab.doc, &tab.layouts) {
                Some((b, _)) => b,
                None => stitch::cached_blocks(node, &tab.doc, &tab.layouts),
            };
            for b in blocks.iter() {
                n += b.segments();
                let mut prev: Option<Point> = None;
                for (p, jump) in &b.pts {
                    if let (Some(q), false) = (prev, *jump) {
                        len += q.distance(*p);
                    }
                    prev = Some(*p);
                }
            }
        }
        (n, len / MM / 1000.0 * 1.35)
    }

    /// The page's blocks and the order the design sews them in.
    pub(crate) fn stitch_sewn(&self) -> (Vec<(u64, Arc<Vec<Block>>)>, Sewn) {
        let page = self.stitch_blocks();
        let order = sewn_order(&page, blocks_key(&page), self.stitch.optimize);
        (page, order)
    }

    /// Where each colour begins in the simulation (the stitches sewn before it), and how many
    /// stitches the simulation sews in all, in the order the design sews.
    pub(crate) fn stitch_color_starts(&self) -> (Vec<usize>, usize) {
        let (page, order) = self.stitch_sewn();
        let mut starts = vec![];
        let mut count = 0usize;
        let mut color: Option<Rgba> = None;
        for (i, bi) in order.iter() {
            let b = &page[*i].1[*bi];
            if b.segments() == 0 {
                continue;
            }
            if color != Some(b.color) || b.stop {
                starts.push(count);
                color = Some(b.color);
            }
            count += b.segments();
        }
        (starts, count)
    }

    // --- The hoop ---

    /// The hoop's rows in the Diseño card: the list (with inches), a size of its own, and the
    /// smallest hoop that holds the design.
    pub(crate) fn stitch_hoop_rows(&mut self, ui: &mut egui::Ui, st: &stitch::Stats) {
        let pal = self.pal;
        let (pw, ph) = self.stitch_page_mm();
        let fits = st.w <= pw + 0.5 && st.h <= ph + 0.5;
        let mut pick: Option<(f64, f64)> = None;
        ui.horizontal(|ui| {
            ui.label("Bastidor");
            crate::theme::combo("stitch-hoop").width(ui.available_width()).selected_text(format!("{} × {} mm", pw.round(), ph.round())).show_ui(ui, |ui| {
                for (group, list) in stitchlib::HOOPS {
                    ui.label(RichText::new(*group).size(10.5).color(pal.muted));
                    for &(w, h) in *list {
                        if ui.selectable_label((pw - w).abs() < 0.5 && (ph - h).abs() < 0.5, stitchlib::hoop_label(w, h)).clicked() {
                            pick = Some((w, h));
                        }
                    }
                }
            });
        });
        // A size of its own.
        let (mut ew, mut eh) = self.stitch.hoop_edit.unwrap_or((pw.round(), ph.round()));
        let mut edited = false;
        ui.horizontal(|ui| {
            let w = crate::theme::share_w(ui, &["×"], 2, 6.0);
            edited |= crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut ew, 20.0..=600.0, ui.add(crate::units::Num::new(&mut ew).range(20.0..=600.0).speed(1.0).max_decimals(0).suffix(" mm")))).changed();
            ui.label("×");
            edited |= crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut eh, 20.0..=600.0, ui.add(crate::units::Num::new(&mut eh).range(20.0..=600.0).speed(1.0).max_decimals(0).suffix(" mm")))).changed();
        });
        if edited {
            self.stitch.hoop_edit = Some((ew, eh));
        }
        let (mut apply, mut fit) = (false, false);
        ui.horizontal(|ui| {
            let bw = crate::theme::share_w(ui, &[], 2, 6.0);
            ui.add_enabled_ui(self.stitch.hoop_edit.is_some(), |ui| {
                apply = crate::theme::fit_button(ui, bw, "Aplicar tamaño").tip("El bastidor con ese ancho y alto: el diseño se queda en su centro").clicked();
            });
            ui.add_enabled_ui(st.stitches > 0, |ui| {
                fit = crate::theme::fit_button(ui, bw, "Ajustar al diseño").tip("El bastidor más pequeño de la lista en el que cabe el diseño, con 5 mm de margen").clicked();
            });
        });
        if !fits {
            ui.add(egui::Label::new(RichText::new(format!("El diseño ({} × {} mm) no cabe en este bastidor: elige uno mayor o reduce el diseño.", crate::stitchui::dec(st.w), crate::stitchui::dec(st.h))).size(11.0).color(pal.warn)).wrap());
        }
        let now = self.stitch.now;
        if let Some((w, h)) = pick {
            self.stitch.hoop_edit = None;
            self.stitch_set_hoop(w, h);
        } else if apply {
            if let Some((w, h)) = self.stitch.hoop_edit.take() {
                self.stitch_set_hoop(w, h);
            }
        } else if fit {
            match stitchlib::hoop_for(st.w, st.h, 5.0) {
                Some((w, h)) => {
                    self.stitch.hoop_edit = None;
                    self.stitch_set_hoop(w, h);
                }
                None => self.notify("Ningún bastidor de la lista es tan grande: escribe un tamaño.", now),
            }
        }
    }

    // --- The machine ---

    /// The machine's settings and the file for it: trims and jumps, tiny stitches, the speed,
    /// the format, and the production sheet.
    pub(crate) fn stitch_machine_card(&mut self, ui: &mut egui::Ui, d: &Design) {
        let pal = self.pal;
        crate::theme::fold_section(ui, &pal, "stitch-machine", "Ajustes de la máquina", false, |ui| {            egui::Grid::new("stitch-machine-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Cortar saltos de más de").tip("El hilo se corta antes de un salto más largo que esto");
                crate::theme::num_field!(ui, &mut self.stitch.trim_over, 0.5..=30.0, ui.add(crate::units::Num::new(&mut self.stitch.trim_over).range(0.5..=30.0).speed(0.05).max_decimals(1).suffix(" mm")));
                ui.end_row();
                ui.label("Velocidad").tip("Puntadas por minuto de la máquina: para calcular el tiempo");
                crate::theme::num_field!(ui, &mut self.stitch.spm, 100.0..=1500.0, ui.add(crate::units::Num::new(&mut self.stitch.spm).range(100.0..=1500.0).speed(10.0).max_decimals(0).suffix(" p/min")));
                ui.end_row();
            });
            let (mut join_on, mut join) = (self.stitch.join_on, self.stitch.join_under);
            opt_mm(ui, &mut join_on, "Unir saltos cortos", "Un salto más corto que esto se cose como una puntada: menos saltos y cortes", &mut join, 0.3, 6.0);
            let (mut clean_on, mut clean) = (self.stitch.clean_on, self.stitch.min_stitch);
            opt_mm(ui, &mut clean_on, "Quitar puntadas cortas", "Las puntadas más cortas que esto no se escriben: sólo harían un nudo de hilo", &mut clean, 0.1, 1.0);
            self.stitch.join_on = join_on;
            self.stitch.join_under = join;
            self.stitch.clean_on = clean_on;
            self.stitch.min_stitch = clean;
        });
        crate::theme::section(ui, &pal, "Archivo para la bordadora", None, |ui| {
            let mut f = self.stitch.format;
            crate::theme::combo("stitch-format").width(ui.available_width()).selected_text(stitch::FORMATS[f.min(stitch::FORMATS.len() - 1)].1).show_ui(ui, |ui| {
                for (i, (_, name)) in stitch::FORMATS.iter().enumerate() {
                    if ui.selectable_label(f == i, *name).clicked() {
                        f = i;
                    }
                }
            });
            self.stitch.format = f;
            ui.horizontal_wrapped(|ui| {
                if crate::dialogs_ui::primary(ui, &pal, "Exportar bordado…") {
                    self.stitch_export();
                }
                if ui.button("Importar bordado…").tip("DST, PES, PEC, JEF o EXP: sus puntadas en el Lienzo").clicked() {
                    self.stitch_import();
                }
            });
            if ui.add_enabled(d.stitches.len() > 1, egui::Button::new("Hoja de producción…")).tip("Un PDF con el diseño, su tamaño, las puntadas, el tiempo y cada color con su hilo, en el orden en que se borda").clicked() {
                self.stitch_sheet_export();
            }
        });
    }

    /// The production sheet, written where the person says.
    pub(crate) fn stitch_sheet_export(&mut self) {
        let now = self.stitch.now;
        let d = self.stitch_design();
        if d.stitches.len() < 2 {
            self.notify("El Lienzo no tiene nada bordado: convierte objetos en bordado primero.", now);
            return;
        }
        let (pw, ph) = self.stitch_page_mm();
        let st = d.stats_at(self.stitch.spm);
        let format = stitch::FORMATS[self.stitch.format.min(stitch::FORMATS.len() - 1)].1;
        let info = crate::stitchsheet::SheetInfo { name: &d.name, hoop: (pw, ph), stats: st, spm: self.stitch.spm, chart: self.stitch.chart, format };
        let pdf = crate::stitchsheet::production_sheet(&d, &info);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let Some(path) = crate::fileio::pick_save(&format!("{} - hoja de producción", d.name), "pdf") else { return };
            match std::fs::write(&path, pdf) {
                Ok(()) => self.notify(format!("Hoja de producción guardada: {}", path.display()), now),
                Err(e) => self.notify(format!("No se pudo guardar la hoja: {e}"), now),
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = pdf;
            self.notify("La hoja de producción llegará pronto a esta plataforma.", now);
        }
    }

    // --- Stitches made editable ---

    /// Each of these embroidered objects replaced by its stitches as paths whose nodes are the
    /// needle points (one for each thread), to move, add and remove with the node tools.
    pub(crate) fn stitch_to_manual(&mut self, ids: &[u64]) {
        let now = self.stitch.now;
        let Some(tab) = self.tab() else { return };
        let mut jobs: Vec<(u64, Vec<Block>)> = vec![];
        for id in ids {
            let Some(n) = tab.doc.get(*id) else { continue };
            let Some(spec) = &n.stitch else { continue };
            if matches!(spec.kind, stitch::StitchKind::Manual | stitch::StitchKind::Applique) {
                continue;
            }
            // As the page sews it (a fill with a hole under what lies above it, cut).
            let blocks = match crate::stitchknock::cut_blocks_of(n, &tab.doc, &tab.layouts) {
                Some((b, _)) => b,
                None => stitch::cached_blocks(n, &tab.doc, &tab.layouts),
            };
            if !blocks.is_empty() {
                jobs.push((*id, blocks.to_vec()));
            }
        }
        if jobs.is_empty() {
            self.notify("Este objeto no tiene puntadas que editar.", now);
            return;
        }
        let mut made = vec![];
        self.edit("Puntadas editables", |t| {
            for (id, blocks) in jobs {
                let children = manual_nodes(&blocks, &mut || t.doc.new_id());
                if let Some(old) = t.doc.get_mut(id) {
                    let mut g = Node::new(old.id, &format!("Puntadas · {}", old.name), Kind::Group);
                    g.visible = old.visible;
                    g.locked = old.locked;
                    g.opacity = old.opacity;
                    g.expanded = false;
                    g.children = children;
                    *old = g;
                    made.push(id);
                }
            }
            t.sel = made.clone();
        });
        self.notify("Puntadas editables: elige el trazado y mueve, añade o quita nodos.", now);
    }
}
