//! Font mode's new cards (their logic is in src/fontmore.rs): «Espaciado», «Interletrado» with its
//! live line of text, «Características OpenType», «Letras acentuadas», «Importar un dibujo (SVG)»
//! and the preview with its window for any text at any size.

use crate::app::App;
use crate::fontmode::FontProject;
use crate::fontmore::*;
use crate::model::*;
use crate::theme::{fit_button, fit_label, fit_num, Tip};
use eframe::egui::{self, Color32, RichText, Vec2};
use kurbo::Shape;
use std::collections::HashMap;

/// Whether a capture asked for this card open (YADESIGN_TEST=m2-font-<name>); the check that
/// everything fits (YADESIGN_TEST=overflow) opens them all.
fn test_open(name: &str) -> bool {
    std::env::var("YADESIGN_TEST").is_ok_and(|t| t == "overflow" || t.starts_with(&format!("m2-font-{name}")))
}

/// What the cards ask for that changes the Lienzos (done once the cards are drawn).
#[derive(Clone, Debug)]
pub enum FontAct {
    SetBearings { page: u64, lsb: f64, rsb: f64 },
    Center(u64),
    AutoSpace { only: Option<u64>, air: f64 },
    MakeLigatures,
    MakeSmallCaps,
    MakeVariant { page: u64, tag: String },
    BuildAccents { spanish: bool, redo: bool },
    DrawMarks,
    ImportSvg { page: u64, bytes: Vec<u8>, fit: FitTo, replace: bool },
}

fn hash64<T: std::hash::Hash>(v: &T) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// What of the font changes how text looks in it (kerning, features and metrics), as a number.
fn fp_key(fp: &FontProject) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (a, b, v) in &fp.kerning {
        a.hash(&mut h);
        b.hash(&mut h);
        v.to_bits().hash(&mut h);
    }
    for f in &fp.features {
        f.hash(&mut h);
    }
    for v in [fp.upm, fp.ascender, fp.descender, fp.x_height, fp.cap_height, fp.line_gap] {
        v.to_bits().hash(&mut h);
    }
    h.finish()
}

/// A picture drawn by `draw` into a pixmap, kept while `key` stays the same.
fn cached_tex(ctx: &egui::Context, id: &'static str, key: u64, w: u32, h: u32, bg: Rgba, draw: impl FnOnce(&mut tiny_skia::Pixmap)) -> Option<egui::TextureHandle> {
    let k = egui::Id::unique(("font-more-tex", id));
    let cached: Option<(u64, egui::TextureHandle)> = ctx.data(|d| d.get_temp(k));
    if let Some((ck, t)) = cached {
        if ck == key {
            return Some(t);
        }
    }
    let mut pm = tiny_skia::Pixmap::new(w.max(2), h.max(2))?;
    pm.fill(crate::render::skia_color(bg));
    draw(&mut pm);
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let t = ctx.load_texture(format!("font-more-{id}"), img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(k, (key, t.clone())));
    Some(t)
}

/// The widths of a row of fields each with its name before it: the names' widths and the fields'.
fn row_w(ui: &egui::Ui, names: &[&str]) -> (Vec<f32>, f32) {
    let lws: Vec<f32> = names.iter().map(|t| crate::theme::text_w(ui, t, 12.0).ceil() + 4.0).collect();
    let n = names.len().max(1);
    let gap = 6.0;
    let w = ((ui.available_width() - lws.iter().sum::<f32>() - gap * (2 * n - 1) as f32) / n as f32).floor().max(30.0);
    (lws, w)
}

/// A number field in font units, `w` wide; true when it changed.
fn units_field(ui: &mut egui::Ui, w: f32, v: &mut f64, lo: f64, hi: f64) -> bool {
    fit_num(ui, w, |ui| crate::theme::num_field!(ui, v, lo..=hi, ui.add(crate::units::Num::new(v).range(lo..=hi).speed(1.0).max_decimals(0)))).changed()
}

/// A button `w` wide that is dimmed (with the reason as its help) when it can't act.
fn button(ui: &mut egui::Ui, w: f32, label: &str, enabled: bool, tip: &str, why: &str) -> bool {
    let r = ui.add_enabled_ui(enabled, |ui| fit_button(ui, w, label)).inner;
    let r = if enabled { r.tip(tip.to_string()) } else { r.on_disabled_hover_text(why.to_string()) };
    r.clicked()
}

/// Two buttons side by side, each half the room.
fn half(ui: &egui::Ui) -> f32 {
    ((ui.available_width() - 6.0) / 2.0).floor().max(40.0)
}

fn full() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

// ---------------------------------------------------------------------------------------------
// What the cards ask for

impl App {
    /// Does what a card asked for (each one step of the history).
    pub(crate) fn font_act(&mut self, a: FontAct) {
        let now = self.graph.now;
        match a {
            FontAct::SetBearings { page, lsb, rsb } => self.live_edit("Espaciado del glifo", |t| {
                set_bearings(&mut t.doc, page, lsb, rsb);
            }),
            FontAct::Center(page) => self.edit("Centrar el glifo", |t| {
                center_glyph(&mut t.doc, page);
            }),
            FontAct::AutoSpace { only, air } => {
                let mut n = 0;
                self.edit("Espaciado automático", |t| n = auto_space(&mut t.doc, air, only));
                self.notify(if n == 1 { "Espaciado automático: 1 glifo.".to_string() } else { format!("Espaciado automático: {n} glifos.") }, now);
            }
            FontAct::MakeLigatures => {
                let mut res = (vec![], vec![]);
                self.edit("Crear ligaduras", |t| res = make_ligatures(&mut t.doc));
                let (made, missing) = res;
                if made.is_empty() {
                    self.drop_step();
                    self.notify(if missing.is_empty() { "Las ligaduras ya están creadas.".to_string() } else { format!("Faltan por dibujar: {}.", missing.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", ")) }, now);
                } else {
                    self.notify(format!("Ligaduras creadas: {}. Su dibujo son las letras juntas, para que lo pulas.", made.join(", ")), now);
                }
            }
            FontAct::MakeSmallCaps => {
                let mut n = 0;
                self.edit("Crear versalitas", |t| n = make_small_caps(&mut t.doc));
                if n == 0 {
                    self.drop_step();
                    self.notify("No hay mayúsculas dibujadas que convertir (o las versalitas ya existen).", now);
                } else {
                    self.notify(format!("Versalitas creadas: {n}. Son las mayúsculas reducidas; ajusta su trazo a mano."), now);
                }
            }
            FontAct::MakeVariant { page, tag } => {
                let mut res: Result<String, String> = Err(String::new());
                self.edit("Crear variante", |t| {
                    let g = t.doc.font.as_deref().and_then(|f| glyph_of_page(f, page));
                    res = match g {
                        Some(g) => make_variant(&mut t.doc, g, &tag),
                        None => Err("Elige un glifo.".into()),
                    };
                });
                match res {
                    Ok(name) => {
                        // Straight to the new glyph, to draw it.
                        if let Some(t) = self.tab_mut() {
                            let id = t.doc.font.as_deref().and_then(|f| glyph_named(f, &name).map(|g| f.glyphs[g].page));
                            if let Some(pi) = id.and_then(|id| t.doc.pages.iter().position(|p| p.id == id)) {
                                t.page = pi;
                                t.need_fit = true;
                            }
                        }
                        self.notify(format!("Variante «{name}» creada: dibújala y la fuente la usará con la característica."), now);
                    }
                    Err(e) => {
                        self.drop_step();
                        self.notify(e, now);
                    }
                }
            }
            FontAct::BuildAccents { spanish, redo } => {
                let mut rep = AccentReport::default();
                self.edit("Letras acentuadas", |t| rep = build_accents(&mut t.doc, spanish, redo));
                if rep.built.is_empty() {
                    self.drop_step();
                    self.notify(if rep.missing.is_empty() { "No hay letras acentuadas por construir.".to_string() } else { format!("No se pudo: falta dibujar {}.", rep.missing.join(", ")) }, now);
                } else {
                    let list: String = rep.built.iter().collect();
                    self.notify(format!("Letras construidas: {list}{}", if rep.missing.is_empty() { String::new() } else { format!(" · falta dibujar {}", rep.missing.join(", ")) }), now);
                }
            }
            FontAct::DrawMarks => {
                let mut done = vec![];
                self.edit("Dibujar las marcas", |t| done = draw_marks(&mut t.doc));
                if done.is_empty() {
                    self.drop_step();
                    self.notify("Las marcas ya están dibujadas.", now);
                } else {
                    let list: String = done.iter().collect();
                    self.notify(format!("Marcas dibujadas: {list}. Son formas sencillas: cámbialas por las tuyas."), now);
                }
            }
            FontAct::ImportSvg { page, bytes, fit, replace } => {
                let mut res: Result<usize, String> = Err(String::new());
                self.edit("Importar un SVG en el glifo", |t| {
                    let g = t.doc.font.as_deref().and_then(|f| glyph_of_page(f, page));
                    res = match g {
                        Some(g) => import_svg(&mut t.doc, g, &bytes, fit, replace),
                        None => Err("Elige un glifo.".into()),
                    };
                });
                match res {
                    Ok(n) => self.notify(format!("SVG colocado en el glifo ({n} forma{}).", if n == 1 { "" } else { "s" }), now),
                    Err(e) => {
                        self.drop_step();
                        self.notify(format!("No se pudo importar el SVG: {e}"), now);
                    }
                }
            }
        }
    }

    /// Takes away the history step of an action that ended up changing nothing.
    fn drop_step(&mut self) {
        if let Some(t) = self.tab_mut() {
            if t.undo() {
                t.redo.clear();
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Espaciado

    /// «Espaciado»: the side bearings of the glyph in view and the automatic spacing.
    pub(crate) fn font_spacing_card(&mut self, ui: &mut egui::Ui, fp: &FontProject, acts: &mut Vec<FontAct>) {
        let pal = self.pal;
        let Some(tab) = self.tab() else { return };
        let page = tab.pages().get(tab.page).map(|p| p.id);
        let cur = page.and_then(|id| glyph_of_page(fp, id));
        let any = has_drawing(&tab.doc);
        let key = egui::Id::unique("font-more-air");
        let mut air: f64 = ui.data(|d| d.get_temp(key)).unwrap_or((fp.upm * 0.07).round());
        crate::theme::fold_section(ui, &pal, "font-spacing", "Espaciado", test_open("spacing"), |ui| {            let info = cur.and_then(|g| {
                let o = outline_of(&tab.doc, fp, g);
                (!o.elements().is_empty()).then(|| {
                    let b = o.bounding_box();
                    (g, b.x0, b.x1, advance_of(&tab.doc, fp, g))
                })
            });
            match (info, page) {
                (Some((g, x0, x1, adv)), Some(page)) => {
                    ui.label(RichText::new(format!("«{}» · {} · avance {adv:.0}", glyph_text(fp, g), fp.glyphs[g].name)).size(11.5).color(pal.muted));
                    let (mut lsb, mut rsb) = (x0, adv - x1);
                    let (lws, w) = row_w(ui, &["Izq.", "Der."]);
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        fit_label(ui, lws[0], "Izq.").on_hover_text("El espacio entre el borde izquierdo del Lienzo y el dibujo");
                        changed |= units_field(ui, w, &mut lsb, -2000.0, 4000.0);
                        fit_label(ui, lws[1], "Der.").on_hover_text("El espacio entre el dibujo y el borde derecho del Lienzo");
                        changed |= units_field(ui, w, &mut rsb, -2000.0, 4000.0);
                    });
                    if changed {
                        acts.push(FontAct::SetBearings { page, lsb, rsb });
                    }
                }
                _ => crate::theme::empty_state(ui, &pal, "Este glifo no tiene dibujo", "Dibuja el glifo para ver y ajustar el espacio a cada lado."),
            }
            let w = half(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if button(ui, w, "Centrar", info.is_some(), "Reparte el espacio sobrante a los dos lados del dibujo", "El glifo no tiene dibujo") {
                    if let Some(p) = page {
                        acts.push(FontAct::Center(p));
                    }
                }
                if button(ui, w, "Espaciar este", info.is_some(), "Mide la forma de este glifo y le da el espaciado automático", "El glifo no tiene dibujo") {
                    if let Some(p) = page {
                        acts.push(FontAct::AutoSpace { only: Some(p), air });
                    }
                }
            });
            crate::theme::pslider(ui, "Aire", &mut air, 10.0..=250.0, "", 0, false).tip("El espacio de partida junto a un trazo recto, en unidades de la fuente");
            if button(ui, ui.available_width(), "Espaciar todos los glifos", any, "Da a cada glifo con dibujo su espaciado automático, con el aire de arriba", "Aún no hay nada dibujado") {
                acts.push(FontAct::AutoSpace { only: None, air });
            }
        });
        ui.data_mut(|d| d.insert_temp(key, air));
    }

    // -----------------------------------------------------------------------------------------
    // Interletrado

    /// «Interletrado»: a pair of letters at large size with its value, the text of the preview with
    /// the pair marked, the pairs the text has, the ones already set, and a suggested value.
    pub(crate) fn font_kerning_card(&mut self, ui: &mut egui::Ui, fp: &mut FontProject) {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let key = egui::Id::unique("font-more-kern");
        let mut st: KernUi = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let Some(tab) = self.tab() else { return };
        let (doc, rev) = (&tab.doc, tab.rev);
        crate::theme::fold_section(ui, &pal, "font-kerning", "Interletrado", test_open("kerning"), |ui| {            if st.a.is_empty() && st.b.is_empty() {
                (st.a, st.b) = first_pair(fp);
            }
            let adv = advances(doc, fp);
            let ga = st.a.chars().next().and_then(|c| glyph_of_char(fp, c));
            let gb = st.b.chars().next().and_then(|c| glyph_of_char(fp, c));
            let kv = match (ga, gb) {
                (Some(a), Some(b)) => kern_of(fp, &fp.glyphs[a].name, &fp.glyphs[b].name),
                _ => 0.0,
            };
            let fk = fp_key(fp);
            // The pair, large, with the edges of each letter's advance and the value.
            let w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 84.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 8.0, Color32::WHITE);
            if let (Some(a), Some(b)) = (ga, gb) {
                let total = adv[a] + kv + adv[b];
                let k = hash64(&(rev, a, b, kv.to_bits(), w as u32, (ppp * 100.0) as u32, fk));
                let scale = 84.0 * 0.60 / fp.upm.max(1.0);
                if let Some(t) = cached_tex(&ctx, "kern-pair", k, (w * ppp) as u32, (84.0 * ppp) as u32, Rgba::WHITE, |pm| {
                    let sh = Shaped { glyphs: vec![(a, 0.0), (b, adv[a] + kv)], width: total };
                    paint(pm, doc, fp, &mut HashMap::new(), &sh, scale * ppp as f64, (w as f64 - total * scale) / 2.0 * ppp as f64, 84.0 * 0.74 * ppp as f64, Rgba::BLACK, None);
                }) {
                    ui.painter().image(t.id(), rect, full(), Color32::WHITE);
                }
                let x0 = rect.left() as f64 + (w as f64 - total * scale) / 2.0;
                let base = rect.top() + 84.0 * 0.74;
                let line = Color32::from_gray(205);
                ui.painter().line_segment([egui::pos2(rect.left() + 6.0, base), egui::pos2(rect.right() - 6.0, base)], egui::Stroke::new(1.0, line));
                for x in [0.0, adv[a], adv[a] + kv, total] {
                    let px = (x0 + x * scale) as f32;
                    ui.painter().line_segment([egui::pos2(px, rect.top() + 10.0), egui::pos2(px, rect.bottom() - 8.0)], egui::Stroke::new(1.0, pal.accent.gamma_multiply(0.55)));
                }
                let txt = if kv == 0.0 { "0".to_string() } else { format!("{:+}", kv as i64).replace('-', "−") };
                ui.painter().text(egui::pos2(rect.center().x, rect.top() + 9.0), egui::Align2::CENTER_CENTER, txt, egui::FontId::proportional(11.0), pal.accent);
            } else {
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Escribe dos letras que la fuente tenga", egui::FontId::proportional(11.5), Color32::from_gray(140));
            }
            // The pair and its value.
            let (lws, _) = row_w(ui, &["Par", "Valor"]);
            let pair_ok = ga.is_some() && gb.is_some();
            let mut new_v: Option<f64> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                fit_label(ui, lws[0], "Par");
                ui.add(egui::TextEdit::singleline(&mut st.a).desired_width(26.0).char_limit(1)).tip("La primera letra del par");
                ui.add(egui::TextEdit::singleline(&mut st.b).desired_width(26.0).char_limit(1)).tip("La segunda letra del par");
                fit_label(ui, lws[1], "Valor");
                let room = ui.available_width().max(50.0);
                let mut v = kv;
                ui.add_enabled_ui(pair_ok, |ui| {
                    if units_field(ui, room, &mut v, -1000.0, 1000.0) {
                        new_v = Some(v);
                    }
                });
            });
            let w2 = half(ui);
            let suggestion = match (ga, gb) {
                (Some(a), Some(b)) => suggest_kern(doc, fp, a, b),
                _ => None,
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if button(ui, w2, "Sugerir", suggestion.is_some(), "Pone el valor que da la forma de las dos letras; luego lo ajustas a tu gusto", if pair_ok { "Las dos letras necesitan tener dibujo" } else { "Elige dos letras que la fuente tenga" }) {
                    new_v = suggestion;
                }
                if button(ui, w2, "Quitar el par", kv != 0.0, "Deja las dos letras sin ajuste", "Este par no tiene ajuste") {
                    new_v = Some(0.0);
                }
            });
            if let (Some(v), Some(a), Some(b)) = (new_v, ga, gb) {
                let (na, nb) = (fp.glyphs[a].name.clone(), fp.glyphs[b].name.clone());
                set_kern(fp, &na, &nb, v);
            }
            // Your text with the pair marked, kerned as it is now.
            let (rect2, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), egui::Sense::hover());
            ui.painter().rect_filled(rect2, 8.0, Color32::WHITE);
            let fk = fp_key(fp);
            let k2 = hash64(&(rev, fp.preview.clone(), w as u32, (ppp * 100.0) as u32, fk, ga, gb));
            if let Some(t) = cached_tex(&ctx, "kern-line", k2, (w * ppp) as u32, (56.0 * ppp) as u32, Rgba::WHITE, |pm| {
                let sh = shape(fp, &adv, &fp.preview, ShapeOpts::default());
                let mark = match (ga, gb) {
                    (Some(a), Some(b)) => sh.glyphs.windows(2).position(|p| p[0].0 == a && p[1].0 == b).map(|k| (k..k + 2, Rgba::hex(0x0A84FF))),
                    _ => None,
                };
                paint(pm, doc, fp, &mut HashMap::new(), &sh, 56.0 * 0.55 / fp.upm.max(1.0) * ppp as f64, 10.0 * ppp as f64, 56.0 * 0.72 * ppp as f64, Rgba::BLACK, mark);
            }) {
                ui.painter().image(t.id(), rect2, full(), Color32::WHITE);
            }
            // The pairs the preview text has, and those already set.
            let pairs = text_pairs(fp);
            if !pairs.is_empty() {
                crate::theme::section_title_tip(ui, &pal, "Pares del texto de prueba", "Los pares de letras seguidas de la vista previa; un clic lo elige. El número es su ajuste.");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                    for &(a, b) in &pairs {
                        let k = kern_of(fp, &fp.glyphs[a].name, &fp.glyphs[b].name);
                        let label = format!("{}{}{}", glyph_text(fp, a), glyph_text(fp, b), if k != 0.0 { format!(" {}", k as i64) } else { String::new() });
                        let on = ga == Some(a) && gb == Some(b);
                        if ui.add(egui::Button::new(RichText::new(label).size(11.5)).selected(on).small()).clicked() {
                            st.a = glyph_text(fp, a).chars().take(1).collect();
                            st.b = glyph_text(fp, b).chars().take(1).collect();
                        }
                    }
                });
                if ui.small_button("Sugerir todos").tip("Pone a cada par del texto de prueba el valor que sugiere la forma de sus letras; luego ajustas los que quieras").clicked() {
                    let all: Vec<(String, String, f64)> = pairs.iter().filter_map(|&(a, b)| Some((fp.glyphs[a].name.clone(), fp.glyphs[b].name.clone(), suggest_kern(doc, fp, a, b)?))).collect();
                    for (na, nb, v) in all {
                        set_kern(fp, &na, &nb, v);
                    }
                }
            }
            if !fp.kerning.is_empty() {
                crate::theme::section_title_tip(ui, &pal, &format!("Pares ajustados ({})", fp.kerning.len()), "Todos los pares con un valor; un clic lo elige.");
                let mut pick: Option<(String, String)> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                    for (a, b, v) in fp.kerning.iter().take(48) {
                        let text = |n: &String| glyph_named(fp, n).map(|g| glyph_text(fp, g)).unwrap_or_else(|| n.clone());
                        let on = ga.is_some_and(|g| fp.glyphs[g].name == *a) && gb.is_some_and(|g| fp.glyphs[g].name == *b);
                        let label = format!("{}{} {}", text(a), text(b), *v as i64);
                        // Pairs of glyphs with no character of their own (a ligature) are only listed.
                        let single = text(a).chars().count() == 1 && text(b).chars().count() == 1;
                        if ui.add(egui::Button::new(RichText::new(label).size(11.5)).selected(on).small()).clicked() && single {
                            pick = Some((text(a), text(b)));
                        }
                    }
                });
                if let Some((a, b)) = pick {
                    st.a = a.chars().take(1).collect();
                    st.b = b.chars().take(1).collect();
                }
                if ui.small_button("Quitar todos los pares").tip("Borra todos los ajustes de interletrado (se deshace con ⌘Z)").clicked() {
                    fp.kerning.clear();
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(key, st));
    }

    // -----------------------------------------------------------------------------------------
    // Características OpenType

    /// «Características OpenType»: the rules written to the font, a new rule, and the helpers that
    /// make ligatures, small capitals and variants.
    pub(crate) fn font_features_card(&mut self, ui: &mut egui::Ui, fp: &mut FontProject, acts: &mut Vec<FontAct>) {
        let pal = self.pal;
        let key = egui::Id::unique("font-more-feat");
        let mut st: FeatUi = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let page = self.tab().and_then(|t| t.pages().get(t.page).map(|p| p.id));
        let cur = page.and_then(|id| glyph_of_page(fp, id));
        let variants: Vec<usize> = FEATURES.iter().enumerate().filter(|(_, f)| !f.2.is_empty()).map(|(i, _)| i).collect();
        let mut remove: Option<usize> = None;
        crate::theme::fold_section(ui, &pal, "font-features", "Características OpenType", test_open("features"), |ui| {            if fp.features.is_empty() {
                crate::theme::empty_state(ui, &pal, "Esta fuente aún no tiene reglas", "Crea ligaduras o versalitas con los botones de abajo, o escribe una regla.");
            }
            for (i, (tag, from, to)) in fp.features.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new(tag).size(10.5).monospace().color(pal.muted)).on_hover_text(feature_name(tag));
                    let name = |n: &String| glyph_named(fp, n).map(|g| glyph_text(fp, g)).unwrap_or_else(|| n.clone());
                    let text = format!("{} → {}", from.iter().map(&name).collect::<Vec<_>>().join(" "), name(to));
                    let room = (ui.available_width() - 26.0).max(40.0);
                    fit_label(ui, room, RichText::new(text).size(12.0));
                    if ui.small_button("×").tip("Quitar la regla").clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.add_space(2.0);
            crate::theme::section_title_tip(ui, &pal, "Nueva regla", "Escribe las letras que se cambian (fi, o nombres de glifos separados por espacios) y el glifo que las sustituye.");
            st.tag = st.tag.min(FEATURES.len() - 1);
            crate::theme::combo("font-feat-tag").width(ui.available_width()).selected_text(FEATURES[st.tag].1).show_ui(ui, |ui| {
                for (i, f) in FEATURES.iter().enumerate() {
                    ui.selectable_value(&mut st.tag, i, f.1);
                }
            });
            let (lws, _) = row_w(ui, &["Cambiar", "Por"]);
            let lw = lws[0].max(lws[1]);
            for (label, text, hint) in [("Cambiar", &mut st.from, if is_ligature_tag(FEATURES[st.tag].0) { "fi" } else { "a" }), ("Por", &mut st.to, if is_ligature_tag(FEATURES[st.tag].0) { "ﬁ o f_i" } else { "a.sc" })] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    fit_label(ui, lw, label);
                    ui.add(egui::TextEdit::singleline(text).desired_width(ui.available_width()).hint_text(hint));
                });
            }
            let parsed = parse_rule(fp, FEATURES[st.tag].0, &st.from, &st.to);
            let w = ui.available_width();
            if button(ui, w, "Añadir la regla", parsed.is_ok(), "La fuente aplicará esta sustitución al escribir", parsed.as_ref().err().map(String::as_str).unwrap_or("")) {
                if let Ok(rule) = parsed {
                    add_rule(fp, rule);
                    st.from.clear();
                    st.to.clear();
                }
            }
            ui.add_space(2.0);
            crate::theme::section_title_tip(ui, &pal, "Crear glifos", "Hace los glifos que las reglas necesitan, con un dibujo de partida para que lo pulas, y añade sus reglas.");
            let w2 = half(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if button(ui, w2, "Ligaduras", true, "Crea fi, fl, ff, ffi y ffl con las letras que tengas dibujadas, juntas para que las unas a tu gusto", "") {
                    acts.push(FontAct::MakeLigatures);
                }
                if button(ui, w2, "Versalitas", true, "Crea una versalita por cada minúscula cuya mayúscula esté dibujada: la mayúscula reducida", "") {
                    acts.push(FontAct::MakeSmallCaps);
                }
            });
            st.variant = st.variant.min(variants.len() - 1);
            crate::theme::combo("font-feat-variant").width(ui.available_width()).selected_text(FEATURES[variants[st.variant]].1).show_ui(ui, |ui| {
                for (k, i) in variants.iter().enumerate() {
                    ui.selectable_value(&mut st.variant, k, FEATURES[*i].1);
                }
            });
            let label = match cur {
                Some(g) => format!("Variante de «{}»", glyph_text(fp, g)),
                None => "Variante del glifo".to_string(),
            };
            if button(ui, w, &label, cur.is_some(), "Copia el glifo en vista como su variante para esta característica; la regla ya queda escrita y tú dibujas la variante", "Elige un glifo en la lista de Lienzos") {
                if let Some(p) = page {
                    acts.push(FontAct::MakeVariant { page: p, tag: FEATURES[variants[st.variant]].0.to_string() });
                }
            }
        });
        if let Some(i) = remove {
            fp.features.remove(i);
        }
        ui.data_mut(|d| d.insert_temp(key, st));
    }

    // -----------------------------------------------------------------------------------------
    // Letras acentuadas

    /// «Letras acentuadas»: the marks, a button that draws basic ones, and the one that builds the
    /// accented letters from a base letter and a mark.
    pub(crate) fn font_accents_card(&mut self, ui: &mut egui::Ui, fp: &FontProject, acts: &mut Vec<FontAct>) {
        let pal = self.pal;
        let key = egui::Id::unique("font-more-acc");
        let mut st: AccUi = ui.data(|d| d.get_temp(key)).unwrap_or(AccUi { spanish: true, redo: false });
        let Some(tab) = self.tab() else { return };
        let (doc, rev) = (&tab.doc, tab.rev);
        let mut go: Option<u64> = None;
        crate::theme::fold_section(ui, &pal, "font-accents", "Letras acentuadas", test_open("accents"), |ui| {            let drawn = |c: char| glyph_of_char(fp, c).is_some_and(|g| !outline_of(doc, fp, g).elements().is_empty());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                for (m, _, _) in ACCENTS {
                    let on = drawn(m);
                    let r = ui.add(egui::Button::new(RichText::new(m.to_string()).size(15.0)).min_size(Vec2::new(28.0, 28.0)).selected(on)).on_hover_text(format!("{}: {}", mark_name(m), if on { "dibujada (un clic va a su Lienzo)" } else { "sin dibujar" }));
                    if r.clicked() {
                        go = glyph_of_char(fp, m).map(|g| fp.glyphs[g].page);
                    }
                }
            });
            let w = ui.available_width();
            if button(ui, w, "Dibujar las marcas básicas", ACCENTS.iter().any(|(m, _, _)| !drawn(*m)), "Dibuja con formas sencillas las marcas que falten (agudo, grave, circunflejo, diéresis, tilde, caron y macrón) para que las cambies por las tuyas", "Todas las marcas están dibujadas") {
                acts.push(FontAct::DrawMarks);
            }
            let opts = [(true, "Español"), (false, "Todas las latinas")];
            crate::theme::segmented(ui, &pal, &mut st.spanish, &opts, ui.available_width());
            crate::theme::checkbox(ui, &mut st.redo, "Rehacer las que ya tienen dibujo").on_hover_text("Cambia también las letras acentuadas que ya dibujaste por las construidas");
            let ck = hash64(&(rev, st.spanish, st.redo, fp_key(fp)));
            let id = egui::Id::unique("font-more-acc-plan");
            let plan: Option<(u64, usize, Vec<String>)> = ui.data(|d| d.get_temp(id));
            let (can, missing) = match plan {
                Some((k, n, m)) if k == ck => (n, m),
                _ => {
                    let (n, m) = plan_accents(doc, fp, st.spanish, st.redo);
                    ui.data_mut(|d| d.insert_temp(id, (ck, n, m.clone())));
                    (n, m)
                }
            };
            let status = if can == 0 && missing.is_empty() { "Todas las letras ya tienen dibujo".to_string() } else if missing.is_empty() { format!("Se pueden construir {can}") } else { format!("Se pueden construir {can} · falta dibujar {}", missing.join(" ")) };
            ui.label(RichText::new(status).size(11.0).color(pal.muted));
            if button(ui, w, "Construir las letras acentuadas", can > 0, "Crea cada letra acentuada con la letra y su marca centrada encima (más alta sobre las mayúsculas)", "No hay letras por construir: dibuja las letras y las marcas que faltan") {
                acts.push(FontAct::BuildAccents { spanish: st.spanish, redo: st.redo });
            }
        });
        ui.data_mut(|d| d.insert_temp(key, st));
        if let Some(id) = go {
            if let Some(t) = self.tab_mut() {
                if let Some(pi) = t.doc.pages.iter().position(|p| p.id == id) {
                    t.page = pi;
                    t.need_fit = true;
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Importar un dibujo

    /// «Importar un dibujo»: an SVG placed in the glyph in view.
    pub(crate) fn font_svg_card(&mut self, ui: &mut egui::Ui, fp: &FontProject, acts: &mut Vec<FontAct>) {
        let pal = self.pal;
        let key = egui::Id::unique("font-more-svg");
        let mut st: SvgUi = ui.data(|d| d.get_temp(key)).unwrap_or(SvgUi { fit: 0, replace: true });
        let page = self.tab().and_then(|t| t.pages().get(t.page).map(|p| p.id));
        let cur = page.and_then(|id| glyph_of_page(fp, id));
        let mut notice: Option<String> = None;
        crate::theme::fold_section(ui, &pal, "font-svg", "Importar un dibujo (SVG)", test_open("svg"), |ui| {            st.fit = st.fit.min(FitTo::ALL.len() - 1);
            crate::theme::combo("font-svg-fit").width(ui.available_width()).selected_text(FitTo::ALL[st.fit].1).show_ui(ui, |ui| {
                for (i, (_, name)) in FitTo::ALL.iter().enumerate() {
                    ui.selectable_value(&mut st.fit, i, *name);
                }
            });
            crate::theme::checkbox(ui, &mut st.replace, "Reemplazar el dibujo del glifo");
            let label = match cur {
                Some(g) => format!("Importar un SVG en «{}»…", glyph_text(fp, g)),
                None => "Importar un SVG…".to_string(),
            };
            let w = ui.available_width();
            if button(ui, w, &label, cur.is_some(), "Elige un archivo SVG y lo coloca en este glifo", "Elige un glifo en la lista de Lienzos") {
                if let (Some(path), Some(p)) = (pick_svg(), page) {
                    match std::fs::read(&path) {
                        Ok(bytes) => acts.push(FontAct::ImportSvg { page: p, bytes, fit: FitTo::ALL[st.fit].0, replace: st.replace }),
                        Err(e) => notice = Some(format!("No se pudo leer el archivo: {e}")),
                    }
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(key, st));
        if let Some(n) = notice {
            let now = self.graph.now;
            self.notify(n, now);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Vista previa

    /// «Vista previa»: the text typed, set in the font as it will be (kerned, with its ligatures),
    /// and the button for the window with any text at any size.
    pub(crate) fn font_preview_card(&mut self, ui: &mut egui::Ui, fp: &mut FontProject) {
        let ctx = ui.ctx().clone();
        ui.add(egui::TextEdit::singleline(&mut fp.preview).desired_width(f32::INFINITY));
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 64.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 8.0, Color32::WHITE);
        if let Some(tab) = self.tab() {
            let ppp = ctx.pixels_per_point();
            let doc = &tab.doc;
            let k = hash64(&(tab.rev, fp.preview.clone(), w as u32, (ppp * 100.0) as u32, fp_key(fp)));
            if let Some(t) = cached_tex(&ctx, "preview-line", k, (w * ppp) as u32, (64.0 * ppp) as u32, Rgba::WHITE, |pm| {
                let adv = advances(doc, fp);
                let sh = shape(fp, &adv, &fp.preview, ShapeOpts::default());
                paint(pm, doc, fp, &mut HashMap::new(), &sh, 64.0 * 0.62 / fp.upm.max(1.0) * ppp as f64, 8.0 * ppp as f64, 64.0 * 0.74 * ppp as f64, Rgba::BLACK, None);
            }) {
                ui.painter().image(t.id(), r, full(), Color32::WHITE);
            }
        }
        if ui.button("Ventana de vista previa…").tip("Una ventana con cualquier texto, a cualquier tamaño y con varios tamaños a la vez").clicked() {
            let wk = egui::Id::unique("font-more-preview-state");
            let mut ws: PreviewWin = ctx.data(|d| d.get_temp(wk)).unwrap_or_default();
            ws.open = true;
            ctx.data_mut(|d| d.insert_temp(wk, ws));
        }
    }

    /// The preview window while it is open (once a frame): the text, the size, what applies
    /// (kerning, ligatures, small capitals), a ladder of sizes and a dark background.
    pub(crate) fn font_preview_window(&mut self, ctx: &egui::Context) {
        let wk = egui::Id::unique("font-more-preview-state");
        let mut st: PreviewWin = ctx.data(|d| d.get_temp(wk)).unwrap_or_default();
        if std::env::var("YADESIGN_TEST").is_ok_and(|t| t == "m2-font-window") && self.frame_no == 30 {
            st.open = true;
        }
        if !st.open {
            return;
        }
        let Some(fp) = self.font_project() else { return };
        let pal = self.pal;
        let ppp = ctx.pixels_per_point();
        let mut close = false;
        let tab = self.tab();
        egui::Window::new("Vista previa de la fuente")
            .id(egui::Id::unique("font-more-preview-window"))
            .title_bar(false)
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(640.0, 460.0))
            .min_size(Vec2::new(380.0, 280.0))
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::symmetric(14, 10)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 7.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Vista previa de la fuente").font(crate::theme::semibold(14.0)).color(pal.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Cerrar").clicked() {
                            close = true;
                        }
                        crate::theme::combo("font-preview-sample").width(150.0).selected_text("Texto de muestra").show_ui(ui, |ui| {
                            for (name, text) in PREVIEW_SAMPLES {
                                if ui.selectable_label(false, name).clicked() {
                                    st.text = text.to_string();
                                }
                            }
                        });
                    });
                });
                ui.add(egui::TextEdit::multiline(&mut st.text).desired_rows(3).desired_width(f32::INFINITY)).tip("El texto que se ve abajo: se actualiza al escribir");
                crate::theme::pslider(ui, "Tamaño", &mut st.size, 8.0..=220.0, " px", 0, false).tip("El tamaño del texto en píxeles");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    crate::theme::checkbox(ui, &mut st.kern, "Interletrado").on_hover_text("Aplica los pares de interletrado de la fuente");
                    crate::theme::checkbox(ui, &mut st.liga, "Ligaduras").on_hover_text("Junta las letras que tienen una ligadura");
                    crate::theme::checkbox(ui, &mut st.smcp, "Versalitas").on_hover_text("Usa las versalitas en lugar de las minúsculas");
                    crate::theme::checkbox(ui, &mut st.ladder, "Varios tamaños").on_hover_text("La primera línea del texto en 12, 18, 24, 36, 48 y 72 píxeles");
                    crate::theme::checkbox(ui, &mut st.dark, "Fondo oscuro");
                });
                let Some(tab) = tab else { return };
                let w = ui.available_width();
                let avail_h = ui.available_height().max(120.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(avail_h).show(ui, |ui| {
                    // The picture is made again only when the text, the options, the font or the
                    // window's width change.
                    let key = hash64(&(tab.rev, st.text.clone(), st.size.to_bits(), st.kern, st.liga, st.smcp, st.ladder, st.dark, w as u32, (ppp * 100.0) as u32, fp_key(&fp)));
                    let tid = egui::Id::unique("font-more-preview-cache");
                    let cached: Option<(u64, egui::TextureHandle, (f32, f32), Vec<(f32, String)>)> = ctx.data(|d| d.get_temp(tid));
                    let (tex, size_px, labels) = match cached {
                        Some((k, t, s, l)) if k == key => (Some(t), s, l),
                        _ => match render_preview(&tab.doc, &fp, &st, w, ppp) {
                            Some(r) => {
                                let img = egui::ColorImage::from_rgba_premultiplied([r.pixmap.width() as usize, r.pixmap.height() as usize], r.pixmap.data());
                                let t = ctx.load_texture("font-more-preview-window", img, egui::TextureOptions::LINEAR);
                                ctx.data_mut(|d| d.insert_temp(tid, (key, t.clone(), r.size, r.labels.clone())));
                                (Some(t), r.size, r.labels)
                            }
                            None => (None, (0.0, 0.0), vec![]),
                        },
                    };
                    if let Some(t) = tex {
                        let h = size_px.1 / ppp;
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
                        ui.painter().image(t.id(), rect, full(), Color32::WHITE);
                        for (y, label) in labels {
                            ui.painter().text(egui::pos2(rect.right() - 6.0, rect.top() + y / ppp), egui::Align2::RIGHT_BOTTOM, label, egui::FontId::proportional(10.0), if st.dark { Color32::from_gray(150) } else { Color32::from_gray(130) });
                        }
                    }
                });
            });
        if close {
            st.open = false;
        }
        ctx.data_mut(|d| d.insert_temp(wk, st));
    }
}

#[derive(Clone, Default)]
struct KernUi {
    a: String,
    b: String,
}

#[derive(Clone, Default)]
struct FeatUi {
    tag: usize,
    from: String,
    to: String,
    variant: usize,
}

#[derive(Clone)]
struct AccUi {
    spanish: bool,
    redo: bool,
}

#[derive(Clone)]
struct SvgUi {
    fit: usize,
    replace: bool,
}

/// What the preview window holds while the app is open.
#[derive(Clone)]
struct PreviewWin {
    open: bool,
    text: String,
    size: f32,
    ladder: bool,
    kern: bool,
    liga: bool,
    smcp: bool,
    dark: bool,
}

impl Default for PreviewWin {
    fn default() -> Self {
        PreviewWin { open: false, text: PREVIEW_SAMPLES[0].1.to_string(), size: 48.0, ladder: false, kern: true, liga: true, smcp: false, dark: false }
    }
}

const PREVIEW_SAMPLES: [(&str, &str); 4] = [
    ("Pangrama", "El veloz murciélago hindú comía feliz cardillo y kiwi. La cigüeña tocaba el saxofón detrás del palenque de paja."),
    ("Alfabeto", "ABCDEFGHIJKLMNÑOPQRSTUVWXYZ\nabcdefghijklmnñopqrstuvwxyz\n0123456789 ¡!¿? .,;:()"),
    ("Ligaduras", "office fifty waffle official final flow"),
    ("Pares de interletrado", "AVATAR TAVO WAYTO Vamos Yo To Ave"),
];

/// A preview drawn: its picture, the pixel size and, for the ladder, each line's baseline (device
/// pixels) with its size's name.
struct Rendered {
    pixmap: tiny_skia::Pixmap,
    size: (f32, f32),
    labels: Vec<(f32, String)>,
}

/// The preview window's text as a picture `w` points wide.
fn render_preview(doc: &Document, fp: &FontProject, st: &PreviewWin, w: f32, ppp: f32) -> Option<Rendered> {
    let adv = advances(doc, fp);
    let o = ShapeOpts { kerning: st.kern, ligatures: st.liga, small_caps: st.smcp };
    let (fg, bg) = if st.dark { (Rgba::hex(0xF2F2F4), Rgba::hex(0x1E1E20)) } else { (Rgba::BLACK, Rgba::WHITE) };
    let ppp = ppp as f64;
    let pad = 14.0 * ppp;
    let wpx = (w as f64 * ppp).max(60.0);
    let em_h = (fp.ascender - fp.descender).max(1.0);
    let mut rows: Vec<(f64, Shaped)> = vec![];
    if st.ladder {
        let first = st.text.lines().next().unwrap_or("").to_string();
        let sh = shape(fp, &adv, &first, o);
        for s in [12.0, 18.0, 24.0, 36.0, 48.0, 72.0] {
            rows.push((s * ppp, sh.clone()));
        }
    } else {
        let size = st.size as f64 * ppp;
        let max_units = (wpx - 2.0 * pad) / (size / fp.upm.max(1.0));
        for l in wrap(fp, &adv, &st.text, o, max_units) {
            rows.push((size, l));
        }
    }
    let line_h = |size: f64| size * (em_h + fp.line_gap.max(0.0)) / fp.upm.max(1.0) * 1.1;
    let total: f64 = rows.iter().map(|(s, _)| line_h(*s)).sum::<f64>() + 2.0 * pad;
    let hpx = total.clamp(80.0 * ppp, 6000.0);
    let mut pm = tiny_skia::Pixmap::new(wpx as u32, hpx as u32)?;
    pm.fill(crate::render::skia_color(bg));
    let mut cache: HashMap<usize, kurbo::BezPath> = HashMap::new();
    let (mut y, mut labels) = (pad, vec![]);
    for (size, sh) in &rows {
        if y > hpx {
            break;
        }
        let lh = line_h(*size);
        let top = y + (lh - size * em_h / fp.upm.max(1.0)) / 2.0;
        let base = top + size * fp.ascender / fp.upm.max(1.0);
        paint(&mut pm, doc, fp, &mut cache, sh, size / fp.upm.max(1.0), pad, base, fg, None);
        if st.ladder {
            labels.push((base as f32, format!("{} px", (size / ppp).round() as i64)));
        }
        y += lh;
    }
    Some(Rendered { size: (wpx as f32, hpx as f32), pixmap: pm, labels })
}

/// The glyph pairs of the preview text, each once (no more than 28).
fn text_pairs(fp: &FontProject) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    let mut prev: Option<usize> = None;
    for c in fp.preview.chars() {
        let g = glyph_of_char(fp, c);
        if let (Some(a), Some(b)) = (prev, g) {
            if !out.contains(&(a, b)) && out.len() < 28 {
                out.push((a, b));
            }
        }
        prev = g;
    }
    out
}

/// The pair the card starts with: A and V when the font has them, else the first pair of the
/// preview text, else the first two glyphs.
fn first_pair(fp: &FontProject) -> (String, String) {
    if glyph_of_char(fp, 'A').is_some() && glyph_of_char(fp, 'V').is_some() {
        return ("A".into(), "V".into());
    }
    if let Some((a, b)) = text_pairs(fp).first() {
        return (glyph_text(fp, *a).chars().take(1).collect(), glyph_text(fp, *b).chars().take(1).collect());
    }
    match (fp.glyphs.first(), fp.glyphs.get(1)) {
        (Some(_), Some(_)) => (glyph_text(fp, 0).chars().take(1).collect(), glyph_text(fp, 1).chars().take(1).collect()),
        _ => (String::new(), String::new()),
    }
}

/// A file window for an SVG drawing.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn pick_svg() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_title("Importar un dibujo SVG").add_filter("SVG", &["svg"]).pick_file()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn pick_svg() -> Option<std::path::PathBuf> {
    None
}
