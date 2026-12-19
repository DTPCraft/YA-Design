//! Chart's look in the options: the «Estilos» card (the chosen chart in each style, small
//! pictures to click, and its finish below them: gradient, soft shadow, the title's place,
//! labels on a backing, round keys) and the «Vista 3D» card (on and off, the views to start
//! from, turn, tilt, perspective, depth, the solids, the light, floor and walls, the series in
//! rows). Also the checks' pictures (YADESIGN_TEST=chart3d…, contact sheets of every kind flat and
//! in 3D) and the self test's checks of the 3D view and the finish.

use crate::app::App;
use crate::chart::chart3d::{self, Solid, View3D, PRESETS};
use crate::chart::chartfinish::{self, Finish, TitleAlign, STYLES};
use crate::chart::{Chart, ChartKind, Grouping, LegendPos, Prim, TextPrim};
use crate::model::*;
use crate::text::FontDb;
use crate::theme::{Pal, Tip};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use kurbo::{Affine, Point, Shape};

/// The checks' pictures of this file: YADESIGN_TEST=chart3d (Chart's sample in 3D with the
/// «Vista 3D» card), =chartstyles (the sample in four styles with the «Estilos» card),
/// =chart3dkinds (every kind in 3D on a large page, its PDF beside the capture) and
/// =chart3dsheet (contact sheets written beside the capture, then it quits).
pub fn is_test(t: &str) -> bool {
    // (Also src/chartplus.rs's: the turn control, the parts and the newer options.)
    matches!(t, "chart3d" | "chartstyles" | "chart3dkinds" | "chart3dsheet" | "chartturn" | "chartparts" | "chartmore")
}

// ---------------------------------------------------------------------------------------------
// Small pictures

/// The chart as a style would leave it, for its small picture: only its drawing (no titles,
/// legend or labels at that size), and the background it shows on.
fn style_preview(c: &Chart, i: usize, bg_now: Option<Rgba>, theme: Option<usize>) -> (Chart, Rgba) {
    let mut p = c.clone();
    p.built = None;
    let style = &STYLES[i % STYLES.len()];
    let (bg, _) = style.apply(&mut p);
    // In the colours of the theme chosen (each style's own when none).
    if let Some(t) = theme {
        p.palette = t;
    }
    p.show_title = false;
    p.subtitle.clear();
    p.legend = LegendPos::None;
    p.show_values = false;
    p.show_percent = false;
    p.show_category = false;
    p.show_series = false;
    p.hole_total = false;
    for ax in [&mut p.x, &mut p.y, &mut p.y2] {
        ax.show = false;
        ax.title.clear();
    }
    p.looks.clear();
    if !p.view3d.on {
        // A flat picture doesn't depend on the camera kept for later.
        p.view3d = View3D::default();
    }
    let kept = bg_now.filter(|b| !chartfinish::style_background(*b));
    (p, bg.or(kept).unwrap_or(Rgba::WHITE))
}

/// Charts side by side (`cols` to a row, each `cw` × `ch` on its background, its name above):
/// the checks' contact sheets.
pub fn sheet(fonts: &FontDb, cells: &[(String, Chart, Option<Rgba>)], cols: usize, cw: f64, ch: f64) -> Option<tiny_skia::Pixmap> {
    let cols = cols.max(1);
    let rows = cells.len().div_ceil(cols);
    let (cap, pad) = (20.0, 12.0);
    let w = pad + cols as f64 * (cw + pad);
    let h = pad + rows as f64 * (ch + cap + pad);
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32)?;
    pm.fill(tiny_skia::Color::from_rgba8(232, 232, 237, 255));
    let faces = crate::chart::Faces::new(fonts, crate::chart::DEFAULT_FONT);
    for (i, (name, c, bg)) in cells.iter().enumerate() {
        let (x, y) = (pad + (i % cols) as f64 * (cw + pad), pad + (i / cols) as f64 * (ch + cap + pad));
        let caption = TextPrim { text: name.clone(), at: Point::new(x + 2.0, y + 14.0), size: 12.0, color: Rgba::hex(0x3A3A3C), bold: true, align: 0.0, angle: 0.0, width: faces.width(name, 12.0, true), fmt: None };
        chartfinish::draw_prims_into(&mut pm, fonts, crate::chart::DEFAULT_FONT, &[Prim::Text(caption)], Affine::IDENTITY);
        let mut c = c.clone();
        c.w = cw;
        c.h = ch;
        let built = c.build(fonts);
        let a = Affine::translate((x, y + cap));
        let card = kurbo::RoundedRect::new(0.0, 0.0, cw, ch, c.corner.min(cw.min(ch) / 2.0)).to_path(0.1);
        chartfinish::draw_prims_into(&mut pm, fonts, &c.font, &[Prim::Fill { path: card, color: bg.unwrap_or(Rgba::WHITE) }], a);
        chartfinish::draw_prims_into(&mut pm, fonts, &c.font, &built.prims, a);
    }
    Some(pm)
}

/// The example of a kind as the checks show it (the same touches as the page of every kind).
fn example(k: ChartKind) -> Chart {
    let mut c = Chart::new(k);
    match k {
        ChartKind::Column => {
            c.show_values = true;
            c.bar_radius = 3.0;
        }
        ChartKind::Line => c.line = crate::chart::LineKind::Smooth,
        ChartKind::Area => c.grouping = Grouping::Stacked,
        ChartKind::Histogram => c.pareto = true,
        _ => {}
    }
    c
}

fn in_3d(mut c: Chart) -> Chart {
    c.view3d = c.view3d.turned_on(c.kind);
    c
}

/// The contact sheets: every kind flat and in 3D, the 3D view's variants, and the styles.
/// Returns how many were written.
pub fn write_sheets(fonts: &FontDb, dir: &std::path::Path) -> usize {
    let _ = std::fs::create_dir_all(dir);
    let mut n = 0;
    let mut save = |name: &str, cells: Vec<(String, Chart, Option<Rgba>)>, cols: usize| {
        if let Some(pm) = sheet(fonts, &cells, cols, 420.0, 280.0) {
            if pm.save_png(dir.join(name)).is_ok() {
                n += 1;
            }
        }
    };
    save("sheet-2d.png", ChartKind::ALL.iter().map(|k| (k.short().to_string(), example(*k), None)).collect(), 4);
    save("sheet-3d.png", ChartKind::ALL.iter().map(|k| (format!("{} · 3D", k.short()), in_3d(example(*k)), None)).collect(), 4);
    // The 3D view's choices.
    let mut more: Vec<(String, Chart, Option<Rgba>)> = vec![];
    let mut add = |name: &str, c: Chart| more.push((name.to_string(), c, None));
    for (s, name) in [(Solid::Cylinder, "Columnas · cilindros"), (Solid::Cone, "Columnas · conos"), (Solid::Pyramid, "Columnas · pirámides")] {
        let mut c = in_3d(example(ChartKind::Column));
        c.view3d.solid = s;
        add(name, c);
    }
    let mut c = in_3d(example(ChartKind::Column));
    c.grouping = Grouping::Stacked;
    add("Columnas apiladas", c);
    let mut c = in_3d(example(ChartKind::Column));
    c.view3d.rows = true;
    c.show_values = false;
    add("Columnas · cada serie en su fila", c);
    let mut c = in_3d(example(ChartKind::Bar));
    c.view3d = c.view3d.preset(0, ChartKind::Bar);
    c.show_values = true;
    add("Barras · isométrica", c);
    let mut c = in_3d(example(ChartKind::Pie));
    c.view3d = c.view3d.preset(2, ChartKind::Pie);
    c.pulled = vec![false, true];
    add("Circular · oblicua, un sector fuera", c);
    let mut c = in_3d(example(ChartKind::Donut));
    c.view3d = c.view3d.preset(0, ChartKind::Donut);
    c.explode = 0.06;
    add("Anillo · isométrica, separados", c);
    let mut c = in_3d(example(ChartKind::Line));
    c.line = crate::chart::LineKind::Stepped;
    c.view3d.rows = true;
    add("Líneas · escalones", c);
    let mut c = in_3d(example(ChartKind::Area));
    c.grouping = Grouping::Clustered;
    c.view3d = c.view3d.preset(0, ChartKind::Area);
    add("Áreas · isométrica", c);
    let mut c = in_3d(example(ChartKind::Scatter));
    c.view3d.rows = true;
    add("Dispersión · en filas", c);
    let mut c = in_3d(example(ChartKind::Waterfall));
    c.view3d.solid = Solid::Cylinder;
    add("Cascada · cilindros", c);
    let mut c = in_3d(example(ChartKind::Funnel));
    c.view3d.solid = Solid::Cone;
    add("Embudo · conos", c);
    let mut c = in_3d(example(ChartKind::Column));
    c.view3d = c.view3d.preset(3, ChartKind::Column);
    add("Columnas · frontal", c);
    let mut c = in_3d(example(ChartKind::Column));
    c.view3d = c.view3d.preset(2, ChartKind::Column);
    c.grouping = Grouping::Percent;
    add("Columnas 100 % · oblicua", c);
    let mut c = in_3d(example(ChartKind::Combo));
    c.view3d = c.view3d.preset(0, ChartKind::Combo);
    add("Mixto · isométrica", c);
    save("sheet-3d-more.png", more, 4);
    // The styles, on three kinds each.
    let mut styles: Vec<(String, Chart, Option<Rgba>)> = vec![];
    for st in STYLES.iter() {
        for k in [ChartKind::Column, ChartKind::Donut, ChartKind::Line] {
            let mut c = example(k);
            c.show_values = k == ChartKind::Column;
            let (bg, _) = st.apply(&mut c);
            styles.push((format!("{} · {}", st.name, k.short()), c, bg));
        }
    }
    save("sheet-styles.png", styles, 3);
    n
}

// ---------------------------------------------------------------------------------------------
// Controls

/// The app's segmented control whose segments each have their own pop-up help.
fn seg_tips<T: PartialEq + Copy>(ui: &mut egui::Ui, pal: &Pal, value: &mut T, options: &[(T, &str, &str)], width: f32) -> bool {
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

/// A ball `px` pixels across lit as `l` lights a chart's solids (the «Luz» tiles' pictures): the
/// light from above at the left, as the 3D view's is by default.
fn lighting_ball(l: chart3d::Lighting, px: usize) -> egui::ColorImage {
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
fn lighting_tiles(ui: &mut egui::Ui, pal: &Pal, value: &mut chart3d::Lighting) -> bool {
    let all = chart3d::Lighting::ALL;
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

impl App {
    /// The object's fill (the chart's background).
    fn chart_bg_now(&self, id: u64) -> Option<Rgba> {
        match self.tab().and_then(|t| t.doc.get(id)).map(|n| &n.kind) {
            Some(Kind::Shape(s)) => match &s.fill {
                Paint::Solid(c) => Some(*c),
                _ => None,
            },
            _ => None,
        }
    }

    fn look_edit(&mut self, id: u64, label: &str, live: bool, f: impl FnOnce(&mut Chart)) {
        let g = |t: &mut crate::app::DocTab| {
            if let Some(c) = crate::chartui::chart_mut(t, id) {
                f(c);
            }
        };
        if live {
            self.live_edit(label, g);
        } else {
            self.edit(label, g);
        }
    }

    /// A style's small picture, drawn in `r` (made again when the chart changes).
    fn style_picture(&self, ui: &egui::Ui, c: &Chart, i: usize, r: Rect, bg_now: Option<Rgba>, theme: Option<usize>) {
        let ppp = ui.ctx().pixels_per_point();
        let (pw, ph) = (((r.width() * ppp).round() as u32).max(4), ((r.height() * ppp).round() as u32).max(4));
        let (p, bg) = style_preview(c, i, bg_now, theme);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (p.content_key(), pw, ph, bg.to_u8()).hash(&mut h);
            h.finish()
        };
        let slot = egui::Id::unique(("chart-style-picture", i));
        let cached = ui.ctx().data(|d| d.get_temp::<(u64, egui::TextureHandle)>(slot)).filter(|(k, _)| *k == key);
        let tex = match cached {
            Some((_, t)) => t,
            None => {
                let Some(pm) = chartfinish::picture(&p, &self.fonts, Some(bg), pw, ph) else { return };
                let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
                let t = ui.ctx().load_texture(format!("chart-style-{i}"), img, egui::TextureOptions::LINEAR);
                ui.ctx().data_mut(|d| d.insert_temp(slot, (key, t.clone())));
                t
            }
        };
        egui::Image::new((tex.id(), r.size())).corner_radius(5).paint_at(ui, r);
    }

    /// «Estilos» at the top of a chart's options: the chart in each style as small live pictures
    /// (three at a time, ‹ › and dots for the rest), in the colours of the theme chosen under them
    /// («Colores»: each style's own, or one of the palettes, which colours the chart at once). A
    /// click puts the style on in those colours; the data and titles stay.
    pub(crate) fn chart_style_strip(&mut self, ui: &mut egui::Ui, id: u64, c: &Chart) {
        use crate::chart::PALETTES;
        let pal = self.pal;
        let bg_now = self.chart_bg_now(id);
        let page_key = egui::Id::unique(("chart-style-page", id));
        let theme_key = egui::Id::unique(("chart-style-theme", id));
        let per = 3;
        let pages = STYLES.len().div_ceil(per);
        let worn_page = STYLES.iter().position(|s| s.worn_by(c, bg_now)).map(|i| i / per);
        let mut page = ui.data(|d| d.get_temp::<usize>(page_key)).or(worn_page).unwrap_or(0).min(pages - 1);
        let mut theme: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(theme_key)).unwrap_or(None);
        let mut chosen = None;
        let mut recolour = None;
        crate::theme::section(ui, &pal, "Estilos", None, |ui| {
            let gap = 5.0;
            let arrow_w = 14.0;
            let tile_w = ((ui.available_width() - 2.0 * arrow_w - gap * (per + 1) as f32) / per as f32).floor().max(30.0);
            let pic_h = (tile_w * 0.68).round();
            let h = pic_h + 20.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let arrow = |ui: &mut egui::Ui, left: bool, on: bool| -> bool {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(arrow_w, h), if on { Sense::click() } else { Sense::hover() });
                    let col = if !on {
                        pal.line
                    } else if resp.hovered() {
                        pal.accent
                    } else {
                        pal.muted
                    };
                    let (cx, cy, s) = (r.center().x, r.center().y - 6.0, 4.5);
                    let k = if left { 1.0 } else { -1.0 };
                    ui.painter().line_segment([Pos2::new(cx + k * s * 0.5, cy - s), Pos2::new(cx - k * s * 0.5, cy)], Stroke::new(1.6, col));
                    ui.painter().line_segment([Pos2::new(cx - k * s * 0.5, cy), Pos2::new(cx + k * s * 0.5, cy + s)], Stroke::new(1.6, col));
                    on && resp.clicked()
                };
                if arrow(ui, true, page > 0) {
                    page -= 1;
                }
                for i in page * per..((page + 1) * per).min(STYLES.len()) {
                    let st = &STYLES[i];
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(tile_w, h), Sense::click());
                    // Worn in these colours: the chart as the style leaves it, its palette the theme's.
                    let on = match theme {
                        Some(t) if c.palette == t && st.palette != t => {
                            let mut probe = c.clone();
                            probe.palette = st.palette;
                            st.worn_by(&probe, bg_now)
                        }
                        Some(t) => c.palette == t && st.worn_by(c, bg_now),
                        None => st.worn_by(c, bg_now),
                    };
                    let fill = if on {
                        pal.sel
                    } else if resp.hovered() {
                        pal.hover
                    } else {
                        pal.field
                    };
                    ui.painter().rect_filled(r, 8.0, fill);
                    let pic = Rect::from_min_size(r.min + Vec2::splat(4.0), Vec2::new(tile_w - 8.0, pic_h - 2.0));
                    self.style_picture(ui, c, i, pic, bg_now, theme);
                    ui.painter().rect_stroke(pic, 5.0, Stroke::new(0.5, if pal.dark { Color32::from_white_alpha(24) } else { Color32::from_black_alpha(22) }), egui::StrokeKind::Inside);
                    if on {
                        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.5, pal.accent), egui::StrokeKind::Inside);
                    }
                    let size = if crate::theme::text_w(ui, st.name, 10.5) > tile_w - 6.0 { 9.5 } else { 10.5 };
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, st.name, FontId::proportional(size), pal.ink);
                    if resp.tip(st.tip).clicked() {
                        chosen = Some(i);
                    }
                }
                if arrow(ui, false, page + 1 < pages) {
                    page += 1;
                }
            });
            // Which page: a dot each.
            let (dots, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
            let step = 10.0;
            let x0 = dots.center().x - step * (pages as f32 - 1.0) / 2.0;
            for p in 0..pages {
                let at = Pos2::new(x0 + p as f32 * step, dots.center().y);
                let r = Rect::from_center_size(at, Vec2::splat(9.0));
                let resp = ui.interact(r, egui::Id::unique(("chart-style-dot", p)), Sense::click());
                ui.painter().circle_filled(at, 3.0, if p == page { pal.accent } else { pal.line });
                if resp.clicked() {
                    page = p;
                }
            }
            // The themes: each style's own colours, or a palette for all of them.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let chip = Vec2::new(22.0, 14.0);
                let (r, resp) = ui.allocate_exact_size(chip, Sense::click());
                let own = theme.is_none();
                ui.painter().rect_filled(r, 4.0, pal.field);
                for (k, s) in STYLES.iter().take(3).enumerate() {
                    let col = PALETTES[s.palette % PALETTES.len()].colors[0];
                    ui.painter().circle_filled(Pos2::new(r.left() + 5.0 + k as f32 * 6.0, r.center().y), 2.6, Color32::from_rgb((col >> 16) as u8, (col >> 8) as u8, col as u8));
                }
                ui.painter().rect_stroke(r, 4.0, Stroke::new(if own { 1.8 } else { 0.8 }, if own { pal.accent } else { pal.line }), egui::StrokeKind::Inside);
                if resp.tip("Los colores de cada estilo").clicked() {
                    theme = None;
                }
                for (i, p) in PALETTES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(chip, Sense::click());
                    let on = theme == Some(i);
                    let cw = (r.width() - 4.0) / 3.0;
                    for (k, col) in p.colors.iter().take(3).enumerate() {
                        let cr = Rect::from_min_size(Pos2::new(r.left() + 2.0 + k as f32 * cw, r.top() + 2.0), Vec2::new(cw, r.height() - 4.0));
                        ui.painter().rect_filled(cr, 1.5, Color32::from_rgb((col >> 16) as u8, (col >> 8) as u8, *col as u8));
                    }
                    ui.painter().rect_stroke(r, 4.0, Stroke::new(if on { 1.8 } else { 0.8 }, if on { pal.accent } else { pal.line }), egui::StrokeKind::Inside);
                    if resp.tip(p.name).clicked() {
                        theme = Some(i);
                        recolour = Some(i);
                    }
                }
            });
        });
        ui.data_mut(|d| {
            d.insert_temp(page_key, page);
            d.insert_temp(theme_key, theme);
        });
        if let Some(i) = chosen {
            let st = &STYLES[i];
            let fill = match (st.background, bg_now) {
                (Some(b), _) => Some(Paint::Solid(Rgba::hex(b))),
                // A background another style gave goes with it.
                (None, Some(b)) if chartfinish::style_background(b) => Some(Paint::None),
                _ => None,
            };
            self.edit(&format!("Estilo «{}»", st.name), |t| {
                if let Some(c) = crate::chartui::chart_mut(t, id) {
                    st.apply(c);
                    if let Some(p) = theme {
                        c.palette = p;
                    }
                }
                if let (Some(f), Some(n)) = (fill, t.doc.get_mut(id)) {
                    if let Kind::Shape(s) = &mut n.kind {
                        s.fill = f;
                    }
                }
            });
        } else if let Some(i) = recolour {
            self.edit("Colores del gráfico", |t| {
                if let Some(c) = crate::chartui::chart_mut(t, id) {
                    c.colors.clear();
                    c.palette = i;
                    // The palette paints every series and slice again.
                    for s in &mut c.series {
                        s.color = None;
                    }
                    c.point_colors.clear();
                }
            });
        }
    }

    /// «Acabado»: the chart's finish (gradient, shadow, the title's place, labels on a
    /// backing, round keys).
    pub(crate) fn chart_styles_card(&mut self, ui: &mut egui::Ui, id: u64, c: &Chart) {
        use crate::theme::{pslider, section, segmented};
        let pal = self.pal;
        let chosen: Option<usize> = None;
        let bg_now = self.chart_bg_now(id);
        let mut fin = c.finish.clone();
        let (mut live, mut step) = (false, false);
        section(ui, &pal, "Acabado", None, |ui| {
            let mut g = fin.gradient * 100.0;
            if pslider(ui, "Degradado", &mut g, 0.0..=100.0, " %", 0, false).tip("Barras, sectores y áreas más claros hacia su extremo").changed() {
                fin.gradient = g / 100.0;
                live = true;
            }
            let mut s = fin.shadow * 100.0;
            if pslider(ui, "Sombra", &mut s, 0.0..=100.0, " %", 0, false).tip("Una sombra suave debajo de barras, sectores y líneas").changed() {
                fin.shadow = s / 100.0;
                live = true;
            }
            ui.horizontal(|ui| {
                let lw = crate::theme::text_w(ui, "Título", 12.0) + 8.0;
                crate::theme::fit_label(ui, lw, egui::RichText::new("Título").size(12.0));
                let opts: Vec<(TitleAlign, &str)> = TitleAlign::ALL.iter().map(|a| (*a, a.name())).collect();
                let w = ui.available_width();
                step |= segmented(ui, &pal, &mut fin.title_align, &opts, w);
            });
            step |= crate::theme::checkbox(ui, &mut fin.label_bg, "Etiquetas de datos con fondo").changed();
            step |= crate::theme::checkbox(ui, &mut fin.round_keys, "Leyenda con marcas redondas").changed();
        });
        if let Some(i) = chosen {
            let st = &STYLES[i];
            let fill = match (st.background, bg_now) {
                (Some(b), _) => Some(Paint::Solid(Rgba::hex(b))),
                // A background another style gave goes with it.
                (None, Some(b)) if chartfinish::style_background(b) => Some(Paint::None),
                _ => None,
            };
            self.edit(&format!("Estilo «{}»", st.name), |t| {
                if let Some(c) = crate::chartui::chart_mut(t, id) {
                    st.apply(c);
                }
                if let (Some(f), Some(n)) = (fill, t.doc.get_mut(id)) {
                    if let Kind::Shape(s) = &mut n.kind {
                        s.fill = f;
                    }
                }
            });
        } else if step || live {
            self.look_edit(id, "Acabado del gráfico", live && !step, move |c| c.finish = fin);
        }
    }

    /// «Vista 3D»: the chart in 3D, its camera, depth, solids, light, floor and walls.
    pub(crate) fn chart_view3d_card(&mut self, ui: &mut egui::Ui, id: u64, c: &Chart) {
        use crate::theme::{pslider, section, segmented};
        let pal = self.pal;
        let k = c.kind;
        let mut on = c.view3d.on;
        let mut v = c.view3d.clone();
        let (mut live, mut step) = (false, false);
        let ns = c.series.len();
        let stacked = k.groups() && c.grouping != Grouping::Clustered;
        section(ui, &pal, "Vista 3D", Some(&mut on), |ui| {            let w = ui.available_width();
            let mut which = v.which(k);
            let presets: Vec<(Option<usize>, &str, &str)> = PRESETS.iter().enumerate().map(|(i, p)| (Some(i), p.name, p.tip)).collect();
            if seg_tips(ui, &pal, &mut which, &presets, w) {
                if let Some(i) = which {
                    v = v.preset(i, k);
                    step = true;
                }
            }
            ui.add_space(2.0);
            let turn = if chart3d::lying(k) { 180.0 } else { 90.0 };
            live |= pslider(ui, "Giro", &mut v.yaw, -turn..=turn, "°", 0, false).tip("Gira el gráfico a izquierda o derecha").changed();
            live |= pslider(ui, "Inclinación", &mut v.pitch, -20.0..=89.0, "°", 0, false).tip("Cuánto se ve desde arriba").changed();
            live |= pslider(ui, "Perspectiva", &mut v.perspective, 0.0..=100.0, " %", 0, false).tip("Lo cercano, más grande; a 0 %, sin perspectiva").changed();
            let depth_name = match k {
                ChartKind::Pie | ChartKind::Donut | ChartKind::Radar => "Grosor",
                ChartKind::Treemap => "Altura",
                _ => "Profundidad",
            };
            live |= pslider(ui, depth_name, &mut v.depth, 5.0..=400.0, " %", 0, false).changed();
            step |= crate::theme::checkbox(ui, &mut v.oblique, "Ejes en ángulo recto").tip("El frente sin girar y el fondo en diagonal").changed();
            if chart3d::has_solids(k) {
                crate::theme::section_title(ui, &pal, "Forma");
                let opts: Vec<(Solid, &str)> = Solid::ALL.iter().map(|s| (*s, s.name())).collect();
                step |= segmented(ui, &pal, &mut v.solid, &opts, w);
            }
            crate::theme::section_title(ui, &pal, "Luz");
            // How the light looks: six small balls, each lit that way.
            step |= lighting_tiles(ui, &pal, &mut v.lighting);
            live |= pslider(ui, "Dirección", &mut v.light, 0.0..=360.0, "°", 0, false).tip("De dónde viene la luz: 0° desde la derecha, 90° desde arriba").changed();
            live |= pslider(ui, "Intensidad", &mut v.light_k, 0.0..=100.0, " %", 0, false).tip("Cuánto oscurece las caras que no mira").changed();
            if chart3d::has_solids(k) || k == ChartKind::Treemap {
                live |= pslider(ui, "Bisel", &mut v.bevel, 0.0..=100.0, " %", 0, false).tip("Bordes biselados en barras, etapas y bloques").changed();
            }
            live |= pslider(ui, "Sombra en el suelo", &mut v.shadow, 0.0..=100.0, " %", 0, false).tip("La sombra que el gráfico proyecta en el suelo").changed();
            if chart3d::has_room(k) || k == ChartKind::Treemap {
                ui.horizontal_wrapped(|ui| {
                    step |= crate::theme::checkbox(ui, &mut v.floor, "Suelo").changed();
                    if chart3d::has_room(k) {
                        step |= crate::theme::checkbox(ui, &mut v.walls, "Paredes").tip("Las paredes del fondo, con la cuadrícula").changed();
                    }
                });
            }
            if chart3d::has_rows(k) && ns > 1 {
                let can = !(stacked && matches!(k, ChartKind::Column | ChartKind::Bar | ChartKind::Combo));
                step |= ui.add_enabled(can, crate::theme::Check::new(&mut v.rows, "Cada serie en su fila")).tip("Las series una detrás de otra, en profundidad").changed();
            }
            let rows_shown = ns > 1 && ((v.rows && chart3d::has_rows(k) && !(stacked && k != ChartKind::Scatter && k != ChartKind::Bubble)) || (matches!(k, ChartKind::Line | ChartKind::Area) && !stacked) || k == ChartKind::Combo);
            if rows_shown {
                live |= pslider(ui, "Espacio entre series", &mut v.gap, 0.0..=300.0, " %", 0, false).changed();
            }
        });
        if on != c.view3d.on {
            let nv = if on { c.view3d.turned_on(k) } else { View3D { on: false, ..c.view3d.clone() } };
            self.look_edit(id, if on { "Vista 3D" } else { "Vista plana" }, false, move |c| c.view3d = nv);
        } else if step || live {
            self.look_edit(id, "Vista 3D", live && !step, move |c| c.view3d = v);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The checks' pictures

    /// YADESIGN_TEST=chart3d…: see [`is_test`].
    pub(crate) fn chart_look_test(&mut self, ctx: &egui::Context) {
        let Some(test) = std::env::var("YADESIGN_TEST").ok().filter(|t| is_test(t)) else { return };
        let f = self.frame_no;
        match (test.as_str(), f) {
            ("chart3dsheet", 2) => {
                let dir = self.screenshot.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| std::path::PathBuf::from("/tmp/chart3d-shots"));
                let fonts = FontDb::quick();
                let n = write_sheets(&fonts, &dir);
                println!("YADESIGN_CHART3D: {n} hojas en {}", dir.display());
                std::process::exit(0);
            }
            ("chart3d" | "chartstyles", 60) => {
                self.set_persona(crate::app::Persona::Chart);
                let mut tab = self.chart_sample_tab();
                let ids: Vec<u64> = tab.doc.pages.first().map(|p| p.layers.iter().flat_map(|l| l.children.iter().map(|n| n.id)).collect()).unwrap_or_default();
                for (i, nid) in ids.iter().enumerate() {
                    let style = [3usize, 2, 4, 1][i % 4];
                    let bg = crate::chartui::chart_mut(&mut tab, *nid).map(|c| {
                        if test == "chart3d" {
                            c.view3d = c.view3d.turned_on(c.kind);
                            if c.kind == ChartKind::Donut {
                                c.pulled = vec![true];
                            }
                            if c.kind == ChartKind::Bar {
                                c.view3d = c.view3d.preset(0, ChartKind::Bar);
                                c.view3d.solid = Solid::Cylinder;
                            }
                            None
                        } else {
                            STYLES[style].apply(c).0
                        }
                    });
                    if let (Some(Some(b)), Some(n)) = (bg, tab.doc.get_mut(*nid)) {
                        if let Kind::Shape(s) = &mut n.kind {
                            s.fill = Paint::Solid(b);
                        }
                    }
                }
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                self.set_tool(crate::tools::Tool::Move);
                let card = if test == "chart3d" { "Vista 3D" } else { "Estilos" };
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), card.to_string()));
                // What doesn't fit in the options (as the overflow check notes it).
                if let Ok(mut at) = crate::theme::OVERFLOW_AT.lock() {
                    *at = format!("Chart · {card}");
                }
            }
            ("chart3d" | "chartstyles", 240) => {
                let over = crate::theme::OVERFLOWS.lock().map(|v| v.clone()).unwrap_or_default();
                println!("YADESIGN_CHART3D: {} cosas no caben", over.len());
                for (at, what, by) in over {
                    println!("YADESIGN_CHART3D: no cabe {at} · {what} · {by:.1} pt");
                }
            }
            ("chart3dkinds", 60) => {
                self.test_chart_kinds();
                if let Some(t) = self.tab_mut() {
                    let ids: Vec<u64> = t.doc.pages.first().map(|p| p.layers.iter().flat_map(|l| l.children.iter().map(|n| n.id)).collect()).unwrap_or_default();
                    for nid in ids {
                        if let Some(c) = crate::chartui::chart_mut(t, nid) {
                            c.view3d = c.view3d.turned_on(c.kind);
                        }
                    }
                    t.doc.title = "Tipos de gráfico en 3D".into();
                    t.touch();
                }
            }
            ("chart3dkinds", 120) => {
                let (Some(tab), Some(shot)) = (self.tab(), self.screenshot.clone()) else { return };
                let pdf = crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None);
                let _ = std::fs::write(shot.with_extension("pdf"), &pdf);
                println!("YADESIGN_CHART3D: PDF de {} bytes junto a la captura", pdf.len());
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Self test

/// The checks of the 3D view and the finish: every kind built in 3D, back-to-front order, the
/// settings saved and read back (older charts open flat), styles and finish, picking in 3D.
pub fn self_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    use chart3d::{order, solid, Cam, V3};
    let mut out = vec![];
    let finite = |b: &kurbo::BezPath| {
        let bb = b.bounding_box();
        bb.x0.is_finite() && bb.y0.is_finite() && bb.x1.is_finite() && bb.y1.is_finite()
    };
    // Every kind in 3D: faces of their own (not the flat drawing), in the chart's box, its values
    // to pick.
    let mut bad = vec![];
    for k in ChartKind::ALL {
        let mut c = example(k);
        c.w = 420.0;
        c.h = 280.0;
        let flat = c.build(fonts);
        let c = in_3d(c);
        let b = c.build(fonts);
        let fills = b.prims.iter().filter(|p| matches!(p, Prim::Fill { .. })).count();
        let all_finite = b.prims.iter().all(|p| match p {
            Prim::Fill { path, .. } | Prim::Line { path, .. } => finite(path),
            Prim::Text(t) => t.at.x.is_finite() && t.at.y.is_finite(),
        });
        let inside = crate::chart::prims_bounds(&b.prims).is_some_and(|r| r.x0 >= -6.0 && r.y0 >= -6.0 && r.x1 <= c.w + 6.0 && r.y1 <= c.h + 6.0);
        if !(all_finite && inside && fills >= 8 && !b.marks.is_empty() && b.prims != flat.prims) {
            bad.push(k.short());
        }
    }
    out.push((format!("gráficos 3D: los {} tipos en 3D, con caras, dentro de su caja y con sus valores (fallan: {})", ChartKind::ALL.len(), if bad.is_empty() { "ninguno".to_string() } else { bad.join(", ") }), bad.is_empty()));
    // Back to front: of two blocks one behind the other the farther goes first; of two stacked,
    // seen from above, the lower.
    let v = View3D { on: true, yaw: 20.0, pitch: 25.0, perspective: 50.0, ..View3D::default() };
    let cam = Cam::new(&v, V3::new(0.5, 1.0, 2.0), 4.0, V3::new(0.0, 0.0, -1.0));
    let (x, y, z) = (V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0));
    let block = |at: V3| solid(at, y, 1.0, x, z, (0.4, 0.4), (0.4, 0.4), Solid::Box, Rgba::BLACK);
    let near = block(V3::new(0.5, 0.0, 0.5));
    let far = block(V3::new(0.7, 0.0, 3.0));
    let low = block(V3::new(0.5, 0.0, 1.5));
    let high = block(V3::new(0.5, 1.0, 1.5));
    let depth_ok = order(&[near.clone(), far.clone()], &cam) == vec![1, 0] && order(&[far, near], &cam) == vec![0, 1];
    let stack_ok = order(&[high.clone(), low.clone()], &cam) == vec![1, 0] && order(&[low, high], &cam) == vec![0, 1];
    out.push((format!("gráficos 3D: las caras se pintan de atrás adelante (profundidad {depth_ok}, apiladas {stack_ok})"), depth_ok && stack_ok));
    // In a picture: a short column in front of a tall one, seen from the front, shows its own
    // colour where they overlap.
    let mut c = Chart::new(ChartKind::Column);
    c.series = vec![crate::chart::Series::new("Delante", &[20.0]), crate::chart::Series::new("Detrás", &[100.0])];
    c.categories = vec!["Uno".into()];
    c.legend = LegendPos::None;
    c.show_title = false;
    c.view3d = View3D { on: true, yaw: 0.0, pitch: 10.0, perspective: 0.0, rows: true, ..View3D::default() };
    c.w = 300.0;
    c.h = 300.0;
    let b = c.build(fonts);
    let front = b.marks.iter().find(|m| m.series == 0).map(|m| m.path.bounding_box());
    let pixel_ok = match (front, chartfinish::picture(&c, fonts, Some(Rgba::WHITE), 300, 300)) {
        (Some(r), Some(pm)) => {
            let p = Point::new(r.center().x, r.y0 + r.height() * 0.7);
            pm.pixel(p.x as u32, p.y as u32).is_some_and(|px| px.blue() > 180 && px.green() < 160)
        }
        _ => false,
    };
    out.push(("gráficos 3D: lo de delante tapa lo de detrás en la imagen".to_string(), pixel_ok));
    // Saved and read back; a chart saved before the 3D view opens flat and plain, as it was.
    let mut c = Chart::new(ChartKind::Pie);
    c.view3d = View3D { on: true, yaw: 10.0, pitch: 50.0, perspective: 30.0, oblique: false, depth: 140.0, solid: Solid::Cylinder, light: 90.0, light_k: 70.0, floor: false, walls: true, rows: true, gap: 80.0, lighting: chart3d::Lighting::Metal, bevel: 30.0, shadow: 40.0 };
    c.finish = Finish { gradient: 0.5, shadow: 0.4, label_bg: true, title_align: TitleAlign::Right, round_keys: true };
    let round = serde_json::to_string(&c).ok().and_then(|s| serde_json::from_str::<Chart>(&s).ok()).is_some_and(|b| b.view3d == c.view3d && b.finish == c.finish);
    let mut fresh = Chart::new(ChartKind::Column);
    fresh.finish = Finish::default();
    let old = serde_json::to_value(&fresh).ok().and_then(|mut v| {
        let o = v.as_object_mut()?;
        o.remove("view3d");
        o.remove("finish");
        serde_json::from_value::<Chart>(v).ok()
    });
    let old_ok = old.is_some_and(|o| !o.view3d.on && o.view3d == View3D::default() && o.finish == Finish::default() && o.build(fonts).prims == fresh.build(fonts).prims);
    out.push((format!("gráficos 3D: la vista y el acabado se guardan y se leen (ida y vuelta {round}, los de antes se abren igual {old_ok})"), round && old_ok));
    // Picking in 3D: a column and a slice under the pointer.
    let mut c = in_3d(Chart::new(ChartKind::Column));
    c.rebuild(fonts);
    let col_ok = c.built.as_ref().and_then(|b| b.marks.iter().find(|m| m.series == 1 && m.point == 2).map(|m| m.path.bounding_box().center())).is_some_and(|p| c.pick(p) == Some((1, 2)));
    let mut p = in_3d(Chart::new(ChartKind::Pie));
    p.rebuild(fonts);
    let slice_ok = p.built.as_ref().and_then(|b| b.marks.iter().find(|m| m.point == 0).map(|m| m.path.clone())).and_then(|path| {
        let bb = path.bounding_box();
        (1..20).flat_map(|i| (1..20).map(move |j| Point::new(bb.x0 + bb.width() * i as f64 / 20.0, bb.y0 + bb.height() * j as f64 / 20.0))).find(|q| path.contains(*q))
    }).is_some_and(|q| p.pick(q) == Some((0, 0)));
    out.push((format!("gráficos 3D: un clic elige la columna o el sector (columna {col_ok}, sector {slice_ok})"), col_ok && slice_ok));
    // The finish: gradients and shadows add shapes; the title goes left; labels get a backing.
    let base = example(ChartKind::Column);
    let count = |c: &Chart| c.build(fonts).prims.iter().filter(|p| matches!(p, Prim::Fill { .. })).count();
    let n0 = count(&base);
    let mut g = base.clone();
    g.finish.gradient = 0.6;
    let mut s = base.clone();
    s.finish.shadow = 0.6;
    let mut l = base.clone();
    l.finish.label_bg = true;
    let title_at = |a: TitleAlign| {
        let mut t = base.clone();
        t.finish.title_align = a;
        t.build(fonts).prims.iter().find_map(|p| match p {
            Prim::Text(x) if x.bold && x.text == t.title => Some((x.at.x, x.align)),
            _ => None,
        })
    };
    let title_left = matches!((title_at(TitleAlign::Left), title_at(TitleAlign::Center)), (Some((xl, al)), Some((xc, ac))) if al == 0.0 && xl < 30.0 && ac == 0.5 && (xc - base.w / 2.0).abs() < 2.0);
    let fin_ok = count(&g) > n0 && count(&s) > n0 && count(&l) > n0 && title_left;
    out.push((format!("gráficos: acabado con degradado, sombra, etiquetas con fondo y título a la izquierda ({fin_ok})"), fin_ok));
    // Styles: each one is seen as worn once put on, and they look different.
    let mut worn = true;
    let mut looks: Vec<Vec<Prim>> = vec![];
    for st in STYLES.iter() {
        let mut c = example(ChartKind::Column);
        let (bg, _) = st.apply(&mut c);
        worn &= st.worn_by(&c, bg);
        looks.push(c.build(fonts).prims);
    }
    let distinct = (0..looks.len()).all(|i| (i + 1..looks.len()).all(|j| looks[i] != looks[j]));
    out.push((format!("gráficos: los {} estilos se ponen y se distinguen (puestos {worn}, distintos {distinct})", STYLES.len()), worn && distinct));
    // A 3D chart in a PDF: its faces as vector shapes.
    let pdf_ok = {
        let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
            title: "Gráfico 3D".into(),
            kind: DocKind::Vector,
            w: 500.0,
            h: 360.0,
            pages: 1,
            facing: false,
            margins: 20.0,
            columns: 1,
            gutter: 12.0,
            bleed: 0.0,
            dpi: 72.0,
            unit: Unit::Pt,
            color: ColorMode::Rgb,
            profile: None,
            transparent: false,
        });
        let size = |doc: &mut Document, three: bool| -> usize {
            let mut c = example(ChartKind::Column);
            if three {
                c = in_3d(c);
            }
            let id = doc.new_id();
            if let Some(l) = doc.pages[0].layers.first_mut() {
                l.children = vec![Node::new(id, "Gráfico", Kind::Shape(ShapeData { geom: Geom::Chart(Box::new(c)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::translate(40.0, 40.0), frame: false }))];
            }
            let mut tab = crate::app::DocTab::new(doc.clone(), None);
            tab.relayout(fonts);
            let pdf = crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None);
            if pdf.starts_with(b"%PDF") {
                pdf.len()
            } else {
                0
            }
        };
        let flat = size(&mut doc, false);
        let deep = size(&mut doc, true);
        flat > 0 && deep > flat
    };
    out.push((format!("gráficos 3D: en PDF, sus caras como formas vectoriales ({pdf_ok})"), pdf_ok));
    out
}
