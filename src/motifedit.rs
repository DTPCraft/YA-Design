//! The motif editor («Editor de motivos») and the list of motifs in the Trazado options
//! («Motivo a lo largo del trazado»). Choosing a motif from the list puts it on the chosen lines
//! and opens the editor for its kind; «Crear motivo» opens it to make a new one, of any of the
//! five kinds (src/motifkinds.rs), from the objects chosen on the Lienzo: Caligrafía (angle,
//! roundness and diameter, each fixed, random or with the pen's pressure), Difusión (size,
//! spacing, scatter and rotation, fixed or random), Arte (width, how it fits the line, with
//! guides to drag; direction, flips, colours, corners), Pincel (shape and bristles) and Mosaico
//! (its five tiles chosen among the objects, scale, spacing, flips, fit and colours). A preview
//! on a sample curve with corners shows it as it changes, and the chosen lines show it too
//! («Previsualizar»). OK keeps it in the document and every line drawn with it follows; Cancel
//! puts everything back.

use crate::app::App;
use crate::model::*;
use crate::motifkinds::*;
use crate::theme::Tip;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use kurbo::{Affine, BezPath};

/// The editor's state (a window).
pub struct MotifEdit {
    /// Making a new motif (the five kinds offered) or editing one.
    pub create: bool,
    pub kind: MotifKind,
    pub name: String,
    /// The motif edited as it was (the lines drawn with it follow the changes).
    pub orig: Option<Motif>,
    /// What it starts as (nothing to keep when OK finds it the same).
    start: Option<Motif>,
    /// The art of Difusión and Arte: shapes (or a picture) in their box, with the motif's other
    /// values.
    pub art: Motif,
    pub pen: PenSet,
    pub spray: SpraySet,
    pub arts: ArtSet,
    pub bristle: BristleSet,
    pub tiles: TileSet,
    /// Arte's width and Mosaico's scale (in line widths).
    pub size: f64,
    pub keep_line: bool,
    /// Mosaico: the tiles to choose from (the motif's own and the objects chosen on the Lienzo).
    pub choices: Vec<Tile>,
    /// The lines chosen: they show the motif as it is edited.
    pub targets: Vec<u64>,
    pub preview: bool,
    /// Their strokes before, to put back.
    before: Option<Vec<(u64, StrokeStyle)>>,
    /// The colour of the lines (the preview's).
    pub ink: Rgba,
    /// The name made up for a new motif (changes with its kind until typed over).
    auto_name: bool,
    /// Arte: the guide being dragged.
    guide: Option<usize>,
    /// The preview's picture and what it shows.
    pic: Option<(u64, egui::TextureHandle)>,
}

impl MotifEdit {
    /// The editor on a motif (its settings read as its kind's).
    pub fn edit(m: &Motif, targets: Vec<u64>, ink: Rgba, nib: Option<Nib>) -> MotifEdit {
        let kind = kind_of(m);
        let tiles = tiles_of(m);
        let mut ed = MotifEdit {
            create: false,
            kind,
            name: m.name.clone(),
            orig: Some(m.clone()),
            start: None,
            art: m.clone(),
            pen: pen_of(Some(m), nib),
            spray: spray_of(m),
            arts: art_of(m),
            bristle: bristle_of(m),
            choices: tiles.tiles().cloned().collect(),
            tiles,
            size: m.size,
            keep_line: m.keep_line,
            targets,
            preview: true,
            before: None,
            ink,
            auto_name: false,
            guide: None,
            pic: None,
        };
        ed.start = Some(ed.motif());
        ed
    }

    /// The editor for a new motif from `art` (the objects chosen, together) and `objects` (each
    /// one, for Mosaico's tiles), named apart from `taken`.
    pub fn new(art: Option<Motif>, objects: Vec<Tile>, taken: &[String], ink: Rgba) -> MotifEdit {
        let kind = if objects.len() >= 2 {
            MotifKind::Tiles
        } else if art.is_some() {
            MotifKind::Art
        } else {
            MotifKind::Calligraphy
        };
        let mut tiles = TileSet::default();
        for (slot, t) in [1, 0, 2, 3, 4].into_iter().zip(&objects) {
            *tiles.slot_mut(slot) = Some(t.clone());
        }
        let art = art.unwrap_or_default();
        let mut ed = MotifEdit {
            create: true,
            kind,
            name: String::new(),
            orig: None,
            start: None,
            arts: ArtSet { guides: [0.25, 0.75], ..ArtSet::default() },
            art,
            pen: PenSet::default(),
            spray: SpraySet::default(),
            bristle: BristleSet::default(),
            tiles,
            choices: objects,
            size: 4.0,
            keep_line: false,
            targets: vec![],
            preview: false,
            before: None,
            ink,
            auto_name: true,
            guide: None,
            pic: None,
        };
        ed.name = free_name(kind.name(), taken);
        ed
    }

    /// Whether its art (Difusión, Arte) or its tiles (Mosaico) are there for its kind.
    pub fn ready(&self) -> bool {
        match self.kind {
            MotifKind::Scatter => !self.art.shapes.is_empty() || self.art.image.is_some(),
            MotifKind::Art => !self.art.shapes.is_empty(),
            MotifKind::Tiles => self.tiles.tiles().next().is_some(),
            _ => true,
        }
    }

    /// The motif as the editor has it.
    pub fn motif(&self) -> Motif {
        let mut m = self.art.clone();
        m.name = if self.name.trim().is_empty() { self.kind.name().to_string() } else { self.name.trim().to_string() };
        m.tint = false;
        m.keep_line = self.keep_line && matches!(self.kind, MotifKind::Scatter | MotifKind::Art | MotifKind::Tiles);
        m.keep_ends = None;
        match self.kind {
            MotifKind::Calligraphy | MotifKind::Bristle => {
                m.shapes.clear();
                m.image = None;
                m.w = 1.0;
                m.h = 1.0;
                m.mode = MotifMode::Repeat;
            }
            MotifKind::Scatter => m.mode = MotifMode::Scatter,
            MotifKind::Art => {
                m.mode = MotifMode::Stretch;
                m.size = self.size;
                m.image = None;
            }
            MotifKind::Tiles => {
                m.mode = MotifMode::Repeat;
                m.size = self.size;
                m.image = None;
            }
        }
        m.kit = Some(match self.kind {
            MotifKind::Calligraphy => MotifKit::Pen(self.pen.clone()),
            MotifKind::Scatter => MotifKit::Spray(self.spray.clone()),
            MotifKind::Art => MotifKit::Art(self.arts.clone()),
            MotifKind::Bristle => MotifKit::Bristle(self.bristle.clone()),
            MotifKind::Tiles => MotifKit::Tiles(self.tiles.clone()),
        });
        // A Mosaico's reference tile is its picture too.
        sync_tiles(&mut m);
        m
    }
}

/// `base` and the first number free among `taken` («Arte 1», «Arte 2»...).
fn free_name(base: &str, taken: &[String]) -> String {
    (1..).map(|i| format!("{base} {i}")).find(|n| !taken.contains(n)).unwrap_or_else(|| base.to_string())
}

/// Shapes moved so their box starts at (0, 0).
fn to_origin(shapes: Vec<MotifShape>, at: kurbo::Point) -> Vec<MotifShape> {
    shapes
        .into_iter()
        .map(|mut s| {
            let mut b = s.path.to_bez();
            b.apply_affine(Affine::translate(-at.to_vec2()));
            s.path = VPath::from_bez(&b);
            s
        })
        .collect()
}

/// Whether a chosen object has art a motif can be made of (shapes, paths, groups of them, or a
/// picture).
fn has_art(n: &Node) -> bool {
    n.visible
        && match &n.kind {
            Kind::Shape(s) => !matches!(s.geom, Geom::Table(_)) || n.children.iter().any(has_art),
            Kind::Pixel(_) => true,
            _ => n.children.iter().any(has_art),
        }
}

impl App {
    /// Whether the objects chosen on the Lienzo can make a motif («Crear motivo» is dimmed
    /// without them).
    pub(crate) fn motif_source_ok(&self) -> bool {
        self.tab().is_some_and(|t| t.selected().into_iter().any(has_art))
    }
}

/// The objects chosen on the Lienzo as a motif's art (all of them together: their shapes, or a
/// picture chosen alone) and each one as a tile (a group is one object).
pub fn chosen_art(tab: &crate::app::DocTab) -> (Option<Motif>, Vec<Tile>) {
    let sel: Vec<Node> = tab.selected().into_iter().cloned().collect();
    let mut art = None;
    if let [one] = sel.as_slice() {
        if let (Kind::Pixel(p), Some(bb)) = (&one.kind, one.page_bounds()) {
            art = Some(Motif { name: one.name.clone(), image: Some(p.raster.clone()), w: bb.width().max(1e-3), h: bb.height().max(1e-3), ..Motif::default() });
        }
    }
    if art.is_none() {
        let (shapes, bb) = crate::styles::shapes_of(&sel);
        if !shapes.is_empty() && bb.width() > 0.0 && bb.height() > 0.0 {
            art = Some(Motif { name: String::new(), shapes: to_origin(shapes, bb.origin()), w: bb.width(), h: bb.height(), ..Motif::default() });
        }
    }
    let mut tiles: Vec<Tile> = vec![];
    for (i, n) in sel.iter().enumerate() {
        let (shapes, bb) = crate::styles::shapes_of(std::slice::from_ref(n));
        if shapes.is_empty() || bb.width() <= 0.0 || bb.height() <= 0.0 {
            continue;
        }
        let mut name = if n.name.trim().is_empty() { format!("Objeto {}", i + 1) } else { n.name.clone() };
        if tiles.iter().any(|t| t.name == name) {
            name = format!("{name} {}", i + 1);
        }
        tiles.push(Tile { name, shapes: to_origin(shapes, bb.origin()), w: bb.width(), h: bb.height() });
    }
    (art, tiles)
}

// ---------------------------------------------------------------------------------------------
// Pictures of motifs (lists and the editor's preview)

/// How many line widths high a motif stands (to fit its pictures).
fn band(m: &Motif) -> f64 {
    match &m.kit {
        Some(MotifKit::Pen(p)) => (p.size.a / 100.0).max(0.05) * 2.2,
        Some(MotifKit::Spray(s)) => s.size.a.max(s.size.b).max(1.0) / 100.0 * (1.0 + s.scatter.a.abs().max(s.scatter.b.abs()) / 100.0),
        Some(MotifKit::Bristle(b)) => b.size.max(1.0) / 100.0 * 1.3,
        Some(MotifKit::Art(a)) if a.fit == ArtFit::Proportional => 1.0,
        _ => match m.mode {
            MotifMode::Scatter => m.size.max(0.05) * (1.0 + m.scatter),
            _ => m.size.max(0.05),
        },
    }
}

/// A key for a motif's picture: what it looks like, and how it is shown.
fn fingerprint(m: &Motif, extra: &[f64]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(m).unwrap_or_default().hash(&mut h);
    for v in extra {
        v.to_bits().hash(&mut h);
    }
    h.finish()
}

/// A picture of `m` along `path` (`size` points, `width` the line's width), in `ink`.
fn line_picture(m: &Motif, path: &BezPath, width: f64, ink: Rgba, size: Vec2, ppp: f32) -> Option<egui::ColorImage> {
    let (pw, ph) = ((size.x * ppp).ceil().max(1.0) as u32, (size.y * ppp).ceil().max(1.0) as u32);
    let mut pm = tiny_skia::Pixmap::new(pw, ph)?;
    let mut st = StrokeStyle { paint: Paint::Solid(ink), width, cap: Cap::Round, join: Join::Round, ..StrokeStyle::default() };
    put_motif(&mut st, Some(m.clone()));
    crate::strokes::draw(&mut pm, path, &st, kurbo::Shape::bounding_box(path), Affine::scale(ppp as f64), None, false);
    Some(egui::ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], pm.data()))
}

/// A picture of a tile's shapes fitted in `size` points.
fn tile_picture(t: &Tile, size: Vec2, ppp: f32) -> Option<egui::ColorImage> {
    let (pw, ph) = ((size.x * ppp).ceil().max(1.0) as u32, (size.y * ppp).ceil().max(1.0) as u32);
    let mut pm = tiny_skia::Pixmap::new(pw, ph)?;
    let k = ((pw as f64 - 4.0) / t.w.max(1e-6)).min((ph as f64 - 4.0) / t.h.max(1e-6));
    let at = Affine::translate(((pw as f64 - t.w * k) / 2.0, (ph as f64 - t.h * k) / 2.0)) * Affine::scale(k);
    crate::paints::draw_shapes(&mut pm, &t.shapes, at, None, None);
    Some(egui::ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], pm.data()))
}

/// A picture made once and kept (by its key) for as long as the app runs.
fn kept_texture(ctx: &egui::Context, key: u64, make: impl FnOnce() -> Option<egui::ColorImage>) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("motif-picture", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let t = ctx.load_texture(format!("motif-{key}"), make()?, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
}

/// A small picture of a motif on a gentle wave (lists).
pub fn motif_chip(ui: &mut egui::Ui, m: &Motif, size: Vec2, ink: Rgba) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = (size.x as f64, size.y as f64);
    let key = fingerprint(m, &[w, h, ppp as f64, ink.r as f64, ink.g as f64, ink.b as f64]);
    let tex = kept_texture(ui.ctx(), key, || {
        let path = BezPath::from_svg(&format!("M{} {} C{} {} {} {} {} {}", w * 0.1, h * 0.62, w * 0.36, h * 0.2, w * 0.62, h * 0.85, w * 0.9, h * 0.4)).unwrap_or_default();
        let lw = (h * 0.55 / band(m)).clamp(0.3, h * 0.4);
        line_picture(m, &path, lw, ink, size, ppp)
    });
    if let Some(t) = tex {
        ui.painter().image(t.id(), r, full_uv(), Color32::WHITE);
    }
    resp
}

/// A tile's picture (Mosaico's slots and lists).
fn tile_chip(ui: &mut egui::Ui, t: Option<&Tile>, size: Vec2, pal: &crate::theme::Pal) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    ui.painter().rect_filled(r, 5.0, Color32::WHITE);
    match t {
        Some(t) => {
            let ppp = ui.ctx().pixels_per_point();
            let key = fingerprint(&Motif { name: t.name.clone(), shapes: t.shapes.clone(), w: t.w, h: t.h, ..Motif::default() }, &[size.x as f64, size.y as f64, ppp as f64, 7.0]);
            if let Some(tex) = kept_texture(ui.ctx(), key, || tile_picture(t, size, ppp)) {
                ui.painter().image(tex.id(), r, full_uv(), Color32::WHITE);
            }
        }
        None => {
            // Ninguno: the red slash of «no colour».
            ui.painter().line_segment([r.left_bottom() + Vec2::new(6.0, -6.0), r.right_top() + Vec2::new(-6.0, 6.0)], Stroke::new(1.4, Color32::from_rgb(0xE0, 0x30, 0x30)));
        }
    }
    ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
    resp
}

/// The editor's sample line: a curve, then sharp turns either way (corners inner and outer), in a
/// `w` × `h` box.
fn sample_line(w: f64, h: f64) -> BezPath {
    let p = |x: f64, y: f64| (x * w, y * h);
    let mut b = BezPath::new();
    b.move_to(p(0.07, 0.72));
    b.curve_to(p(0.2, 0.18), p(0.38, 0.18), p(0.48, 0.55));
    b.line_to(p(0.64, 0.25));
    b.line_to(p(0.8, 0.75));
    b.line_to(p(0.93, 0.4));
    b
}

/// A line's own stroke (a shape's or a text frame's).
fn stroke_of(n: Option<&mut Node>) -> Option<&mut StrokeStyle> {
    match &mut n?.kind {
        Kind::Shape(s) => Some(&mut s.stroke),
        Kind::Text(t) => Some(&mut t.stroke),
        _ => None,
    }
}

/// The width of a row's share in the options column.
const COL: f32 = 296.0;

/// A colour swatch to click (the key colour of «Desplazamiento de tono»).
fn swatch(ui: &mut egui::Ui, c: Rgba, on: bool, pal: &crate::theme::Pal) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    ui.painter().rect_filled(r.shrink(2.0), 4.0, crate::theme::to_c32(c));
    if on {
        ui.painter().rect_stroke(r, 5.0, Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
    }
    resp
}

/// «Colorear»: how the motif takes the line's colour, and the key colour among `colours`.
fn colorize_row(ui: &mut egui::Ui, pal: &crate::theme::Pal, id: &str, how: &mut Colorize, key: &mut Option<Rgba>, colours: &[Rgba]) {
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Colorear").tip("Cómo toma el motivo el color del trazado");
        crate::theme::combo(("motif-colorize", id)).width(COL - 92.0).selected_text(how.name()).show_ui(ui, |ui| {
            for c in Colorize::ALL {
                ui.selectable_value(how, c, c.name()).tip(c.tip());
            }
        });
    });
    if *how == Colorize::HueShift && !colours.is_empty() {
        ui.horizontal_wrapped(|ui| {
            crate::theme::fit_label(ui, 84.0, "Color clave").tip("El color del motivo que toma el color del trazado");
            let current = key.or_else(|| colours.first().copied());
            for c in colours.iter().take(9) {
                if swatch(ui, *c, current == Some(*c), pal).tip("Elegir como color clave").clicked() {
                    *key = Some(*c);
                }
            }
        });
    }
}

/// A number field in a row, `w` wide.
fn field(ui: &mut egui::Ui, w: f32, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> egui::Response {
    let speed = ((range.end() - range.start()) / 300.0).max(0.05);
    crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, v, range.clone(), ui.add(crate::units::Num::new(v).range(range.clone()).speed(speed).max_decimals(0).suffix(suffix))))
}

impl App {
    /// Opens the motif editor on `m` (the motif chosen in the list, or the line's own); `targets`:
    /// the lines chosen, which show it as it changes.
    pub(crate) fn open_motif_editor(&mut self, m: Motif, targets: Vec<u64>) {
        let (_, st) = self.current_stroke();
        // An extra stroke of Apariencia, or the letters' own, isn't the lines' own stroke: no
        // preview on them (the lines using the motif still follow what's kept).
        let targets = if self.look_target(false).is_some() || crate::textstroke::on_letters() { vec![] } else { targets };
        let ink = st.paint.main_color().filter(|c| c.a > 0.05).unwrap_or(Rgba::hex(0x1D1D1F));
        self.dialog = Some(crate::dialogs::Dialog::Motif(Box::new(MotifEdit::edit(&m, targets, ink, st.nib))));
    }

    /// «Crear motivo»: the editor for a new motif made from the objects chosen on the Lienzo.
    pub(crate) fn open_motif_creator(&mut self) {
        let Some(tab) = self.tab() else { return };
        let (art, objects) = chosen_art(tab);
        let taken: Vec<String> = all_motifs(&tab.doc.library).into_iter().map(|m| m.name).collect();
        self.dialog = Some(crate::dialogs::Dialog::Motif(Box::new(MotifEdit::new(art, objects, &taken, Rgba::hex(0x1D1D1F)))));
    }

    /// The chosen lines with the motif as the editor has it (`show`), or as they were.
    fn motif_on_lines(&mut self, ed: &mut MotifEdit, show: bool) {
        if ed.targets.is_empty() {
            return;
        }
        let want = (show && ed.preview && ed.ready()).then(|| ed.motif());
        let Some(tab) = self.tab_mut() else { return };
        if ed.before.is_none() {
            let mut v = vec![];
            for id in &ed.targets {
                if let Some(st) = stroke_of(tab.doc.get_mut(*id)) {
                    v.push((*id, st.clone()));
                }
            }
            ed.before = Some(v);
        }
        let mut changed = false;
        for (id, before) in ed.before.iter().flatten() {
            let mut st = before.clone();
            if let Some(m) = &want {
                put_motif(&mut st, Some(m.clone()));
            }
            if let Some(cur) = stroke_of(tab.doc.get_mut(*id)) {
                if *cur != st {
                    *cur = st;
                    changed = true;
                }
            }
        }
        if changed {
            tab.touch();
        }
    }

    /// OK: the motif kept in the document (a built-in one changed is kept as the document's own),
    /// on the chosen lines, and every line drawn with it takes the change. One undo step. Edited
    /// under another name, it is a new motif (the first one stays as it was).
    fn motif_commit(&mut self, ed: &mut MotifEdit, now: f64) {
        self.motif_on_lines(ed, false);
        let mut m = ed.motif();
        let copy = ed.orig.as_ref().is_some_and(|o| !o.name.is_empty() && o.name != m.name);
        if !ed.create && !copy && ed.start.as_ref() == Some(&m) {
            return;
        }
        let fresh = ed.create || copy;
        let orig = ed.orig.as_ref().map(|o| o.name.clone()).filter(|_| !copy);
        let Some(tab) = self.tab() else { return };
        // A name of its own: never another motif's.
        let taken: Vec<String> = all_motifs(&tab.doc.library).into_iter().map(|x| x.name).filter(|n| Some(n) != orig.as_ref()).collect();
        if taken.contains(&m.name) {
            m.name = free_name(&m.name, &taken);
        }
        let targets = ed.targets.clone();
        let label = if fresh { "Crear motivo" } else { "Editar motivo" };
        let mut followed = 0;
        self.edit(label, |t| {
            let lib = &mut t.doc.library.motifs;
            match orig.as_ref().and_then(|n| lib.iter().position(|x| &x.name == n)).or_else(|| lib.iter().position(|x| x.name == m.name)) {
                Some(i) => lib[i] = m.clone(),
                None => lib.push(m.clone()),
            }
            if let Some(n) = &orig {
                followed = replace_motif(&mut t.doc, n, &m);
            }
            for id in &targets {
                if let Some(st) = stroke_of(t.doc.get_mut(*id)) {
                    put_motif(st, Some(m.clone()));
                }
            }
        });
        // What's drawn next with the same motif takes it too.
        if orig.as_ref().is_some_and(|n| self.stroke.motif.as_ref().is_some_and(|x| &x.name == n)) {
            put_motif(&mut self.stroke, Some(m.clone()));
        }
        let msg = if fresh {
            format!("«{}» guardado en el documento: elígelo en Trazado ▸ Motivo a lo largo del trazado.", m.name)
        } else if followed > 1 {
            format!("«{}» cambiado en las {followed} líneas que lo usan.", m.name)
        } else {
            format!("«{}» guardado en el documento.", m.name)
        };
        self.notify(msg, now);
    }

    /// The motif editor's window; true when it closes.
    pub(crate) fn dialog_motif(&mut self, ui: &mut egui::Ui, ed: &mut MotifEdit, escape: bool) -> bool {
        let pal = self.pal;
        let now = ui.ctx().input(|i| i.time);
        let full = 560.0;
        ui.set_width(full);
        let mut close = false;
        let mut ok = false;
        // The five kinds (a new motif): those made from objects need them chosen.
        if ed.create {
            let taken: Vec<String> = self.tab().map(|t| all_motifs(&t.doc.library).into_iter().map(|m| m.name).collect()).unwrap_or_default();
            let gap = 6.0;
            let w = ((full - gap * 4.0) / 5.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for k in MotifKind::ALL {
                    let can = !k.needs_objects()
                        || match k {
                            MotifKind::Tiles => ed.choices.len() >= 2,
                            MotifKind::Art => !ed.art.shapes.is_empty(),
                            _ => !ed.art.shapes.is_empty() || ed.art.image.is_some(),
                        };
                    let why = if k == MotifKind::Tiles { "Elige en el Lienzo dos objetos o más (un grupo cuenta como uno)" } else { "Elige en el Lienzo los objetos del motivo" };
                    let r = ui.add_enabled_ui(can, |ui| crate::theme::option_tile(ui, &pal, w, k.icon(), k.name(), ed.kind == k, k.tip())).inner.on_disabled_hover_text(why);
                    if r.clicked() && ed.kind != k {
                        ed.kind = k;
                        if ed.auto_name {
                            ed.name = free_name(k.name(), &taken);
                        }
                    }
                }
            });
            ui.add_space(10.0);
        }
        ui.horizontal(|ui| {
            if !ed.create {
                crate::icons::paint(ui, ed.kind.icon(), Rect::from_min_size(ui.cursor().min + Vec2::new(0.0, 3.0), Vec2::splat(16.0)), pal.muted);
                ui.add_space(20.0);
                ui.label(RichText::new(ed.kind.name()).font(crate::theme::semibold(12.5)).color(pal.ink)).tip(ed.kind.tip());
                ui.add_space(10.0);
            }
            ui.label("Nombre");
            let tip = if ed.create { "El nombre del motivo en la lista" } else { "Con otro nombre se guarda como un motivo nuevo y el actual no cambia" };
            if ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(240.0)).tip(tip).changed() {
                ed.auto_name = false;
            }
        });
        ui.add_space(8.0);
        if ed.kind == MotifKind::Tiles {
            self.motif_slots(ui, ed);
            ui.add_space(8.0);
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(full - COL - 14.0);
                self.motif_preview(ui, ed);
            });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.set_width(COL);
                egui::ScrollArea::vertical().id_salt("motif-options").max_height(300.0).show(ui, |ui| {
                    ui.set_width(COL - 6.0);
                    match ed.kind {
                        MotifKind::Calligraphy => pen_options(ui, &pal, ed),
                        MotifKind::Scatter => spray_options(ui, &pal, ed),
                        MotifKind::Art => art_options(ui, &pal, ed),
                        MotifKind::Bristle => bristle_options(ui, ed),
                        MotifKind::Tiles => tile_options(ui, &pal, ed),
                    }
                });
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if !ed.targets.is_empty() {
                crate::theme::checkbox(ui, &mut ed.preview, RichText::new("Previsualizar").size(12.0)).tip("Las líneas elegidas muestran el motivo mientras lo cambias");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ready = ed.ready();
                let renamed = ed.orig.as_ref().is_some_and(|o| !o.name.is_empty() && o.name != ed.name.trim());
                let tip = if ed.create || renamed { "Guarda el motivo nuevo en el documento" } else { "Guarda los cambios: las líneas con este motivo cambian" };
                let r = ui.add_enabled_ui(ready, |ui| crate::dialogs_ui::primary_tip(ui, &pal, "OK", tip)).inner;
                if r {
                    ok = true;
                    close = true;
                }
                if crate::dialogs_ui::secondary(ui, "Cancelar") {
                    close = true;
                }
            });
        });
        if ok {
            self.motif_commit(ed, now);
        } else if close || escape {
            self.motif_on_lines(ed, false);
            close = true;
        } else {
            self.motif_on_lines(ed, true);
        }
        close
    }

    /// The preview: the motif along a sample line with corners (Arte: its art above, with the
    /// guides to drag).
    fn motif_preview(&mut self, ui: &mut egui::Ui, ed: &mut MotifEdit) {
        let pal = self.pal;
        let w = ui.available_width();
        let ppp = ui.ctx().pixels_per_point();
        if ed.kind == MotifKind::Art {
            art_strip(ui, &pal, ed, Vec2::new(w, 64.0));
            ui.add_space(6.0);
        }
        let h = if ed.kind == MotifKind::Art { 170.0 } else { 240.0 };
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect_filled(r, 10.0, Color32::WHITE);
        ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
        if !ed.ready() {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if ed.kind == MotifKind::Tiles { "Elige los mosaicos" } else { "Elige objetos en el Lienzo" }, egui::FontId::proportional(12.0), Color32::from_gray(140));
            return;
        }
        let m = ed.motif();
        let path = sample_line(w as f64, h as f64);
        // The line's width: the motif about a sixth of the box high.
        let lw = (h as f64 / 6.5 / band(&m)).clamp(0.2, 40.0);
        let key = fingerprint(&m, &[w as f64, h as f64, ppp as f64, lw, ed.ink.r as f64, ed.ink.g as f64, ed.ink.b as f64]);
        if ed.pic.as_ref().map(|p| p.0) != Some(key) {
            if let Some(img) = line_picture(&m, &path, lw, ed.ink, Vec2::new(w, h), ppp) {
                ed.pic = Some((key, ui.ctx().load_texture("motif-editor-preview", img, egui::TextureOptions::LINEAR)));
            }
        }
        if let Some((_, t)) = &ed.pic {
            ui.painter().with_clip_rect(r.shrink(1.0)).image(t.id(), r, full_uv(), Color32::WHITE);
        }
    }

    /// Mosaico's five tiles: each one a box with its picture; a click opens the list of the tiles
    /// to choose from (the objects chosen on the Lienzo and the motif's own) and «Ninguno».
    fn motif_slots(&mut self, ui: &mut egui::Ui, ed: &mut MotifEdit) {
        let pal = self.pal;
        let gap = 6.0;
        let w = ((ui.available_width() - gap * 4.0) / 5.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in 0..5 {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let current = ed.tiles.slot(i).clone();
                    let tip = format!("{}: {}", SLOT_NAMES[i], current.as_ref().map(|t| t.name.as_str()).unwrap_or("Ninguno"));
                    tile_chip(ui, current.as_ref(), Vec2::new(w, 50.0), &pal).tip(tip);
                    let shown = current.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| "Ninguno".into());
                    let slot = crate::theme::combo(("motif-slot", i)).width(w).selected_text(shown).show_ui(ui, |ui| {
                        ui.set_min_width(170.0);
                        ui.label(RichText::new(SLOT_NAMES[i]).font(crate::theme::semibold(11.0)).color(pal.muted));
                        ui.horizontal(|ui| {
                            let pic = tile_chip(ui, None, Vec2::new(40.0, 26.0), &pal);
                            if ui.selectable_label(current.is_none(), "Ninguno").clicked() || pic.clicked() {
                                *ed.tiles.slot_mut(i) = None;
                            }
                        });
                        for t in ed.choices.clone() {
                            ui.horizontal(|ui| {
                                let pic = tile_chip(ui, Some(&t), Vec2::new(40.0, 26.0), &pal);
                                let on = current.as_ref().is_some_and(|c| c.name == t.name && c.shapes == t.shapes);
                                if ui.selectable_label(on, &t.name).clicked() || pic.clicked() {
                                    *ed.tiles.slot_mut(i) = Some(t.clone());
                                }
                            });
                        }
                    });
                    // Where the lateral tile's list is (YADESIGN_TEST=motivoscrear:lista opens it).
                    if i == 1 {
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("motif-slot-rect"), slot.response.rect));
                    }
                    ui.label(RichText::new(SLOT_SHORT[i]).size(10.5).color(pal.muted));
                });
            }
        });
    }
}

/// Arte's art as it goes along the line (turned and flipped), with the two guides: dragged, they
/// set the part that stretches («Estirar entre guías»).
fn art_strip(ui: &mut egui::Ui, pal: &crate::theme::Pal, ed: &mut MotifEdit, size: Vec2) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().rect_filled(r, 8.0, Color32::WHITE);
    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
    if ed.art.shapes.is_empty() {
        return;
    }
    let (turn, aw, ah) = art_frame(ed.art.w.max(1e-6), ed.art.h.max(1e-6), &ed.arts);
    let tile = Tile { name: String::new(), shapes: ed.art.shapes.iter().map(|s| MotifShape { path: VPath::from_bez(&(turn * s.path.to_bez())), ..s.clone() }).collect(), w: aw, h: ah };
    let inner = r.shrink2(Vec2::new(12.0, 8.0));
    let k = (inner.width() as f64 / aw).min(inner.height() as f64 / ah);
    let shown = Rect::from_center_size(inner.center(), Vec2::new((aw * k) as f32, (ah * k) as f32));
    let ppp = ui.ctx().pixels_per_point();
    let key = fingerprint(&Motif { shapes: tile.shapes.clone(), w: aw, h: ah, ..Motif::default() }, &[shown.width() as f64, shown.height() as f64, ppp as f64, 11.0]);
    if let Some(t) = kept_texture(ui.ctx(), key, || tile_picture(&tile, shown.size(), ppp)) {
        ui.painter().image(t.id(), shown, full_uv(), Color32::WHITE);
    }
    if ed.arts.fit != ArtFit::Guides {
        return;
    }
    // The guides: dashed lines across the art; the nearer one follows the pointer.
    let x_of = |g: f64| shown.left() + (g.clamp(0.0, 1.0) as f32) * shown.width();
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.drag_started() || (resp.clicked() && ed.guide.is_none()) {
            let d0 = (p.x - x_of(ed.arts.guides[0])).abs();
            let d1 = (p.x - x_of(ed.arts.guides[1])).abs();
            ed.guide = Some(if d0 <= d1 { 0 } else { 1 });
        }
        if let Some(g) = ed.guide {
            ed.arts.guides[g] = (((p.x - shown.left()) / shown.width().max(1.0)) as f64).clamp(0.0, 1.0);
        }
    }
    if resp.drag_stopped() || resp.clicked() {
        ed.guide = None;
    }
    for g in ed.arts.guides {
        let x = x_of(g);
        let mut y = r.top() + 3.0;
        while y < r.bottom() - 3.0 {
            ui.painter().line_segment([Pos2::new(x, y), Pos2::new(x, (y + 4.0).min(r.bottom() - 3.0))], Stroke::new(1.5, pal.accent));
            y += 7.0;
        }
        ui.painter().circle_filled(Pos2::new(x, r.top() + 4.0), 3.5, pal.accent);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    resp.tip("Arrastra las guías: solo la parte entre ellas se estira a lo largo del trazado");
}

// ---------------------------------------------------------------------------------------------
// Each kind's options

/// One of Caligrafía's values: the value, how it varies (fixed, random for each line, with the
/// pen's pressure) and by how much (±).
#[allow(clippy::too_many_arguments)]
fn pen_row(ui: &mut egui::Ui, id: &str, label: &str, tip: &str, v: &mut Vary, range: std::ops::RangeInclusive<f64>, most: f64, suffix: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        crate::theme::fit_label(ui, 66.0, label).tip(tip);
        field(ui, 64.0, &mut v.a, range, suffix).tip(tip);
        crate::theme::combo(("motif-pen-vary", id)).width(88.0).selected_text(v.mode.name()).show_ui(ui, |ui| {
            ui.selectable_value(&mut v.mode, VaryMode::Fixed, "Fija").tip("El mismo valor siempre");
            ui.selectable_value(&mut v.mode, VaryMode::Random, "Aleatoria").tip("Un valor al azar para cada línea, dentro de la variación");
            ui.selectable_value(&mut v.mode, VaryMode::Pressure, "Presión").tip("Cambia con la presión del lápiz a lo largo de la línea (sin presión, con su grosor variable)");
        });
        ui.add_enabled_ui(v.mode != VaryMode::Fixed, |ui| field(ui, 54.0, &mut v.b, 0.0..=most, suffix).tip("Variación: cuánto puede cambiar, a más y a menos"));
    });
}

/// Caligrafía: the pen's shape, and its angle, roundness and diameter.
fn pen_options(ui: &mut egui::Ui, pal: &crate::theme::Pal, ed: &mut MotifEdit) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 74.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, Color32::WHITE);
    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
    let rx = (30.0 * (ed.pen.size.a / 100.0).clamp(0.25, 1.15)) as f32;
    let ry = (rx as f64 * (ed.pen.round.a / 100.0).clamp(0.02, 1.0)).max(1.0) as f32;
    let (s, c) = (ed.pen.angle.a.to_radians().sin() as f32, ed.pen.angle.a.to_radians().cos() as f32);
    let pts: Vec<Pos2> = (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * std::f32::consts::TAU;
            let (x, y) = (rx * t.cos(), ry * t.sin());
            r.center() + Vec2::new(x * c - y * s, x * s + y * c)
        })
        .collect();
    ui.painter().add(egui::Shape::convex_polygon(pts, Color32::from_gray(40), Stroke::NONE));
    ui.painter().line_segment([r.center() - Vec2::new(c, s) * (rx + 6.0), r.center() + Vec2::new(c, s) * (rx + 6.0)], Stroke::new(1.0, pal.accent));
    ui.add_space(6.0);
    pen_row(ui, "angle", "Ángulo", "El ángulo de la plumilla", &mut ed.pen.angle, -180.0..=180.0, 180.0, "°");
    pen_row(ui, "round", "Redondez", "Lo redonda que es la plumilla (100 %: un círculo)", &mut ed.pen.round, 2.0..=100.0, 100.0, " %");
    pen_row(ui, "size", "Diámetro", "El ancho de la plumilla, en % del grosor de la línea", &mut ed.pen.size, 1.0..=1000.0, 500.0, " %");
}

/// One of Difusión's values: fixed, or random between a least and a most.
fn spray_row(ui: &mut egui::Ui, id: &str, label: &str, tip: &str, v: &mut Vary, range: std::ops::RangeInclusive<f64>, suffix: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        crate::theme::fit_label(ui, 72.0, label).tip(tip);
        crate::theme::combo(("motif-spray-vary", id)).width(90.0).selected_text(v.mode.name()).show_ui(ui, |ui| {
            ui.selectable_value(&mut v.mode, VaryMode::Fixed, "Fija").tip("El mismo valor en todas las copias");
            ui.selectable_value(&mut v.mode, VaryMode::Random, "Aleatoria").tip("Un valor al azar para cada copia, entre el mínimo y el máximo");
        });
        if v.mode == VaryMode::Random {
            field(ui, 54.0, &mut v.a, range.clone(), suffix).tip("Mínimo");
            field(ui, 54.0, &mut v.b, range, suffix).tip("Máximo");
        } else {
            field(ui, 114.0, &mut v.a, range, suffix).tip(tip);
            v.b = v.a;
        }
    });
}

/// Difusión: size, spacing, scatter and rotation; what the rotation is relative to; colours.
fn spray_options(ui: &mut egui::Ui, pal: &crate::theme::Pal, ed: &mut MotifEdit) {
    spray_row(ui, "size", "Tamaño", "El alto de cada copia, en % del grosor de la línea", &mut ed.spray.size, 1.0..=5000.0, " %");
    spray_row(ui, "spacing", "Espaciado", "De una copia a la siguiente, en % de su largo (100 %: una tras otra)", &mut ed.spray.spacing, 1.0..=1000.0, " %");
    spray_row(ui, "scatter", "Dispersión", "Lo lejos que se apartan de la línea, en % de su alto (negativo: al otro lado)", &mut ed.spray.scatter, -1000.0..=1000.0, " %");
    spray_row(ui, "rotation", "Rotación", "El giro de cada copia", &mut ed.spray.rotation, -360.0..=360.0, "°");
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 108.0, "Rotación relativa a").tip("Las copias giran desde la horizontal del Lienzo o desde la dirección del trazado");
        crate::theme::segmented(ui, pal, &mut ed.spray.to_path, &[(false, "Página"), (true, "Trazado")], COL - 120.0);
    });
    ui.add_space(4.0);
    let colours = colours_of(&ed.art.shapes, 9);
    colorize_row(ui, pal, "spray", &mut ed.spray.colorize, &mut ed.spray.key, &colours);
    crate::theme::checkbox(ui, &mut ed.keep_line, RichText::new("Con la línea debajo").size(12.0)).tip("El trazado se dibuja también, bajo las copias");
}

/// Arte: width, how it fits the line, direction, flips, colours, corners.
fn art_options(ui: &mut egui::Ui, pal: &crate::theme::Pal, ed: &mut MotifEdit) {
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Ancho").tip("El alto del arte, en % del grosor de la línea");
        let mut pc = ed.size * 100.0;
        let fixed = ed.arts.fit == ArtFit::Proportional;
        if ui.add_enabled_ui(!fixed, |ui| field(ui, 90.0, &mut pc, 5.0..=5000.0, " %")).inner.on_disabled_hover_text("Al escalar proporcionalmente, el alto sigue al largo del trazado").changed() {
            ed.size = (pc / 100.0).max(0.05);
        }
    });
    ui.label(RichText::new("Opciones de escala").size(11.0).color(pal.muted));
    crate::theme::combo("motif-art-fit").width(COL - 8.0).selected_text(ed.arts.fit.name()).show_ui(ui, |ui| {
        for f in ArtFit::ALL {
            let tip = match f {
                ArtFit::Proportional => "El arte se alarga con el trazado y conserva sus proporciones",
                ArtFit::Stretch => "El arte se estira a lo largo de todo el trazado; su alto es el ancho",
                ArtFit::Guides => "Solo se estira la parte entre las guías (arrástralas sobre el arte)",
            };
            ui.selectable_value(&mut ed.arts.fit, f, f.name()).tip(tip);
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Dirección").tip("Por qué lado del arte empieza el trazado");
        crate::theme::segmented(ui, pal, &mut ed.arts.dir, &[(ArtDir::Right, "→"), (ArtDir::Left, "←"), (ArtDir::Down, "↓"), (ArtDir::Up, "↑")], COL - 96.0);
    });
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Voltear");
        crate::theme::checkbox(ui, &mut ed.arts.flip_along, RichText::new("A lo largo").size(12.0)).tip("El arte, invertido de principio a fin");
        ui.add_space(6.0);
        crate::theme::checkbox(ui, &mut ed.arts.flip_across, RichText::new("A lo ancho").size(12.0)).tip("El arte, invertido de un lado al otro del trazado");
    });
    let colours = colours_of(&ed.art.shapes, 9);
    colorize_row(ui, pal, "art", &mut ed.arts.colorize, &mut ed.arts.key, &colours);
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Superposición").tip("Qué pasa con el arte en las esquinas y en las curvas cerradas");
        crate::theme::checkbox(ui, &mut ed.arts.ease, RichText::new("Evitarla").size(12.0)).tip("Suaviza esquinas y pliegues para que el arte no se superponga a sí mismo");
    });
    crate::theme::checkbox(ui, &mut ed.keep_line, RichText::new("Con la línea debajo").size(12.0)).tip("El trazado se dibuja también, bajo el arte");
}

/// Pincel: the brush's shape and its bristles.
fn bristle_options(ui: &mut egui::Ui, ed: &mut MotifEdit) {
    let b = &mut ed.bristle;
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Forma").tip("La forma del pincel y de su punta");
        crate::theme::combo("motif-bristle-shape").width(COL - 96.0).selected_text(b.shape.name()).show_ui(ui, |ui| {
            for s in BristleShape::ALL {
                ui.selectable_value(&mut b.shape, s, s.name());
            }
        });
    });
    ui.add_space(2.0);
    crate::theme::pslider(ui, "Tamaño", &mut b.size, 10.0..=1000.0, " %", 0, false).tip("El ancho del pincel, en % del grosor de la línea");
    crate::theme::pslider(ui, "Longitud de las cerdas", &mut b.length, 25.0..=300.0, " %", 0, false).tip("Cerdas más largas se arrastran más al empezar y al acabar");
    crate::theme::pslider(ui, "Densidad de las cerdas", &mut b.density, 1.0..=100.0, " %", 0, false).tip("Cuántas cerdas tiene el pincel");
    crate::theme::pslider(ui, "Grosor de las cerdas", &mut b.thickness, 1.0..=100.0, " %", 0, false).tip("Lo gruesa que es cada cerda");
    crate::theme::pslider(ui, "Opacidad de la pintura", &mut b.opacity, 1.0..=100.0, " %", 0, false).tip("Lo que cubre la pintura de cada cerda");
    crate::theme::pslider(ui, "Rigidez", &mut b.stiffness, 1.0..=100.0, " %", 0, false).tip("Cerdas blandas se ondulan; rígidas, van rectas");
}

/// Mosaico: scale, spacing, flips, how the tiles fit, colours.
fn tile_options(ui: &mut egui::Ui, pal: &crate::theme::Pal, ed: &mut MotifEdit) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        crate::theme::fit_label(ui, 58.0, "Escala").tip("El alto de los mosaicos, en % del grosor de la línea");
        let mut pc = ed.size * 100.0;
        if field(ui, 80.0, &mut pc, 5.0..=5000.0, " %").changed() {
            ed.size = (pc / 100.0).max(0.05);
        }
        crate::theme::fit_label(ui, 66.0, "Espaciado").tip("El hueco entre mosaicos laterales, en % de su largo");
        field(ui, 66.0, &mut ed.tiles.spacing, -50.0..=1000.0, " %");
    });
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 58.0, "Voltear");
        crate::theme::checkbox(ui, &mut ed.tiles.flip_along, RichText::new("A lo largo").size(12.0)).tip("Los mosaicos, invertidos de principio a fin");
        ui.add_space(6.0);
        crate::theme::checkbox(ui, &mut ed.tiles.flip_across, RichText::new("A lo ancho").size(12.0)).tip("Los mosaicos, invertidos de un lado al otro del trazado");
    });
    ui.horizontal(|ui| {
        crate::theme::fit_label(ui, 84.0, "Encaje").tip("Cómo llenan los mosaicos cada tramo entre esquinas");
        crate::theme::combo("motif-tile-fit").width(COL - 96.0).selected_text(ed.tiles.fit.name()).show_ui(ui, |ui| {
            for f in TileFit::ALL {
                ui.selectable_value(&mut ed.tiles.fit, f, f.name()).tip(f.tip());
            }
        });
    });
    let shapes: Vec<MotifShape> = ed.tiles.tiles().flat_map(|t| t.shapes.iter().cloned()).collect();
    let colours = colours_of(&shapes, 9);
    colorize_row(ui, pal, "tiles", &mut ed.tiles.colorize, &mut ed.tiles.key, &colours);
    crate::theme::checkbox(ui, &mut ed.keep_line, RichText::new("Con la línea debajo").size(12.0)).tip("El trazado se dibuja también, bajo los mosaicos");
    crate::theme::note(ui, "Una esquina sin mosaico propio se hace con el lateral, cortado en inglete.");
}

// ---------------------------------------------------------------------------------------------
// The list in the Trazado options

impl App {
    /// «Motivo a lo largo del trazado» in the Trazado options: the motifs of every kind (Ninguno
    /// first), each with its picture; choosing one puts it on the line and opens its editor. The
    /// editor's button beside it, and «Crear motivo…».
    pub(crate) fn motif_fold(&mut self, ui: &mut egui::Ui, st: &mut StrokeStyle, lib: &StrokeLibrary) -> Option<crate::strokeui::StrokeAsk> {
        use crate::strokeui::StrokeAsk;
        let pal = self.pal;
        if !crate::theme::fold_header(ui, &pal, "stroke-motif", "Motivo a lo largo del trazado", st.motif.is_some()) {
            return None;
        }
        let mut ask = None;
        let list = all_motifs(lib);
        let current = shown_motif(st);
        let ink = st.paint.main_color().filter(|c| c.a > 0.05).unwrap_or(Rgba::hex(0x1D1D1F));
        let full = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (pr, _) = ui.allocate_exact_size(Vec2::new(46.0, 22.0), Sense::hover());
            ui.painter().rect_filled(pr, 5.0, Color32::WHITE);
            if let Some(m) = &current {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pr));
                motif_chip(&mut child, m, pr.size(), ink);
            }
            let name = current.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| "Ninguno".into());
            let list_resp = crate::theme::combo("stroke-motif-pick").width((full - 46.0 - 26.0 - 12.0).max(80.0)).height(460.0).selected_text(name).show_ui(ui, |ui| {
                ui.set_min_width(230.0);
                if ui.selectable_label(current.is_none(), "Ninguno").tip("La línea sin motivo").clicked() {
                    put_motif(st, None);
                }
                for kind in MotifKind::ALL {
                    let of: Vec<&Motif> = list.iter().filter(|m| kind_of(m) == kind).collect();
                    if of.is_empty() {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(kind.name()).font(crate::theme::semibold(11.0)).color(pal.muted)).tip(kind.tip());
                    for m in of {
                        ui.horizontal(|ui| {
                            let (cr, _) = ui.allocate_exact_size(Vec2::new(56.0, 22.0), Sense::hover());
                            ui.painter().rect_filled(cr, 4.0, Color32::WHITE);
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cr));
                            let pic = motif_chip(&mut child, m, cr.size(), ink);
                            let on = current.as_ref().is_some_and(|c| c.name == m.name);
                            if ui.selectable_label(on, &m.name).clicked() || pic.clicked() {
                                put_motif(st, Some(m.clone()));
                                ask = Some(StrokeAsk::EditMotif(Box::new(m.clone())));
                            }
                        });
                    }
                }
            });
            // Where the list is (YADESIGN_TEST=motivoslista opens it with a click).
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("motif-list-rect"), list_resp.response.rect));
            let can = current.is_some();
            if ui.add_enabled_ui(can, |ui| crate::theme::icon_button(ui, &pal, "square-pen", 22.0, false, "Editor de motivos: cambia el motivo de la línea")).inner.clicked() {
                if let Some(m) = &current {
                    ask = Some(StrokeAsk::EditMotif(Box::new(m.clone())));
                }
            }
        });
        // A new motif from the objects chosen on the Lienzo (dimmed without any to make one of).
        let can = self.motif_source_ok();
        if ui.add_enabled(can, egui::Button::new("Crear motivo…")).tip("Un motivo nuevo con los objetos elegidos: Difusión, Arte o Mosaico (también Caligrafía o Pincel)").on_disabled_hover_text("Elige en el Lienzo formas, trazados o grupos para hacer el motivo").clicked() {
            ask = Some(StrokeAsk::NewMotif);
        }
        // Its own colours, each one editable on this line (they change in every part of it).
        if let Some(m) = st.motif.as_mut() {
            motif_colours(ui, &pal, m);
        }
        ask
    }
}

/// A line's motif's own colours (those that aren't the line's): each one a colour field; a
/// change changes it in every shape and tile of the motif.
fn motif_colours(ui: &mut egui::Ui, pal: &crate::theme::Pal, m: &mut Motif) {
    let coloured = match &m.kit {
        Some(MotifKit::Spray(s)) => s.colorize != Colorize::None,
        Some(MotifKit::Art(a)) => a.colorize != Colorize::None,
        Some(MotifKit::Tiles(t)) => t.colorize != Colorize::None,
        Some(MotifKit::Pen(_)) | Some(MotifKit::Bristle(_)) => return,
        None => m.tint,
    };
    if coloured || m.image.is_some() {
        return;
    }
    let mut all: Vec<MotifShape> = m.shapes.clone();
    if let Some(MotifKit::Tiles(t)) = &m.kit {
        all.extend(t.tiles().flat_map(|x| x.shapes.iter().cloned()));
    }
    let colours = colours_of(&all, 6);
    if colours.is_empty() {
        return;
    }
    ui.label(RichText::new("Colores del motivo").size(11.0).color(pal.muted)).tip("Cada color del motivo; cámbialo y cambia en todas sus partes");
    for (i, c0) in colours.iter().enumerate() {
        let mut c = *c0;
        let changed = ui.push_id(("motif-colour", i), |ui| crate::colorui::edit(ui, &mut c)).inner;
        if changed && c != *c0 {
            let swap = |shapes: &mut Vec<MotifShape>| {
                for s in shapes {
                    if s.fill == Paint::Solid(*c0) {
                        s.fill = Paint::Solid(c);
                    }
                    if let Some((p, _)) = &mut s.stroke {
                        if *p == Paint::Solid(*c0) {
                            *p = Paint::Solid(c);
                        }
                    }
                }
            };
            swap(&mut m.shapes);
            if let Some(MotifKit::Tiles(t)) = &mut m.kit {
                for i in 0..5 {
                    if let Some(tile) = t.slot_mut(i) {
                        swap(&mut tile.shapes);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Checks and screenshots

/// A motif of each kind: Caligrafía, Difusión, Arte, Pincel and Mosaico (the checks' and the
/// screenshots').
fn samples() -> Vec<Motif> {
    let more = more_builtins();
    let pick = |name: &str| builtin_motifs().into_iter().find(|m| m.name == name).unwrap_or_default();
    let stars = pick("Estrellas dispersas");
    let spray = Motif {
        name: "Estrellas al viento".into(),
        kit: Some(MotifKit::Spray(SpraySet { size: Vary::random(250.0, 650.0), spacing: Vary::random(70.0, 150.0), scatter: Vary::random(-110.0, 110.0), rotation: Vary::random(-40.0, 40.0), to_path: true, colorize: Colorize::Tints, key: None })),
        tint: false,
        ..stars
    };
    let arrow = pick("Flecha dibujada");
    let art = Motif { name: "Flecha de arte".into(), kit: Some(MotifKit::Art(ArtSet { colorize: Colorize::Tints, ..art_of(&arrow) })), tint: false, keep_ends: None, ..arrow };
    vec![more[0].clone(), spray, art, more[1].clone(), more[4].clone()]
}

/// A line of the sample document.
fn sample_line_node(tab: &mut crate::app::DocTab, name: &str, d: &str, at: (f64, f64), width: f64, colour: u32, m: Option<Motif>) -> u64 {
    let id = tab.doc.new_id();
    let mut st = StrokeStyle { paint: Paint::Solid(Rgba::hex(colour)), width, cap: Cap::Round, join: Join::Round, ..StrokeStyle::default() };
    put_motif(&mut st, m);
    let path = VPath::from_bez(&BezPath::from_svg(d).unwrap_or_default());
    tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(path), fill: Paint::None, stroke: st, xf: Xf::translate(at.0, at.1), frame: false })));
    id
}

/// The kinds with other settings and on closed lines (YADESIGN_TEST=motivosvarios): a pen that
/// varies at random along the line and one with pressure; Arte kept in proportion and flipped;
/// Difusión round a rectangle, turned from the Lienzo; Mosaico round a circle and with its gaps
/// spread; Pincel round a circle and a fan.
fn varied_lines(tab: &mut crate::app::DocTab) -> Vec<u64> {
    let s = samples();
    let wave = "M0 40 C60 -20 130 -20 190 30 S280 90 330 20";
    let circle = "M60 0 C93 0 120 27 120 60 C120 93 93 120 60 120 C27 120 0 93 0 60 C0 27 27 0 60 0 Z";
    let kit = |m: &Motif, name: &str, k: MotifKit| Motif { name: name.into(), kit: Some(k), ..m.clone() };
    let random_pen = kit(&s[0], "Pluma al azar", MotifKit::Pen(PenSet { angle: Vary { mode: VaryMode::Random, a: 40.0, b: 40.0 }, round: Vary { mode: VaryMode::Random, a: 30.0, b: 20.0 }, size: Vary { mode: VaryMode::Random, a: 100.0, b: 60.0 } }));
    let press_pen = kit(&s[0], "Pluma con presión", MotifKit::Pen(PenSet { angle: Vary::pen(30.0), round: Vary::pen(15.0), size: Vary { mode: VaryMode::Pressure, a: 100.0, b: 80.0 } }));
    let proportional = kit(&s[2], "Flecha proporcional", MotifKit::Art(ArtSet { fit: ArtFit::Proportional, colorize: Colorize::Tints, ..ArtSet::default() }));
    let flipped = kit(&s[2], "Flecha volteada", MotifKit::Art(ArtSet { flip_across: true, colorize: Colorize::Tints, ..art_of(&s[2]) }));
    let stars = kit(&s[1], "Estrellas rectas", MotifKit::Spray(SpraySet { size: Vary::fixed(350.0), spacing: Vary::fixed(160.0), rotation: Vary::random(-25.0, 25.0), to_path: false, colorize: Colorize::HueShift, ..spray_of(&s[1]) }));
    let mut spaced = tiles_of(&s[4]);
    (spaced.outer, spaced.inner, spaced.start, spaced.end) = (None, None, None, None);
    spaced.fit = TileFit::AddSpace;
    spaced.spacing = 45.0;
    spaced.flip_along = true;
    let spaced = kit(&s[4], "Cuentas espaciadas", MotifKit::Tiles(spaced));
    let fan = more_builtins().remove(3);
    let rect = "M0 0 L130 0 L130 90 L0 90 Z";
    vec![
        sample_line_node(tab, "Pluma al azar", wave, (50.0, 40.0), 9.0, 0x1D3557, Some(random_pen)),
        sample_line_node(tab, "Pluma con presión", wave, (50.0, 140.0), 7.0, 0x6A040F, Some(press_pen)),
        sample_line_node(tab, "Flecha proporcional", "M0 40 C30 0 70 60 110 20", (50.0, 250.0), 4.0, 0xC2410C, Some(proportional)),
        sample_line_node(tab, "Flecha volteada", "M0 50 C60 -10 120 80 190 20", (260.0, 250.0), 5.0, 0x0B6E4F, Some(flipped)),
        sample_line_node(tab, "Estrellas rectas", rect, (50.0, 350.0), 3.0, 0x7B2CBF, Some(stars)),
        sample_line_node(tab, "Mosaico en círculo", circle, (260.0, 330.0), 4.0, 0x8C5A2B, Some(s[4].clone())),
        sample_line_node(tab, "Cuentas espaciadas", wave, (50.0, 500.0), 5.0, 0x8C5A2B, Some(spaced)),
        sample_line_node(tab, "Abanico", circle, (50.0, 600.0), 14.0, 0x2A9D8F, Some(fan)),
        sample_line_node(tab, "Pincel plano", wave, (230.0, 620.0), 14.0, 0xE76F51, Some(more_builtins().remove(2))),
    ]
}

impl App {
    /// YADESIGN_TEST=motivos[:<kind>]: lines drawn with a motif of each kind (Caligrafía, Difusión,
    /// Arte, Pincel and Mosaico on an open and a closed line), the first (or the kind: caligrafia,
    /// difusion, arte, pincel, mosaico) chosen with the Trazado tool, its options scrolled to the
    /// list; =motivoslista: the same with the list open; =motivoseditor:<kind>: the editor open on
    /// that line; =motivoscrear: four objects chosen (a group counts as one) and «Crear motivo»
    /// (=motivoscrear:lista, with the lateral tile's list open); =motivoscambiar[:deshacer]: the
    /// Mosaico changed and OK (and undone); =motivosvarios: other settings and closed lines;
    /// =motivosexportar: the lines written as PDF and SVG in /tmp/motivos-shots.
    pub(crate) fn motif_test(&mut self, ctx: &egui::Context) {
        let Some(test) = std::env::var("YADESIGN_TEST").ok().filter(|t| t.starts_with("motivos")) else { return };
        let f = self.frame_no;
        let kind = test.split_once(':').map(|(_, k)| k.to_string()).unwrap_or_default();
        if f == 20 {
            let nd = crate::sample::NewDoc { title: "Motivos".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
            let mut tab = crate::app::DocTab::new(crate::sample::new_document(&nd), None);
            let s = samples();
            let wave = "M0 60 C70 -10 150 -10 220 50 S360 130 430 40";
            let ids = if test == "motivosvarios" {
                varied_lines(&mut tab)
            } else {
                vec![
                    sample_line_node(&mut tab, "Caligrafía", wave, (80.0, 60.0), 7.0, 0x1D3557, Some(s[0].clone())),
                    sample_line_node(&mut tab, "Difusión", wave, (80.0, 190.0), 4.0, 0xE76F51, Some(s[1].clone())),
                    sample_line_node(&mut tab, "Arte", "M0 50 C90 -20 200 90 300 20 S420 0 440 60", (80.0, 340.0), 5.0, 0xC2410C, Some(s[2].clone())),
                    sample_line_node(&mut tab, "Pincel", wave, (80.0, 450.0), 16.0, 0x2A9D8F, Some(s[3].clone())),
                    sample_line_node(&mut tab, "Mosaico", "M0 0 L180 0 L180 150 L0 150 Z", (80.0, 600.0), 5.0, 0x8C5A2B, Some(s[4].clone())),
                    sample_line_node(&mut tab, "Mosaico abierto", "M0 120 L70 20 L140 120 L210 20", (320.0, 610.0), 5.0, 0x8C5A2B, Some(s[4].clone())),
                ]
            };
            let kinds = ["caligrafia", "difusion", "arte", "pincel", "mosaico"];
            let which = if test.starts_with("motivoscambiar") { 4 } else { kinds.iter().position(|x| *x == kind).unwrap_or(0) };
            tab.sel = vec![ids[which.min(ids.len() - 1)]];
            if test.starts_with("motivoscrear") {
                // Four objects to make tiles of: a group of two, a star, a square and a circle.
                let shape = |tab: &mut crate::app::DocTab, name: &str, geom: Geom, at: (f64, f64), fill: u32| -> Node {
                    let id = tab.doc.new_id();
                    Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(fill)), stroke: StrokeStyle::default(), xf: Xf::translate(at.0, at.1), frame: false }))
                };
                let a = shape(&mut tab, "Barra", Geom::Rect { w: 60.0, h: 14.0, r: 3.0, rc: None, ck: None }, (360.0, 470.0), 0x264653);
                let b = shape(&mut tab, "Punto", Geom::Ellipse { w: 14.0, h: 14.0 }, (383.0, 470.0), 0xE9C46A);
                let gid = tab.doc.new_id();
                let mut g = Node::new(gid, "Grupo lateral", Kind::Group);
                g.children = vec![a, b];
                tab.insert(0, g);
                let star = shape(&mut tab, "Estrella", Geom::Polygon { w: 40.0, h: 40.0, sides: 5, star: true, inner: 0.5, round: 0.0, twist: 0.0 }, (440.0, 460.0), 0xE76F51);
                let sid = star.id;
                tab.insert(0, star);
                let sq = shape(&mut tab, "Cuadrado", Geom::Rect { w: 30.0, h: 30.0, r: 0.0, rc: None, ck: None }, (500.0, 465.0), 0x2A9D8F);
                let qid = sq.id;
                tab.insert(0, sq);
                let ci = shape(&mut tab, "Círculo", Geom::Ellipse { w: 24.0, h: 24.0 }, (540.0, 468.0), 0x8E44AD);
                let cid = ci.id;
                tab.insert(0, ci);
                tab.sel = vec![gid, sid, qid, cid];
            }
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(crate::tools::Tool::Outline);
        }
        if f == 40 {
            if test.starts_with("motivoseditor:") || test.starts_with("motivoscambiar") {
                let (ids, st) = self.current_stroke();
                if let Some(m) = shown_motif(&st) {
                    self.open_motif_editor(m, ids);
                }
                // Arte: its guides, to stretch the shaft alone.
                if let (Some(crate::dialogs::Dialog::Motif(ed)), "arte") = (&mut self.dialog, kind.as_str()) {
                    ed.arts.fit = ArtFit::Guides;
                }
            } else if test.starts_with("motivoscrear") {
                self.open_motif_creator();
            }
        }
        // The Trazado options scrolled down to «Motivo a lo largo del trazado».
        if f == 50 && (test.starts_with("motivos:") || test == "motivos" || test.starts_with("motivoslista")) {
            self.pending_events.push(egui::Event::PointerMoved(egui::pos2(200.0, 500.0)));
            self.pending_events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -420.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        }
        // A list opened with a click: the motifs' (the pointer then away) or a Mosaico slot's.
        let list = if test.starts_with("motivoslista") { Some("motif-list-rect") } else if test == "motivoscrear:lista" { Some("motif-slot-rect") } else { None };
        if let Some(key) = list.filter(|_| f == 120 || f == 122) {
            if let Some(r) = ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(key))) {
                self.pending_events.push(egui::Event::PointerMoved(r.center()));
                self.pending_events.push(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed: f == 120, modifiers: egui::Modifiers::NONE });
            }
        }
        // The Mosaico changed in the editor and OK (one undo step), then undone.
        if test.starts_with("motivoscambiar") && f == 60 {
            if let Some(crate::dialogs::Dialog::Motif(mut ed)) = self.dialog.take() {
                ed.tiles.flip_across = true;
                ed.tiles.fit = TileFit::AddSpace;
                ed.tiles.spacing = 30.0;
                ed.size = 7.0;
                self.motif_commit(&mut ed, 0.0);
            }
        }
        if test == "motivoscambiar:deshacer" && f == 100 {
            if let Some(t) = self.tab_mut() {
                t.undo();
            }
        }
        // The lines written as PDF and SVG.
        if test == "motivosexportar" && f == 60 {
            if let Some(tab) = self.tab() {
                let _ = std::fs::write("/tmp/motivos-shots/motivos.pdf", crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None));
                let _ = std::fs::write("/tmp/motivos-shots/motivos.svg", crate::export::svg_page(tab, 0));
            }
        }
    }
}

/// Two JSON values the same, numbers to within a hair (reading a decimal can end one digit apart).
fn same_json(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value as V;
    match (a, b) {
        (V::Number(x), V::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
            _ => x == y,
        },
        (V::Array(x), V::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_json(p, q)),
        (V::Object(x), V::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w))),
        _ => a == b,
    }
}

/// The motif editor's checks: each kind laid along a line; Mosaico's corner, start and end tiles
/// where they go; the pen as before; random and pressure values; colours; old documents; a
/// change followed by the lines with the motif; drawn, in PDF and in SVG.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let line = |m: &Motif, w: f64| {
        let mut st = StrokeStyle { paint: Paint::Solid(Rgba::hex(0x204080)), width: w, ..StrokeStyle::default() };
        put_motif(&mut st, Some(m.clone()));
        st
    };
    let areas = |v: &[crate::motifbend::MotifPiece]| v.iter().filter(|p| matches!(p, crate::motifbend::MotifPiece::Area(..))).count();
    let curve = BezPath::from_svg("M0 100 C60 0 140 0 200 100 L300 20 L400 100").unwrap_or_default();
    // Each kind laid along a line with a curve and corners.
    let s = samples();
    let mut counts = vec![];
    for m in &s {
        let st = line(m, 4.0);
        counts.push(areas(&crate::motifbend::motif_pieces(&curve, &st, m, 0.05)));
    }
    let bristle = crate::motifbend::motif_pieces(&curve, &line(&s[3], 12.0), &s[3], 0.05);
    let see_through = bristle.iter().all(|p| matches!(p, crate::motifbend::MotifPiece::Area(_, Paint::Solid(c), _) if c.a < 0.999));
    out.push((format!("motivos de cada tipo a lo largo de una línea (piezas: caligrafía {}, difusión {}, arte {}, pincel {} translúcidas {see_through}, mosaico {})", counts[0], counts[1], counts[2], counts[3], counts[4]), counts[0] == 1 && counts[1] >= 8 && counts[2] >= 1 && counts[3] >= 20 && see_through && counts[4] >= 10));
    // Mosaico: unique colours for each tile, on a rectangle drawn clockwise (outer corners) and
    // anticlockwise (inner ones), and on an open line (its start and end).
    let sq = |c: u32| Tile { name: format!("{c:06X}"), shapes: vec![MotifShape { path: VPath::from_bez(&kurbo::Shape::to_path(&kurbo::Rect::new(0.0, 0.0, 1.0, 1.0), 0.01)), fill: Paint::Solid(Rgba::hex(c)), stroke: None }], w: 1.0, h: 1.0 };
    let ts = TileSet { side: Some(sq(0xFF0000)), outer: Some(sq(0x0000FF)), inner: Some(sq(0x00FF00)), start: Some(sq(0xFFFF00)), end: Some(sq(0xFF00FF)), ..TileSet::default() };
    let tm = Motif { name: "Prueba".into(), size: 5.0, kit: Some(MotifKit::Tiles(ts)), ..Motif::default() };
    let tst = line(&tm, 4.0);
    let of = |v: &[crate::motifbend::MotifPiece], c: u32| -> Vec<kurbo::Rect> {
        v.iter()
            .filter_map(|p| match p {
                crate::motifbend::MotifPiece::Area(b, Paint::Solid(x), _) if x.to_hex() == format!("{c:06X}") => Some(kurbo::Shape::bounding_box(b)),
                _ => None,
            })
            .collect()
    };
    let cw = BezPath::from_svg("M0 0 L200 0 L200 120 L0 120 Z").unwrap_or_default();
    let ccw = BezPath::from_svg("M0 0 L0 120 L200 120 L200 0 Z").unwrap_or_default();
    let corners = [kurbo::Point::new(0.0, 0.0), kurbo::Point::new(200.0, 0.0), kurbo::Point::new(200.0, 120.0), kurbo::Point::new(0.0, 120.0)];
    let at_corners = |boxes: &[kurbo::Rect]| boxes.len() == 4 && corners.iter().all(|c| boxes.iter().any(|b| b.inflate(0.5, 0.5).contains(*c)));
    let p_cw = crate::motifbend::motif_pieces(&cw, &tst, &tm, 0.05);
    let p_ccw = crate::motifbend::motif_pieces(&ccw, &tst, &tm, 0.05);
    let outer_ok = at_corners(&of(&p_cw, 0x0000FF)) && of(&p_cw, 0x00FF00).is_empty();
    let inner_ok = at_corners(&of(&p_ccw, 0x00FF00)) && of(&p_ccw, 0x0000FF).is_empty();
    // Side tiles fill the sides between the corner tiles (20 pt high, 10 pt kept clear of each corner).
    let sides = of(&p_cw, 0xFF0000);
    let side_ok = sides.len() >= 8 && sides.iter().all(|b| corners.iter().all(|c| !b.inflate(-0.5, -0.5).contains(*c)));
    let open = BezPath::from_svg("M0 0 L300 0").unwrap_or_default();
    let p_open = crate::motifbend::motif_pieces(&open, &tst, &tm, 0.05);
    let (st0, en0) = (of(&p_open, 0xFFFF00), of(&p_open, 0xFF00FF));
    let ends_ok = st0.len() == 1 && en0.len() == 1 && st0[0].x0.abs() < 0.5 && (en0[0].x1 - 300.0).abs() < 0.5 && of(&p_open, 0x0000FF).is_empty();
    out.push((format!("mosaico: esquinas exteriores {outer_ok} e interiores {inner_ok} en su sitio, laterales entre ellas {side_ok} ({}), inicial y final en los extremos {ends_ok}", sides.len()), outer_ok && inner_ok && side_ok && ends_ok));
    // Without a corner tile, the side tiles meet on the corner's mitre (the corner's outside covered).
    let auto = Motif { kit: Some(MotifKit::Tiles(TileSet { side: Some(sq(0xFF0000)), ..TileSet::default() })), ..tm.clone() };
    let p_auto = crate::motifbend::motif_pieces(&cw, &line(&auto, 4.0), &auto, 0.05);
    let near = kurbo::Point::new(-4.0, -4.0);
    let mitred = p_auto.iter().any(|p| matches!(p, crate::motifbend::MotifPiece::Area(b, ..) if kurbo::Shape::contains(b, near)));
    out.push((format!("mosaico sin esquina propia: los laterales se unen en inglete ({mitred})"), mitred));
    // Caligrafía as before: fixed, the same outline as the line's pen; random, its own for each
    // line (the same again for the same line); with pressure, the width follows it.
    let pen = s[0].clone();
    let pst = line(&pen, 6.0);
    let old = crate::strokes::stroke_area(&curve, &StrokeStyle { nib: Some(Nib { angle: 40.0, thin: 0.2 }), width: 6.0, ..pst.clone() }, 4.0, false);
    let new = match crate::motifbend::motif_pieces(&curve, &pst, &pen, 0.05).first() {
        Some(crate::motifbend::MotifPiece::Area(b, ..)) => Some(b.clone()),
        _ => None,
    };
    let same = old.is_some() && new.is_some() && old.as_ref().map(|b| b.elements().len()) == new.as_ref().map(|b| b.elements().len()) && old.as_ref().map(kurbo::Shape::bounding_box) == new.as_ref().map(kurbo::Shape::bounding_box);
    let mut rand = pen.clone();
    rand.kit = Some(MotifKit::Pen(PenSet { size: Vary { mode: VaryMode::Random, a: 100.0, b: 80.0 }, ..PenSet::default() }));
    let rst = line(&rand, 6.0);
    let width_of = |p: &BezPath, st: &StrokeStyle, m: &Motif| match crate::motifbend::motif_pieces(p, st, m, 0.05).first() {
        Some(crate::motifbend::MotifPiece::Area(b, ..)) => kurbo::Shape::area(b).abs(),
        _ => 0.0,
    };
    let other = BezPath::from_svg("M3 100 C63 0 143 0 203 100 L303 20 L403 100").unwrap_or_default();
    let (a1, a2, a3) = (width_of(&curve, &rst, &rand), width_of(&curve, &rst, &rand), width_of(&other, &rst, &rand));
    let random_ok = a1 > 0.0 && (a1 - a2).abs() < 1e-9 && (a1 - a3).abs() > a1 * 0.01;
    let mut press = pen.clone();
    press.kit = Some(MotifKit::Pen(PenSet { size: Vary { mode: VaryMode::Pressure, a: 100.0, b: 90.0 }, ..PenSet::default() }));
    let mut pst2 = line(&press, 6.0);
    pst2.widths = vec![WidthPoint::new(0.0, 0.1), WidthPoint::new(1.0, 1.0)];
    let flat = BezPath::from_svg("M0 0 L400 0").unwrap_or_default();
    // The pen's thickest place (across a straight line) between x0 and x1.
    let thick = |st: &StrokeStyle, m: &Motif, x0: f64, x1: f64| match crate::motifbend::motif_pieces(&flat, st, m, 0.05).first() {
        Some(crate::motifbend::MotifPiece::Area(b, ..)) => {
            let mut hi: f64 = 0.0;
            kurbo::flatten(b.iter(), 0.05, |el| {
                if let kurbo::PathEl::LineTo(p) | kurbo::PathEl::MoveTo(p) = el {
                    if p.x >= x0 && p.x <= x1 {
                        hi = hi.max(p.y.abs());
                    }
                }
            });
            hi
        }
        _ => 0.0,
    };
    let pressure_ok = thick(&pst2, &press, 380.0, 400.0) > thick(&pst2, &press, 0.0, 20.0) * 3.0;
    // Random: the pen changes along one line too (its thickest places differ from stretch to
    // stretch), and a fixed pen's don't.
    let spread = |st: &StrokeStyle, m: &Motif| {
        let v: Vec<f64> = (0..8).map(|i| thick(st, m, i as f64 * 50.0 + 5.0, i as f64 * 50.0 + 45.0)).collect();
        let (lo, hi) = (v.iter().cloned().fold(f64::MAX, f64::min), v.iter().cloned().fold(0.0, f64::max));
        (hi - lo) / hi.max(1e-9)
    };
    let along_ok = spread(&rst, &rand) > 0.12 && spread(&pst, &pen) < 0.01;
    out.push((format!("caligrafía como antes (misma silueta {same}), aleatoria por línea {random_ok} y a lo largo de ella {along_ok}, con presión {pressure_ok}"), same && random_ok && along_ok && pressure_ok));
    // Colours: tints, tints and shades, hue shift.
    let ink = Rgba::hex(0x2060C0);
    let tints = recolour(Rgba::BLACK, Colorize::Tints, ink, Rgba::BLACK) == ink && recolour(Rgba::WHITE, Colorize::Tints, ink, Rgba::BLACK) == Rgba::WHITE;
    let shades = recolour(Rgba::BLACK, Colorize::TintsShades, ink, Rgba::BLACK) == Rgba::BLACK && recolour(Rgba::WHITE, Colorize::TintsShades, ink, Rgba::BLACK) == Rgba::WHITE;
    let key = Rgba::hex(0xC02020);
    let grey = Rgba::hex(0x808080);
    let hue = recolour(key, Colorize::HueShift, ink, key) == ink && recolour(grey, Colorize::HueShift, ink, key) == grey && (recolour(Rgba::hex(0x20C020), Colorize::HueShift, ink, key).to_hsv()[0] - (120.0 + ink.to_hsv()[0] - key.to_hsv()[0]).rem_euclid(360.0)).abs() < 1.0;
    out.push((format!("colorear motivos: tintes {tints}, tintes y sombras {shades}, desplazamiento de tono {hue}"), tints && shades && hue));
    // Old documents open (a motif without the editor's settings), and the new ones are kept.
    let old_json = r#"{"name":"Viejo","shapes":[],"w":2.0,"h":1.0,"mode":"Scatter","size":3.0}"#;
    let old_ok = serde_json::from_str::<Motif>(old_json).is_ok_and(|m| m.kit.is_none() && kind_of(&m) == MotifKind::Scatter);
    let kept = s.iter().chain(std::iter::once(&tm)).all(|m| match serde_json::to_string(m).ok().and_then(|j| serde_json::from_str::<Motif>(&j).ok()) {
        Some(back) => back.kit.as_ref().map(std::mem::discriminant) == m.kit.as_ref().map(std::mem::discriminant) && match (serde_json::to_value(m), serde_json::to_value(&back)) {
            (Ok(a), Ok(b)) => same_json(&a, &b),
            _ => false,
        },
        None => false,
    });
    out.push((format!("motivos: los documentos anteriores abren ({old_ok}) y los nuevos se guardan y leen igual ({kept})"), old_ok && kept));
    // A change to a motif reaches every line drawn with it (and no other), and the editor's
    // motif keeps the kind and settings it was given.
    let nd = crate::sample::NewDoc { title: "Motivos".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
    let mut tab = crate::app::DocTab::new(crate::sample::new_document(&nd), None);
    let a = sample_line_node(&mut tab, "A", "M0 0 L200 0 L200 100", (60.0, 100.0), 4.0, 0x204080, Some(s[4].clone()));
    let b = sample_line_node(&mut tab, "B", "M0 0 C50 -40 150 40 200 0", (60.0, 300.0), 4.0, 0x204080, Some(s[4].clone()));
    let c = sample_line_node(&mut tab, "C", "M0 0 L200 0", (60.0, 500.0), 4.0, 0x204080, Some(s[1].clone()));
    let mut ed = MotifEdit::edit(&s[4], vec![a], Rgba::BLACK, None);
    ed.tiles.flip_across = true;
    ed.size = 7.0;
    let changed = ed.motif();
    let n = replace_motif(&mut tab.doc, &s[4].name, &changed);
    let motif_of = |tab: &crate::app::DocTab, id: u64| match tab.doc.get(id).map(|n| &n.kind) {
        Some(Kind::Shape(sd)) => sd.stroke.motif.clone(),
        _ => None,
    };
    let follows = n == 2 && motif_of(&tab, a).as_ref() == Some(&changed) && motif_of(&tab, b).as_ref() == Some(&changed) && motif_of(&tab, c).as_ref() == Some(&s[1]);
    let kinds_ok = MotifKind::ALL.iter().zip(&s).all(|(k, m)| {
        let e = MotifEdit::edit(m, vec![], Rgba::BLACK, None);
        e.kind == *k && kind_of(&e.motif()) == *k && e.motif() == *m
    });
    out.push((format!("editar un motivo cambia las líneas que lo usan ({n} de 3) y el editor conserva cada tipo ({kinds_ok})"), follows && kinds_ok));
    // Drawn on the Lienzo, in PDF and in SVG.
    tab.relayout(fonts);
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(1)), grid: None, stitches: false };
    let pm = crate::render::render_page_image(&ctx, &tab.doc.pages[0], 1.0, false);
    // The rosette of the outer corner at A's corner (260, 100).
    let painted = pm.as_ref().and_then(|p| p.pixel(262, 98)).is_some_and(|p| !(p.red() > 250 && p.green() > 250 && p.blue() > 250));
    let pdf = crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None).len() > 2000;
    let svg = crate::export::svg_page(&tab, 0).matches("<path").count() > 40;
    out.push((format!("motivos del editor en el Lienzo ({painted}), en PDF ({pdf}) y en SVG ({svg})"), painted && pdf && svg));
    out
}
