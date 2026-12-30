//! The person's own shapes, «Formas personalizadas»: shapes drawn on the canvas, kept with
//! YA! Design's settings (so every document has them) by «Añadir a las formas» or «Guardar forma»
//! under a name the person gives, shown in «Formas y figuras» after its collections and drawn like
//! any other shape: dragged out to any size (⇧ keeps their proportions), then edited as curves.
//! Libraries (.ydl, libraries.rs) carry them to other computers.

use crate::app::App;
use crate::model::*;
use eframe::egui;
use kurbo::{Affine, BezPath, PathEl, Shape as _};

/// What the person's shapes are called: one list, after the ready-made collections (asked for on
/// 2026-12-29; before, they could be kept in several libraries of their own).
pub const CUSTOM: &str = "Formas personalizadas";

/// The person's shapes as one list, «Formas personalizadas» (older settings may have several
/// libraries: their shapes are put together, in order).
pub fn one_library(libs: &mut Vec<UserLibrary>) {
    if libs.is_empty() || (libs.len() == 1 && libs[0].name == CUSTOM) {
        return;
    }
    let shapes: Vec<UserShape> = libs.drain(..).flat_map(|l| l.shapes).collect();
    libs.push(UserLibrary { name: CUSTOM.into(), shapes });
}

/// One shape of a library.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct UserShape {
    pub name: String,
    /// Its outline in a box from 0 to 1 across and down.
    pub path: VPath,
    /// Its width over its height when it was kept (a click draws it that way).
    pub aspect: f64,
}

/// A library of the person's shapes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct UserLibrary {
    pub name: String,
    pub shapes: Vec<UserShape>,
}

/// The outline of some objects (their shapes, inside groups too), on the page.
pub fn outline_of(nodes: &[&Node]) -> BezPath {
    fn walk(n: &Node, out: &mut BezPath) {
        match &n.kind {
            Kind::Group => {
                for c in &n.children {
                    walk(c, out);
                }
            }
            Kind::Shape(s) if !matches!(s.geom, Geom::Table(_)) => {
                let mut b = s.geom.to_bez();
                b.apply_affine(s.xf.a());
                for el in b.elements() {
                    out.push(*el);
                }
            }
            _ => {}
        }
    }
    let mut out = BezPath::new();
    for n in nodes {
        walk(n, &mut out);
    }
    out
}

/// A shape to keep from an outline on the page: the outline in a 0..1 box, and its proportions.
pub fn user_shape(name: &str, page_path: &BezPath) -> Option<UserShape> {
    if page_path.elements().is_empty() {
        return None;
    }
    let b = page_path.bounding_box();
    let (w, h) = (b.width().max(1e-6), b.height().max(1e-6));
    let mut p = page_path.clone();
    p.apply_affine(Affine::scale_non_uniform(1.0 / w, 1.0 / h) * Affine::translate((-b.x0, -b.y0)));
    Some(UserShape { name: name.into(), path: VPath::from_bez(&p), aspect: w / h })
}

/// The shape drawn into `r` (on the page): a path of its own, and where it goes.
pub fn shape_geom(s: &UserShape, r: kurbo::Rect) -> (Geom, Xf) {
    let mut b = s.path.to_bez();
    b.apply_affine(Affine::scale_non_uniform(r.width().max(0.5), r.height().max(0.5)));
    (Geom::Path(VPath::from_bez(&b)), Xf::translate(r.x0, r.y0))
}

/// The box dragged from `start` to `p` with the proportions `aspect` (width over height), from
/// its middle with `center`.
pub fn keep_aspect(start: kurbo::Point, p: kurbo::Point, aspect: f64, center: bool) -> kurbo::Rect {
    let d = p - start;
    let aspect = aspect.max(1e-6);
    let (mut w, mut h) = (d.x.abs(), d.y.abs());
    if w / h.max(1e-9) > aspect {
        h = w / aspect;
    } else {
        w = h * aspect;
    }
    let (sx, sy) = (if d.x < 0.0 { -1.0 } else { 1.0 }, if d.y < 0.0 { -1.0 } else { 1.0 });
    if center {
        kurbo::Rect::new(start.x - w, start.y - h, start.x + w, start.y + h)
    } else {
        kurbo::Rect::from_points(start, start + kurbo::Vec2::new(w * sx, h * sy))
    }
}

/// A shape's outline as an icon in `rect`, keeping its proportions.
pub fn paint_icon(p: &egui::Painter, rect: egui::Rect, s: &UserShape, color: egui::Color32) {
    let (w, h) = if s.aspect >= 1.0 { (1.0, 1.0 / s.aspect.max(1e-6)) } else { (s.aspect, 1.0) };
    let size = rect.width().min(rect.height()) as f64 * 0.86;
    let (bw, bh) = (w * size, h * size);
    let (x0, y0) = (rect.center().x as f64 - bw / 2.0, rect.center().y as f64 - bh / 2.0);
    let mut b = s.path.to_bez();
    b.apply_affine(Affine::translate((x0, y0)) * Affine::scale_non_uniform(bw, bh));
    let pos = |q: kurbo::Point| egui::pos2(q.x as f32, q.y as f32);
    let mut line: Vec<egui::Pos2> = vec![];
    let mut lines: Vec<Vec<egui::Pos2>> = vec![];
    kurbo::flatten(b.elements().iter().copied(), 0.25, |el| match el {
        PathEl::MoveTo(q) => {
            if line.len() > 1 {
                lines.push(std::mem::take(&mut line));
            }
            line = vec![pos(q)];
        }
        PathEl::LineTo(q) => line.push(pos(q)),
        PathEl::ClosePath => {
            if let Some(f) = line.first().copied() {
                line.push(f);
            }
        }
        _ => {}
    });
    if line.len() > 1 {
        lines.push(line);
    }
    for l in lines {
        p.add(egui::Shape::line(l, egui::Stroke::new(1.5, color)));
    }
}

impl App {
    /// The person's shape chosen for «Formas y figuras», if any.
    pub(crate) fn user_shape(&self) -> Option<&UserShape> {
        let (l, i) = self.shape_opts.user?;
        self.settings.shape_libs.get(l as usize)?.shapes.get(i as usize)
    }

    /// Whether the objects chosen on the Lienzo can be kept as a shape (shapes, or groups of them).
    pub(crate) fn can_keep_shape(&self) -> bool {
        self.tab().map(|t| !outline_of(&t.selected()).elements().is_empty()).unwrap_or(false)
    }

    /// «Añadir a las formas» and «Guardar forma»: the window asking the name the chosen objects'
    /// shape is kept under.
    pub(crate) fn ask_shape_name(&mut self, now: f64) {
        if !self.can_keep_shape() {
            self.notify("Elige una o más formas en el Lienzo para añadirlas a las formas.", now);
            return;
        }
        let first = self.tab().and_then(|t| t.selected().first().map(|n| n.name.clone())).unwrap_or_default();
        let count = self.custom_shapes().len();
        let name = if first.is_empty() || first.starts_with("Capa") { format!("Forma {}", count + 1) } else { first };
        self.dialog = Some(crate::dialogs::Dialog::ShapeName { name });
    }

    /// Keeps the chosen objects' outline, as one shape named `name`, at the end of «Formas
    /// personalizadas». The name it got.
    pub(crate) fn add_selection_to_shapes(&mut self, name: &str, now: f64) -> Option<String> {
        let path = self.tab().map(|t| outline_of(&t.selected())).unwrap_or_default();
        let mut shapes = self.custom_shapes();
        let base = if name.trim().is_empty() { format!("Forma {}", shapes.len() + 1) } else { name.trim().to_string() };
        let name = crate::libraries::free_name(&base, |c| shapes.iter().any(|s| s.name == c));
        let Some(shape) = user_shape(&name, &path) else {
            self.notify("Elige una o más formas en el Lienzo para añadirlas a las formas.", now);
            return None;
        };
        shapes.push(shape);
        self.set_custom_shapes(shapes);
        self.notify(format!("«{name}» se añadió a {CUSTOM}."), now);
        Some(name)
    }

    /// «Borrar» in «Formas y figuras»: the shape of «Formas personalizadas» chosen in the list
    /// taken out of it.
    pub(crate) fn delete_custom_shape(&mut self, now: f64) {
        let Some((_, i)) = self.shape_opts.user else { return };
        let mut shapes = self.custom_shapes();
        if (i as usize) >= shapes.len() {
            return;
        }
        let gone = shapes.remove(i as usize);
        self.set_custom_shapes(shapes);
        self.shape_opts.user = None;
        if matches!(self.tool(), crate::tools::Tool::Shape(_)) {
            self.set_tool(crate::tools::Tool::Rect);
        }
        self.notify(format!("«{}» se quitó de {CUSTOM}.", gone.name), now);
    }

    /// The window of «Añadir a las formas»: the shape's name, then Cancelar or Añadir (Intro).
    pub(crate) fn shape_name_dialog(&mut self, ui: &mut egui::Ui, name: &mut String, escape: bool) -> bool {
        let pal = self.pal;
        let now = ui.input(|i| i.time);
        let mut close = escape;
        let mut add = false;
        ui.set_width(320.0);
        ui.horizontal(|ui| {
            ui.label("Nombre");
            let r = ui.add(egui::TextEdit::singleline(name).desired_width(ui.available_width()));
            if !r.has_focus() && ui.ctx().memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                add = true;
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if crate::dialogs_ui::secondary(ui, "Cancelar") {
                close = true;
            }
            if crate::dialogs_ui::primary(ui, &pal, "Añadir") {
                add = true;
            }
        });
        if add {
            let n = name.clone();
            self.add_selection_to_shapes(&n, now);
            close = true;
        }
        close
    }

    /// «Ajustes de la forma» for a shape of «Formas personalizadas» chosen in the list: its name.
    pub(crate) fn custom_shape_settings(&mut self, ui: &mut egui::Ui) {
        let Some((_, i)) = self.shape_opts.user else { return };
        let mut shapes = self.custom_shapes();
        let Some(mut name) = shapes.get(i as usize).map(|s| s.name.clone()) else { return };
        ui.horizontal(|ui| {
            ui.label("Nombre");
            if ui.add(egui::TextEdit::singleline(&mut name).desired_width(ui.available_width())).changed() && !name.trim().is_empty() {
                shapes[i as usize].name = name.clone();
                self.set_custom_shapes(shapes);
            }
        });
    }
}
