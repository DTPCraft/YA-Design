//! Captures of the Color palette: `YADESIGN_TEST=tool:selección YADESIGN_COLOR=<scene>` with
//! `--studio draw` (or `graph`, `chart`) and `--screenshot <file.png>` (`tool:` keeps the scripted
//! drawing session away):
//! - `campo-relleno`: the first object chosen and the Color palette open on a colour field of a
//!   Relleno (a pink): its chip in front with that colour, the object's own stroke behind it;
//! - `campo-trazado`: the same with a field of a Trazado (a green): the Trazado chip in front;
//! - `armonias`: the Color palette open on its «Armonías», as «Rueda de colores…» of Graph and
//!   Chart (and «Ventana ▸ Armonías…») leave it, with the first object chosen.

use crate::app::App;
use crate::model::Rgba;
use eframe::egui;

/// A colour field clicked in a real egui (no window): the field the Color palette edits then.
fn clicked_field(stroke: bool) -> Option<crate::colorui::Bound> {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0));
    let mut colour = Rgba::hex(0x30D158);
    let mut at = egui::Pos2::ZERO;
    let mut pass = |events: Vec<egui::Event>, time: f64| {
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let top = ui.cursor().min;
            crate::colorui::stroke_fields(stroke, || crate::colorui::edit(ui, &mut colour));
            at = top + egui::vec2(18.0, 10.0);
        });
        // No window takes the font textures: they are let go on purpose.
        out.textures_delta.clear();
        at
    };
    let at = pass(vec![], 0.0);
    pass(vec![egui::Event::PointerMoved(at)], 0.1);
    let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    pass(vec![button(true)], 0.2);
    pass(vec![button(false)], 0.3);
    crate::colorui::bound(&ctx)
}

/// The self test's checks: a colour field of a Trazado, once clicked, is chosen as such (the Color
/// palette then shows its Trazado chip in front), any other as a Relleno's or a Fondo's; and a
/// field drawn outside those leaves nothing behind.
pub fn self_checks() -> Vec<(String, bool)> {
    let (stroke, fill) = (clicked_field(true), clicked_field(false));
    let ok = stroke.as_ref().is_some_and(|b| b.stroke) && fill.as_ref().is_some_and(|b| !b.stroke);
    let nested = crate::colorui::stroke_fields(true, || crate::colorui::stroke_fields(false, || crate::colorui::in_stroke_fields()));
    let back = !crate::colorui::in_stroke_fields() && crate::colorui::stroke_fields(true, crate::colorui::in_stroke_fields);
    vec![(format!("paleta Color con un campo elegido: el de un Trazado muestra el Trazado delante ({:?}), el de un Relleno o un Fondo el Relleno ({:?}); lo anidado y lo de fuera vuelve a lo de antes ({})", stroke.as_ref().map(|b| b.stroke), fill.as_ref().map(|b| b.stroke), !nested && back), ok && !nested && back)]
}

impl App {
    /// One frame of these scenes (nothing without YADESIGN_COLOR).
    pub(crate) fn color_test(&mut self, ctx: &egui::Context) {
        let Ok(scene) = std::env::var("YADESIGN_COLOR") else { return };
        if !std::env::var("YADESIGN_TEST").is_ok_and(|t| t.starts_with("tool:")) {
            return;
        }
        if self.frame_no == 30 {
            // The first object of the first Lienzo chosen.
            let first = self.tab().and_then(|t| t.pages().first().and_then(|p| p.layers.iter().flat_map(|l| l.children.iter()).find(|n| matches!(n.kind, crate::model::Kind::Shape(_))).map(|n| n.id)));
            if let (Some(id), Some(t)) = (first, self.tab_mut()) {
                t.sel = vec![id];
            }
            if scene == "armonias" {
                self.open_harmony(ctx);
            } else {
                self.open_palette(crate::studio::P_COLOR);
            }
        }
        if self.frame_no >= 30 && scene.starts_with("campo-") {
            let stroke = scene == "campo-trazado";
            crate::colorui::bind_as_field(ctx, if stroke { Rgba::hex(0x30D158) } else { Rgba::hex(0xFF375F) }, stroke);
            ctx.request_repaint();
        }
    }
}
