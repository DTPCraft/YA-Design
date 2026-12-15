//! The Canales palette (Pixel): the chosen picture's colour channels — the whole picture (RGB),
//! red, green and blue, and its transparency (alfa) — each with a small picture of it. A click
//! shows that channel alone on the Lienzo, in greys; under the list, what can be done with the
//! channel shown: a pixel selection from it, inverting it, or a new layer made from it.
//! Opened from Imagen › Canales or the picture's menu; its tab sits right after Capas.

use crate::app::App;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Vec2};

/// The channels' names, as the palette lists them.
pub const NAMES: [&str; 5] = ["RGB", "Rojo", "Verde", "Azul", "Alfa"];

/// What the palette shows and keeps.
#[derive(Default)]
pub struct ChannelsUi {
    /// The palette's tab is shown (opened from Imagen › Canales or the picture's menu).
    pub open: bool,
    /// The channel shown: 0 the whole picture, 1–3 red, green, blue, 4 alpha.
    pub active: u8,
    /// Small pictures of the five channels, for (picture, document state).
    thumbs: Option<(u64, u64, Vec<egui::TextureHandle>)>,
    /// The channel shown, in greys at full size, for (picture, document state, channel).
    view: Option<(u64, u64, u8, egui::TextureHandle)>,
}

/// One channel's value (1 red, 2 green, 3 blue, 4 alpha) of a pixel, its colour unpremultiplied.
fn value(p: tiny_skia::PremultipliedColorU8, k: u8) -> u8 {
    let c = p.demultiply();
    match k {
        1 => c.red(),
        2 => c.green(),
        3 => c.blue(),
        _ => c.alpha(),
    }
}

/// Picture `pm` (channel `k`, or the whole picture with 0) at most `max` pixels across.
fn channel_image(pm: &tiny_skia::Pixmap, k: u8, max: u32) -> egui::ColorImage {
    let (w, h) = (pm.width().max(1), pm.height().max(1));
    let s = (max as f64 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1));
    let mut bytes = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        for x in 0..tw {
            let sx = (((x as f64 + 0.5) / s) as u32).min(w - 1);
            let sy = (((y as f64 + 0.5) / s) as u32).min(h - 1);
            let p = pm.pixel(sx, sy).unwrap_or_else(|| tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 0).unwrap());
            if k == 0 {
                let c = p.demultiply();
                bytes.extend([c.red(), c.green(), c.blue(), c.alpha()]);
            } else {
                let v = value(p, k);
                bytes.extend([v, v, v, 255]);
            }
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &bytes)
}

/// Channel `k` of `pm` turned the other way round (its colours kept with their transparency).
fn invert(pm: &mut tiny_skia::Pixmap, k: u8) {
    for p in pm.pixels_mut() {
        let c = p.demultiply();
        let (mut r, mut g, mut b, mut a) = (c.red(), c.green(), c.blue(), c.alpha());
        match k {
            1 => r = 255 - r,
            2 => g = 255 - g,
            3 => b = 255 - b,
            _ => a = 255 - a,
        }
        *p = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
    }
}

/// Channel `k` of `pm` as an opaque picture in greys.
fn gray(pm: &tiny_skia::Pixmap, k: u8) -> Option<tiny_skia::Pixmap> {
    let mut out = tiny_skia::Pixmap::new(pm.width(), pm.height())?;
    for (o, p) in out.pixels_mut().iter_mut().zip(pm.pixels()) {
        let v = value(*p, k);
        *o = tiny_skia::ColorU8::from_rgba(v, v, v, 255).premultiply();
    }
    Some(out)
}

impl App {
    /// Imagen › Canales (and the picture's menu): the palette's tab, right after Capas.
    pub(crate) fn open_channels(&mut self) {
        self.channels.open = true;
        self.left_tab = 4;
        self.settings.left_open = true;
    }

    /// The picture whose channels are shown: the pixel layer chosen (one inside the picture being
    /// edited too), else the picture chosen or being edited. Its id, page and pixels.
    fn channel_picture(&self) -> Option<(u64, usize, PixelData)> {
        let tab = self.tab()?;
        let id = tab.selected().into_iter().find(|n| matches!(n.kind, Kind::Pixel(_))).map(|n| n.id).or_else(|| tab.chosen_picture())?;
        let page = tab.page_of(id)?;
        match &tab.doc.get(id)?.kind {
            Kind::Pixel(p) => Some((id, page, p.clone())),
            _ => None,
        }
    }

    /// The Canales palette: the chosen picture's channels and what can be done with the one shown.
    pub(crate) fn channels_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        // The picture whose channels are shown (the tab already says «Canales»).
        let title = self.channel_picture().and_then(|(id, _, _)| self.tab()?.doc.get(id).map(|n| n.name.clone())).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, &pal, "x", 18.0, false, "Cerrar los canales").clicked() {
                    self.channels.open = false;
                    self.channels.active = 0;
                    self.left_tab = 0;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(title).font(crate::theme::semibold(13.0)).color(pal.ink)).truncate());
                });
            });
        });
        ui.add_space(4.0);
        let Some((id, _page, p)) = self.channel_picture() else {
            crate::theme::empty_state(ui, &pal, "Elige una imagen en el Lienzo.", "Sus canales de color aparecen aquí.");
            return;
        };
        let rev = self.tab().map(|t| t.rev).unwrap_or(0);
        if self.channels.thumbs.as_ref().map(|t| (t.0, t.1)) != Some((id, rev)) {
            let ctx = ui.ctx().clone();
            let thumbs = (0..5u8).map(|k| ctx.load_texture(format!("canal-{k}"), channel_image(&p.raster.0, k, 96), egui::TextureOptions::LINEAR)).collect();
            self.channels.thumbs = Some((id, rev, thumbs));
        }
        let thumbs: Vec<egui::TextureHandle> = self.channels.thumbs.as_ref().map(|t| t.2.clone()).unwrap_or_default();
        let mut pick = None;
        for (k, name) in NAMES.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
            if self.channels.active == k as u8 {
                ui.painter().rect_filled(r, CornerRadius::same(6), pal.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(6), pal.hover);
            }
            if let Some(t) = thumbs.get(k) {
                let sz = t.size_vec2();
                let fit = (52.0 / sz.x).min(32.0 / sz.y);
                let tr = Rect::from_center_size(egui::pos2(r.left() + 32.0, r.center().y), sz * fit);
                if k == 0 || k == 4 {
                    crate::theme::checker(ui.painter(), tr, 4.0);
                }
                ui.painter().image(t.id(), tr, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
            ui.painter().text(egui::pos2(r.left() + 66.0, r.center().y), egui::Align2::LEFT_CENTER, *name, egui::FontId::proportional(12.5), pal.ink);
            if resp.tip(if k == 0 { "La imagen entera" } else { "Ver solo este canal, en grises" }).clicked() {
                pick = Some(k as u8);
            }
        }
        if let Some(k) = pick {
            self.channels.active = k;
        }
        ui.add_space(6.0);
        let k = self.channels.active;
        let on = k != 0;
        let now = ui.input(|i| i.time);
        let half = ((ui.available_width() - 4.0) / 2.0).floor();
        ui.add_enabled_ui(on, |ui| {
            if ui.add_sized([ui.available_width(), 22.0], egui::Button::new("Selección desde el canal")).tip("Selecciona los píxeles según los valores del canal: claros, del todo; grises, en parte").clicked() {
                self.channel_selection(k, now);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.add_sized([half, 22.0], egui::Button::new("Invertir canal")).tip("Los valores del canal al revés (dentro de la selección, si la hay)").clicked() {
                    self.pixel_op_on(id, "Invertir canal", &move |pm| invert(pm, k));
                }
                if ui.add_sized([half, 22.0], egui::Button::new("Duplicar como capa")).tip("Una capa nueva con el canal en grises").clicked() {
                    self.channel_to_layer(k);
                }
            });
        });
        if !on {
            crate::theme::note(ui, "Elige un canal para trabajar con él.");
        }
    }

    /// A pixel selection from channel `k` of the chosen picture: its light parts chosen.
    fn channel_selection(&mut self, k: u8, now: f64) {
        let Some((_, page, p)) = self.channel_picture() else { return };
        let Some(tab) = self.tab() else { return };
        let pg = tab.pages()[page].clone();
        let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let mut s = crate::raster::Selection::empty(page, pg.w, pg.h, scale);
        let inv = p.xf.a().inverse();
        for y in 0..s.h {
            for x in 0..s.w {
                let q = inv * kurbo::Point::new((x as f64 + 0.5) / scale, (y as f64 + 0.5) / scale);
                if q.x >= 0.0 && q.y >= 0.0 {
                    if let Some(c) = p.raster.0.pixel(q.x as u32, q.y as u32) {
                        s.data[(y * s.w + x) as usize] = value(c, k);
                    }
                }
            }
        }
        if let Some(t) = self.tab_mut() {
            t.psel = Some(s);
        }
        self.notify(format!("Selección desde el canal {}.", NAMES[k as usize].to_lowercase()), now);
    }

    /// A new layer with channel `k` of the chosen picture in greys, over it, chosen.
    fn channel_to_layer(&mut self, k: u8) {
        let Some((_, page, p)) = self.channel_picture() else { return };
        let Some(pm) = gray(&p.raster.0, k) else { return };
        let name = format!("Canal {}", NAMES[k as usize].to_lowercase());
        self.edit("Duplicar canal", |t| {
            let nid = t.doc.new_id();
            let node = Node::new(nid, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: p.xf.clone(), source: None }));
            // Inside the picture being edited, as one of its layers; else over it on the page.
            match t.open_picture() {
                Some(pic) => {
                    t.insert_in_picture(pic, node);
                }
                None => {
                    t.insert(page, node);
                    t.sel = vec![nid];
                }
            }
        });
    }

    /// On the Lienzo, while the palette shows one channel: the chosen picture's channel in greys,
    /// over the picture where it lies.
    pub(crate) fn paint_channel_view(&mut self, painter: &egui::Painter, view: Rect) {
        let k = self.channels.active;
        if !self.channels.open || k == 0 {
            return;
        }
        let Some((id, page, p)) = self.channel_picture() else { return };
        let rev = self.tab().map(|t| t.rev).unwrap_or(0);
        if self.channels.view.as_ref().map(|v| (v.0, v.1, v.2)) != Some((id, rev, k)) {
            let tex = painter.ctx().load_texture("canal-vista", channel_image(&p.raster.0, k, 2048), egui::TextureOptions::LINEAR);
            self.channels.view = Some((id, rev, k, tex));
        }
        let Some((_, _, _, tex)) = self.channels.view.as_ref() else { return };
        let Some(tab) = self.tab() else { return };
        let (w, h) = (p.raster.w() as f64, p.raster.h() as f64);
        let a = p.xf.a();
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| crate::canvas::page_to_screen(tab, view, page, a * kurbo::Point::new(x, y)));
        let mut mesh = egui::Mesh::with_texture(tex.id());
        for (c, uv) in corners.iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
            mesh.vertices.push(egui::epaint::Vertex { pos: *c, uv: egui::pos2(uv.0, uv.1), color: Color32::WHITE });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(egui::Shape::mesh(mesh));
    }
}
