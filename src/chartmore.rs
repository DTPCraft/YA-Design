//! What a chart adds to its kind's drawing (2026-12-16): notes placed on it, data labels in
//! bubbles with a point («Llamada»), the data table under its plot, lines from each category's
//! highest to its lowest value, and two more kinds: «Rayos de sol» (a hierarchy in rings: the
//! categories' groups written «Grupo/Parte», or each series with its categories) and
//! «Medidor» (a dial for each category's value).

use super::*;

/// A note on a chart: its words and where it is (chart units: its text's anchor on its baseline,
/// aligned there as its paragraph says).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub text: String,
    pub x: f64,
    pub y: f64,
}

/// A dial's look: how much of a circle its arc takes, how thick it is, a needle, and three
/// coloured bands (low, middle, high) under it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gauge {
    pub sweep: f64,
    pub thick: f64,
    pub needle: bool,
    pub bands: bool,
}

impl Default for Gauge {
    fn default() -> Self {
        Gauge { sweep: 240.0, thick: 0.2, needle: false, bands: false }
    }
}

/// What a chart adds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct More {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// The data table under the plot (columns, lines, areas and mixed charts).
    pub table: bool,
    /// Lines from each category's highest to its lowest value (lines).
    pub high_low: bool,
    /// «Rayos de sol»: the hole in the middle (a share of the radius).
    pub hole: f64,
    pub gauge: Gauge,
    /// A picture behind the whole chart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<PicFill>,
    /// A category's own picture (a slice, a tile, a stage, a bar with one colour each).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_pics: Vec<(u32, PicFill)>,
    /// A picture behind the data, in the plot area (over its colour; asked for on 2026-12-28).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot_pic: Option<PicFill>,
}

impl Default for More {
    fn default() -> Self {
        More { notes: vec![], table: false, high_low: false, hole: 0.22, gauge: Gauge::default(), bg: None, point_pics: vec![], plot_pic: None }
    }
}

// ---------------------------------------------------------------------------------------------
// Pictures

thread_local! {
    /// While a chart is weighed to know whether it changed: its pictures count by their number.
    static WEIGHING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` with the chart's pictures weighed by their numbers alone (not written out as PNG).
pub fn weighing<R>(f: impl FnOnce() -> R) -> R {
    let was = WEIGHING.with(|w| w.replace(true));
    let r = f();
    WEIGHING.with(|w| w.set(was));
    r
}

/// A picture kept in a chart: its pixels and a number that changes with them. Saved as PNG; while
/// the chart is weighed, its number alone.
#[derive(Clone, Debug)]
pub struct Pic(pub Arc<(crate::model::Raster, u64)>);

impl Pic {
    /// A picture (made smaller when larger than 1600 pixels across).
    pub fn new(pm: tiny_skia::Pixmap) -> Pic {
        let most = 1600.0;
        let (w, h) = (pm.width() as f64, pm.height() as f64);
        let pm = if w.max(h) > most {
            let k = most / w.max(h);
            let (nw, nh) = (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
            match tiny_skia::Pixmap::new(nw, nh) {
                Some(mut small) => {
                    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
                    small.draw_pixmap(0, 0, pm.as_ref(), &paint, tiny_skia::Transform::from_scale((nw as f64 / w) as f32, (nh as f64 / h) as f32), None);
                    small
                }
                None => pm,
            }
        } else {
            pm
        };
        let key = {
            use std::hash::Hash;
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            (pm.width(), pm.height(), pm.data()).hash(&mut hs);
            hs.finish()
        };
        Pic(Arc::new((crate::model::Raster(Arc::new(pm)), key)))
    }
    pub fn raster(&self) -> &crate::model::Raster {
        &self.0 .0
    }
    pub fn key(&self) -> u64 {
        self.0 .1
    }
}

impl PartialEq for Pic {
    fn eq(&self, o: &Self) -> bool {
        self.key() == o.key()
    }
}

impl Serialize for Pic {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if WEIGHING.with(|w| w.get()) {
            s.serialize_u64(self.key())
        } else {
            self.raster().serialize(s)
        }
    }
}

impl<'de> Deserialize<'de> for Pic {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = crate::model::Raster::deserialize(d)?;
        Ok(Pic::new((*r.0).clone()))
    }
}

/// How a picture fills a shape: covering it (cut to fit), stretched to it, or repeated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PicFit {
    #[default]
    Cover,
    Stretch,
    Tile,
}
named!(PicFit { Cover => "Rellenar", Stretch => "Estirar", Tile => "Mosaico" });

/// A picture filling a series' bars, slices and areas (and its markers), a category's piece, or
/// the chart's background.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PicFill {
    pub pic: Option<Pic>,
    pub fit: PicFit,
    /// How wide a tile is (points), repeated.
    pub tile: f64,
    /// A series' markers as the picture too (lines and points).
    pub markers: bool,
}

impl Default for PicFill {
    fn default() -> Self {
        PicFill { pic: None, fit: PicFit::Cover, tile: 40.0, markers: false }
    }
}

impl PicFill {
    /// The paint that puts the picture over `r` (chart units) as it asks.
    pub fn paint(&self, r: Rect) -> Option<crate::model::Paint> {
        use crate::model::{Paint, PatternFill, PatternKind, PatternTile};
        let pic = self.pic.as_ref()?;
        let (iw, ih) = (pic.raster().w().max(1) as f64, pic.raster().h().max(1) as f64);
        let (rw, rh) = (r.width().max(0.01), r.height().max(0.01));
        let (tw, th, scale, offset) = match self.fit {
            PicFit::Stretch => (rw, rh, rw, [r.x0, r.y0]),
            PicFit::Tile => (iw, ih, self.tile.clamp(2.0, 2000.0), [r.x0, r.y0]),
            PicFit::Cover => {
                let w = rw.max(rh * iw / ih);
                let h = w * ih / iw;
                (iw, ih, w, [r.center().x - w / 2.0, r.center().y - h / 2.0])
            }
        };
        let tile = PatternTile { name: String::new(), w: tw, h: th, shapes: vec![], image: Some(pic.raster().clone()) };
        Some(Paint::Pattern(PatternFill { kind: PatternKind::Dots, fg: Rgba::BLACK, bg: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }, scale, angle: 0.0, tile: Some(tile), offset }))
    }
}

/// A chart's pieces in their order: runs of plain pieces and the pictures between them.
pub enum Piece<'a> {
    Prims(&'a [Prim]),
    Pic(&'a BezPath, &'a crate::model::Paint),
}

/// The pieces of `b` in the order they are drawn.
pub fn pieces(b: &Built) -> Vec<Piece<'_>> {
    let mut out = vec![];
    let mut from = 0;
    for (at, path, paint) in &b.pics {
        let at = (*at).clamp(from, b.prims.len());
        if at > from {
            out.push(Piece::Prims(&b.prims[from..at]));
            from = at;
        }
        out.push(Piece::Pic(path, paint));
    }
    if from < b.prims.len() {
        out.push(Piece::Prims(&b.prims[from..]));
    }
    out
}

impl Chart {
    /// The picture filling series `s`'s piece of category `i` (its own, or its series'), if any.
    pub fn pic_for(&self, s: usize, i: Option<usize>) -> Option<&PicFill> {
        let own = i.and_then(|i| self.more.point_pics.iter().find(|(k, _)| *k as usize == i).map(|(_, p)| p));
        own.or_else(|| self.series.get(s).and_then(|x| x.pic.as_ref())).filter(|p| p.pic.is_some())
    }
}

impl More {
    pub fn is_plain(&self) -> bool {
        *self == More::default()
    }
}

/// Whether a kind can show the data table under its plot.
pub fn has_table(k: ChartKind) -> bool {
    matches!(k, ChartKind::Column | ChartKind::Line | ChartKind::Area | ChartKind::Combo)
}

impl Chart {
    /// A note added in the middle of its plot; its number.
    pub fn add_note(&mut self, text: &str) -> usize {
        let at = self.built.as_ref().map(|b| b.plot.center()).unwrap_or(Point::new(self.w / 2.0, self.h / 2.0));
        self.more.notes.push(Note { text: text.into(), x: at.x, y: at.y });
        self.more.notes.len() - 1
    }
    /// Note `k` taken away: the later notes' own types and places go with them.
    pub fn remove_note(&mut self, k: usize) {
        if k >= self.more.notes.len() {
            return;
        }
        self.more.notes.remove(k);
        let k = k as u32;
        let shift = |p: Part| -> Option<Part> {
            match p {
                Part::Note(j) if j == k => None,
                Part::Note(j) if j > k => Some(Part::Note(j - 1)),
                p => Some(p),
            }
        };
        self.looks = std::mem::take(&mut self.looks).into_iter().filter_map(|(p, l)| shift(p).map(|q| (q, l))).collect();
        self.fmts = std::mem::take(&mut self.fmts).into_iter().filter_map(|(p, f)| shift(p).map(|q| (q, f))).collect();
        self.rich = std::mem::take(&mut self.rich).into_iter().filter_map(|(p, r)| shift(p).map(|q| (q, r))).collect();
    }
}

/// A piece of a ring of «Rayos de sol»: its ring (0 the innermost), its angles, value, name and
/// colour, its series and category (a group has none), and whether nothing is outside it.
pub(super) struct Ray {
    pub ring: usize,
    pub a0: f64,
    pub a1: f64,
    pub value: f64,
    pub name: String,
    pub color: Rgba,
    pub series: usize,
    pub point: Option<usize>,
    pub leaf: bool,
}

struct SunNode {
    name: String,
    value: f64,
    kids: Vec<SunNode>,
    series: usize,
    point: Option<usize>,
}

fn sum_up(n: &mut SunNode) -> f64 {
    if !n.kids.is_empty() {
        n.value = n.kids.iter_mut().map(sum_up).sum();
    }
    n.value
}

fn depth(n: &SunNode) -> usize {
    1 + n.kids.iter().map(depth).max().unwrap_or(0)
}

/// `c` lighter by `t` (0..1).
fn lighter(c: Rgba, t: f64) -> Rgba {
    chart3d::toward_white(c, t)
}

impl B<'_> {
    /// The notes, over everything.
    pub(super) fn notes(&mut self) {
        let c = self.c;
        for (k, n) in c.more.notes.iter().enumerate() {
            let part = Part::Note(k as u32);
            let align = c.fmt_of(Some(part)).align.map(charttext::align_k).unwrap_or(0.5);
            // Its lines as far apart as its paragraph says, inside its indents (charttext.rs).
            self.lines_text(part, &n.text, Point::new(n.x, n.y), c.size, c.ink, false, align, 0.0, None);
        }
    }

    /// A data label in a bubble pointing at its value («Llamada»): `anchor` the value's place,
    /// `dir` the way the bubble goes from it; dragged, the bubble moves and still points there.
    pub(super) fn callout(&mut self, part: Part, t: &str, anchor: Point, dir: Vec2, lab: f64, fill: Rgba) {
        let lk = self.c.chain_look(part);
        if lk.hidden || t.trim().is_empty() {
            return;
        }
        let (size, ink, bold, fmt) = self.rich_fmt(part, lab, ink_on(fill), false);
        let w = self.measure(t, size, bold, &fmt);
        let (bw, bh) = (w + size * 1.0, size * 1.6);
        let reach = size * 0.75;
        let off = if dir.x.abs() > dir.y.abs() { bw / 2.0 } else { bh / 2.0 };
        let ctr = anchor + dir * (reach + off) + Vec2::new(lk.dx, lk.dy);
        let r = Rect::from_center_size(ctr, (bw, bh));
        let body = kurbo::RoundedRect::from_rect(r, bh * 0.32).to_path(0.1);
        // The point: from the bubble's middle to the value, the bubble over it.
        let to = anchor - ctr;
        let len = to.hypot().max(1e-9);
        let side = Vec2::new(-to.y, to.x) / len * (size * 0.36).min(bh * 0.3);
        let tip = anchor - to / len * 1.5;
        let point = polygon(&[ctr + side, ctr - side, tip]);
        let mut shade = body.clone();
        shade.apply_affine(Affine::translate((0.0, 1.0)));
        self.fill(shade, Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.12 });
        self.fill(point, fill);
        self.fill(body, fill);
        self.text_in(t, Point::new(ctr.x, base(ctr.y, size)), size, ink, bold, 0.5, 0.0, fmt);
        self.regions.push(Region { part, rect: r, index: None });
    }

    /// The data table's height and its first column's width (the series' keys and names).
    pub(super) fn table_room(&self, lab: f64) -> (f64, f64) {
        let c = self.c;
        let size = self.psize(Part::Table, lab * 0.95);
        let rh = size * 1.75;
        let names = c.series.iter().map(|s| self.ptw(Part::Table, &s.name, size, false)).fold(0.0, f64::max);
        ((1 + c.series.len()) as f64 * rh, names + size * 1.6 + 10.0)
    }

    /// The data table under the plot: the categories across (in their slots), each series below
    /// with its key, name and values, on hairlines.
    pub(super) fn data_table(&mut self, plot: Rect, slots: &[(f64, f64)], labels: &[String], lab: f64) {
        let c = self.c;
        let size = self.psize(Part::Table, lab * 0.95);
        let rh = size * 1.75;
        let (h, name_w) = self.table_room(lab);
        let top = plot.y1;
        let left = plot.x0 - name_w;
        let bottom = top + h;
        let grid = c.grid_color;
        let muted = self.muted();
        let rows = 1 + c.series.len();
        for r in 0..=rows {
            let y = top + r as f64 * rh;
            self.seg(Point::new(if r == 0 { plot.x0 } else { left }, y), Point::new(plot.x1, y), grid, 0.75);
        }
        self.seg(Point::new(left, top + rh), Point::new(left, bottom), grid, 0.75);
        for (i, (a, b)) in slots.iter().enumerate() {
            self.seg(Point::new(*a, top), Point::new(*a, bottom), grid, 0.75);
            if i + 1 == slots.len() || (b - slots[i + 1].0).abs() > 0.01 {
                self.seg(Point::new(*b, top), Point::new(*b, bottom), grid, 0.75);
            }
        }
        for (i, l) in labels.iter().enumerate() {
            let Some((a, b)) = slots.get(i) else { break };
            let t = self.fit_part(Part::Table, l, size, false, (b - a) - 4.0);
            self.ptext(Part::Table, &t, Point::new((a + b) / 2.0, base(top + rh / 2.0, size)), size, muted, false, 0.5, 0.0);
        }
        for (s, ser) in c.series.iter().enumerate() {
            let cy = top + (s as f64 + 1.5) * rh;
            let key = size * 0.7;
            let col = self.scolor(s);
            self.fill(kurbo::RoundedRect::new(left + 5.0, cy - key / 2.0, left + 5.0 + key, cy + key / 2.0, 1.5).to_path(0.1), col);
            let t = self.fit_part(Part::Table, &ser.name, size, false, name_w - key - 14.0);
            self.ptext(Part::Table, &t, Point::new(left + 9.0 + key, base(cy, size)), size, c.ink, false, 0.0, 0.0);
            for (i, (a, b)) in slots.iter().enumerate() {
                if let Some(v) = c.value(s, i) {
                    let v = self.fmt(v);
                    let t = self.fit_part(Part::Table, &v, size, false, (b - a) - 4.0);
                    self.ptext(Part::Table, &t, Point::new((a + b) / 2.0, base(cy, size)), size, c.ink, false, 0.5, 0.0);
                }
            }
        }
        self.regions.push(Region { part: Part::Table, rect: Rect::new(left, top, plot.x1, bottom), index: None });
    }

    // -- «Rayos de sol»

    /// The rings of «Rayos de sol» and how many there are: the categories' groups when they are
    /// written «Grupo/Parte» (the first series' values), else each series round its categories,
    /// else one ring of categories.
    pub(super) fn rays(&self) -> (Vec<Ray>, usize) {
        let c = self.c;
        let n = c.rows();
        let hier = (0..n).any(|i| c.categories.get(i).is_some_and(|t| t.contains('/')));
        let by_series = !hier && c.series.len() > 1;
        let mut roots: Vec<SunNode> = vec![];
        if by_series {
            for (s, ser) in c.series.iter().enumerate() {
                let kids: Vec<SunNode> = (0..n).filter_map(|i| c.value(s, i).filter(|v| *v > 0.0).map(|v| SunNode { name: c.category(i), value: v, kids: vec![], series: s, point: Some(i) })).collect();
                if !kids.is_empty() {
                    roots.push(SunNode { name: ser.name.clone(), value: 0.0, kids, series: s, point: None });
                }
            }
        } else {
            for i in 0..n {
                let Some(v) = c.value(0, i).filter(|v| *v > 0.0) else { continue };
                let name = c.category(i);
                let mut path: Vec<String> = name.split('/').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if path.is_empty() {
                    path.push(name);
                }
                let mut level: &mut Vec<SunNode> = &mut roots;
                for (d, part) in path.iter().enumerate() {
                    if d + 1 == path.len() {
                        level.push(SunNode { name: part.clone(), value: v, kids: vec![], series: 0, point: Some(i) });
                    } else {
                        let at = match level.iter().position(|x| x.point.is_none() && x.name == *part) {
                            Some(k) => k,
                            None => {
                                level.push(SunNode { name: part.clone(), value: 0.0, kids: vec![], series: 0, point: None });
                                level.len() - 1
                            }
                        };
                        level = &mut level[at].kids;
                    }
                }
            }
        }
        let total: f64 = roots.iter_mut().map(sum_up).sum();
        let rings = roots.iter().map(depth).max().unwrap_or(0);
        let mut out = vec![];
        if total <= 0.0 {
            return (out, rings);
        }
        let start = -FRAC_PI_2 + c.start_angle.to_radians();
        let dir = if c.clockwise { 1.0 } else { -1.0 };
        // Each node: its share of its parent's angle, its colour from its parent's (lighter for
        // each sibling further on, and again each ring further out).
        fn place(c: &Chart, nodes: &[SunNode], from: f64, span: f64, total: f64, ring: usize, dir: f64, parent: Rgba, out: &mut Vec<Ray>) {
            let mut a = from;
            let m = nodes.len().max(1);
            for (j, nd) in nodes.iter().enumerate() {
                let sweep = if total > 0.0 { nd.value / total * span } else { 0.0 };
                let (a0, a1) = if dir > 0.0 { (a, a + sweep) } else { (a - sweep, a) };
                a += dir * sweep;
                let own = nd.point.and_then(|i| c.point_colors.get(i).copied().flatten());
                let color = own.unwrap_or_else(|| lighter(parent, 0.14 + 0.34 * (j as f64 + 0.5) / m as f64));
                out.push(Ray { ring, a0, a1, value: nd.value, name: nd.name.clone(), color, series: nd.series, point: nd.point, leaf: nd.kids.is_empty() });
                if !nd.kids.is_empty() {
                    place(c, &nd.kids, if dir > 0.0 { a0 } else { a1 }, sweep, nd.value, ring + 1, dir, color, out);
                }
            }
        }
        // The innermost ring in the palette's colours (each series' own when they are the groups).
        let mut a = start;
        for (j, nd) in roots.iter().enumerate() {
            let sweep = nd.value / total * TAU;
            let (a0, a1) = if dir > 0.0 { (a, a + sweep) } else { (a - sweep, a) };
            a += dir * sweep;
            let own = nd.point.and_then(|i| c.point_colors.get(i).copied().flatten());
            let color = own.unwrap_or(if by_series { self.scolor(nd.series) } else { self.pcolor(j) });
            out.push(Ray { ring: 0, a0, a1, value: nd.value, name: nd.name.clone(), color, series: nd.series, point: nd.point, leaf: nd.kids.is_empty() });
            if !nd.kids.is_empty() {
                place(c, &nd.kids, if dir > 0.0 { a0 } else { a1 }, sweep, nd.value, 1, dir, color, &mut out);
            }
        }
        (out, rings)
    }

    /// The words on a ray: its name, value and share of the whole, as the labels ask.
    pub(super) fn ray_label(&self, r: &Ray, total: f64) -> Vec<String> {
        let c = self.c;
        let mut out = vec![];
        if c.show_category || !(c.show_values || c.show_percent || c.show_series) {
            out.push(r.name.clone());
        }
        let mut l = vec![];
        if c.show_values {
            l.push(self.fmt(r.value));
        }
        if c.show_percent && total > 0.0 {
            l.push(self.pct(r.value / total * 100.0));
        }
        if !l.is_empty() {
            out.push(l.join(" · "));
        }
        out
    }

    /// A ray's label piece: a category's value of its series, a group the labels of its series.
    pub(super) fn ray_part(r: &Ray) -> Part {
        match r.point {
            Some(i) => Part::PointValue(r.series as u32, i as u32),
            None => Part::SeriesValues(r.series as u32),
        }
    }

    /// «Rayos de sol» flat: its rings round a hole, each piece edged in white, the words on those
    /// they fit on.
    pub(super) fn sunburst(&mut self, area: Rect) {
        let c = self.c;
        let (rays, rings) = self.rays();
        let lab = c.size * 0.92;
        if rays.is_empty() {
            let m = self.muted();
            self.text("Rayos de sol necesita valores positivos", Point::new(area.center().x, base(area.center().y, lab)), lab, m, false, 0.5, 0.0);
            return;
        }
        let r = (area.width().min(area.height()) / 2.0 - 2.0).max(10.0);
        let ctr = area.center();
        let hole = c.more.hole.clamp(0.0, 0.8) * r;
        let thick = (r - hole) / rings.max(1) as f64;
        let total: f64 = rays.iter().filter(|x| x.ring == 0).map(|x| x.value).sum();
        let shadow_at = self.prims.len();
        for ray in &rays {
            let ri = hole + ray.ring as f64 * thick;
            let ro = ri + thick;
            let sweep = ray.a1 - ray.a0;
            let path = if sweep >= TAU - 1e-6 {
                let mut p = kurbo::Circle::new(ctr, ro).to_path(0.05);
                if ri > 0.0 {
                    for el in kurbo::Circle::new(ctr, ri).to_path(0.05).elements() {
                        p.push(*el);
                    }
                }
                p
            } else {
                kurbo::CircleSegment::new(ctr, ro, ri, ray.a0, sweep).to_path(0.05)
            };
            let mid = (ray.a0 + ray.a1) / 2.0;
            self.finish_fill(&path, ray.color, ctr + unit(mid) * ro, ctr + unit(mid) * ri.max(ro * 0.1));
            if ray.point.is_some() {
                self.pic_over(&path, ray.series, ray.point);
            }
            self.stroke(path.clone(), Rgba::WHITE, 1.2, None);
            self.marks.push(Mark { series: ray.series, point: ray.point.unwrap_or(usize::MAX), path });
        }
        if c.finish.shadow > 0.0 {
            self.soft_shadows(shadow_at, &[(Rect::from_center_size(ctr, (2.0 * r, 2.0 * r)), r)]);
        }
        for ray in &rays {
            let lines = self.ray_label(ray, total);
            if lines.is_empty() {
                continue;
            }
            let part = Self::ray_part(ray);
            let size = self.psize(part, lab);
            let ri = hole + ray.ring as f64 * thick;
            let rm = ri + thick / 2.0;
            let sweep = ray.a1 - ray.a0;
            let whole = sweep >= TAU - 1e-6;
            let mid = if whole { -FRAC_PI_2 } else { (ray.a0 + ray.a1) / 2.0 };
            let p = if whole && ri <= 0.0 { ctr } else { ctr + unit(mid) * rm };
            // As many of its lines as fit in the piece: a level box at its middle, measured across
            // the ring and along it.
            let fits = |w: f64, h: f64| -> bool {
                if whole && ri <= 0.0 {
                    return w <= 2.0 * thick * 0.85 && h <= 2.0 * thick * 0.85;
                }
                let (cs, sn) = (mid.cos().abs(), mid.sin().abs());
                w * cs + h * sn <= thick * 0.92 && w * sn + h * cs <= sweep.min(std::f64::consts::PI) * rm * 0.92
            };
            let lh = size * 1.2;
            let mut shown: Vec<String> = vec![];
            let mut widest: f64 = 0.0;
            for l in &lines {
                let w = self.ptw(part, l, size, false) + 4.0;
                if fits(widest.max(w), (shown.len() + 1) as f64 * lh) {
                    widest = widest.max(w);
                    shown.push(l.clone());
                } else {
                    break;
                }
            }
            if shown.is_empty() {
                continue;
            }
            let y0 = p.y - (shown.len() as f64 - 1.0) * lh / 2.0;
            for (k, l) in shown.iter().enumerate() {
                self.ptext(part, l, Point::new(p.x, base(y0 + k as f64 * lh, size)), size, ink_on(ray.color), false, 0.5, 0.0);
            }
        }
    }

    // -- «Medidor»

    /// The dials' scale: the value axis's limits, or from zero (or a round number under the
    /// lowest value) to a round number over the highest.
    pub(super) fn gauge_range(&self) -> (f64, f64) {
        let c = self.c;
        let vals: Vec<f64> = (0..c.rows()).filter_map(|i| c.value(0, i)).collect();
        let hi_v = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let lo_v = vals.iter().cloned().fold(f64::INFINITY, f64::min);
        let lo = c.y.min.unwrap_or(if lo_v.is_finite() && lo_v < 0.0 {
            let st = nice_step(lo_v.abs(), 4.0);
            (lo_v / st).floor() * st
        } else {
            0.0
        });
        let hi = c.y.max.unwrap_or_else(|| {
            if !hi_v.is_finite() || hi_v <= lo {
                lo + 100.0
            } else {
                let st = nice_step(hi_v - lo, 5.0);
                lo + ((hi_v - lo) / st).ceil() * st
            }
        });
        (lo, if hi > lo { hi } else { lo + 1.0 })
    }

    /// «Medidor»: a dial for each category's value of the first series, side by side, each with
    /// its arc (the value's part in colour, round ends), its number in the middle, its name, and
    /// its scale's ends; a needle and three bands when asked.
    pub(super) fn gauge(&mut self, area: Rect) {
        let c = self.c;
        let lab = c.size * 0.92;
        let vals: Vec<(usize, f64)> = (0..c.rows()).filter_map(|i| c.value(0, i).map(|v| (i, v))).collect();
        if vals.is_empty() {
            let m = self.muted();
            self.text("Un medidor necesita un valor", Point::new(area.center().x, base(area.center().y, lab)), lab, m, false, 0.5, 0.0);
            return;
        }
        let g = c.more.gauge.clone();
        let sweep = g.sweep.clamp(90.0, 340.0).to_radians();
        let start = -FRAC_PI_2 - sweep / 2.0;
        // How far below its centre the arc reaches (a share of its radius).
        let low = (sweep / 2.0 - FRAC_PI_2).sin().max(0.0);
        let k = vals.len();
        // The grid that gives each dial the most room.
        let mut best = (1usize, 0.0f64);
        for cols in 1..=k {
            let rows = k.div_ceil(cols);
            let (cw, ch) = (area.width() / cols as f64, area.height() / rows as f64);
            let r = (cw / 2.0 - 6.0).min((ch - lab * 3.2) / (1.0 + low.max(0.25))).max(4.0);
            if r > best.1 {
                best = (cols, r);
            }
        }
        let (cols, r) = best;
        let rows = k.div_ceil(cols);
        let (cw, ch) = (area.width() / cols as f64, area.height() / rows as f64);
        let (lo, hi) = self.gauge_range();
        let muted = self.muted();
        let t = (g.thick.clamp(0.04, 0.5) * r).max(2.0);
        let frac = |v: f64| ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        for (n, (i, v)) in vals.iter().enumerate() {
            let (col_i, row_i) = (n % cols, n / cols);
            // Centred in its cell: the arc and the name under it.
            let block = r * (1.0 + low.max(0.25)) + lab * 2.6;
            let top = area.y0 + row_i as f64 * ch + (ch - block).max(0.0) / 2.0;
            let ctr = Point::new(area.x0 + (col_i as f64 + 0.5) * cw, top + r);
            let color = if c.vary || vals.len() > 1 { self.pcolor(*i) } else { self.scolor(0) };
            let arc = |a0: f64, a1: f64, ro: f64, ri: f64| -> BezPath { kurbo::CircleSegment::new(ctr, ro, ri, a0, (a1 - a0).max(1e-6)).to_path(0.05) };
            let cap = |b: &mut B, a: f64, ro: f64, ri: f64, col: Rgba| {
                let m = (ro + ri) / 2.0;
                b.fill(kurbo::Circle::new(ctr + unit(a) * m, (ro - ri) / 2.0).to_path(0.05), col);
            };
            let track = arc(start, start + sweep, r, r - t);
            let fv = frac(*v);
            let shadow_at = self.prims.len();
            if g.bands {
                // Low, middle and high, thinner, on the outer edge; the value with the needle.
                let bands = [(0.0, 1.0 / 3.0, c.down), (1.0 / 3.0, 2.0 / 3.0, Rgba::hex(0xFFCC00)), (2.0 / 3.0, 1.0, c.up)];
                for (f0, f1, col) in bands {
                    self.fill(arc(start + sweep * f0, start + sweep * f1, r, r - t * 0.55), col);
                }
                let ticks = 10;
                for q in 0..=ticks {
                    let a = start + sweep * q as f64 / ticks as f64;
                    let long = q % 5 == 0;
                    self.seg(ctr + unit(a) * (r - t * 0.6), ctr + unit(a) * (r - t * if long { 1.15 } else { 0.9 }), muted, if long { 1.2 } else { 0.75 });
                }
            } else {
                let grey = with_alpha(c.grid_color, 0.9);
                self.fill(track.clone(), grey);
                cap(self, start, r, r - t, grey);
                cap(self, start + sweep, r, r - t, grey);
                if fv > 0.0005 {
                    let a1 = start + sweep * fv;
                    let path = arc(start, a1, r, r - t);
                    self.finish_fill(&path, color, ctr + unit(a1) * r, ctr + unit(start) * r);
                    cap(self, start, r, r - t, color);
                    cap(self, a1, r, r - t, color);
                }
            }
            if c.finish.shadow > 0.0 {
                self.soft_shadows(shadow_at, &[(Rect::new(ctr.x - r, ctr.y - r, ctr.x + r, ctr.y + r * low.max(0.1)), r * 0.5)]);
            }
            if g.needle || g.bands {
                let a = start + sweep * fv;
                let tip = ctr + unit(a) * (r - t * 0.35);
                let side = unit(a + FRAC_PI_2) * (t * 0.16).clamp(1.2, 5.0);
                let back = ctr - unit(a) * (t * 0.4);
                self.fill(polygon(&[back + side, tip, back - side]), c.ink);
                self.fill(kurbo::Circle::new(ctr, (t * 0.32).clamp(2.0, 9.0)).to_path(0.05), c.ink);
                self.fill(kurbo::Circle::new(ctr, (t * 0.12).clamp(0.8, 3.0)).to_path(0.05), Rgba::WHITE);
            }
            self.marks.push(Mark { series: 0, point: *i, path: track });
            // Its number, name and scale's ends.
            let part = Part::PointValue(0, *i as u32);
            let vsize = self.psize(part, (r * 0.34).min(c.size * 3.2).max(lab));
            let has_needle = g.needle || g.bands;
            let vy = if has_needle { ctr.y + r * (0.18 + low * 0.5).min(0.5) + vsize * 0.35 } else if sweep >= 200f64.to_radians() { ctr.y + vsize * 0.35 } else { ctr.y - r * 0.12 };
            let words = {
                let mut parts = vec![];
                if c.show_series {
                    if let Some(s) = c.series.first() {
                        parts.push(s.name.clone());
                    }
                }
                parts.push(self.fmt(*v));
                if c.show_percent {
                    parts.push(self.pct(fv * 100.0));
                }
                parts.join(" · ")
            };
            self.ptext(part, &words, Point::new(ctr.x, vy), vsize, c.ink, true, 0.5, 0.0);
            let name_y = (vy + lab * 1.5).max(ctr.y + r * low + lab * 1.2);
            let name = self.fit_part(Part::XLabels, &c.category(*i), lab, false, cw - 8.0);
            self.ptext(Part::XLabels, &name, Point::new(ctr.x, name_y), lab, muted, false, 0.5, 0.0);
            if c.y.show {
                let small = lab * 0.9;
                for (f, txt) in [(0.0, self.fmt(lo)), (1.0, self.fmt(hi))] {
                    let a = start + sweep * f;
                    let p = ctr + unit(a) * (r - t / 2.0);
                    let below = p.y + t / 2.0 + small * 1.15;
                    self.ptext(Part::YLabels, &txt, Point::new(p.x, below), small, muted, false, 0.5, 0.0);
                }
            }
        }
    }
}
