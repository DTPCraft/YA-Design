//! The colour editor: a choice of colour model (RGB,
//! CMYK, HSB, CIE L*a*b* or grey) and a slider for each of its channels, each track painted with
//! the colours that channel would give (as the document in front shows them), the exact value
//! beside its name, and the opacity; in an HDR document, the intensity above white. It shows
//! exactly what was typed in the model being used (30/0/0/10 in CMYK stays 30/0/0/10, not what
//! the RGB colour it makes would give back), CMYK goes through the document's CMYK profile, and
//! it is the same in the Colour panel and in every colour window of the app.

use crate::model::Rgba;
use crate::theme::Pal;
use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Vec2};
use crate::theme::Tip;

/// The colour models the sliders can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ColorModel {
    #[default]
    Rgb,
    Cmyk,
    Hsb,
    Gray,
    /// CIE L*a*b* (D50).
    Lab,
}

impl ColorModel {
    pub const ALL: [(ColorModel, &'static str); 5] = [(ColorModel::Rgb, "RGB"), (ColorModel::Cmyk, "CMYK"), (ColorModel::Hsb, "HSB"), (ColorModel::Lab, "LAB"), (ColorModel::Gray, "GRIS")];
    /// The model a document's colour mode calls for.
    pub fn for_mode(m: crate::model::ColorMode) -> ColorModel {
        match m {
            crate::model::ColorMode::Cmyk => ColorModel::Cmyk,
            crate::model::ColorMode::Gray => ColorModel::Gray,
            crate::model::ColorMode::Lab => ColorModel::Lab,
            _ => ColorModel::Rgb,
        }
    }
}

/// The values last typed in each model, for the colour they made: shown as they were typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorMemo {
    pub rgba: Rgba,
    pub cmyk: [f32; 4],
    pub hsb: [f32; 3],
    pub lab: [f32; 3],
}

fn memo_id() -> egui::Id {
    egui::Id::unique("color-memo")
}

pub fn set_model(ctx: &egui::Context, m: ColorModel) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("color-model"), m));
}

fn memo(ctx: &egui::Context, c: Rgba) -> Option<ColorMemo> {
    let m: Option<ColorMemo> = ctx.data(|d| d.get_temp(memo_id()));
    m.filter(|m| m.rgba == c).or_else(|| {
        // Any colour defined before (in this document or this session) keeps its values.
        crate::colormgmt::defined(c).map(|d| ColorMemo { rgba: c, cmyk: d.cmyk, hsb: d.hsb, lab: d.lab })
    })
}

/// The colour's CMYK (0..1): what was typed for it, else worked out through the document's CMYK
/// profile (colormgmt.rs).
pub fn cmyk_of(ctx: &egui::Context, c: Rgba) -> [f32; 4] {
    memo(ctx, c).map(|m| m.cmyk).unwrap_or_else(|| crate::colormgmt::rgb_to_cmyk(c))
}

/// The colour's hue, saturation and brightness: what was typed for it, else worked out.
pub fn hsb_of(ctx: &egui::Context, c: Rgba) -> [f32; 3] {
    memo(ctx, c).map(|m| m.hsb).unwrap_or_else(|| c.to_hsv())
}

/// The colour's L*, a*, b*: what was typed for it, else worked out.
pub fn lab_of(ctx: &egui::Context, c: Rgba) -> [f32; 3] {
    memo(ctx, c).map(|m| m.lab).unwrap_or_else(|| crate::colormgmt::rgb_to_lab(c))
}

/// Keeps the values just typed in `model` for the colour they made; returns the colour that
/// stands for them (the same, or a float step away when that colour already means other inks).
fn remember(ctx: &egui::Context, rgba: Rgba, model: ColorModel, cmyk: Option<[f32; 4]>, hsb: Option<[f32; 3]>, lab: Option<[f32; 3]>) -> Rgba {
    let cmyk = cmyk.unwrap_or_else(|| crate::colormgmt::rgb_to_cmyk(rgba));
    let hsb = hsb.unwrap_or_else(|| rgba.to_hsv());
    let lab = lab.unwrap_or_else(|| crate::colormgmt::rgb_to_lab(rgba));
    // Kept for good: the colour shows these values whenever it is chosen again (and the
    // document saves them); typed in CMYK it prints with exactly those inks.
    let rgba = crate::colormgmt::define(crate::model::ColorDef { rgba, cmyk, hsb, lab, typed: Some(model), registration: false }).with_a(rgba.a);
    ctx.data_mut(|d| d.insert_temp(memo_id(), ColorMemo { rgba, cmyk, hsb, lab }));
    rgba
}

/// A colour as the document in front shows it (its tracks).
fn c32(c: Rgba) -> Color32 {
    let [r, g, b, _] = crate::colormgmt::screen(c.with_a(1.0)).to_u8();
    Color32::from_rgb(r, g, b)
}

/// Inks (percentages) as the document in front shows them: as its CMYK profile prints them.
fn inks32(v: [f32; 4]) -> Color32 {
    let [r, g, b, _] = crate::colormgmt::screen_inks(v.map(|x| x / 100.0)).to_u8();
    Color32::from_rgb(r, g, b)
}

/// One channel: its name and exact value on a line, and below it a thin track painted with the
/// colours it gives (a white knob on it). True when it changed.
#[allow(clippy::too_many_arguments)]
fn channel(ui: &mut egui::Ui, pal: &Pal, label: &str, v: &mut f32, min: f32, max: f32, suffix: &str, decimals: usize, paint: impl Fn(f32) -> Color32) -> bool {
    let width = ui.available_width();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.label(RichText::new(label).size(12.0).color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut x = *v as f64;
            let r = crate::theme::num_field!(ui, &mut x, min as f64..=max as f64, ui.add(crate::units::Num::new(&mut x).range(min as f64..=max as f64).speed((max - min) as f64 / 200.0).max_decimals(decimals).suffix(suffix)));
            if r.changed() {
                *v = x as f32;
                changed = true;
            }
        });
    });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 12.0, 6.0));
    let p = ui.painter();
    let n = 48;
    let span = (max - min).max(1e-6);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let x0 = track.left() + track.width() * t0;
        let x1 = track.left() + track.width() * (i + 1) as f32 / n as f32;
        p.rect_filled(Rect::from_min_max(egui::pos2(x0, track.top()), egui::pos2(x1 + 0.5, track.bottom())), 0.0, paint(min + (t0 + 0.5 / n as f32) * span));
    }
    p.rect_stroke(track, CornerRadius::same(3), Stroke::new(1.0, if pal.dark { Color32::from_white_alpha(30) } else { Color32::from_black_alpha(30) }), egui::StrokeKind::Outside);
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let q = 10f32.powi(decimals as i32);
        let nv = ((min + t * span) * q).round() / q;
        if nv != *v {
            *v = nv;
            changed = true;
        }
    }
    let kx = track.left() + track.width() * ((*v - min) / span).clamp(0.0, 1.0);
    let knob = egui::pos2(kx, track.center().y);
    p.circle_filled(knob + Vec2::new(0.0, 1.0), 7.0, Color32::from_black_alpha(50));
    p.circle_filled(knob, 7.0, Color32::WHITE);
    p.circle_stroke(knob, 7.0, Stroke::new(1.0, Color32::from_black_alpha(40)));
    changed
}

/// The model's sliders for `c` (and its opacity); the new colour when one moved. In an HDR
/// document an Intensity slider makes colours brighter than white (in stops).
pub fn sliders(ui: &mut egui::Ui, pal: &Pal, c: Rgba, model: ColorModel) -> Option<Rgba> {
    let ctx = ui.ctx().clone();
    let a = c.a;
    let hdr = crate::colormgmt::active().hdr;
    // An HDR colour is a colour within white times 2^intensity.
    let peak = c.r.max(c.g).max(c.b);
    let (base, intensity) = if hdr && peak > 1.0 { (Rgba { r: c.r / peak, g: c.g / peak, b: c.b / peak, a }, peak.log2()) } else { (c, 0.0) };
    let mut out: Option<Rgba> = None;
    match model {
        ColorModel::Rgb => {
            let [r0, g0, b0, _] = base.to_u8().map(|v| v as f32);
            let (mut r, mut g, mut b) = (r0, g0, b0);
            let mk = |r: f32, g: f32, b: f32| Rgba::from_u8([r.round() as u8, g.round() as u8, b.round() as u8, 255]);
            let mut ch = channel(ui, pal, "Rojo", &mut r, 0.0, 255.0, "", 0, |t| c32(mk(t, g0, b0)));
            ch |= channel(ui, pal, "Verde", &mut g, 0.0, 255.0, "", 0, |t| c32(mk(r0, t, b0)));
            ch |= channel(ui, pal, "Azul", &mut b, 0.0, 255.0, "", 0, |t| c32(mk(r0, g0, t)));
            if ch {
                let n = mk(r, g, b).with_a(a);
                out = Some(remember(&ctx, n, ColorModel::Rgb, None, None, None));
            }
        }
        ColorModel::Cmyk => {
            let k0 = cmyk_of(&ctx, base).map(|v| v * 100.0);
            let mut v = k0;
            let mk = |v: [f32; 4]| crate::colormgmt::cmyk_to_rgb(v.map(|x| x / 100.0));
            let names = ["Cian", "Magenta", "Amarillo", "Negro"];
            let mut ch = false;
            for i in 0..4 {
                let start = k0;
                ch |= channel(ui, pal, names[i], &mut v[i], 0.0, 100.0, " %", 1, |t| {
                    let mut w = start;
                    w[i] = t;
                    inks32(w)
                });
            }
            if ch {
                // Exactly the percentages typed (to a tenth, as the fields show them).
                let v = v.map(|x| ((x * 10.0).round() / 10.0).clamp(0.0, 100.0));
                let n = mk(v).with_a(a);
                out = Some(remember(&ctx, n, ColorModel::Cmyk, Some(v.map(|x| x / 100.0)), None, None));
            }
        }
        ColorModel::Hsb => {
            let [h0, s0, b0] = hsb_of(&ctx, base);
            let (mut h, mut s, mut b) = (h0, s0 * 100.0, b0 * 100.0);
            let mut ch = channel(ui, pal, "Tono", &mut h, 0.0, 360.0, "°", 1, |t| c32(Rgba::from_hsv(t, s0.max(0.6), b0.max(0.6))));
            ch |= channel(ui, pal, "Saturación", &mut s, 0.0, 100.0, " %", 1, |t| c32(Rgba::from_hsv(h0, t / 100.0, b0)));
            ch |= channel(ui, pal, "Brillo", &mut b, 0.0, 100.0, " %", 1, |t| c32(Rgba::from_hsv(h0, s0, t / 100.0)));
            if ch {
                let n = Rgba::from_hsv(h, s / 100.0, b / 100.0).with_a(a);
                out = Some(remember(&ctx, n, ColorModel::Hsb, None, Some([h, s / 100.0, b / 100.0]), None));
            }
        }
        ColorModel::Lab => {
            let l0 = lab_of(&ctx, base);
            let mut v = l0;
            let mk = crate::colormgmt::lab_to_rgb;
            let mut ch = channel(ui, pal, "Luminosidad L*", &mut v[0], 0.0, 100.0, "", 1, |t| c32(mk([t, l0[1], l0[2]])));
            ch |= channel(ui, pal, "Verde–rojo a*", &mut v[1], -128.0, 127.0, "", 1, |t| c32(mk([l0[0], t, l0[2]])));
            ch |= channel(ui, pal, "Azul–amarillo b*", &mut v[2], -128.0, 127.0, "", 1, |t| c32(mk([l0[0], l0[1], t])));
            if ch {
                let n = mk(v).with_a(a);
                out = Some(remember(&ctx, n, ColorModel::Lab, None, None, Some(v)));
            }
        }
        ColorModel::Gray => {
            // The amount of black, as print apps give grey.
            let g0 = (1.0 - (0.299 * base.r + 0.587 * base.g + 0.114 * base.b)) * 100.0;
            let mut k = (g0 * 10.0).round() / 10.0;
            // In a CMYK document grey is black ink alone.
            let print = crate::colormgmt::active().print;
            if channel(ui, pal, "Negro", &mut k, 0.0, 100.0, " %", 1, |t| {
                let l = 1.0 - t / 100.0;
                if print {
                    inks32([0.0, 0.0, 0.0, t])
                } else {
                    c32(Rgba { r: l, g: l, b: l, a: 1.0 })
                }
            }) {
                let l = 1.0 - k / 100.0;
                let n = Rgba { r: l, g: l, b: l, a };
                out = Some(remember(&ctx, n, ColorModel::Gray, Some([0.0, 0.0, 0.0, k / 100.0]), None, None));
            }
        }
    }
    // HDR: how far above white the colour is, in stops.
    let mut colour = out.unwrap_or(base);
    if hdr {
        let mut stops = intensity;
        let before = colour;
        let moved = channel(ui, pal, "Intensidad HDR", &mut stops, 0.0, 8.0, " EV", 2, |t| {
            let k = 1.0 + t / 8.0;
            c32(Rgba { r: (before.r * k).min(1.0), g: (before.g * k).min(1.0), b: (before.b * k).min(1.0), a: 1.0 })
        });
        let k = 2f32.powf(stops);
        colour = Rgba { r: colour.r * k, g: colour.g * k, b: colour.b * k, a: colour.a };
        if moved {
            out = Some(colour);
        } else if out.is_some() {
            out = Some(colour);
        }
    } else {
        colour = out.unwrap_or(c);
    }
    let mut op = colour.a * 100.0;
    let shown = crate::colormgmt::screen(colour.with_a(1.0));
    if channel(ui, pal, "Opacidad", &mut op, 0.0, 100.0, " %", 0, |t| {
        let w = 1.0 - t / 100.0;
        let mix = |v: f32| (v.clamp(0.0, 1.0) * (1.0 - w) * 255.0 + w * 200.0) as u8;
        Color32::from_rgb(mix(shown.r), mix(shown.g), mix(shown.b))
    }) {
        let n = colour.with_a(op / 100.0);
        // The opacity changes nothing else: the colour keeps its definition (its RGB is its key).
        if let Some(m) = ctx.data(|d| d.get_temp::<ColorMemo>(memo_id())).filter(|m| m.rgba.with_a(1.0) == colour.with_a(1.0)) {
            ctx.data_mut(|d| d.insert_temp(memo_id(), ColorMemo { rgba: n, ..m }));
        }
        out = Some(n);
    }
    out
}

/// The colour model's sliders and the colour in every system (the model chosen elsewhere).
pub fn editor_body(ui: &mut egui::Ui, pal: &Pal, c: Rgba, model: ColorModel) -> Option<Rgba> {
    let out = sliders(ui, pal, c, model);
    let now = out.unwrap_or(c);
    let ctx = ui.ctx().clone();
    let [cc, m, y, k] = cmyk_of(&ctx, now).map(|v| v * 100.0);
    let [h, s, b] = hsb_of(&ctx, now);
    let [l, la, lb] = lab_of(&ctx, now);
    let [r, g, bb, _] = now.to_u8();
    // Only the decimals each value has (C0, not C0.0: 2026-12-27).
    let n = |v: f64| crate::units::shown_number(v, 0, 1);
    let line = format!("#{} · R{r} G{g} B{bb} · C{} M{} Y{} K{} · H{h:.0}° S{:.0} B{:.0} · L{} a{} b{}", now.to_hex(), n(cc as f64), n(m as f64), n(y as f64), n(k as f64), s * 100.0, b * 100.0, n(l as f64), n(la as f64), n(lb as f64));
    ui.add(egui::Label::new(RichText::new(line).size(11.0).color(pal.muted)).wrap());
    out
}

/// The colour profile of a colour mode, chosen among YA! Design's own and the ones installed on
/// the computer that suit the mode (a document's colour setup, when it's created and later).
/// True when it changed.
pub fn profile_combo(ui: &mut egui::Ui, pal: &Pal, id: &str, mode: crate::model::ColorMode, profile: &mut Option<String>, width: f32) -> bool {
    let list = crate::icc::choices(mode);
    if list.is_empty() {
        ui.label(RichText::new("Ningún perfil CMYK instalado").size(12.0).color(pal.muted)).tip("Instala perfiles ICC CMYK (FOGRA, SWOP, GRACoL…) en la carpeta de perfiles de color del sistema.");
        return false;
    }
    let shown = profile.clone().unwrap_or_else(|| "Sin perfil".into());
    // The name without its bracketed details (the standard's number), cut to the field.
    let base = match shown.find(" (") {
        Some(i) if i > 3 => shown[..i].to_string(),
        _ => shown.clone(),
    };
    let room = ((width - 28.0) / 6.6).max(8.0) as usize;
    let short: String = if base.chars().count() > room { format!("{}…", base.chars().take(room - 1).collect::<String>()) } else { base };
    let mut changed = false;
    crate::theme::combo(id)
        .width(width)
        .height(320.0)
        .selected_text(short)
        .show_ui(ui, |ui| {
            ui.set_min_width(width.max(280.0));
            // YA! Design's own profiles, then the computer's.
            let mut own = true;
            for name in &list {
                let builtin = crate::icc::is_builtin(name);
                if own && !builtin {
                    own = false;
                    ui.separator();
                    ui.label(RichText::new("Instalados en este ordenador").size(11.0).color(pal.muted));
                }
                let on = profile.as_deref() == Some(name.as_str());
                let where_ = if builtin { "Incluido en YA! Design".to_string() } else { crate::icc::find(name).map(|p| p.path.display().to_string()).unwrap_or_default() };
                if ui.selectable_label(on, name).tip(where_).clicked() && !on {
                    *profile = Some(name.clone());
                    changed = true;
                }
            }
        })
        .response
        .tip(format!("Perfil de color: {shown}"));
    changed
}

/// The colour field the Color palette edits: the last one clicked, while it stays on screen.
#[derive(Clone, Debug)]
pub struct Bound {
    pub id: egui::Id,
    /// Its colour as it was drawn last.
    pub current: Rgba,
    /// A colour the palette chose for it (the field takes it the next time it's drawn).
    pub set: Option<Rgba>,
    /// The field may have no colour (see-through).
    pub none_ok: bool,
    /// The pass it was last drawn in: a field no longer on screen lets the palette go.
    pub pass: u64,
    /// What the field colours: a Trazado (a stroke, a line, an outline, a border) rather than a
    /// Relleno or a Fondo. The palette shows the matching chip in front, with the field's colour.
    pub stroke: bool,
}

thread_local! {
    /// While the fields of a Trazado are drawn (`stroke_fields`).
    static STROKE_FIELDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The side of a colour well: a swatch's of the Color palette's Muestras (asked for on 2026-12-27:
/// every colour field that size).
pub const SWATCH: f32 = 22.0;

/// Runs `add` with the colour fields it draws being a Trazado's (`on`): the Color palette, edit-
/// ing one of them, shows its Trazado chip in front with that colour; any other field is a
/// Relleno's or a Fondo's.
pub fn stroke_fields<R>(on: bool, add: impl FnOnce() -> R) -> R {
    let before = STROKE_FIELDS.with(|s| s.replace(on));
    let out = add();
    STROKE_FIELDS.with(|s| s.set(before));
    out
}

/// Whether the fields drawn now are a Trazado's (inside `stroke_fields(true, …)`).
pub fn in_stroke_fields() -> bool {
    STROKE_FIELDS.with(|s| s.get())
}

fn bound_id() -> egui::Id {
    egui::Id::unique("color-field-bound")
}

/// The colour field the Color palette is editing, if it's still on screen.
pub fn bound(ctx: &egui::Context) -> Option<Bound> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Bound>(bound_id())).filter(|b| now.saturating_sub(b.pass) <= 2)
}

/// The Color palette chose `c` for the field being edited.
pub fn bound_set(ctx: &egui::Context, c: Rgba) {
    ctx.data_mut(|d| {
        if let Some(mut b) = d.get_temp::<Bound>(bound_id()) {
            b.set = Some(c);
            b.current = c;
            d.insert_temp(bound_id(), b);
        }
    });
}

/// The Color palette lets the field go (it edits the selection's fill or stroke again).
pub fn unbind(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Bound>(bound_id()));
}

/// Gives the Color palette a colour that isn't a field (a mesh node chosen on the Lienzo), named
/// by `id`, and asks for the palette to open.
pub fn bind_value(ctx: &egui::Context, id: egui::Id, c: Rgba, none_ok: bool) {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        d.insert_temp(bound_id(), Bound { id, current: c, set: None, none_ok, pass: now, stroke: false });
        d.insert_temp(egui::Id::unique("color-field-open"), true);
    });
}

/// A colour field chosen as a click would (the captures' scenes, src/colortest.rs), `stroke` for
/// a Trazado's; called every frame it should stay chosen.
pub fn bind_as_field(ctx: &egui::Context, c: Rgba, stroke: bool) {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let id = egui::Id::unique("color-field-scene");
        let b = d.get_temp::<Bound>(bound_id()).filter(|b| b.id == id).map(|b| Bound { pass: now, ..b }).unwrap_or(Bound { id, current: c, set: None, none_ok: false, pass: now, stroke });
        d.insert_temp(bound_id(), b);
    });
}

/// For a colour given with `bind_value`, called every pass while it's on screen: keeps it
/// bound and returns the colour the palette chose for it, if any.
pub fn take_bound_value(ctx: &egui::Context, id: egui::Id, current: Rgba) -> Option<Rgba> {
    let mut b = bound(ctx).filter(|b| b.id == id)?;
    let out = b.set.take();
    b.current = out.unwrap_or(current);
    b.pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(bound_id(), b));
    out
}

/// Whether a colour field was clicked since the last call (the app opens the Color palette).
pub fn take_open_request(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("color-field-open"))).unwrap_or(false)
}

/// A colour field: a click chooses it (ringed) and opens the Color palette, which edits it there;
/// no pop-up mixer of its own.
fn field(ui: &mut egui::Ui, c: &mut Rgba, none_ok: bool) -> bool {
    let pal = Pal::new(ui.visuals().dark_mode);
    // The size of a swatch of the Color palette's Muestras, everywhere (asked for on 2026-12-27).
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::click());
    let ctx = ui.ctx().clone();
    let now = ctx.cumulative_pass_nr();
    let mut changed = false;
    let mine = bound(&ctx).filter(|b| b.id == resp.id);
    if let Some(mut b) = mine.clone() {
        if let Some(n) = b.set.take() {
            *c = if !none_ok && n.a <= 0.0 { Rgba { a: 1.0, ..n } } else { n };
            changed = true;
        }
        b.current = *c;
        b.pass = now;
        ctx.data_mut(|d| d.insert_temp(bound_id(), b));
    }
    let none = none_ok && c.a <= 0.0;
    crate::theme::paint_chip(ui.painter(), r, &if none { crate::model::Paint::None } else { crate::model::Paint::Solid(*c) }, 4.0);
    if mine.is_some() {
        ui.painter().rect_stroke(r.expand(2.0), 5.0, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Outside);
    }
    let resp = resp.tip(if mine.is_some() { "Este color se edita en la paleta Color" } else { "Clic: editar este color en la paleta Color" });
    if resp.clicked() {
        let stroke = STROKE_FIELDS.with(|s| s.get());
        ctx.data_mut(|d| {
            d.insert_temp(bound_id(), Bound { id: resp.id, current: *c, set: None, none_ok, pass: now, stroke });
            d.insert_temp(egui::Id::unique("color-field-open"), true);
        });
    }
    changed
}

/// A colour field (what every colour field of the app uses): chosen with a click, edited in the
/// Color palette.
pub fn edit(ui: &mut egui::Ui, c: &mut Rgba) -> bool {
    field(ui, c, false)
}

/// A colour field whose colour can also be none (no ink: see-through), the colour well for a
/// gradient's colours and the two colours of pattern, texture, dot and procedural
/// fills. None is a colour with no opacity; the Color palette offers «Ningún color» for it.
pub fn edit_or_none(ui: &mut egui::Ui, c: &mut Rgba) -> bool {
    field(ui, c, true)
}
