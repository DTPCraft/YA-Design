//! The Canales palette (Pixel): the chosen picture's channels — its colour model's (red, green
//! and blue; cyan, magenta, yellow and black...), its transparency (alfa) and its own channels —
//! each with a small picture of it and a checkbox. The channels checked show on the Lienzo (one
//! alone in greys, several in their colours) and are the ones brushes, pixel commands, Imagen ›
//! Ajustes and the Filtro menu change; under each one, the live effects that change it. Below the
//! list: a new channel, mixing channels, a selection from them, inverting them, a layer made of
//! them, and taking away the picture's own channels. Opened from Imagen › Canales or the
//! picture's menu; its tab sits right after Capas.

use crate::app::App;
use crate::model::*;
use crate::pixfx::{self, extra_bit, Live, Space, ALPHA};
use crate::theme::Tip;
use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Vec2};
use tiny_skia::Pixmap;

/// What the palette shows and keeps.
#[derive(Default)]
pub struct ChannelsUi {
    /// The palette's tab is shown (opened from Imagen › Canales or the picture's menu).
    pub open: bool,
    /// The channels checked, for one picture: its id and their bits (src/pixfx.rs); None: all
    /// its colour channels and its alpha.
    pub checked: Option<(u64, u32)>,
    /// What the brush stroke under way paints (src/pixfx.rs).
    pub stroke: Option<pixfx::StrokeTo>,
    /// Small pictures of the rows, for (picture, document state).
    thumbs: Option<(u64, u64, Vec<egui::TextureHandle>)>,
    /// The channels checked, over the picture on the Lienzo, for (picture, document state, bits).
    view: Option<(u64, u64, u32, egui::TextureHandle)>,
    /// The own channel being renamed: picture, channel, its name so far.
    renaming: Option<(u64, usize, String)>,
}

/// What the channels in `mask` of a picture (`pm` as it shows, its own channels `ex` with their
/// colours, of space `sp`) look like, unpremultiplied: one alone in greys (ink dark for CMYK),
/// several in their colours, all of them as the picture; its own channels shown with colour
/// channels lie over them in their colour where they're dark.
pub fn view_rgba(pm: &Pixmap, ex: &[Vec<u8>], colors: &[Rgba], mask: u32, sp: &Space) -> Vec<[u8; 4]> {
    let (w, h) = (pm.width(), pm.height());
    let len = (w * h) as usize;
    let n = sp.model.count();
    let all = (1u32 << n) - 1;
    let colours = mask & all;
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let grey = |v: &[f32]| v.iter().map(|x| [q(*x), q(*x), q(*x), 255]).collect::<Vec<[u8; 4]>>();
    let mut out: Vec<[u8; 4]> = if colours == all {
        pm.pixels().iter().map(|p| crate::raster::unpremul(*p)).map(|c| [q(c[0]), q(c[1]), q(c[2]), q(c[3])]).collect()
    } else if colours != 0 {
        let ch = pixfx::split(pm, sp);
        if colours.count_ones() == 1 {
            let k = colours.trailing_zeros() as usize;
            let v: Vec<f32> = if sp.model == pixfx::Model::Cmyk { ch.c[k].iter().map(|x| 1.0 - x).collect() } else { ch.c[k].clone() };
            grey(&v)
        } else {
            let c: Vec<Vec<f32>> = ch.c.iter().enumerate().map(|(k, v)| if colours & (1 << k) != 0 { v.clone() } else { vec![sp.model.neutral(k); len] }).collect();
            let shown = pixfx::join(&pixfx::Chans { w, h, c, a: vec![1.0; len] }, sp);
            shown.pixels().iter().map(|p| [p.red(), p.green(), p.blue(), 255]).collect()
        }
    } else if mask & ALPHA != 0 {
        pm.pixels().iter().map(|p| [p.alpha(), p.alpha(), p.alpha(), 255]).collect()
    } else if let Some(i) = (0..ex.len()).find(|i| mask & extra_bit(*i) != 0) {
        ex[i].iter().map(|v| [*v, *v, *v, 255]).collect()
    } else {
        vec![[0, 0, 0, 255]; len]
    };
    // Own channels over the others, in their colour where they're dark (the first one alone is
    // shown in greys).
    let alone = colours == 0 && mask & ALPHA == 0;
    let first = (0..ex.len()).find(|i| mask & extra_bit(*i) != 0);
    for (i, v) in ex.iter().enumerate() {
        if mask & extra_bit(i) == 0 || (alone && Some(i) == first) {
            continue;
        }
        let c = colors.get(i).copied().unwrap_or(Rgba::hex(0xFF3B30));
        let tint = [c.r * 255.0, c.g * 255.0, c.b * 255.0];
        for (o, x) in out.iter_mut().zip(v.iter()) {
            let k = 0.5 * (1.0 - *x as f32 / 255.0);
            for j in 0..3 {
                o[j] = (o[j] as f32 * (1.0 - k) + tint[j] * k).round() as u8;
            }
            o[3] = o[3].max((k * 255.0) as u8);
        }
    }
    out
}

/// A picture's pixels as they show and its own channels, at most `max` pixels across.
fn shown_small(n: &Node, p: &PixelData, max: u32) -> (Pixmap, Vec<Vec<u8>>) {
    let full = pixfx::shown(n, p);
    let (w, h) = (full.width().max(1), full.height().max(1));
    let s = (max as f64 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1));
    let pm = if (tw, th) == (w, h) { (*full).clone() } else { crate::raster::resample(&full, tw, th) };
    let ex = pixfx::shown_extras(n, p).into_iter().map(|v| pixfx::Plane::from_vec(w, h, v).fit(tw, th).to_vec()).collect();
    (pm, ex)
}

/// An image for egui of straight RGBA pixels `w` × `h`.
fn image(px: &[[u8; 4]], w: u32, h: u32) -> egui::ColorImage {
    let bytes: Vec<u8> = px.iter().flatten().copied().collect();
    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &bytes)
}

/// The colours of a picture's own channels.
fn extra_colors(n: &Node) -> Vec<Rgba> {
    n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.color).collect()).unwrap_or_default()
}

/// A mask's own-channel bits with channels `gone` taken out (those after them move up).
fn without_extras(mask: u32, gone: &[usize]) -> u32 {
    let mut out = mask & !(!0u32 << 5);
    let mut to = 0;
    for i in 0..pixfx::MAX_EXTRA {
        if gone.contains(&i) {
            continue;
        }
        if mask & extra_bit(i) != 0 {
            out |= extra_bit(to);
        }
        to += 1;
    }
    out
}

/// One row of the palette: what it stands for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Row {
    /// The whole picture (its colour channels and alpha).
    All,
    Colour(usize),
    Alpha,
    Own(usize),
}

/// The channels checked after row `r` (its bit `bit`) is checked (`on`) or not, from `mask`
/// (`full`: the whole picture). A colour channel left out of the whole picture leaves its alpha
/// out too (the others are changed, its transparency kept); every colour channel checked again is
/// the whole picture again.
pub(crate) fn toggled(mask: u32, r: Row, bit: u32, on: bool, full: u32) -> u32 {
    let colours = full & !ALPHA;
    match r {
        Row::All if on => mask | full,
        // Its own channels checked stay alone; else its alpha.
        Row::All => match mask & !full {
            0 => ALPHA,
            rest => rest,
        },
        Row::Colour(_) if on => {
            let m = mask | bit;
            if m & colours == colours {
                m | ALPHA
            } else {
                m
            }
        }
        Row::Colour(_) if mask & full == full => match mask & !bit & !ALPHA {
            0 => mask & !bit,
            m => m,
        },
        _ if on => mask | bit,
        _ => mask & !bit,
    }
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
        let id = self.channel_pic()?;
        let page = tab.page_of(id)?;
        match &tab.doc.get(id)?.kind {
            Kind::Pixel(p) => Some((id, page, p.clone())),
            _ => None,
        }
    }

    /// The channels checked for picture `id` of space `sp`.
    fn checked_of(&self, id: u64, sp: &Space) -> u32 {
        match self.channels.checked {
            Some((p, m)) if p == id => m,
            _ => pixfx::full_mask(sp),
        }
    }

    /// The Canales palette: the chosen picture's channels, their effects and what can be done with
    /// the channels checked.
    pub(crate) fn channels_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let info = self.channel_pic().and_then(|id| self.tab()?.doc.get(id).map(|n| (n.name.clone(), pixfx::space_of(n))));
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, &pal, "x", 18.0, false, "Cerrar los canales").clicked() {
                    self.channels.open = false;
                    self.channels.checked = None;
                    self.left_tab = 0;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if let Some((name, sp)) = &info {
                        ui.add(egui::Label::new(RichText::new(name).font(crate::theme::semibold(13.0)).color(pal.ink)).truncate()).tip(sp.label());
                    }
                });
            });
        });
        let Some((id, _page, p)) = self.channel_picture() else {
            crate::theme::empty_state(ui, &pal, "Elige una imagen en el Lienzo.", "Sus canales de color aparecen aquí.");
            return;
        };
        let Some(node) = self.tab().and_then(|t| t.doc.get(id)).cloned() else { return };
        let sp = pixfx::space_of(&node);
        if let Some((_, sp)) = &info {
            ui.label(RichText::new(sp.label()).size(11.0).color(pal.muted));
        }
        ui.add_space(2.0);
        let cnt = sp.model.count();
        let extras: Vec<String> = node.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        let fx: Vec<Live> = node.pixfx.as_deref().map(|x| x.fx.clone()).unwrap_or_default();
        let full = pixfx::full_mask(&sp);
        let mask = self.checked_of(id, &sp);
        // The rows: the whole picture (with more than one colour channel), each colour channel,
        // the alpha, the picture's own channels.
        let mut rows: Vec<Row> = vec![];
        if cnt > 1 {
            rows.push(Row::All);
        }
        rows.extend((0..cnt).map(Row::Colour));
        rows.push(Row::Alpha);
        rows.extend((0..extras.len()).map(Row::Own));
        let row_mask = |r: Row| match r {
            Row::All => full,
            Row::Colour(k) => 1 << k,
            Row::Alpha => ALPHA,
            Row::Own(i) => extra_bit(i),
        };
        // Their small pictures, made again when the picture changes.
        let rev = self.tab().map(|t| t.rev).unwrap_or(0);
        if self.channels.thumbs.as_ref().map(|t| (t.0, t.1, t.2.len())) != Some((id, rev, rows.len())) {
            let (small, ex) = shown_small(&node, &p, 96);
            let colors = extra_colors(&node);
            let ctx = ui.ctx().clone();
            let thumbs = rows.iter().enumerate().map(|(k, r)| ctx.load_texture(format!("canal-{k}"), image(&view_rgba(&small, &ex, &colors, row_mask(*r), &sp), small.width(), small.height()), egui::TextureOptions::LINEAR)).collect();
            self.channels.thumbs = Some((id, rev, thumbs));
        }
        let thumbs: Vec<egui::TextureHandle> = self.channels.thumbs.as_ref().map(|t| t.2.clone()).unwrap_or_default();
        let mut set: Option<u32> = None;
        let mut fx_cmd: Option<(usize, pixfx::RowCmd)> = None;
        let mut rename_done: Option<(usize, String)> = None;
        let mut dup: Option<(usize, String)> = None;
        let mut gone: Option<usize> = None;
        let last = fx.len().saturating_sub(1);
        for (k, r) in rows.iter().enumerate() {
            let bit = row_mask(*r);
            let (rr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
            let on = if *r == Row::All { mask & full == full } else { mask & bit != 0 };
            let mixed = *r == Row::All && !on && mask & full != 0;
            if on {
                ui.painter().rect_filled(rr, CornerRadius::same(6), pal.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(rr, CornerRadius::same(6), pal.hover);
            }
            // Its checkbox, before its picture.
            let cr = Rect::from_center_size(egui::pos2(rr.left() + 12.0, rr.center().y), Vec2::splat(crate::theme::CHECK_SIZE + 4.0));
            let mut tick = on;
            let check = ui.put(cr, crate::theme::Check::new(&mut tick, "").mixed(mixed)).tip(match r {
                Row::All => "Todos los canales de color",
                _ => "Marcado: se ve y se edita",
            });
            if check.changed() {
                set = Some(toggled(mask, *r, bit, tick, full));
            }
            if let Some(t) = thumbs.get(k) {
                let sz = t.size_vec2();
                let fit = (52.0 / sz.x).min(32.0 / sz.y);
                let tr = Rect::from_center_size(egui::pos2(rr.left() + 54.0, rr.center().y), sz * fit);
                if *r == Row::All {
                    crate::theme::checker(ui.painter(), tr, 4.0);
                }
                ui.painter().image(t.id(), tr, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
            let name = match r {
                Row::All => sp.model.short().to_string(),
                Row::Colour(c) => sp.model.channels()[*c].to_string(),
                Row::Alpha => "Alfa".to_string(),
                Row::Own(i) => extras[*i].clone(),
            };
            let name_x = rr.left() + 88.0;
            let renaming = match (&self.channels.renaming, r) {
                (Some((pid, i, _)), Row::Own(j)) => *pid == id && i == j,
                _ => false,
            };
            if renaming {
                let mut s = self.channels.renaming.as_ref().map(|x| x.2.clone()).unwrap_or_default();
                let tr = Rect::from_min_max(egui::pos2(name_x - 2.0, rr.center().y - 10.0), egui::pos2(rr.right() - 6.0, rr.center().y + 10.0));
                let te = ui.put(tr, egui::TextEdit::singleline(&mut s).font(egui::FontId::proportional(12.5)));
                te.request_focus();
                if let Some(x) = self.channels.renaming.as_mut() {
                    x.2 = s.clone();
                }
                if te.lost_focus() {
                    if let Row::Own(i) = r {
                        rename_done = Some((*i, s));
                    }
                }
            } else {
                let font = egui::FontId::proportional(12.5);
                let shown = pixfx::fit_text(ui, &name, &font, (rr.right() - 8.0 - name_x).max(12.0));
                ui.painter().text(egui::pos2(name_x, rr.center().y), egui::Align2::LEFT_CENTER, shown, font, pal.ink);
            }
            let tip = match r {
                Row::All => "La imagen entera: todos sus canales",
                Row::Own(_) => "Ver y editar solo este canal (⇧ clic: añadirlo). Doble clic: cambiar su nombre",
                _ => "Ver y editar solo este canal (⇧ clic: añadirlo a los marcados)",
            };
            let resp = resp.tip(crate::keys::os(tip));
            if resp.double_clicked() {
                if let Row::Own(i) = r {
                    self.channels.renaming = Some((id, *i, name.clone()));
                }
            } else if resp.clicked() && !check.clicked() {
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                set = Some(match (r, add) {
                    (Row::All, _) => full,
                    (_, true) => toggled(mask, *r, bit, !on, full),
                    (_, false) => bit,
                });
            }
            // Its menu: a copy of it as a channel of the picture's own; renaming or taking away
            // one of those.
            if *r != Row::All {
                resp.context_menu(|ui| {
                    if ui.add_enabled(extras.len() < pixfx::MAX_EXTRA, egui::Button::new("Duplicar canal")).clicked() {
                        let src = match r {
                            Row::Colour(c) => *c,
                            Row::Own(i) => cnt + 1 + *i,
                            _ => cnt,
                        };
                        dup = Some((src, name.clone()));
                        ui.close();
                    }
                    if let Row::Own(i) = r {
                        if ui.button("Cambiar nombre").clicked() {
                            self.channels.renaming = Some((id, *i, name.clone()));
                            ui.close();
                        }
                        if ui.button("Eliminar canal").clicked() {
                            gone = Some(*i);
                            ui.close();
                        }
                    }
                });
            }
            // Its live effects: those of the whole picture (all its colour channels) under the
            // first row, those kept to some channels under each of them.
            let colours = full & !ALPHA;
            let whole = |c: u32| c == 0 || c & colours == colours;
            for (e_k, e) in fx.iter().enumerate().rev() {
                let here = match r {
                    Row::All => whole(e.chans),
                    Row::Colour(_) if cnt == 1 => whole(e.chans),
                    Row::Colour(_) | Row::Alpha => !whole(e.chans) && e.chans & bit != 0,
                    Row::Own(_) => e.chans & bit != 0,
                };
                if here {
                    let tag = pixfx::chans_label(e.chans, &sp, &extras);
                    if let Some(c) = self.live_row(ui, e, 1, &tag, e_k == last, e_k == 0) {
                        fx_cmd = Some((e_k, c));
                    }
                }
            }
        }
        if let Some(m) = set {
            // Nothing checked is all of them again.
            let m = if m == 0 { full } else { m };
            self.channels.checked = (m != full).then_some((id, m));
        }
        if let Some((i, name)) = rename_done {
            self.channels.renaming = None;
            let name = name.trim().to_string();
            if !name.is_empty() {
                self.edit("Cambiar nombre del canal", |t| {
                    if let Some(c) = t.doc.get_mut(id).and_then(|n| n.pixfx.as_deref_mut()).and_then(|x| x.extra.get_mut(i)) {
                        c.name = name;
                    }
                });
            }
        }
        if let Some((k, c)) = fx_cmd {
            self.live_cmd(id, k, c);
        }
        if let Some((src, name)) = dup {
            let mut w = vec![0.0; cnt + 1 + extras.len()];
            if let Some(x) = w.get_mut(src) {
                *x = 100.0;
            }
            self.mix_channels(id, usize::MAX, &w, 0.0, &format!("{name} copia"));
        }
        if let Some(i) = gone {
            self.delete_channels(id, &[i]);
        }
        ui.add_space(6.0);
        // What can be done with the channels checked (some of them, not all).
        let mask = self.checked_of(id, &sp);
        let some = mask != full;
        let own: Vec<usize> = (0..extras.len()).filter(|i| mask & extra_bit(*i) != 0).collect();
        let now = ui.input(|i| i.time);
        let gap = 2.0;
        let size = ((ui.available_width() - gap * 5.0) / 6.0).floor().clamp(18.0, 26.0);
        let buttons: [(&str, &str, bool); 6] = [
            ("plus", "Nuevo canal (de la selección de píxeles, si la hay)", extras.len() < pixfx::MAX_EXTRA),
            ("blend", "Mezclar canales…", true),
            ("square-dashed", "Selección desde los canales marcados: claros, del todo; grises, en parte", true),
            ("contrast", "Invertir los canales marcados (dentro de la selección, si la hay)", some),
            ("copy", "Duplicar como capa: una capa nueva con los canales marcados", some),
            ("trash-2", "Eliminar los canales propios marcados", !own.is_empty()),
        ];
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (k, (icon, tip, on)) in buttons.iter().enumerate() {
                if ui.add_enabled_ui(*on, |ui| crate::theme::icon_button(ui, &pal, icon, size, false, tip)).inner.clicked() {
                    clicked = Some(k);
                }
            }
        });
        match clicked {
            Some(0) => self.new_channel(id),
            Some(1) => self.open_mix(),
            Some(2) => self.channel_selection(id, mask, now),
            Some(3) => self.pixel_op_on(id, "Invertir canal", &|pm| crate::filters::apply_adj(pm, &Adj::Invert, 1.0, None)),
            Some(4) => self.channel_to_layer(id, mask),
            Some(5) => self.delete_channels(id, &own),
            _ => {}
        }
    }

    /// What channels `mask` of picture `id` look like, on its pixel grid (straight RGBA).
    fn channels_full(&self, id: u64, mask: u32) -> Option<(Vec<[u8; 4]>, u32, u32, PixelData)> {
        let n = self.tab()?.doc.get(id)?;
        let Kind::Pixel(p) = &n.kind else { return None };
        let sp = pixfx::space_of(n);
        let pm = pixfx::shown(n, p);
        let ex = pixfx::shown_extras(n, p);
        let px = view_rgba(&pm, &ex, &extra_colors(n), mask, &sp);
        Some((px, pm.width(), pm.height(), p.clone()))
    }

    /// A pixel selection from channels `mask` of picture `id`: their light parts chosen.
    fn channel_selection(&mut self, id: u64, mask: u32, now: f64) {
        let Some((px, w, _h, p)) = self.channels_full(id, mask) else { return };
        let Some(tab) = self.tab() else { return };
        let Some(page) = tab.page_of(id) else { return };
        let pg = tab.pages()[page].clone();
        let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let mut s = crate::raster::Selection::empty(page, pg.w, pg.h, scale);
        let inv = p.xf.a().inverse();
        let h = px.len() as u32 / w.max(1);
        for y in 0..s.h {
            for x in 0..s.w {
                let q = inv * kurbo::Point::new((x as f64 + 0.5) / scale, (y as f64 + 0.5) / scale);
                if q.x >= 0.0 && q.y >= 0.0 && (q.x as u32) < w && (q.y as u32) < h {
                    let c = px[(q.y as u32 * w + q.x as u32) as usize];
                    let l = crate::raster::luma([c[0] as f32, c[1] as f32, c[2] as f32]) * c[3] as f32 / 255.0;
                    s.data[(y * s.w + x) as usize] = l.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        if let Some(t) = self.tab_mut() {
            t.psel = Some(s);
        }
        self.notify("Selección desde los canales marcados.", now);
    }

    /// A new layer with channels `mask` of picture `id` as they show, over it, chosen.
    fn channel_to_layer(&mut self, id: u64, mask: u32) {
        let Some((px, w, h, p)) = self.channels_full(id, mask) else { return };
        let Some(page) = self.tab().and_then(|t| t.page_of(id)) else { return };
        let Some(mut pm) = Pixmap::new(w.max(1), h.max(1)) else { return };
        for (o, c) in pm.pixels_mut().iter_mut().zip(px.iter()) {
            *o = tiny_skia::ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply();
        }
        let label = self.tab().and_then(|t| t.doc.get(id)).map(|n| {
            let sp = pixfx::space_of(n);
            let extras: Vec<String> = n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
            pixfx::chans_label(mask, &sp, &extras)
        });
        let name = format!("Canal {}", label.unwrap_or_default().to_lowercase());
        self.edit("Duplicar canal", |t| {
            let nid = t.doc.new_id();
            let node = Node::new(nid, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: p.xf, source: None }));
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

    /// A new channel of picture `id`'s own: the pixel selection over it, or empty (black); it shows
    /// checked alone, to paint on.
    fn new_channel(&mut self, id: u64) {
        let Some((w, h, xf, k)) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| match &n.kind {
            Kind::Pixel(p) => Some((p.raster.w(), p.raster.h(), p.xf.a(), n.pixfx.as_deref().map(|x| x.extra.len()).unwrap_or(0))),
            _ => None,
        }) else {
            return;
        };
        if k >= pixfx::MAX_EXTRA {
            return;
        }
        let sel = self.tab().and_then(|t| t.psel.clone());
        let data: Vec<u8> = match &sel {
            Some(s) => (0..w * h)
                .map(|i| {
                    let q = xf * kurbo::Point::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                    (s.at_pt(q.x, q.y) * 255.0).round() as u8
                })
                .collect(),
            None => vec![0; (w * h) as usize],
        };
        let used: Vec<String> = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.pixfx.as_deref()).map(|x| x.extra.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        let name = (1..).map(|i| format!("Canal {i}")).find(|n| !used.contains(n)).unwrap_or_default();
        self.edit("Nuevo canal", |t| {
            if let Some(n) = t.doc.get_mut(id) {
                pixfx::extra_mut(n).extra.push(pixfx::ExtraChan { name, plane: pixfx::Plane::from_vec(w, h, data), color: Rgba::hex(0xFF3B30) });
            }
        });
        self.channels.checked = Some((id, extra_bit(k)));
    }

    /// Picture `id`'s own channels `gone` taken away (their effects' channels follow).
    fn delete_channels(&mut self, id: u64, gone: &[usize]) {
        if gone.is_empty() {
            return;
        }
        let gone = gone.to_vec();
        self.edit(if gone.len() == 1 { "Eliminar canal" } else { "Eliminar canales" }, |t| {
            if let Some(n) = t.doc.get_mut(id) {
                if let Some(x) = n.pixfx.as_deref_mut() {
                    let mut i = 0;
                    x.extra.retain(|_| {
                        i += 1;
                        !gone.contains(&(i - 1))
                    });
                    // Effects on those channels alone go with them; the others keep theirs.
                    x.fx.retain_mut(|e| {
                        if e.chans == 0 {
                            return true;
                        }
                        e.chans = without_extras(e.chans, &gone);
                        e.chans != 0
                    });
                }
                pixfx::tidy(n);
            }
        });
        if let Some((p, m)) = self.channels.checked {
            if p == id {
                let m = without_extras(m, &gone);
                self.channels.checked = (m != 0).then_some((id, m));
            }
        }
    }

    /// On the Lienzo, while some channels are checked (not all): those channels over the picture
    /// where it lies (one alone in greys, several in their colours).
    pub(crate) fn paint_channel_view(&mut self, painter: &egui::Painter, view: Rect) {
        if !self.channels.open {
            return;
        }
        let Some((id, page, p)) = self.channel_picture() else { return };
        let Some(node) = self.tab().and_then(|t| t.doc.get(id)).cloned() else { return };
        let sp = pixfx::space_of(&node);
        let mask = self.checked_of(id, &sp);
        if mask == pixfx::full_mask(&sp) {
            return;
        }
        let rev = self.tab().map(|t| t.rev).unwrap_or(0);
        if self.channels.view.as_ref().map(|v| (v.0, v.1, v.2)) != Some((id, rev, mask)) {
            let (small, ex) = shown_small(&node, &p, 2048);
            let px = view_rgba(&small, &ex, &extra_colors(&node), mask, &sp);
            let tex = painter.ctx().load_texture("canal-vista", image(&px, small.width(), small.height()), egui::TextureOptions::LINEAR);
            self.channels.view = Some((id, rev, mask, tex));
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
