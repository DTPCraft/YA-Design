//! «Copiar propiedades de…» (Edición, and the objects' menu; asked for on 2026-12-29): with some
//! objects chosen, the pointer turns into a red Selección arrow and the next object clicked on the
//! Lienzo gives them its properties: fill and stroke (with its brush, dashes, width profile,
//! arrowheads and motif), the extra fills and strokes of its appearance, effects, opacity and
//! blending. Esc, or a click where there's no object, leaves everything as it was.

use crate::app::App;
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

/// The properties one object gives another.
#[derive(Clone, Debug)]
pub struct Props {
    pub fill: Option<Paint>,
    pub stroke: Option<StrokeStyle>,
    pub appearance: Vec<Appearance>,
    pub appearance_mix: Vec<Mix>,
    pub fill_name: Option<String>,
    pub stroke_name: Option<String>,
    pub appearance_names: Vec<Option<String>>,
    pub stroke_blur: f32,
    pub effects: Effects,
    pub vfx: VectorFx,
    pub opacity: f32,
    pub blend: Blend,
    pub fill_blend: Blend,
    pub stroke_blend: Blend,
    pub fill_opacity: f32,
    pub stroke_opacity: f32,
}

/// What `n` gives: its own fill and stroke (a shape's, a text frame's), and the rest of its look.
pub fn props_of(n: &Node) -> Props {
    let (fill, stroke) = match &n.kind {
        Kind::Shape(s) => (Some(s.fill.clone()), Some(s.stroke.clone())),
        Kind::Text(t) => (Some(t.fill.clone()), Some(t.stroke.clone())),
        _ => (None, None),
    };
    Props {
        fill,
        stroke,
        appearance: n.appearance.clone(),
        appearance_mix: n.appearance_mix.clone(),
        fill_name: n.fill_name.clone(),
        stroke_name: n.stroke_name.clone(),
        appearance_names: n.appearance_names.clone(),
        stroke_blur: n.stroke_blur,
        effects: n.effects.clone(),
        vfx: n.vfx.clone(),
        opacity: n.opacity,
        blend: n.blend,
        fill_blend: n.fill_blend,
        stroke_blend: n.stroke_blend,
        fill_opacity: n.fill_opacity,
        stroke_opacity: n.stroke_opacity,
    }
}

/// `p` given to `n`: fill and stroke where it has them (a group gives them to its shapes and
/// texts), the rest of the look to `n` itself.
pub fn give(n: &mut Node, p: &Props) {
    fn paint(n: &mut Node, p: &Props) {
        match &mut n.kind {
            Kind::Shape(s) => {
                if let Some(f) = &p.fill {
                    s.fill = f.clone();
                }
                if let Some(st) = &p.stroke {
                    s.stroke = st.clone();
                }
            }
            Kind::Text(t) => {
                if let Some(f) = &p.fill {
                    t.fill = f.clone();
                }
                if let Some(st) = &p.stroke {
                    t.stroke = st.clone();
                }
            }
            Kind::Group => {
                for c in &mut n.children {
                    paint(c, p);
                }
            }
            _ => {}
        }
    }
    paint(n, p);
    n.appearance = p.appearance.clone();
    n.appearance_mix = p.appearance_mix.clone();
    n.fill_name = p.fill_name.clone();
    n.stroke_name = p.stroke_name.clone();
    n.appearance_names = p.appearance_names.clone();
    n.stroke_blur = p.stroke_blur;
    n.effects = p.effects.clone();
    n.vfx = p.vfx.clone();
    n.opacity = p.opacity;
    n.blend = p.blend;
    n.fill_blend = p.fill_blend;
    n.stroke_blend = p.stroke_blend;
    n.fill_opacity = p.fill_opacity;
    n.stroke_opacity = p.stroke_opacity;
}

/// The red Selección arrow at `p` (its point there), with a light edge so it shows on any colour.
pub fn paint_red_pointer(ctx: &egui::Context, p: Pos2) {
    ctx.set_cursor_icon(egui::CursorIcon::None);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("props-pointer")));
    // The tool's arrow (assets/icons/tool-select.svg) has its point at (4.4, 2.6) of 18.
    let tip = Vec2::new(4.4, 2.6);
    crate::icons::paint_pointer(&painter, ctx, "tool-select", p, tip);
    let rect = Rect::from_min_size(p - tip, Vec2::splat(18.0));
    crate::icons::paint_with(&painter, ctx, "tool-select", rect, Color32::from_rgb(0xE5, 0x23, 0x2B));
}

impl App {
    /// «Copiar propiedades de…»: the next object clicked gives its properties to the chosen ones.
    pub(crate) fn start_copy_props(&mut self, now: f64) {
        let ids = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
        if ids.is_empty() {
            self.notify("Elige primero los objetos que recibirán las propiedades.", now);
            return;
        }
        self.props_from = Some(ids);
        self.notify("Haz clic en el objeto del que copiar las propiedades (Esc cancela).", now);
    }

    /// While «Copiar propiedades de…» waits for its source: the red pointer over the Lienzo, Esc
    /// to give up, and the click that copies. True while it's waiting (the Lienzo's tools rest).
    pub(crate) fn props_pick(&mut self, ui: &egui::Ui, resp: &egui::Response) -> bool {
        let Some(targets) = self.props_from.clone() else { return false };
        let now = ui.input(|i| i.time);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) || self.tab().is_none() {
            self.props_from = None;
            return true;
        }
        if let Some(p) = resp.hover_pos() {
            paint_red_pointer(ui.ctx(), p);
        }
        if !resp.clicked() {
            return true;
        }
        self.props_from = None;
        let Some(p) = resp.interact_pointer_pos() else { return true };
        let Some(tab) = self.tab() else { return true };
        let (page, pt) = self.page_point(tab, p);
        let tol = 4.0 / tab.zoom;
        let source = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, true)).filter(|id| !targets.contains(id));
        let Some(props) = source.and_then(|id| tab.doc.get(id)).map(props_of) else {
            self.notify("No hay ningún objeto ahí: las propiedades no cambiaron.", now);
            return true;
        };
        let name = source.and_then(|id| tab.doc.get(id)).map(|n| n.name.clone()).unwrap_or_default();
        self.edit("Copiar propiedades", |t| {
            for id in &targets {
                if let Some(n) = t.doc.get_mut(*id) {
                    give(n, &props);
                }
            }
            t.sel = targets.clone();
        });
        self.notify(format!("Propiedades de «{name}» copiadas."), now);
        true
    }
}

/// The self test's checks: a shape's fill, stroke and effects reach another one (and a group's
/// shapes), and nothing else of it changes.
pub fn selftest(ck: &mut dyn FnMut(&str, bool)) {
    let mut doc = crate::sample::sample_document();
    let mut stroke = StrokeStyle::default();
    stroke.width = 6.0;
    stroke.paint = Paint::Solid(Rgba::hex(0x32C832));
    let mut src = crate::sample::shape_node(&mut doc, "Fuente", Geom::Ellipse { w: 40.0, h: 40.0 }, 0.0, 0.0, Paint::Solid(Rgba::hex(0x6432C8)), stroke.clone());
    src.opacity = 0.5;
    let mut dst = crate::sample::shape_node(&mut doc, "Destino", Geom::Rect { w: 80.0, h: 30.0, r: 0.0, rc: None, ck: None }, 100.0, 0.0, Paint::Solid(Rgba::BLACK), StrokeStyle::default());
    let before = dst.clone();
    give(&mut dst, &props_of(&src));
    let ok = matches!(&dst.kind, Kind::Shape(s) if s.fill == Paint::Solid(Rgba::hex(0x6432C8)) && s.stroke == stroke && matches!(s.geom, Geom::Rect { .. }));
    ck("Copiar propiedades: relleno, trazo y opacidad pasan; la forma sigue igual", ok && dst.opacity == 0.5 && dst.name == before.name && dst.id == before.id);
    let a = crate::sample::shape_node(&mut doc, "a", Geom::Ellipse { w: 10.0, h: 10.0 }, 0.0, 0.0, Paint::None, StrokeStyle::default());
    let gid = doc.new_id();
    let mut g = Node::new(gid, "Grupo", Kind::Group);
    g.children.push(a);
    give(&mut g, &props_of(&src));
    ck("Copiar propiedades: un grupo las da a sus formas", matches!(&g.children[0].kind, Kind::Shape(s) if s.fill == Paint::Solid(Rgba::hex(0x6432C8))));
}
