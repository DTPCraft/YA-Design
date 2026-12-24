//! Windows the person can move. The app's dialogs and editing windows open in the middle of the
//! work, over its backdrop; the top strip of each one (where its title is) drags it anywhere on the
//! screen, and it keeps the place it was given for as long as the app runs (the same window opens
//! there again). A window stays inside the screen: moved against an edge, it stops there.
//!
//! The checks are in this module too: `self_checks` (`--selftest`) and `YADESIGN_MOVEWIN=1`
//! (a dialog opened and dragged by its title with the pointer, then its place printed;
//! `=imprimir` and `=inicio` for the print window and the start window).

use crate::app::App;
use eframe::egui::{self, Align2, CursorIcon, Id, Rect, Sense, Vec2};

/// How tall the strip that drags a window is: the card's top margin and its title's row.
pub const GRIP_H: f32 = 48.0;

/// Where a window is: how far its middle is from the screen's, how big its card was drawn last,
/// and the offset a drag began from.
#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    offset: Vec2,
    size: Option<Vec2>,
    grab: Option<Vec2>,
}

/// `offset` (how far a card's middle is from the screen's) kept so that a card of `size` stays
/// inside `screen`; a card as large as the screen or larger stays centred on that axis.
pub fn clamp_offset(offset: Vec2, size: Vec2, screen: Rect) -> Vec2 {
    let room = ((screen.size() - size) * 0.5).max(Vec2::ZERO);
    Vec2::new(offset.x.clamp(-room.x, room.x), offset.y.clamp(-room.y, room.y))
}

/// A window like `egui::Modal` (centred, over a backdrop that stops what is behind it) that its
/// top strip moves. `id` names its area; `slot` (the window's title or kind) the place it keeps,
/// so different windows each keep their own.
pub fn show<T>(ctx: &egui::Context, id: Id, slot: impl std::hash::Hash + std::fmt::Debug, frame: egui::Frame, content: impl FnOnce(&mut egui::Ui) -> T) -> egui::ModalResponse<T> {
    let slot = id.with(slot);
    let grip = slot.with("grip");
    let screen = ctx.content_rect();
    let mut spot = ctx.data(|d| d.get_temp::<Spot>(slot)).unwrap_or_default();
    // While the strip is dragged the window goes with the pointer, in this very frame.
    if ctx.is_being_dragged(grip) {
        if let (Some(now), Some(from)) = (ctx.input(|i| i.pointer.latest_pos()), ctx.input(|i| i.pointer.press_origin())) {
            let start = *spot.grab.get_or_insert(spot.offset);
            spot.offset = start + (now - from);
            ctx.request_repaint();
        }
    } else {
        spot.grab = None;
    }
    let size = spot.size.unwrap_or(Vec2::ZERO);
    spot.offset = clamp_offset(spot.offset, size, screen);
    let at = screen.center() + spot.offset;
    let area = egui::Area::new(id).kind(egui::UiKind::Modal).sense(Sense::hover()).order(egui::Order::Foreground).interactable(true).pivot(Align2::CENTER_CENTER).fixed_pos(at);
    let known = spot.size;
    let out = egui::Modal::new(id).frame(frame).area(area).show(ctx, |ui| {
        // A window's texts aren't picked up by the pointer (a drag over its title would select
        // them instead of moving the window, as in any other app's windows).
        ui.style_mut().interaction.selectable_labels = false;
        // The strip is the first thing the card has, so every control in it (the title's own
        // fields and buttons) answers before it does.
        if let Some(size) = known {
            let card = Rect::from_center_size(at, size);
            let strip = Rect::from_min_size(card.min, Vec2::new(card.width(), GRIP_H.min(card.height())));
            let resp = ui.interact(strip, grip, Sense::drag());
            if resp.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            } else if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        content(ui)
    });
    spot.size = Some(out.response.rect.size());
    ctx.data_mut(|d| d.insert_temp(slot, spot));
    out
}

/// Where the window `id` is on screen now (its card), when it is open.
pub fn card_rect(ctx: &egui::Context, id: Id) -> Option<Rect> {
    ctx.memory(|m| m.area_rect(id))
}

impl App {
    /// YADESIGN_MOVEWIN=1 (with YADESIGN_TEST=tool:selección, which keeps the scripted session
    /// out): a dialog opens, the pointer takes it by its title and drags it down and to the left,
    /// and its place is printed (and kept on the picture).
    pub(crate) fn movewin_test(&mut self, ctx: &egui::Context) {
        let Ok(which) = std::env::var("YADESIGN_MOVEWIN") else { return };
        // =imprimir: the print window, =inicio: the start window, any other: «Exportar».
        let id = Id::unique(match which.as_str() {
            "imprimir" => "yadesign-print",
            "inicio" => "yadesign-start",
            _ => "yadesign-dialog",
        });
        let key = Id::unique("movewin-test-from");
        let at = |r: Rect| r.min + Vec2::new(70.0, 34.0);
        match self.frame_no {
            30 => {
                let Some(t) = self.tab() else { return };
                self.dialog = Some(match which.as_str() {
                    "imprimir" => crate::dialogs::Dialog::Print(Box::new(crate::print::PrintState::new(t))),
                    "inicio" => crate::dialogs::Dialog::new_document(self.persona),
                    _ => crate::dialogs::Dialog::Export(crate::dialogs::ExportState::new(t)),
                });
            }
            60 => {
                if let Some(r) = card_rect(ctx, id) {
                    ctx.data_mut(|d| d.insert_temp(key, r));
                    self.pending_events.push(egui::Event::PointerMoved(at(r)));
                }
            }
            62 => {
                if let Some(r) = ctx.data(|d| d.get_temp::<Rect>(key)) {
                    self.pending_events.push(egui::Event::PointerButton { pos: at(r), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
                }
            }
            64..=75 => {
                if let Some(r) = ctx.data(|d| d.get_temp::<Rect>(key)) {
                    let k = (self.frame_no - 63) as f32 / 12.0;
                    self.pending_events.push(egui::Event::PointerMoved(at(r) + Vec2::new(-260.0, 150.0) * k));
                }
            }
            76 => {
                if let Some(r) = ctx.data(|d| d.get_temp::<Rect>(key)) {
                    self.pending_events.push(egui::Event::PointerButton { pos: at(r) + Vec2::new(-260.0, 150.0), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
                }
            }
            100 => {
                let (from, now) = (ctx.data(|d| d.get_temp::<Rect>(key)), card_rect(ctx, id));
                if let (Some(a), Some(b)) = (from, now) {
                    let d = b.min - a.min;
                    println!("YADESIGN_MOVEWIN: la ventana estaba en ({:.0}, {:.0}) y está en ({:.0}, {:.0}): se movió ({:.0}, {:.0}); dentro de la pantalla: {}", a.min.x, a.min.y, b.min.x, b.min.y, d.x, d.y, ctx.content_rect().contains_rect(b));
                } else {
                    println!("YADESIGN_MOVEWIN: no se encontró la ventana");
                }
            }
            _ => {}
        }
    }
}

/// The checks of `--selftest`: a window dragged out of the screen stops at its edge, one in the
/// middle is left where it is, and one as large as the screen doesn't move on that axis.
pub fn self_checks() -> Vec<(String, bool)> {
    let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 700.0));
    let card = Vec2::new(400.0, 300.0);
    let mut out = vec![];
    let inside = |o: Vec2| {
        let r = Rect::from_center_size(screen.center() + o, card);
        screen.contains_rect(r)
    };
    let far = clamp_offset(Vec2::new(5000.0, -5000.0), card, screen);
    out.push((format!("ventanas movibles: arrastrada fuera de la pantalla se queda en su borde ({:.0}, {:.0})", far.x, far.y), inside(far) && (far.x - 300.0).abs() < 1e-3 && (far.y + 200.0).abs() < 1e-3));
    let mid = Vec2::new(-120.0, 80.0);
    out.push(("ventanas movibles: una ventana a medio camino queda donde está".to_string(), clamp_offset(mid, card, screen) == mid));
    let big = clamp_offset(Vec2::new(90.0, 90.0), Vec2::new(1200.0, 300.0), screen);
    out.push(("ventanas movibles: más ancha que la pantalla no se mueve en horizontal, sí en vertical".to_string(), big.x == 0.0 && big.y == 90.0));
    out.push(("ventanas movibles: sin saber su tamaño, el desplazamiento cabe en la pantalla".to_string(), clamp_offset(Vec2::new(2000.0, 0.0), Vec2::ZERO, screen).x == 500.0));
    out
}
