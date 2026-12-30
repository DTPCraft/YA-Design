//! Pixel and file operations the menus run, and the canvas's right-click menu.

use crate::app::App;
use crate::dialogs::Dialog;
use crate::menus::{Action, AlignTo, Fit, MItem};
use crate::model::*;
use crate::ops::{remove_nodes, tidy_stories};
use eframe::egui;
use kurbo::{Affine, Point};

/// What «Colocar» brings from a document `doc` into `tab`: the objects of its first Lienzo with
/// something to show (what its visible layers hold), their texts with their stories, as one group
/// named `name` centred on `at` (None: the middle of Lienzo `page`), chosen; one undo step.
/// Which of its Lienzos it was (None: nothing to place).
/// What a page of a document gives when placed: the visible objects of its visible layers.
pub(crate) fn page_objects(p: &Page) -> Vec<Node> {
    let mut v = vec![];
    for l in p.layers.iter().filter(|l| l.visible) {
        if l.is_group() {
            v.extend(l.children.iter().filter(|n| n.visible).cloned());
        } else {
            v.push(l.clone());
        }
    }
    v
}

pub(crate) fn place_document_into(tab: &mut crate::app::DocTab, doc: &Document, page: usize, at: Option<Point>, name: &str) -> Option<usize> {
    let (pi, nodes) = doc.pages.iter().enumerate().map(|(i, p)| (i, page_objects(p))).find(|(_, v)| !v.is_empty())?;
    let center = at.or_else(|| tab.pages().get(page).map(|p| Point::new(p.w / 2.0, p.h / 2.0)))?;
    tab.text = None;
    crate::pasteext::nodes_in_as(tab, page, nodes, &doc.stories, center, Some(name), "Colocar");
    Some(pi)
}

impl App {
    pub fn flatten(&mut self) {
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let pg = &tab.pages()[page];
        let scale = (tab.doc.dpi / 72.0).min(6000.0 / pg.w.max(pg.h).max(1.0));
        let Some(comp) = self.composite(page, scale) else { return };
        self.edit("Acoplar", |t| {
            let id = t.doc.new_id();
            let lid = t.doc.new_id();
            let px = Node::new(id, "Fondo", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new((*comp).clone())), xf: Xf::from(Affine::scale(1.0 / scale)), source: None }));
            let mut layer = Node::new(lid, "Capa 1", Kind::Group);
            layer.children.push(px);
            if let Some(p) = t.pages_mut().get_mut(page) {
                p.layers = vec![layer];
                p.bg = None;
                p.master = None;
            }
            tidy_stories(&mut t.doc);
            t.sel = vec![id];
        });
    }

    pub fn rasterize_selection(&mut self) {
        let Some(tab) = self.tab() else { return };
        let scale = tab.doc.dpi / 72.0;
        let items: Vec<Node> = tab.selected().iter().filter(|n| !matches!(n.kind, Kind::Pixel(_))).map(|n| (*n).clone()).collect();
        let mut outs = vec![];
        {
            let ctx = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
            for n in items {
                let Some(b) = n.page_bounds() else { continue };
                let b = b.inflate(2.0, 2.0);
                let (w, h) = (((b.width() * scale).ceil() as u32).max(1), ((b.height() * scale).ceil() as u32).max(1));
                let Some(mut pm) = tiny_skia::Pixmap::new(w, h) else { continue };
                crate::render::render_node(&ctx, &n, &mut pm, Affine::scale(scale) * Affine::translate((-b.x0, -b.y0)), None);
                outs.push((n.id, n.name.clone(), pm, b));
            }
        }
        self.edit("Rasterizar", |t| {
            for (id, name, pm, b) in outs {
                let Some(p) = t.doc.find(id) else { continue };
                let node = Node::new(id, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(Affine::translate((b.x0, b.y0)) * Affine::scale(1.0 / scale)), source: None }));
                if let Some((list, i)) = t.doc.siblings_mut(&p) {
                    list[i] = node;
                }
            }
            tidy_stories(&mut t.doc);
        });
    }

    pub fn merge_down(&mut self, now: f64) {
        // An opened picture's bottom layer goes down into its own pixels (src/picture.rs).
        match self.docs.get_mut(self.active).and_then(|t| t.merge_into_picture(&self.fonts)) {
            Some(true) => return,
            Some(false) => {
                self.notify("La capa de debajo está oculta o bloqueada.", now);
                return;
            }
            None => {}
        }
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.sel.first().copied() else { return };
        let Some(p) = tab.doc.find(id) else { return };
        let i = *p.idx.last().unwrap();
        if i == 0 {
            self.notify("No hay ninguna capa debajo.", now);
            return;
        }
        let mut below_path = p.clone();
        *below_path.idx.last_mut().unwrap() = i - 1;
        let (Some(top), Some(below)) = (tab.doc.node(&p).cloned(), tab.doc.node(&below_path).cloned()) else { return };
        let scale = tab.doc.dpi / 72.0;
        let Some(b) = top.page_bounds().into_iter().chain(below.page_bounds()).reduce(|a, b| a.union(b)) else { return };
        let (w, h) = (((b.width() * scale).ceil() as u32).max(1), ((b.height() * scale).ceil() as u32).max(1));
        let Some(mut pm) = tiny_skia::Pixmap::new(w, h) else { return };
        {
            let ctx = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
            let xf = Affine::scale(scale) * Affine::translate((-b.x0, -b.y0));
            crate::render::render_node(&ctx, &below, &mut pm, xf, None);
            crate::render::render_node(&ctx, &top, &mut pm, xf, None);
        }
        let (bid, name) = (below.id, below.name.clone());
        self.edit("Combinar hacia abajo", |t| {
            remove_nodes(&mut t.doc, &[id]);
            if let Some(bp) = t.doc.find(bid) {
                let node = Node::new(bid, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(Affine::translate((b.x0, b.y0)) * Affine::scale(1.0 / scale)), source: None }));
                if let Some((list, j)) = t.doc.siblings_mut(&bp) {
                    list[j] = node;
                }
            }
            tidy_stories(&mut t.doc);
            t.sel = vec![bid];
        });
    }

    pub fn add_mask(&mut self, from_sel: bool, now: f64) {
        let Some(tab) = self.tab() else { return };
        let Some(n) = tab.first_selected().cloned() else {
            self.notify("Selecciona una capa.", now);
            return;
        };
        let Some(b) = n.page_bounds() else { return };
        let scale = (tab.doc.dpi / 72.0).min(4000.0 / b.width().max(b.height()).max(1.0));
        let (w, h) = (((b.width() * scale).ceil() as u32).max(1), ((b.height() * scale).ceil() as u32).max(1));
        let mut r = Raster::new(w, h);
        {
            let pm = r.make_mut();
            match (&tab.psel, from_sel) {
                (Some(s), true) => {
                    for y in 0..h {
                        for x in 0..w {
                            let v = (s.at_pt(b.x0 + (x as f64 + 0.5) / scale, b.y0 + (y as f64 + 0.5) / scale) * 255.0) as u8;
                            pm.pixels_mut()[(y * w + x) as usize] = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).unwrap();
                        }
                    }
                }
                _ => pm.fill(tiny_skia::Color::WHITE),
            }
        }
        let id = n.id;
        self.edit("Máscara de capa", |t| {
            if let Some(node) = t.doc.get_mut(id) {
                node.mask = Some(MaskData { raster: r, xf: Xf::from(Affine::translate((b.x0, b.y0)) * Affine::scale(1.0 / scale)), enabled: true });
            }
            t.psel = None;
        });
    }

    /// Applies (pixels) or deletes the masks of the selection.
    pub fn mask_done(&mut self, apply: bool) {
        let ids = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
        self.edit(if apply { "Aplicar máscara" } else { "Eliminar máscara" }, |t| {
            for id in ids {
                let Some(n) = t.doc.get_mut(id) else { continue };
                let Some(mask) = n.mask.take() else { continue };
                if !apply {
                    continue;
                }
                if let Kind::Pixel(p) = &mut n.kind {
                    let (w, h) = (p.raster.w(), p.raster.h());
                    let mut cov = tiny_skia::Pixmap::new(w, h).unwrap();
                    let m = p.xf.a().inverse() * mask.xf.a();
                    cov.draw_pixmap(0, 0, (*mask.raster.0).as_ref(), &tiny_skia::PixmapPaint::default(), crate::render::skia_xf(m), None);
                    let data: Vec<u8> = cov.pixels().iter().map(|c| c.red()).collect();
                    if let Some(mk) = tiny_skia::Mask::from_vec(data, tiny_skia::IntSize::from_wh(w, h).unwrap()) {
                        p.raster.make_mut().apply_mask(&mk);
                    }
                } else {
                    n.mask = Some(mask);
                }
            }
        });
    }

    pub fn select_alpha(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.active_pixel() else {
            self.notify("Selecciona una capa de píxeles.", now);
            return;
        };
        let Some(page) = tab.page_of(id) else { return };
        let Some(Kind::Pixel(p)) = tab.doc.get(id).map(|n| &n.kind) else { return };
        let pg = tab.pages()[page].clone();
        let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let mut s = crate::raster::Selection::empty(page, pg.w, pg.h, scale);
        let inv = p.xf.a().inverse();
        for y in 0..s.h {
            for x in 0..s.w {
                let q = inv * Point::new((x as f64 + 0.5) / scale, (y as f64 + 0.5) / scale);
                if q.x >= 0.0 && q.y >= 0.0 {
                    if let Some(c) = p.raster.0.pixel(q.x as u32, q.y as u32) {
                        s.data[(y * s.w + x) as usize] = c.alpha();
                    }
                }
            }
        }
        if let Some(t) = self.tab_mut() {
            t.psel = Some(s);
        }
    }

    /// «Crear selección» (Pixel): a pixel selection the shape of the objects or pictures chosen
    /// inside the picture being edited — a shape's own outline, a text's letters, a picture's
    /// opaque pixels (with its own layers, however deep), a group's members — cut to the edited
    /// picture's canvas (src/picture.rs).
    pub fn select_from_objects(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        if !tab.sel.iter().any(|id| tab.open_pic != Some(*id) && tab.page_of(*id).is_some()) {
            self.notify("Elige primero un objeto o una imagen dentro de la imagen.", now);
            return;
        }
        let Some(s) = tab.selection_from_objects(&self.fonts) else {
            self.notify("Lo elegido no tiene una forma para la selección.", now);
            return;
        };
        if let Some(t) = self.tab_mut() {
            t.psel = Some(s);
        }
    }

    /// Runs a pixel operation on the active pixel layer, limited to the selection.
    pub fn pixel_op(&mut self, label: &str, now: f64, f: &dyn Fn(&mut tiny_skia::Pixmap)) {
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.active_pixel() else {
            self.notify("Selecciona una capa de píxeles en el panel Capas.", now);
            return;
        };
        self.pixel_op_on(id, label, f);
    }

    /// `f` on the pixels of picture `id` (inside the pixel selection, when there is one), as one
    /// step to undo.
    pub fn pixel_op_on(&mut self, id: u64, label: &str, f: &dyn Fn(&mut tiny_skia::Pixmap)) {
        // Only the channels checked in Canales, when they aren't all (src/pixfx.rs).
        if self.channel_op(id, label, f) {
            return;
        }
        self.edit(label, |t| {
            let psel = t.psel.clone();
            if let Some(Node { kind: Kind::Pixel(p), .. }) = t.doc.get_mut(id) {
                let xf = p.xf.a();
                // The pixels as they were, for what the selection leaves out: the step to undo
                // already holds them, so they are shared, not copied (and not kept at all
                // without a selection).
                let orig = psel.is_some().then(|| std::sync::Arc::clone(&p.raster.0));
                let pm = p.raster.make_mut();
                f(pm);
                if let (Some(s), Some(orig)) = (psel, orig) {
                    let w = pm.width();
                    let mask: Vec<u8> = (0..pm.width() * pm.height())
                        .map(|i| {
                            let q = xf * Point::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                            (s.at_pt(q.x, q.y) * 255.0) as u8
                        })
                        .collect();
                    crate::filters::mix_by_mask(pm, &orig, &mask);
                }
            }
        });
    }

    pub fn fill_pixel_selection(&mut self, stroke: bool, now: f64) {
        let fg = self.fg;
        let Some(sel) = self.tab().and_then(|t| t.psel.clone()) else {
            self.notify("Primero haz una selección de píxeles.", now);
            return;
        };
        if let Some(t) = self.tab_mut() {
            t.snapshot(if stroke { "Contornear" } else { "Rellenar" });
        }
        let Some(id) = self.ensure_pixel_layer(sel.page, true) else { return };
        let Some(t) = self.tab_mut() else { return };
        let dpi = t.doc.dpi;
        if let Some(Node { kind: Kind::Pixel(p), .. }) = t.doc.get_mut(id) {
            let xf = p.xf.a();
            let pm = p.raster.make_mut();
            let w = pm.width();
            if stroke {
                let mut pb = tiny_skia::PathBuilder::new();
                for (a, b) in sel.outline() {
                    pb.move_to(a.0 as f32, a.1 as f32);
                    pb.line_to(b.0 as f32, b.1 as f32);
                }
                if let Some(path) = pb.finish() {
                    let mut paint = tiny_skia::Paint::default();
                    paint.set_color(crate::render::skia_color(fg));
                    let st = tiny_skia::Stroke { width: 3.0 * (72.0 / dpi) as f32, ..Default::default() };
                    pm.stroke_path(&path, &paint, &st, crate::render::skia_xf(xf.inverse()), None);
                }
            } else {
                let mask: Vec<u8> = (0..pm.width() * pm.height())
                    .map(|i| {
                        let q = xf * Point::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                        (sel.at_pt(q.x, q.y) * 255.0) as u8
                    })
                    .collect();
                crate::raster::fill_mask(pm, &mask, fg, 1.0);
            }
        }
        t.touch();
    }

    pub fn clear_pixels_in_selection(&mut self) {
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.active_pixel() else { return };
        self.edit("Borrar píxeles", |t| {
            let Some(sel) = t.psel.clone() else { return };
            if let Some(Node { kind: Kind::Pixel(p), .. }) = t.doc.get_mut(id) {
                let xf = p.xf.a();
                let pm = p.raster.make_mut();
                let w = pm.width();
                for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
                    let q = xf * Point::new((i as u32 % w) as f64 + 0.5, (i as u32 / w) as f64 + 0.5);
                    let k = 1.0 - sel.at_pt(q.x, q.y);
                    if k < 1.0 {
                        crate::raster::put(px, [px.red() as f32 * k, px.green() as f32 * k, px.blue() as f32 * k, px.alpha() as f32 * k]);
                    }
                }
            }
        });
    }

    /// Places a picture: into the selected frame (filling it), or on the page.
    pub fn add_picture(&mut self, page: usize, pm: tiny_skia::Pixmap, source: Option<String>, name: &str) {
        let Some(tab) = self.tab() else { return };
        let frame = tab.first_selected().filter(|n| matches!(&n.kind, Kind::Shape(_) | Kind::Text(_))).map(|n| n.id);
        let dpi = tab.doc.dpi;
        let pg = tab.pages().get(page).cloned();
        let name = name.to_string();
        self.edit("Colocar", |t| {
            let id = t.doc.new_id();
            let (w, h) = (pm.width() as f64, pm.height() as f64);
            match frame {
                Some(fid) => {
                    let Some(fb) = t.doc.get(fid).and_then(|n| n.page_bounds()) else { return };
                    let s = (fb.width() / w).max(fb.height() / h);
                    let xf = Affine::translate((fb.x0 + (fb.width() - w * s) / 2.0, fb.y0 + (fb.height() - h * s) / 2.0)) * Affine::scale(s);
                    let pic = Node::new(id, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(xf), source }));
                    if let Some(f) = t.doc.get_mut(fid) {
                        f.children.clear();
                        f.children.push(pic);
                        // A shape becomes a frame keeping its own fill, stroke and effects.
                        if let Kind::Shape(s) = &mut f.kind {
                            s.frame = true;
                        }
                    }
                    t.sel = vec![fid];
                }
                None => {
                    let Some(pg) = pg else { return };
                    let mut s = 72.0 / dpi.max(1.0);
                    let fit = ((pg.w * 0.9) / (w * s)).min((pg.h * 0.9) / (h * s));
                    if fit < 1.0 {
                        s *= fit;
                    }
                    let xf = Affine::translate(((pg.w - w * s) / 2.0, (pg.h - h * s) / 2.0)) * Affine::scale(s);
                    let pic = Node::new(id, &name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(xf), source }));
                    t.insert(page, pic);
                }
            }
        });
    }

    pub fn place(&mut self, _now: f64) {
        let page = self.tab().map(|t| t.page).unwrap_or(0);
        self.ask_file(crate::app::FileWhat::Place { page });
    }

    /// Places the file chosen in «Colocar» on page `page`.
    pub fn place_path(&mut self, path: &std::path::Path, page: usize, now: f64) {
        let path = path.to_path_buf();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        // Text from word processors: into the text, the chosen frame or a new frame.
        if crate::textimport::is_text_file(&path) {
            self.start_text_import(&path, crate::textimport::ImportMode::Place { page }, now);
            return;
        }
        // Every other kind of file YA! Design opens (asked for on 2026-12-28): its own documents
        // (its PDFs and .presscraft files), other PDFs and other programs' drawings (AI, CDR,
        // EPS, EMF, WMF, DXF, ODG, SVGZ…): the objects of their first Lienzo, editable, as one
        // group in the middle of the Lienzo.
        let picture = crate::imgformats::READ_EXTS.contains(&ext.as_str());
        if ext != "svg" && !picture {
            self.place_document(&path, page, None, now);
            return;
        }
        if ext == "svg" {
            match crate::fileio::read_svg(&path) {
                Ok(mut s) => {
                    let (w, h) = (s.w, s.h);
                    let center = self.tab().and_then(|t| t.pages().get(page).map(|p| Point::new(p.w / 2.0, p.h / 2.0))).unwrap_or(Point::ZERO);
                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "SVG".into());
                    // Its texts come in as editable text, in their own fonts where installed.
                    crate::svgtext::resolve(&mut s.texts, &self.fonts);
                    self.edit("Colocar SVG", |t| {
                        let id = t.doc.new_id();
                        let mut g = Node::new(id, &name, Kind::Group);
                        let texts: Vec<Node> = s.texts.iter().map(|x| crate::svgtext::text_node(&mut t.doc, x)).collect();
                        let mut next = t.doc.next_id + 1;
                        for mut n in s.nodes {
                            n.reassign_ids(&mut next);
                            g.children.push(n);
                        }
                        g.children.extend(texts);
                        t.doc.next_id = next;
                        g.transform_by(Affine::translate((center.x - w / 2.0, center.y - h / 2.0)));
                        t.insert(page, g);
                    });
                }
                Err(e) => self.notify(format!("No se pudo colocar: {e}"), now),
            }
            return;
        }
        match crate::fileio::load_image(&path) {
            Ok(pm) => {
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.add_picture(page, pm, Some(path.display().to_string()), &name);
            }
            Err(e) => self.notify(format!("No se pudo colocar: {e}"), now),
        }
    }

    /// «Colocar» a document (YA! Design's own, a PDF, another program's drawing): the objects of
    /// its first Lienzo with something on it, their texts with their stories, as one group named
    /// after the file, centred on `at` (None: the middle of Lienzo `page`), chosen. A font is
    /// opened in the Font mode instead (it has nothing to place). True when something was placed.
    pub(crate) fn place_document(&mut self, path: &std::path::Path, page: usize, at: Option<Point>, now: f64) -> bool {
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Documento".into());
        let doc = match crate::fileio::open_any_with(path, Some(&self.fonts)) {
            Ok(d) => d,
            Err(e) => {
                self.notify(format!("No se pudo colocar {name}: {e}"), now);
                return false;
            }
        };
        if doc.font.is_some() {
            self.notify("Una fuente no se coloca: se abre en el modo Font (Archivo › Abrir).", now);
            return false;
        }
        // Several pages with something on them: a window to choose which (src/placepages.rs).
        if doc.pages.iter().filter(|p| !page_objects(p).is_empty()).count() > 1 {
            let st = crate::placepages::PlacePages::new(doc, &name, page, at, &self.fonts);
            self.dialog = Some(crate::dialogs::Dialog::PlacePages(Box::new(st)));
            return true;
        }
        let Some(tab) = self.tab_mut() else { return false };
        let Some(pi) = place_document_into(tab, &doc, page, at, &name) else {
            self.notify(format!("{name} no tiene nada que colocar."), now);
            return false;
        };
        let fonts = &self.fonts;
        if let Some(t) = self.docs.get_mut(self.active) {
            t.relayout(fonts);
        }
        if doc.pages.len() > 1 {
            self.notify(format!("Se colocó el Lienzo {} de {} de {name}.", pi + 1, doc.pages.len()), now);
        }
        true
    }

    pub fn package(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let Some(dir) = crate::fileio::pick_folder() else { return };
        match crate::fileio::package(tab, &self.fonts, &dir) {
            Ok(folder) => self.notify(format!("Paquete creado en {}", folder.display()), now),
            Err(e) => self.notify(format!("No se pudo empaquetar: {e}"), now),
        }
    }

    pub fn run_export(&mut self, st: crate::dialogs::ExportState, now: f64) {
        let Some(tab) = self.tab() else { return };
        let Some(path) = crate::fileio::pick_export(&tab.title(), st.kind) else { return };
        // «Máxima compatibilidad»: a copy of the document with what the format can't keep as
        // outlines and paths, for the file alone (src/exportcompat.rs).
        let compat = self.compat_tab(&st);
        let Some(tab) = compat.as_ref().or(self.tab()) else { return };
        // Pictures are encoded away from the window: the message comes when they're written.
        match crate::export::export_soon(tab, &self.fonts, &st, &path) {
            Ok(Some(n)) => self.notify(crate::export::exported_message(&path, n), now),
            Ok(None) => self.notice = Some((format!("Exportando {}…", path.display()), f64::MAX)),
            Err(e) => self.notify(format!("No se pudo exportar: {e}"), now),
        }
    }

    /// Exports being written away from the window: their message once each is done; closing
    /// YA! Design waits until they are.
    pub fn export_poll(&mut self, ctx: &egui::Context, now: f64) {
        for msg in crate::export::finished() {
            self.notify(msg, now);
        }
        if crate::export::writing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.quit_requested = true;
            }
            if self.quit_requested && self.notice.is_none() {
                self.notice = Some(("Terminando de exportar…".into(), f64::MAX));
            }
        }
    }

    pub fn open_adjust_dialog(&mut self, i: usize, now: f64) {
        // A picture keeps it live, to edit, turn off or take away (src/pixfx.rs).
        if self.live_adjust_dialog(i) {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.active_pixel() else {
            self.notify("Selecciona una capa de píxeles, o usa Capa › Nueva capa de ajuste.", now);
            return;
        };
        let Some(Kind::Pixel(p)) = tab.doc.get(id).map(|n| &n.kind) else { return };
        let orig = p.raster.clone();
        if let Some(adj) = Adj::all().get(i).cloned() {
            self.dialog = Some(Dialog::Adjust { layer: id, adj, orig });
        }
    }

    pub fn open_filter_dialog(&mut self, k: crate::menus::FilterKind, now: f64) {
        // A picture keeps it live, to edit, turn off or take away (src/pixfx.rs).
        if self.live_filter_dialog(crate::dialogs::default_filter(k)) {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let Some(id) = tab.active_pixel() else {
            self.notify("Los filtros trabajan sobre una capa de píxeles: selecciónala en el panel Capas.", now);
            return;
        };
        let Some(Kind::Pixel(p)) = tab.doc.get(id).map(|n| &n.kind) else { return };
        let orig = p.raster.clone();
        self.dialog = Some(Dialog::Filter { layer: id, filter: crate::dialogs::default_filter(k), orig, preview: true });
    }

    /// Right-click menu on the canvas.
    /// The fill and stroke colours of the first selected object that has them (a shape, a text
    /// frame, the text's own colour).
    pub(crate) fn selection_colors(&self) -> (Option<Rgba>, Option<Rgba>) {
        let Some(tab) = self.tab() else { return (None, None) };
        // A group or a frame chosen: the colours its objects share (2026-12-27).
        if tab.selected().first().is_some_and(|n| n.is_group() || !n.children.is_empty()) {
            if let Some(c) = self.selection_uniform_colors() {
                return c;
            }
        }
        for n in tab.selected() {
            match &n.kind {
                Kind::Shape(s) => return (s.fill.main_color(), s.stroke.visible().then(|| s.stroke.paint.main_color()).flatten()),
                Kind::Text(t) => {
                    let ink = tab.doc.story(t.story).and_then(|s| s.paras.iter().find(|p| p.len() > 0)).map(|p| p.fmt_at(0).color);
                    return (t.fill.main_color().or(ink), t.stroke.visible().then(|| t.stroke.paint.main_color()).flatten());
                }
                _ => {}
            }
        }
        (None, None)
    }

    /// Keeps `c` among the document's swatches (named by its values), unless it's there already.
    pub(crate) fn add_color_to_swatches(&mut self, c: Rgba, now: f64) {
        let Some(tab) = self.tab() else { return };
        if crate::inks::has_swatch(&tab.doc, c) {
            self.notify("Ese color ya está en las muestras.", now);
            return;
        }
        // Named after its exact inks in a print document (inks.rs).
        self.edit("Añadir a las muestras", |t| {
            crate::inks::add_swatch(&mut t.doc, c);
        });
        let name = self.tab().and_then(|t| t.doc.swatches.last()).map(|s| s.name.clone()).unwrap_or_default();
        self.notify(format!("«{name}» se añadió a las muestras."), now);
    }

    pub fn canvas_menu(&mut self, ui: &mut egui::Ui) {
        // A guide right-clicked: its own menu (src/guides.rs).
        if self.guide_menu(ui) {
            return;
        }
        use Action as A;
        let a = |l: &str, act: A| MItem::Act { label: l.into(), act, key: None, checked: None, enabled: true };
        let sub = |l: &str, items: Vec<MItem>| MItem::Sub { label: l.into(), items };
        let (has_sel, has_text, has_frame, shapes) = match self.tab() {
            Some(t) => {
                let s = t.selected();
                (!s.is_empty(), s.iter().any(|n| matches!(n.kind, Kind::Text(_))), s.iter().any(|n| matches!(&n.kind, Kind::Shape(sd) if sd.frame)), s.iter().filter(|n| matches!(n.kind, Kind::Shape(_))).count())
            }
            None => (false, false, false, 0),
        };
        let mut items = vec![];
        // Pixel, with a picture being edited (or chosen): its colour channels (src/channels.rs).
        if self.persona == crate::app::Persona::Pixel && self.tab().is_some_and(|t| t.chosen_picture().is_some()) {
            items.extend([a("Canales", A::ShowChannels), MItem::Sep]);
        }
        // Writing in a text: its paragraph style and notes first, in the Texto menu's order.
        if self.tab().is_some_and(|t| t.text.is_some()) {
            items.push(a("Opciones de estilo de párrafo…", A::TextMore(13)));
            let mut notes = vec![a("Insertar nota al pie", A::TextMore(0)), a("Insertar nota al final", A::TextMore(1))];
            if self.note_at_caret().is_some() {
                notes.push(a("Editar nota…", A::TextMore(2)));
            }
            items.push(sub("Notas", notes));
            items.push(MItem::Sep);
        }
        if has_sel {
            // What the Edición menu has, in its order.
            items.extend([a("Cortar", A::Cut), a("Copiar", A::Copy), a("Copiar propiedades de…", A::CopyPropsFrom), a("Pegar", A::Paste), a("Borrar", A::Delete), MItem::Sep, a("Duplicar", A::Duplicate), a("Duplicación avanzada…", A::ShowSection(0)), MItem::Sep]);
            // What the Objeto menu has, in its order.
            items.extend([a("Agrupar", A::Group), a("Desagrupar", A::Ungroup), MItem::Sep, a("Bloquear", A::Lock), a("Ocultar", A::Hide), MItem::Sep]);
            items.push(sub("Organizar", vec![a("Traer al frente", A::Arrange(2)), a("Hacia delante", A::Arrange(1)), a("Hacia atrás", A::Arrange(-1)), a("Enviar detrás", A::Arrange(-2))]));
            items.push(sub(
                "Alinear",
                vec![
                    a("Izquierda", A::AlignObjects(AlignTo::Left)),
                    a("Centro horizontal", A::AlignObjects(AlignTo::HCenter)),
                    a("Derecha", A::AlignObjects(AlignTo::Right)),
                    MItem::Sep,
                    a("Arriba", A::AlignObjects(AlignTo::Top)),
                    a("Centro vertical", A::AlignObjects(AlignTo::VCenter)),
                    a("Abajo", A::AlignObjects(AlignTo::Bottom)),
                    MItem::Sep,
                    a("Distribuir horizontalmente", A::AlignObjects(AlignTo::DistH)),
                    a("Distribuir verticalmente", A::AlignObjects(AlignTo::DistV)),
                ],
            ));
            {
                use crate::booleans::BoolOp as B;
                items.push(sub("Geometría", vec![a("Añadir", A::Boolean(B::Add)), a("Sustraer", A::Boolean(B::Subtract)), a("Intersección", A::Boolean(B::Intersect)), a("Excluir", A::Boolean(B::Xor)), a("Dividir", A::Boolean(B::Divide))]));
            }
            items.push(MItem::Sep);
            // Shapes and text become outlines to edit node by node (one command for both).
            // Always listed: dimmed when the selection has nothing they apply to.
            items.push(a("Crear contornos", A::CreateOutlines));
            // The line of a shape as a filled outline (its fill kept apart).
            items.push(a("Contornear trazado", A::ExpandStroke));
            items.push(sub("Trazados", vec![a("Combinar", A::CompoundPath), a("Descombinar", A::ReleaseCompound), MItem::Sep, a("Cerrar trazado", A::ClosePath), a("Invertir dirección", A::ReversePath), a("Simplificar trazado", A::SimplifyPath)]));
            // A clipping mask: the shape on top cuts what's under it (Crear), or lets it go
            // (Liberar).
            let (can_make, can_release) = match self.tab() {
                Some(t) => {
                    let order = crate::ops::sel_in_order(t);
                    let top_is_shape = order.last().and_then(|(id, _)| t.doc.get(*id)).is_some_and(|n| matches!(&n.kind, Kind::Shape(s) if !matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_))));
                    (order.len() >= 2 && top_is_shape, t.selected().iter().any(|n| matches!(n.kind, Kind::Shape(_)) && !n.children.is_empty()))
                }
                None => (false, false),
            };
            items.push(sub(
                "Máscara de recorte",
                vec![
                    MItem::Act { label: "Crear".into(), act: A::ClipMask, key: Some("Cmd+7".into()), checked: None, enabled: can_make },
                    MItem::Act { label: "Liberar".into(), act: A::ReleaseClip, key: Some("Alt+Cmd+7".into()), checked: None, enabled: can_release },
                ],
            ));
            // Live copies made on the Lienzo: radial, grid, mirror or linear.
            let repeats = self.tab().is_some_and(|t| t.selected().iter().any(|n| n.repeat.is_some()));
            let mut rep: Vec<MItem> = crate::repeat::KINDS.iter().map(|(k, l)| a(l, A::Repeat(Some(*k)))).collect();
            if repeats {
                rep.extend([MItem::Sep, a("Expandir", A::ExpandRepeat), a("Quitar", A::Repeat(None))]);
            }
            rep.extend([MItem::Sep, a("Opciones de la matriz…", A::ShowSection(1))]);
            items.push(sub("Matriz de repetición", rep));
            items.push(MItem::Sep);
            // The objects kept once as a symbol, whose copies follow it (paleta Símbolos); their
            // outline as an arrowhead for lines (dimmed unless they are vector); and kept, under a
            // name, among the shapes («Formas personalizadas»).
            items.push(a("Crear símbolo", A::MakeSymbol));
            items.push(a("Crear punta con la selección", A::MakeArrow));
            if shapes >= 1 || self.can_keep_shape() {
                items.push(a("Añadir a las formas…", A::AddToShapes));
            }
            if has_frame {
                items.push(sub("Encaje", vec![a("Llenar marco proporcionalmente", A::FitContent(Fit::FillProportional)), a("Encajar contenido proporcionalmente", A::FitContent(Fit::FitProportional)), a("Centrar contenido", A::FitContent(Fit::Center))]));
            }
            items.push(sub("Efectos", vec![a("Sombra paralela", A::DropShadow), a("Resplandor exterior", A::OuterGlow), a("Borrar efectos", A::ClearEffects)]));
            items.push(MItem::Sep);
            // The colours the object wears, kept as swatches.
            let (fill, stroke) = self.selection_colors();
            if fill.is_some() || stroke.is_some() {
                let mut add = vec![];
                if let Some(c) = fill {
                    add.push(a(&format!("Color de relleno ({})", c.to_hex()), A::AddColorToSwatches(c)));
                }
                if let Some(c) = stroke {
                    add.push(a(&format!("Color del trazo ({})", c.to_hex()), A::AddColorToSwatches(c)));
                }
                items.push(sub("Añadir a las muestras", add));
            }
            // Any shape or text holds a picture (the shape keeps its look; the text shows it in
            // its letters).
            if has_frame || shapes == 1 {
                items.push(a("Usar como marco de imagen…", A::Place));
            } else if has_text && self.tab().is_some_and(|t| t.sel.len() == 1) {
                items.push(a("Usar el texto como marco de imagen…", A::Place));
            }
            // What the Texto menu has, in its order.
            if has_text {
                items.push(a("Opciones de marco de texto…", A::TextFrameOptions));
            }
            items.push(sub(
                "Ajuste de texto",
                vec![
                    a("Sin ajuste", A::Wrap(WrapMode::None)),
                    a("Ajustar al cuadro delimitador", A::Wrap(WrapMode::Box)),
                    a("Ajustar a la forma del objeto", A::Wrap(WrapMode::Contour)),
                    a("Saltar objeto", A::Wrap(WrapMode::Jump)),
                    a("Saltar a la columna siguiente", A::Wrap(WrapMode::Column)),
                    a("Contorno personalizado", A::Wrap(WrapMode::Custom)),
                    MItem::Sep,
                    a("Editar contorno de ajuste", A::WrapEdit),
                    a("Opciones de ajuste…", A::ShowTab(0, crate::studio::P_WRAP)),
                ],
            ));
            // Anchored to a text: with a paragraph, as a character, to a text frame, or let go
            // (asked for on 2026-12-26).
            items.push(sub("Anclar a texto", vec![a("Anclar con el párrafo", A::Anchor(0)), a("Anclar como carácter", A::Anchor(1)), a("Anclar a caja de texto", A::Anchor(2)), MItem::Sep, a("Desanclar de texto", A::Anchor(3))]));
        } else {
            items.extend([a("Pegar", A::Paste), a("Colocar…", A::Place), a("Seleccionar todo", A::SelectAll), MItem::Sep, a("Encajar Lienzo en la ventana", A::FitPage), a("Añadir Lienzo", A::AddPage)]);
        }
        // Guides along what's chosen (dimmed with nothing chosen).
        items.extend([MItem::Sep, MItem::Act { label: "Crear guías a partir de objetos".into(), act: A::GuidesFromObjects, key: None, checked: None, enabled: has_sel }]);
        // What was right-clicked: a locked object can be unlocked; hidden objects shown again.
        if let Some((page, pt)) = self.menu_at {
            let (locked, any_hidden, any_locked) = match self.tab() {
                Some(t) => {
                    let tol = 4.0 / t.zoom;
                    let mut locked = None;
                    let (mut hidden, mut lk) = (false, false);
                    if let Some(pg) = t.pages().get(page) {
                        for l in &pg.layers {
                            l.walk(&mut |c| {
                                if !c.visible {
                                    hidden = true;
                                }
                                if c.locked && !c.is_group() {
                                    lk = true;
                                    if c.visible && crate::tools::node_hit(c, pt, tol) {
                                        locked = Some((c.id, c.name.clone()));
                                    }
                                }
                            });
                        }
                    }
                    (locked, hidden, lk)
                }
                None => (None, false, false),
            };
            if locked.is_some() || any_hidden || any_locked {
                items.push(MItem::Sep);
            }
            if let Some((id, name)) = locked {
                items.push(a(&format!("Desbloquear «{name}»"), A::UnlockNode(id)));
            }
            if any_locked {
                items.push(a("Desbloquear todo", A::UnlockAll));
            }
            if any_hidden {
                items.push(a("Mostrar objetos ocultos", A::ShowAll));
            }
        }
        self.gate_items(&mut items);
        let mut chosen = None;
        crate::menus::draw_menu_items(ui, &items, &mut chosen);
        if let Some(act) = chosen {
            let ctx = ui.ctx().clone();
            self.action(act, &ctx);
        }
    }

    /// «Simplificar trazado»: each chosen path (inside groups too) with as few nodes as keep its
    /// shape (curvefit::simplify); says how many nodes went.
    pub(crate) fn simplify_paths(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        let (mut before, mut after) = (0usize, 0usize);
        let mut any_path = false;
        if let Some(t) = self.tab() {
            for id in &ids {
                if let Some(n) = t.doc.get(*id) {
                    n.walk(&mut |c| {
                        if let Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) = &c.kind {
                            any_path = true;
                            let b = p.to_bez();
                            let n0 = crate::curvefit::node_count(&b);
                            before += n0;
                            after += crate::curvefit::simplify(&b).map(|s| crate::curvefit::node_count(&s)).unwrap_or(n0);
                        }
                    });
                }
            }
        }
        if !any_path {
            self.notify("Elige uno o más trazados para simplificarlos (Crear contornos convierte formas y textos en trazados).", now);
            return;
        }
        if after >= before {
            self.notify("Los trazados elegidos ya tienen los nodos justos.", now);
            return;
        }
        self.edit("Simplificar trazado", |t| {
            for id in &ids {
                if let Some(n) = t.doc.get_mut(*id) {
                    n.walk_mut(&mut |c| {
                        if let Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) = &mut c.kind {
                            if let Some(s) = crate::curvefit::simplify(&p.to_bez()) {
                                *p = VPath::from_bez(&s);
                            }
                        }
                    });
                }
            }
        });
        self.notify(format!("Simplificar trazado: de {before} a {after} nodos."), now);
    }
}
