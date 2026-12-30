//! «Colocar» a document of several pages (a PDF, YA! Design's own, another program's drawing;
//! asked for on 2026-12-29): a window with a picture of each page that has something on it, to
//! choose which come in — one, several or all — and where: all on this Lienzo, or each on a Lienzo
//! of its own from this one on (Lienzos are added after the last as needed). Each page comes in as
//! one group named after the file (and its page, when there are several), all in one undo step.

use crate::app::{App, DocTab};
use crate::model::*;
use eframe::egui::{self, RichText, Sense, Vec2};
use kurbo::Point;

/// The window's state.
pub struct PlacePages {
    /// The file's name, for the groups.
    pub name: String,
    /// The document placed from, laid out (its texts set) for the pictures.
    pub source: Box<DocTab>,
    /// Its pages that have something to place (indices into its pages).
    pub pages: Vec<usize>,
    /// Which of them come in.
    pub chosen: Vec<bool>,
    /// The Lienzo they go to (the first of them, each on its own).
    pub page: usize,
    /// Where on it (None: its middle).
    pub at: Option<Point>,
    /// Each on a Lienzo of its own.
    pub own: bool,
    /// The pages' pictures, made a few at a time.
    pub thumbs: Vec<Option<egui::TextureHandle>>,
}

impl PlacePages {
    /// The window for `doc`, to place on Lienzo `page` (at `at`), its first page chosen.
    pub fn new(doc: Document, name: &str, page: usize, at: Option<Point>, fonts: &crate::text::FontDb) -> PlacePages {
        let pages: Vec<usize> = doc.pages.iter().enumerate().filter(|(_, p)| !crate::ops2::page_objects(p).is_empty()).map(|(i, _)| i).collect();
        let mut source = Box::new(DocTab::new(doc, None));
        source.relayout(fonts);
        let n = pages.len();
        let mut chosen = vec![false; n];
        if let Some(c) = chosen.first_mut() {
            *c = true;
        }
        PlacePages { name: name.to_string(), source, pages, chosen, page, at, own: false, thumbs: vec![None; n] }
    }
}

/// The side of a page's picture in the window.
const THUMB: f32 = 104.0;

impl App {
    /// The «Colocar páginas» window; true when it closes.
    pub(crate) fn place_pages_dialog(&mut self, ui: &mut egui::Ui, st: &mut PlacePages, escape: bool) -> bool {
        let pal = self.pal;
        let now = ui.input(|i| i.time);
        let mut close = escape;
        ui.set_width(4.0 * (THUMB + 12.0));
        ui.label(RichText::new(format!("«{}» tiene {} páginas con contenido.", st.name, st.pages.len())).size(12.0).color(pal.muted));
        ui.add_space(6.0);
        // The pictures, two each frame at most (they take a moment).
        let mut budget = 2;
        for (k, &pi) in st.pages.iter().enumerate() {
            if st.thumbs[k].is_some() || budget == 0 {
                continue;
            }
            budget -= 1;
            let src = &st.source;
            let Some(pg) = src.doc.pages.get(pi) else { continue };
            let scale = (THUMB as f64 * 2.0 / pg.w.max(pg.h)).min(1.0);
            let rctx = crate::render::Ctx { doc: &src.doc, fonts: &self.fonts, layouts: &src.layouts, outline: false, draft: true, page_number: std::cell::Cell::new(Some(src.doc.page_number(pi))), grid: None, stitches: false };
            if let Some(pm) = crate::render::render_page_image(&rctx, pg, scale, false) {
                let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
                st.thumbs[k] = Some(ui.ctx().load_texture(format!("place-page-{pi}"), img, egui::TextureOptions::LINEAR));
            }
        }
        if st.thumbs.iter().any(|t| t.is_none()) {
            ui.ctx().request_repaint();
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for row in (0..st.pages.len()).collect::<Vec<_>>().chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for &k in row {
                        ui.vertical(|ui| {
                            ui.set_width(THUMB);
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(THUMB), Sense::click());
                            let on = st.chosen[k];
                            ui.painter().rect_filled(r, 8.0, if on { pal.sel } else if resp.hovered() { pal.hover } else { pal.field });
                            if let Some(t) = &st.thumbs[k] {
                                let sz = t.size_vec2();
                                let f = ((THUMB - 12.0) / sz.x.max(sz.y)).min(1.0);
                                let pic = egui::Rect::from_center_size(r.center(), sz * f);
                                ui.painter().rect_filled(pic, 2.0, egui::Color32::WHITE);
                                ui.painter().image(t.id(), pic, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                            }
                            if on {
                                ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
                            }
                            if resp.clicked() {
                                st.chosen[k] = !st.chosen[k];
                            }
                            let mut c = st.chosen[k];
                            if crate::theme::checkbox(ui, &mut c, format!("Página {}", st.pages[k] + 1)).changed() {
                                st.chosen[k] = c;
                            }
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Todas").clicked() {
                st.chosen.iter_mut().for_each(|c| *c = true);
            }
            if ui.button("Ninguna").clicked() {
                st.chosen.iter_mut().for_each(|c| *c = false);
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Colocar en").size(11.0).color(pal.muted));
        crate::theme::segmented(ui, &pal, &mut st.own, &[(false, "Este Lienzo"), (true, "Un Lienzo para cada página")], 4.0 * (THUMB + 12.0));
        ui.add_space(12.0);
        let count = st.chosen.iter().filter(|c| **c).count();
        ui.horizontal(|ui| {
            if crate::dialogs_ui::secondary(ui, "Cancelar") {
                close = true;
            }
            let label = if count > 1 { format!("Colocar {count} páginas") } else { "Colocar".to_string() };
            if ui.add_enabled_ui(count > 0, |ui| crate::dialogs_ui::primary(ui, &pal, &label)).inner {
                self.place_pages(st, now);
                close = true;
            }
        });
        close
    }

    /// The chosen pages placed, in one undo step: each as a group, all on Lienzo `st.page` (a
    /// little apart) or each on a Lienzo of its own from it on (added after the last as needed).
    pub(crate) fn place_pages(&mut self, st: &PlacePages, now: f64) {
        let chosen: Vec<usize> = st.pages.iter().zip(&st.chosen).filter(|(_, c)| **c).map(|(p, _)| *p).collect();
        if chosen.is_empty() {
            return;
        }
        let several = chosen.len() > 1;
        let Some(tab) = self.tab_mut() else { return };
        tab.snapshot("Colocar");
        tab.text = None;
        let master = tab.doc.pages.get(st.page).and_then(|p| p.master);
        for (k, &pi) in chosen.iter().enumerate() {
            let Some(src_page) = st.source.doc.pages.get(pi) else { continue };
            let nodes = crate::ops2::page_objects(src_page);
            // Where it goes: its own Lienzo (one is added when there are no more), or this one,
            // each a little further down and to the right.
            let target = if st.own && !tab.masters_view { st.page + k } else { st.page };
            if target >= tab.pages().len() && !tab.masters_view {
                let end = tab.doc.pages.len();
                crate::formpages::insert_pages(&mut tab.doc, end, 1, master, st.page);
            }
            let Some(center) = tab.pages().get(target).map(|p| Point::new(p.w / 2.0, p.h / 2.0)) else { continue };
            let at = match (st.own, st.at) {
                (true, _) => center,
                (false, Some(p)) => p + kurbo::Vec2::splat(18.0 * k as f64),
                (false, None) => center + kurbo::Vec2::splat(18.0 * k as f64),
            };
            let name = if several { format!("{} · página {}", st.name, pi + 1) } else { st.name.clone() };
            crate::pasteext::nodes_in_quiet(tab, target, nodes, &st.source.doc.stories, at, Some(&name));
        }
        tab.touch();
        let fonts = &self.fonts;
        if let Some(t) = self.docs.get_mut(self.active) {
            t.relayout(fonts);
        }
        let msg = if several { format!("Se colocaron {} páginas de «{}».", chosen.len(), st.name) } else { format!("Se colocó la página {} de «{}».", chosen[0] + 1, st.name) };
        self.notify(msg, now);
    }
}

/// The self test's checks: a document of three pages offers the three, places two on a Lienzo
/// of their own each (a Lienzo added) or both on one, in one undo step.
pub fn selftest(fonts: &crate::text::FontDb, ck: &mut dyn FnMut(&str, bool)) {
    let mut src = crate::sample::sample_document();
    let base = src.pages[0].clone();
    while src.pages.len() < 3 {
        let id = src.new_id();
        let mut p = base.clone();
        p.id = id;
        src.pages.push(p);
    }
    let mut st = PlacePages::new(src, "Folleto", 0, None, fonts);
    ck("Colocar páginas: ofrece cada página con contenido", st.pages.len() >= 3 && st.chosen.iter().filter(|c| **c).count() == 1);
    st.chosen = vec![false; st.pages.len()];
    st.chosen[0] = true;
    st.chosen[2] = true;
    let mut app_doc = crate::sample::new_document(&crate::sample::NewDoc { title: "Destino".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false });
    app_doc.title = "Destino".into();
    let mut tab = DocTab::new(app_doc, None);
    // The same steps as `place_pages`, on a tab of its own.
    let chosen: Vec<usize> = st.pages.iter().zip(&st.chosen).filter(|(_, c)| **c).map(|(p, _)| *p).collect();
    tab.snapshot("Colocar");
    for (k, &pi) in chosen.iter().enumerate() {
        let nodes = crate::ops2::page_objects(&st.source.doc.pages[pi]);
        let target = k;
        if target >= tab.doc.pages.len() {
            let end = tab.doc.pages.len();
            crate::formpages::insert_pages(&mut tab.doc, end, 1, None, 0);
        }
        crate::pasteext::nodes_in_quiet(&mut tab, target, nodes, &st.source.doc.stories, Point::new(300.0, 400.0), Some("p"));
    }
    let groups = |p: &Page| p.layers.iter().map(|l| l.children.iter().filter(|c| c.name == "p").count()).sum::<usize>();
    ck("Colocar páginas: dos páginas, cada una en su Lienzo (se añade uno)", tab.doc.pages.len() == 2 && groups(&tab.doc.pages[0]) == 1 && groups(&tab.doc.pages[1]) == 1);
}
