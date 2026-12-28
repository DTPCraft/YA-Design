//! The «Vista 3D» card and the turn control Chart and Graph share (asked for on 2026-12-19): a
//! chart and a diagram in 3D are set up the same way — the card's checkbox, its row of views to
//! start from, «Giro», «Inclinación» and «Perspectiva», then what is the object's own (a chart's
//! depth and solids, a diagram's thickness and whether it lies on the floor), «Luz» with its six
//! looks as lit balls, «Dirección», «Intensidad», «Bisel» and the shadow it casts, then the rest
//! of the object's own (a chart's floor, walls and rows) — and turned the same way on the Lienzo:
//! a round handle with four arrows at the object's centre, dragged across to turn it and up and
//! down to tilt it (⇧: one way only), «Giro · Inclinación» beside it while it moves, one step
//! to undo per drag.

use crate::chart::chart3d::{self, Lighting};
use crate::model::Rgba;
use crate::theme::{Pal, Tip};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// How many degrees a point of drag turns the object (across) and tilts it (up and down).
pub const TURN_PER_PT: f64 = 0.5;
pub const TILT_PER_PT: f64 = 0.4;

/// A view turned by a drag of `dx`, `dy` points from where it was (`yaw`, `pitch`): across turns
/// it round its upright axis, down tilts it to be seen more from above; ⇧ keeps to the larger of
/// the two. Within the card's ranges (`yaws`, `pitches`), in whole degrees.
pub fn turn_by(yaw: f64, pitch: f64, dx: f64, dy: f64, shift: bool, yaws: (f64, f64), pitches: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = if shift {
        if dx.abs() >= dy.abs() {
            (dx, 0.0)
        } else {
            (0.0, dy)
        }
    } else {
        (dx, dy)
    };
    ((yaw + dx * TURN_PER_PT).clamp(yaws.0, yaws.1).round(), (pitch + dy * TILT_PER_PT).clamp(pitches.0, pitches.1).round())
}

// ---------------------------------------------------------------------------------------------
// The card

/// What both a chart's and a diagram's 3D view keep: the camera, the light and its look, the
/// bevel and the shadow on the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Common3D {
    pub yaw: f64,
    pub pitch: f64,
    pub perspective: f64,
    pub lighting: Lighting,
    pub light: f64,
    pub light_k: f64,
    pub bevel: f64,
    pub shadow: f64,
}

/// How an object's card shows them: its views to start from (name, pop-up help) and which one its
/// camera is, how far it turns and tilts, what turning it does (pop-up help), and its bevel
/// (range, units, decimals, pop-up help) when it has one.
pub struct Spec<'a> {
    pub presets: &'a [(&'a str, &'a str)],
    pub which: Option<usize>,
    pub yaws: (f64, f64),
    pub pitches: (f64, f64),
    pub turn_tip: &'a str,
    pub bevel: Option<(f64, f64, &'a str, usize, &'a str)>,
}

/// What changed in the card: a view chosen, values dragged (`live`: one step to undo as they
/// move) or set at once (`step`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Changed {
    pub preset: Option<usize>,
    pub live: bool,
    pub step: bool,
}

/// «Vista 3D»: its checkbox `on`, the views to start from, Giro, Inclinación and Perspectiva,
/// what `shape` adds (the object's depth, how it stands…), «Luz» with its six looks, Dirección,
/// Intensidad, Bisel (when it has one), the shadow, and what `room` adds. `shape` and `room`
/// answer whether they changed something live and at once.
pub fn card(ui: &mut egui::Ui, pal: &Pal, on: &mut bool, spec: &Spec, v: &mut Common3D, shape: impl FnOnce(&mut egui::Ui) -> (bool, bool), room: impl FnOnce(&mut egui::Ui) -> (bool, bool)) -> Changed {
    card_with(ui, pal, Some(on), spec, v, shape, room)
}

/// `card`, with its «Habilitar» checkbox only when `on` is given: the first line of the card
/// once it's unfolded, the checkbox at the left of the word (asked for on 2026-12-27: no checkbox
/// in the title); its settings can be reached only while it's checked (dimmed otherwise).
pub fn card_with(ui: &mut egui::Ui, pal: &Pal, on: Option<&mut bool>, spec: &Spec, v: &mut Common3D, shape: impl FnOnce(&mut egui::Ui) -> (bool, bool), room: impl FnOnce(&mut egui::Ui) -> (bool, bool)) -> Changed {
    let mut out = Changed::default();
    crate::theme::section(ui, pal, "Vista 3D", None, |ui| {
        // The card title's pop-up help.
        crate::theme::note(ui, "En volumen, con luz y sombras: se imprime\ny exporta igual que se ve. Gíralo también\ncon el control redondo de su centro.");
        let enabled = match on {
            Some(o) => {
                if crate::theme::checkbox(ui, o, "Habilitar").tip("En volumen, con luz y sombras").changed() {
                    out.step = true;
                }
                *o
            }
            None => true,
        };
        ui.add_enabled_ui(enabled, |ui| card_body(ui, pal, spec, v, shape, room, &mut out));
    });
    out
}

/// The card's settings, under «Habilitar».
fn card_body(ui: &mut egui::Ui, pal: &Pal, spec: &Spec, v: &mut Common3D, shape: impl FnOnce(&mut egui::Ui) -> (bool, bool), room: impl FnOnce(&mut egui::Ui) -> (bool, bool), out: &mut Changed) {
    use crate::theme::pslider;
    {
        let w = ui.available_width();
        let mut which = spec.which;
        let presets: Vec<(Option<usize>, &str, &str)> = spec.presets.iter().enumerate().map(|(i, (name, tip))| (Some(i), *name, *tip)).collect();
        if seg_tips(ui, pal, &mut which, &presets, w) {
            out.preset = which;
        }
        ui.add_space(2.0);
        out.live |= pslider(ui, "Giro", &mut v.yaw, spec.yaws.0..=spec.yaws.1, "°", 0, false).tip(spec.turn_tip).changed();
        out.live |= pslider(ui, "Inclinación", &mut v.pitch, spec.pitches.0..=spec.pitches.1, "°", 0, false).tip("Cuánto se ve desde arriba").changed();
        out.live |= pslider(ui, "Perspectiva", &mut v.perspective, 0.0..=100.0, " %", 0, false).tip("Lo cercano, más grande; a 0 %, sin perspectiva").changed();
        let (live, step) = shape(ui);
        out.live |= live;
        out.step |= step;
        crate::theme::section_title(ui, pal, "Luz");
        // How the light looks: six small balls, each lit that way.
        out.step |= lighting_tiles(ui, pal, &mut v.lighting);
        out.live |= pslider(ui, "Dirección", &mut v.light, 0.0..=360.0, "°", 0, false).tip("De dónde viene la luz: 0° desde la derecha, 90° desde arriba").changed();
        out.live |= pslider(ui, "Intensidad", &mut v.light_k, 0.0..=100.0, " %", 0, false).tip("Cuánto oscurece las caras que no mira").changed();
        if let Some((lo, hi, suffix, decimals, tip)) = spec.bevel {
            out.live |= pslider(ui, "Bisel", &mut v.bevel, lo..=hi, suffix, decimals, false).tip(tip).changed();
        }
        out.live |= pslider(ui, "Sombra en el suelo", &mut v.shadow, 0.0..=100.0, " %", 0, false).tip("La sombra que proyecta en el suelo o en el fondo").changed();
        let (live, step) = room(ui);
        out.live |= live;
        out.step |= step;
    }
}

/// The app's segmented control whose segments each have their own pop-up help (the views to
/// start from).
pub fn seg_tips<T: PartialEq + Copy>(ui: &mut egui::Ui, pal: &Pal, value: &mut T, options: &[(T, &str, &str)], width: f32) -> bool {
    let h = 24.0;
    let n = options.len().max(1) as f32;
    let width = width.min(ui.available_width()).max(30.0 * n);
    let (rect, base) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    crate::theme::capsule_track(ui.painter(), rect, pal);
    let w = rect.width() / n;
    let widest = options.iter().map(|(_, l, _)| crate::theme::text_w(ui, l, 12.0)).fold(0.0, f32::max);
    let size = if widest > w - 8.0 { (12.0 * (w - 8.0) / widest).max(9.0) } else { 12.0 };
    let mut changed = false;
    for (i, (v, label, tip)) in options.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + w * i as f32, rect.top()), Vec2::new(w, h)).shrink(2.0);
        let resp = ui.interact(r, base.id.with(("seg-tip", i)), Sense::click());
        let on = *value == *v;
        if on {
            crate::theme::capsule_knob(ui.painter(), r, pal, false);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), pal.hover);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *label, FontId::proportional(size), if on { pal.ink } else { pal.muted });
        if resp.tip(*tip).clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// A ball `px` pixels across lit as `l` lights the solids (the «Luz» tiles' pictures): the light
/// from above at the left, as the 3D view's is by default.
fn lighting_ball(l: Lighting, px: usize) -> egui::ColorImage {
    let (kk, amb, spec, pow, flat, keep) = l.params();
    let base = Rgba::hex(0x2F7BF5);
    let grey = 0.3 * base.r + 0.59 * base.g + 0.11 * base.b;
    let k32 = keep as f32;
    let c = Rgba { r: grey + (base.r - grey) * k32, g: grey + (base.g - grey) * k32, b: grey + (base.b - grey) * k32, a: 1.0 };
    let norm = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let light = norm([-0.45, 0.55, 0.7]);
    let half = norm([light[0], light[1], light[2] + 1.0]);
    let strength = 0.6;
    let mut rgba = vec![0u8; px * px * 4];
    for py in 0..px {
        for qx in 0..px {
            let x = (qx as f64 + 0.5) / px as f64 * 2.0 - 1.0;
            let y = -((py as f64 + 0.5) / px as f64 * 2.0 - 1.0);
            let r = (x * x + y * y).sqrt();
            // Smooth at its edge.
            let cover = ((1.0 - r) * px as f64 / 2.0 + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let n = [x, y, (1.0 - (r * r).min(1.0)).sqrt()];
            let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
            let f = 1.0 + strength * (lit - light[2]) * 1.15 * kk + amb;
            let mut out = chart3d::tone(c, f);
            let g = 0.55f64.max(flat);
            if spec > 0.0 {
                let sp = (n[0] * half[0] + n[1] * half[1] + n[2] * half[2]).max(0.0).powf(pow) * g * strength * spec;
                out = chart3d::toward_white(out, sp);
            }
            let [r8, g8, b8, _] = out.to_u8();
            let at = (py * px + qx) * 4;
            rgba[at..at + 4].copy_from_slice(&[r8, g8, b8, (cover * 255.0).round() as u8]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([px, px], &rgba)
}

/// «Luz»: the six ways the light can look, as tiles with a lit ball (three to a row).
pub fn lighting_tiles(ui: &mut egui::Ui, pal: &Pal, value: &mut Lighting) -> bool {
    let all = Lighting::ALL;
    let cols = 3;
    let gap = 4.0;
    let tile_w = ((ui.available_width() - gap * (cols - 1) as f32) / cols as f32).floor().max(30.0);
    let tile_h = 50.0;
    let ppp = ui.ctx().pixels_per_point();
    let ball = 24.0;
    let mut changed = false;
    for row in all.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for l in row {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                let on = *value == *l;
                let fill = if on {
                    pal.sel
                } else if resp.hovered() {
                    pal.hover
                } else {
                    pal.field
                };
                ui.painter().rect_filled(r, 8.0, fill);
                if on {
                    ui.painter().rect_stroke(r, 8.0, Stroke::new(1.5, pal.accent), egui::StrokeKind::Inside);
                }
                let px = ((ball * ppp).round() as usize).max(8);
                let slot = egui::Id::unique(("chart-light-ball", l.name(), px));
                let tex = match ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(slot)) {
                    Some(t) => t,
                    None => {
                        let t = ui.ctx().load_texture(format!("chart-light-{}", l.name()), lighting_ball(*l, px), egui::TextureOptions::LINEAR);
                        ui.ctx().data_mut(|d| d.insert_temp(slot, t.clone()));
                        t
                    }
                };
                let at = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 4.0 + ball / 2.0), Vec2::splat(ball));
                egui::Image::new((tex.id(), at.size())).paint_at(ui, at);
                let size = if crate::theme::text_w(ui, l.name(), 10.5) > tile_w - 6.0 { 9.5 } else { 10.5 };
                ui.painter().text(Pos2::new(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, l.name(), FontId::proportional(size), pal.ink);
                if resp.tip(l.tip()).clicked() && !on {
                    *value = *l;
                    changed = true;
                }
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    changed
}

// ---------------------------------------------------------------------------------------------
// The turn control

/// What the turn control did this frame: a drag began, the pointer is `moved` that far from where
/// it began (⇧ kept to one way), the drag ended.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knob {
    pub started: bool,
    pub moved: Option<(f64, f64)>,
    pub ended: bool,
}

/// The radius of the turn control's round handle.
pub const KNOB_R: f32 = 17.0;

/// The turn control at `at` (the screen; the middle of the object in 3D): a round handle on a
/// soft shadow with four arrows round a dot, grabbed and dragged.
pub fn knob(ctx: &egui::Context, salt: &str, at: Pos2, pal: &Pal) -> Knob {
    let r = KNOB_R;
    let mut out = Knob::default();
    egui::Area::new(egui::Id::unique(("turn-control", salt))).order(egui::Order::Middle).fixed_pos(at - Vec2::new(r + 3.0, r + 3.0)).show(ctx, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(2.0 * r + 6.0, 2.0 * r + 6.0), Sense::drag());
        let grabbing = resp.dragged();
        let resp = resp.on_hover_cursor(if grabbing { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        let resp = Tip::tip(resp, "Arrastra para girar en 3D. ⇧: solo en un sentido");
        let hot = resp.hovered() || resp.dragged();
        let p = ui.painter();
        let ctr = rect.center();
        // A round handle on a soft shadow, four arrows round a dot.
        p.circle_filled(ctr + Vec2::new(0.0, 1.5), r + 0.5, Color32::from_black_alpha(46));
        p.circle_filled(ctr, r, if hot { pal.sel } else { pal.card });
        p.circle_stroke(ctr, r, Stroke::new(1.0, if hot { pal.accent } else { pal.line }));
        let ink = pal.accent;
        for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let dir = Vec2::new(dx, dy);
            let side = Vec2::new(-dy, dx);
            let tip = ctr + dir * (r - 4.0);
            let base = ctr + dir * (r - 9.5);
            p.add(egui::Shape::convex_polygon(vec![tip, base + side * 4.0, base - side * 4.0], ink, Stroke::NONE));
        }
        p.circle_filled(ctr, 2.6, ink);
        out.started = resp.drag_started();
        if resp.dragged() {
            if let (Some(o), Some(now)) = (ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos()) {
                let shift = ui.input(|i| i.modifiers.shift);
                let (x, y) = ((now.x - o.x) as f64, (now.y - o.y) as f64);
                out.moved = Some(if shift {
                    if x.abs() >= y.abs() {
                        (x, 0.0)
                    } else {
                        (0.0, y)
                    }
                } else {
                    (x, y)
                });
            }
        }
        out.ended = resp.drag_stopped();
    });
    out
}

/// «Giro · Inclinación» under the turn control at `at`, while it moves.
pub fn readout(ctx: &egui::Context, salt: &str, at: Pos2, pal: &Pal, yaw: f64, pitch: f64) {
    let text = format!("Giro {yaw:.0}°   Inclinación {pitch:.0}°");
    egui::Area::new(egui::Id::unique(("turn-values", salt))).order(egui::Order::Tooltip).interactable(false).fixed_pos(at + Vec2::new(-74.0, KNOB_R + 10.0)).show(ctx, |ui| {
        egui::Frame::popup(&ctx.global_style()).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 5)).show(ui, |ui| {
            // On one line, whatever room the area had when it first showed.
            ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(pal.ink)).wrap_mode(egui::TextWrapMode::Extend));
        });
    });
}
