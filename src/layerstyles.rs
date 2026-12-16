//! Layer styles as filters (Filtro ▸ Estilos de capa, Pixel): drop and inner shadows, outer and
//! inner glows, bevel and emboss, satin, colour, gradient and pattern overlays, and stroke. Each
//! works on the picture's opaque shape (its alpha): what reaches outside it (shadows, glows, an
//! outer bevel, a stroke outside) is drawn on the transparent pixels around it, without making
//! the picture bigger; what is inside keeps the picture's transparency as it is. A fully opaque
//! picture's own edges are its shape's edges.

use crate::filters::Filter;
use crate::filters_fx::{blur, blur_padded, distances, fbm, inside, mix, over, pack_pm, par_rows, premuls, sample1, signed, Px};
use crate::filters_more::{blend_row, choice, color_row, pct, sl};
use crate::model::{Blend, Rgba};
use eframe::egui;
use tiny_skia::Pixmap;

/// «Bisel y relieve»: where the relief is.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BevelStyle {
    Outer,
    Inner,
    Emboss,
    Pillow,
    Stroke,
}

/// «Bisel y relieve»: how its slope is cut.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BevelTech {
    Smooth,
    ChiselHard,
    ChiselSoft,
}

/// The profile of a bevel's slope.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Contour {
    Linear,
    Rounded,
    SCurve,
    Cone,
    Ring,
}

/// A glow's edge: soft (blurred) or precise (following the shape).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum GlowTech {
    Soft,
    Precise,
}

/// «Superposición de degradado»: the gradient's shape.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum GradStyle {
    Linear,
    Radial,
    Angle,
    Reflected,
    Diamond,
}

/// «Superposición de motivo»: the patterns made here.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Motif {
    Checks,
    Stripes,
    Dots,
    Bricks,
    Hexagons,
    Zigzag,
    Weave,
    Noise,
}

/// «Trazo»: where it goes from the shape's edge.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum StrokePos {
    Outside,
    Inside,
    Center,
}

/// The shadow's offset for a light from `angle`° (the shadow falls the other way).
fn offset(angle: f32, distance: f32) -> (f32, f32) {
    let a = angle.to_radians();
    (-a.cos() * distance, a.sin() * distance)
}

/// The shape grown by `spread` % of `size` (solid) and softened over the rest: the coverage of
/// shadows and glows. `inv`: the outside of the shape instead (inner effects), beyond the
/// picture's edge counting as outside.
fn grow_soften(alpha: &[f32], w: usize, h: usize, size: f32, spread: f32, inv: bool) -> Vec<f32> {
    let mut m: Vec<f32> = if inv { alpha.iter().map(|a| 1.0 - a).collect() } else { alpha.to_vec() };
    let grow = size.max(0.0) * spread.clamp(0.0, 100.0) / 100.0;
    let soft = (size - grow).max(0.0);
    if grow >= 0.5 {
        let (d_in, _) = distances(&m, w, h, inv);
        for (v, d) in m.iter_mut().zip(&d_in) {
            *v = v.max((grow + 1.0 - d).clamp(0.0, 1.0));
        }
    }
    if soft >= 0.5 {
        m = blur_padded(&m, w, h, soft / 2.0, if inv { 1.0 } else { 0.0 });
    }
    m
}

/// A glow's strength: from the shape's edge outwards (or, `inner`, inwards).
fn glow_cover(alpha: &[f32], w: usize, h: usize, size: f32, spread: f32, tech: GlowTech, inner: bool) -> Vec<f32> {
    match tech {
        GlowTech::Soft => grow_soften(alpha, w, h, size, spread, inner).iter().map(|v| (v * 2.0).min(1.0)).collect(),
        GlowTech::Precise => {
            let (d_in, d_out) = distances(alpha, w, h, false);
            let grow = size.max(0.0) * spread.clamp(0.0, 100.0) / 100.0;
            let soft = (size - grow).max(0.5);
            let d = if inner { d_out } else { d_in };
            d.iter().map(|d| (1.0 - (d - 0.5 - grow).max(0.0) / soft).clamp(0.0, 1.0)).collect()
        }
    }
}

/// A glow's colour and opacity at strength `m`: one colour, or from `c2` (far) to `c1` (near).
fn glow_color(c1: Rgba, c2: Rgba, gradient: bool, m: f32) -> ([f32; 3], f32) {
    let c = if gradient { c2.lerp(c1, m) } else { c1 };
    ([c.r, c.g, c.b], m * c.a)
}

/// An effect beneath the picture: colour `cs` at opacity `a`, seen where the picture lets it
/// through.
fn under(b: Px, cs: [f32; 3], a: f32, mode: Blend) -> Px {
    if a <= 0.0 {
        return b;
    }
    mix(over(b, cs, a, mode), b, b[3])
}

fn contour(c: Contour, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match c {
        Contour::Linear => t,
        Contour::Rounded => 1.0 - (1.0 - t) * (1.0 - t),
        Contour::SCurve => t * t * (3.0 - 2.0 * t),
        Contour::Cone => 1.0 - (2.0 * t - 1.0).abs(),
        Contour::Ring => 0.5 - 0.5 * (std::f32::consts::TAU * t).cos(),
    }
}

/// A pattern's value (0: first colour, 1: second) at (`x`, `y`), its cells `s` pixels.
fn motif(m: Motif, x: f32, y: f32, s: f32) -> f32 {
    let (u, v) = (x / s, y / s);
    let step = |on: bool| if on { 1.0 } else { 0.0 };
    match m {
        Motif::Checks => ((u.floor() + v.floor()) as i64).rem_euclid(2) as f32,
        Motif::Stripes => step((u + v).rem_euclid(1.0) >= 0.5),
        Motif::Dots => {
            let (fu, fv) = (u.rem_euclid(1.0) - 0.5, v.rem_euclid(1.0) - 0.5);
            step(fu * fu + fv * fv >= 0.09)
        }
        Motif::Bricks => {
            let shift = if (v.floor() as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let (fu, fv) = ((u / 2.0 + shift).rem_euclid(1.0), v.rem_euclid(1.0));
            step(fu >= 0.05 && fv >= 0.12)
        }
        Motif::Hexagons => {
            // Pointy hexagons: the nearest centre (axial coordinates rounded), then how far
            // towards its edge.
            let q = (3f32.sqrt() / 3.0 * u - v / 3.0) * 1.2;
            let r = (2.0 / 3.0 * v) * 1.2;
            let (cx, cz) = (q, r);
            let cy = -cx - cz;
            let (mut rx, ry, mut rz) = (cx.round(), cy.round(), cz.round());
            let (dx, dy, dz) = ((rx - cx).abs(), (ry - cy).abs(), (rz - cz).abs());
            if dx > dy && dx > dz {
                rx = -ry - rz;
            } else if dy <= dz {
                rz = -rx - ry;
            }
            let (hx, hy) = (3f32.sqrt() * (rx + rz / 2.0) / 1.2, 1.5 * rz / 1.2);
            let (px, py) = ((u - hx).abs() * 1.2, (v - hy).abs() * 1.2);
            let n = py.max(px * 3f32.sqrt() / 2.0 + py / 2.0);
            step(n < 0.86)
        }
        Motif::Zigzag => step((v + (u.rem_euclid(1.0) - 0.5).abs()).rem_euclid(1.0) >= 0.5),
        Motif::Weave => {
            let across = (u.floor() as i64 + v.floor() as i64).rem_euclid(2) == 0;
            let band = if across { v.rem_euclid(1.0) } else { u.rem_euclid(1.0) };
            if (band * 3.0).rem_euclid(1.0) < 0.18 {
                0.0
            } else if across {
                0.75
            } else {
                1.0
            }
        }
        Motif::Noise => fbm(u / 2.0, v / 2.0, 3, 77, false),
    }
}

fn write(pm: &mut Pixmap, src: &[Px], f: impl Fn(usize, usize, usize, Px) -> Px + Sync) {
    let w = pm.width() as usize;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            *p = pack_pm(f(x, y, i, src[i]));
        }
    });
}

/// Applies a layer style to `pm` (`orig`: the picture before it).
pub fn apply(pm: &mut Pixmap, orig: &Pixmap, f: Filter) {
    let (w, h) = (orig.width() as usize, orig.height() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let src = premuls(orig);
    let alpha: Vec<f32> = src.iter().map(|c| c[3]).collect();
    let rgb = |c: Rgba| [c.r, c.g, c.b];
    match f {
        Filter::DropShadow { color, blend, opacity, angle, distance, spread, size } => {
            let m = grow_soften(&alpha, w, h, size, spread, false);
            let (dx, dy) = offset(angle, distance);
            let k = opacity / 100.0 * color.a;
            write(pm, &src, |x, y, _, b| under(b, rgb(color), sample1(&m, w, h, x as f32 - dx, y as f32 - dy, Some(0.0)) * k, blend));
        }
        Filter::InnerShadow { color, blend, opacity, angle, distance, choke, size } => {
            let m = grow_soften(&alpha, w, h, size, choke, true);
            let (dx, dy) = offset(angle, distance);
            let k = opacity / 100.0 * color.a;
            write(pm, &src, |x, y, _, b| inside(b, rgb(color), sample1(&m, w, h, x as f32 - dx, y as f32 - dy, Some(1.0)) * k, blend));
        }
        Filter::OuterGlow { color, color2, gradient, blend, opacity, spread, size, tech } => {
            let cov = glow_cover(&alpha, w, h, size, spread, tech, false);
            let k = opacity / 100.0;
            write(pm, &src, |_, _, i, b| {
                let (c, a) = glow_color(color, color2, gradient, cov[i]);
                under(b, c, a * k, blend)
            });
        }
        Filter::InnerGlow { color, color2, gradient, blend, opacity, choke, size, tech, center } => {
            let edge = glow_cover(&alpha, w, h, size, choke, tech, true);
            let k = opacity / 100.0;
            write(pm, &src, |_, _, i, b| {
                let m = if center { 1.0 - edge[i] } else { edge[i] };
                let (c, a) = glow_color(color, color2, gradient, m);
                inside(b, c, a * k, blend)
            });
        }
        Filter::BevelEmboss { style, tech, depth, down, size, soften, angle, altitude, contour: shape, hi_color, hi_blend, hi_opacity, sh_color, sh_blend, sh_opacity } => {
            let (d_in, d_out) = distances(&alpha, w, h, false);
            let sd = signed(&alpha, &d_in, &d_out);
            let sz = size.max(1.0);
            let mut hgt: Vec<f32> = sd
                .iter()
                .map(|&s| {
                    let t = match style {
                        BevelStyle::Inner => s / sz,
                        BevelStyle::Outer => 1.0 + s / sz,
                        BevelStyle::Emboss => 0.5 + s / sz,
                        BevelStyle::Pillow => s.abs() / (sz * 0.5),
                        BevelStyle::Stroke => 1.0 - s.abs() / (sz * 0.5),
                    };
                    let v = contour(shape, t);
                    let v = if tech == BevelTech::Smooth { v * v * (3.0 - 2.0 * v) } else { v };
                    v * sz * depth / 100.0 * if down { -1.0 } else { 1.0 }
                })
                .collect();
            match tech {
                BevelTech::Smooth => blur(&mut hgt, w, h, sz / 4.0),
                BevelTech::ChiselSoft => blur(&mut hgt, w, h, 1.0),
                BevelTech::ChiselHard => {}
            }
            if soften >= 0.25 {
                blur(&mut hgt, w, h, soften / 2.0);
            }
            let (a, e) = (angle.to_radians(), altitude.clamp(0.0, 90.0).to_radians());
            let l = [e.cos() * a.cos(), -e.cos() * a.sin(), e.sin()];
            let flat = l[2];
            let clip = style == BevelStyle::Inner;
            let (hk, sk) = (hi_opacity / 100.0 * hi_color.a, sh_opacity / 100.0 * sh_color.a);
            let (wi, hi) = (w as i64, h as i64);
            let at = |x: i64, y: i64| hgt[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
            write(pm, &src, |x, y, _, b| {
                let (x, y) = (x as i64, y as i64);
                let gx = (at(x + 1, y) - at(x - 1, y)) / 2.0;
                let gy = (at(x, y + 1) - at(x, y - 1)) / 2.0;
                let len = (gx * gx + gy * gy + 1.0).sqrt();
                let shade = (-gx * l[0] - gy * l[1] + l[2]) / len;
                let lit = ((shade - flat) / (1.0 - flat).max(0.05)).clamp(0.0, 1.0);
                let dark = ((flat - shade) / flat.max(0.05)).clamp(0.0, 1.0);
                let mut o = b;
                if lit > 0.002 {
                    o = if clip { inside(o, rgb(hi_color), lit * hk, hi_blend) } else { over(o, rgb(hi_color), lit * hk, hi_blend) };
                }
                if dark > 0.002 {
                    o = if clip { inside(o, rgb(sh_color), dark * sk, sh_blend) } else { over(o, rgb(sh_color), dark * sk, sh_blend) };
                }
                o
            });
        }
        Filter::Satin { color, blend, opacity, angle, distance, size, invert } => {
            let bl = blur_padded(&alpha, w, h, size.max(0.0) / 2.0, 0.0);
            let (dx, dy) = offset(angle, distance);
            let k = opacity / 100.0 * color.a;
            write(pm, &src, |x, y, _, b| {
                let (fx, fy) = (x as f32, y as f32);
                let d = (sample1(&bl, w, h, fx - dx, fy - dy, Some(0.0)) - sample1(&bl, w, h, fx + dx, fy + dy, Some(0.0))).abs();
                let m = if invert { 1.0 - d } else { d };
                inside(b, rgb(color), m * k, blend)
            });
        }
        Filter::ColorOverlay { color, blend, opacity } => {
            let k = opacity / 100.0 * color.a;
            write(pm, &src, |_, _, _, b| inside(b, rgb(color), k, blend));
        }
        Filter::GradientOverlay { color, color2, style, angle, scale, invert, blend, opacity } => {
            // Over the box of what is opaque (the whole picture when nothing is).
            let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
            for y in 0..h {
                for x in 0..w {
                    if alpha[y * w + x] > 0.02 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x + 1);
                        y1 = y1.max(y + 1);
                    }
                }
            }
            if x1 <= x0 || y1 <= y0 {
                (x0, y0, x1, y1) = (0, 0, w, h);
            }
            let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
            let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
            let a = angle.to_radians();
            let (ux, uy) = (a.cos(), -a.sin());
            let sc = (scale / 100.0).max(0.05);
            let half = (((bw * ux).abs() + (bh * uy).abs()) / 2.0 * sc).max(0.5);
            let rad = ((bw * bw + bh * bh).sqrt() / 2.0 * sc).max(0.5);
            let k = opacity / 100.0;
            write(pm, &src, |x, y, _, b| {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let along = dx * ux + dy * uy;
                let t = match style {
                    GradStyle::Linear => 0.5 + along / (2.0 * half),
                    GradStyle::Radial => (dx * dx + dy * dy).sqrt() / rad,
                    GradStyle::Angle => (((-dy).atan2(dx) - a) / std::f32::consts::TAU).rem_euclid(1.0),
                    GradStyle::Reflected => along.abs() / half,
                    GradStyle::Diamond => ((dx * ux + dy * uy).abs() + (-dx * uy + dy * ux).abs()) / rad,
                }
                .clamp(0.0, 1.0);
                let t = if invert { 1.0 - t } else { t };
                let c = color.lerp(color2, t);
                inside(b, rgb(c), c.a * k, blend)
            });
        }
        Filter::PatternOverlay { motif: m, scale, color, color2, blend, opacity } => {
            let s = (16.0 * scale / 100.0).max(2.0);
            let k = opacity / 100.0;
            write(pm, &src, |x, y, _, b| {
                if b[3] <= 0.0 {
                    return b;
                }
                // Four samples a pixel (clean edges).
                let (fx, fy) = (x as f32, y as f32);
                let v = if m == Motif::Noise { motif(m, fx, fy, s) } else { [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().map(|(ox, oy)| motif(m, fx + ox, fy + oy, s)).sum::<f32>() / 4.0 };
                let c = color.lerp(color2, v);
                inside(b, rgb(c), c.a * k, blend)
            });
        }
        Filter::Stroke { size, position, color, blend, opacity } => {
            let (d_in, d_out) = distances(&alpha, w, h, false);
            let sd = signed(&alpha, &d_in, &d_out);
            let sz = size.max(0.0);
            let (s0, s1) = match position {
                StrokePos::Outside => (-sz, 0.0),
                StrokePos::Inside => (0.0, sz),
                StrokePos::Center => (-sz / 2.0, sz / 2.0),
            };
            let k = opacity / 100.0 * color.a;
            write(pm, &src, |_, _, i, b| {
                let s = sd[i];
                let cov = ((s + 0.5).min(s1) - (s - 0.5).max(s0)).clamp(0.0, 1.0);
                over(b, rgb(color), cov * k, blend)
            });
        }
        _ => {}
    }
}

/// A glow's settings (outer, or inner with where it starts).
#[allow(clippy::too_many_arguments)]
fn glow_editor(ui: &mut egui::Ui, color: &mut Rgba, color2: &mut Rgba, gradient: &mut bool, blend: &mut Blend, opacity: &mut f32, spread: &mut f32, size: &mut f32, tech: &mut GlowTech, center: Option<&mut bool>) -> bool {
    let mut c = blend_row(ui, "Modo de fusión", blend);
    c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
    c |= choice(ui, "Relleno", gradient, &[(false, "Color"), (true, "Degradado")]);
    c |= color_row(ui, if *gradient { "Color del borde" } else { "Color" }, color);
    if *gradient {
        c |= color_row(ui, "Color del extremo", color2);
    }
    c |= choice(ui, "Técnica", tech, &[(GlowTech::Soft, "Suave"), (GlowTech::Precise, "Precisa")]);
    let inner = center.is_some();
    c |= pct(ui, if inner { "Estrangulamiento" } else { "Extensión" }, spread, 0.0..=100.0);
    c |= sl(ui, "Tamaño", size, 0.0..=250.0, " px");
    if let Some(center) = center {
        c |= choice(ui, "Origen", center, &[(true, "Centro"), (false, "Borde")]);
    }
    c
}

/// The settings of a layer style in the filter window; true when one changed.
pub fn editor(ui: &mut egui::Ui, f: &mut Filter) -> bool {
    let mut c = false;
    let pal = crate::theme::Pal::new(ui.visuals().dark_mode);
    let outer = matches!(f, Filter::DropShadow { .. });
    match f {
        Filter::DropShadow { color, blend, opacity, angle, distance, spread, size } | Filter::InnerShadow { color, blend, opacity, angle, distance, choke: spread, size } => {
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= color_row(ui, "Color", color);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
            c |= sl(ui, "Ángulo", angle, -180.0..=180.0, "°");
            c |= sl(ui, "Distancia", distance, 0.0..=300.0, " px");
            c |= pct(ui, if outer { "Extensión" } else { "Estrangulamiento" }, spread, 0.0..=100.0);
            c |= sl(ui, "Tamaño", size, 0.0..=250.0, " px");
        }
        Filter::OuterGlow { color, color2, gradient, blend, opacity, spread, size, tech } => c |= glow_editor(ui, color, color2, gradient, blend, opacity, spread, size, tech, None),
        Filter::InnerGlow { color, color2, gradient, blend, opacity, choke, size, tech, center } => c |= glow_editor(ui, color, color2, gradient, blend, opacity, choke, size, tech, Some(center)),
        Filter::BevelEmboss { style, tech, depth, down, size, soften, angle, altitude, contour, hi_color, hi_blend, hi_opacity, sh_color, sh_blend, sh_opacity } => {
            ui.columns(2, |cols| {
                if let [l, r] = cols {
                    crate::theme::section_title(l, &pal, "Estructura");
                    c |= choice(l, "Estilo", style, &[(BevelStyle::Outer, "Bisel exterior"), (BevelStyle::Inner, "Bisel interior"), (BevelStyle::Emboss, "Relieve"), (BevelStyle::Pillow, "Relieve en almohadilla"), (BevelStyle::Stroke, "Relieve de trazo")]);
                    c |= choice(l, "Técnica", tech, &[(BevelTech::Smooth, "Suave"), (BevelTech::ChiselHard, "Cincel duro"), (BevelTech::ChiselSoft, "Cincel suave")]);
                    c |= pct(l, "Profundidad", depth, 1.0..=1000.0);
                    c |= choice(l, "Dirección", down, &[(false, "Arriba"), (true, "Abajo")]);
                    c |= sl(l, "Tamaño", size, 1.0..=250.0, " px");
                    c |= sl(l, "Suavizar", soften, 0.0..=16.0, " px");
                    c |= choice(l, "Contorno", contour, &[(Contour::Linear, "Lineal"), (Contour::Rounded, "Redondeado"), (Contour::SCurve, "Curva en S"), (Contour::Cone, "Cono"), (Contour::Ring, "Anillo")]);
                    crate::theme::section_title(r, &pal, "Sombreado");
                    c |= sl(r, "Ángulo", angle, -180.0..=180.0, "°");
                    c |= sl(r, "Altitud", altitude, 0.0..=90.0, "°");
                    c |= blend_row(r, "Iluminación", hi_blend);
                    c |= color_row(r, "Color de iluminación", hi_color);
                    c |= pct(r, "Opacidad de iluminación", hi_opacity, 0.0..=100.0);
                    c |= blend_row(r, "Sombra", sh_blend);
                    c |= color_row(r, "Color de sombra", sh_color);
                    c |= pct(r, "Opacidad de sombra", sh_opacity, 0.0..=100.0);
                }
            });
        }
        Filter::Satin { color, blend, opacity, angle, distance, size, invert } => {
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= color_row(ui, "Color", color);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
            c |= sl(ui, "Ángulo", angle, -180.0..=180.0, "°");
            c |= sl(ui, "Distancia", distance, 0.0..=250.0, " px");
            c |= sl(ui, "Tamaño", size, 0.0..=250.0, " px");
            c |= crate::filters_more::check(ui, invert, "Invertir");
        }
        Filter::ColorOverlay { color, blend, opacity } => {
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= color_row(ui, "Color", color);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
        }
        Filter::GradientOverlay { color, color2, style, angle, scale, invert, blend, opacity } => {
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
            c |= color_row(ui, "Color inicial", color);
            c |= color_row(ui, "Color final", color2);
            c |= choice(ui, "Estilo", style, &[(GradStyle::Linear, "Lineal"), (GradStyle::Radial, "Radial"), (GradStyle::Angle, "Angular"), (GradStyle::Reflected, "Reflejado"), (GradStyle::Diamond, "Rombo")]);
            c |= sl(ui, "Ángulo", angle, -180.0..=180.0, "°");
            c |= pct(ui, "Escala", scale, 10.0..=150.0);
            c |= crate::filters_more::check(ui, invert, "Invertir");
        }
        Filter::PatternOverlay { motif, scale, color, color2, blend, opacity } => {
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
            c |= choice(ui, "Motivo", motif, &[(Motif::Checks, "Cuadros"), (Motif::Stripes, "Rayas"), (Motif::Dots, "Lunares"), (Motif::Bricks, "Ladrillos"), (Motif::Hexagons, "Panal"), (Motif::Zigzag, "Zigzag"), (Motif::Weave, "Tejido"), (Motif::Noise, "Ruido")]);
            c |= pct(ui, "Escala", scale, 10.0..=1000.0);
            c |= color_row(ui, "Primer color", color);
            c |= color_row(ui, "Segundo color", color2);
        }
        Filter::Stroke { size, position, color, blend, opacity } => {
            c |= sl(ui, "Tamaño", size, 1.0..=250.0, " px");
            c |= choice(ui, "Posición", position, &[(StrokePos::Outside, "Fuera"), (StrokePos::Inside, "Dentro"), (StrokePos::Center, "Centro")]);
            c |= blend_row(ui, "Modo de fusión", blend);
            c |= color_row(ui, "Color", color);
            c |= pct(ui, "Opacidad", opacity, 0.0..=100.0);
        }
        _ => {}
    }
    c
}
