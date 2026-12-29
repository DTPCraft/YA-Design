//! Stitch's interface: the Puntadas tool (a click on any object of the Lienzo — a shape, a text in
//! any installed or active font, a group such as a logo — makes it embroidery; a picture is
//! digitized on its own), the options cards (the chosen objects' stitches, the design and its
//! hoop, its threads, the simulation, auto-digitizing a picture and the machine files), the hoop
//! drawn round the page and the simulation's needle.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::stitch::{self, Block, Design, StitchKind, StitchSpec, MM};
use crate::tools::Tool;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use kurbo::{Affine, Point};
use std::collections::HashMap;
use std::sync::Arc;
use crate::theme::Tip;

pub struct StitchState {
    /// The stitches drawn as thread (else the objects as they are).
    pub realistic: bool,
    /// The simulation: how many stitches are sewn so far (None: all), whether it runs and how
    /// fast (stitches a second).
    pub sim: Option<f64>,
    pub playing: bool,
    pub speed: f64,
    last: f64,
    /// Auto-digitizing: colours, background left out, detail.
    pub colors: u32,
    pub remove_bg: bool,
    pub detail: f32,
    /// The machine file's format (stitch::FORMATS).
    pub format: usize,
    shown: Option<usize>,
    pub now: f64,
    /// The thread's travel shown: from where each run of stitches ends to where the next one
    /// starts (jumps and trims), as dashed lines.
    pub show_jumps: bool,
    /// Sewn in an order with fewer thread changes and shorter travel (the same picture).
    pub optimize: bool,
    /// The monogram being made: its initials (first name, surname, middle), the traditional
    /// order (surname large in the centre), its frame and whether the frame is satin.
    pub mono: [String; 3],
    pub mono_traditional: bool,
    pub mono_frame: usize,
    pub mono_satin: bool,
    /// The machine's settings (src/stitchcards.rs): the thread is trimmed on a jump longer than
    /// `trim_over` mm; a jump shorter than `join_under` mm is sewn as a stitch (when `join_on`);
    /// stitches shorter than `min_stitch` mm are left out (when `clean_on`); stitches a minute.
    pub trim_over: f64,
    pub join_on: bool,
    pub join_under: f64,
    pub clean_on: bool,
    pub min_stitch: f64,
    pub spm: f64,
    /// The thread chart the Hilos card and the production sheet name threads in.
    pub chart: crate::stitchlib::ThreadChart,
    /// The density of thread seen over the Lienzo.
    pub show_density: bool,
    /// The hoop's size being typed (mm); None: the page's own.
    pub hoop_edit: Option<(f64, f64)>,
    /// The warning of the Revisión card marked on the Lienzo: its object and what is wrong.
    pub flag: Option<(u64, crate::stitchcheck::Problem)>,
}

impl StitchState {
    /// How the machine design is made from the stitches.
    pub fn design_opts(&self) -> stitch::DesignOpts {
        stitch::DesignOpts { trim_over: self.trim_over, join_under: if self.join_on { self.join_under } else { 0.0 }, min_stitch: if self.clean_on { self.min_stitch } else { 0.0 } }
    }
}

impl Default for StitchState {
    fn default() -> Self {
        StitchState {
            realistic: true,
            sim: None,
            playing: false,
            speed: 400.0,
            last: 0.0,
            colors: 5,
            remove_bg: true,
            detail: 45.0,
            format: 0,
            shown: None,
            now: 0.0,
            show_jumps: true,
            optimize: true,
            mono: ["A".into(), "B".into(), "C".into()],
            mono_traditional: true,
            mono_frame: 1,
            mono_satin: true,
            trim_over: 3.0,
            join_on: true,
            join_under: 1.0,
            clean_on: true,
            min_stitch: 0.2,
            spm: 700.0,
            chart: crate::stitchlib::ThreadChart::Brother,
            show_density: false,
            hoop_edit: None,
            flag: None,
        }
    }
}

/// The monogram's frames (the first: none).
pub const MONO_FRAMES: [&str; 8] = ["Sin marco", "Círculo", "Óvalo", "Rombo", "Escudo", "Hexágono", "Festón", "Cuadrado redondeado"];

/// A monogram frame `size` big: its geometry and its box.
fn mono_frame_geom(kind: usize, size: f64) -> Option<(Geom, f64, f64)> {
    match kind {
        1 => Some((Geom::Ellipse { w: size, h: size }, size, size)),
        2 => Some((Geom::Ellipse { w: size * 0.78, h: size }, size * 0.78, size)),
        3 => Some((Geom::Polygon { w: size, h: size, sides: 4, star: false, inner: 0.5, round: 0.0, twist: 0.0 }, size, size)),
        4 => {
            let (w, h) = (size * 0.86, size);
            let mut b = kurbo::BezPath::new();
            b.move_to((0.0, 0.0));
            b.quad_to((w / 2.0, 0.08 * h), (w, 0.0));
            b.line_to((w, 0.45 * h));
            b.curve_to((w, 0.75 * h), (0.68 * w, 0.9 * h), (w / 2.0, h));
            b.curve_to((0.32 * w, 0.9 * h), (0.0, 0.75 * h), (0.0, 0.45 * h));
            b.close_path();
            Some((Geom::Path(VPath::from_bez(&b)), w, h))
        }
        5 => Some((Geom::Polygon { w: size, h: size * 0.88, sides: 6, star: false, inner: 0.5, round: 0.0, twist: 0.0 }, size, size * 0.88)),
        6 => {
            let r = size / 2.0;
            let mut b = kurbo::BezPath::new();
            for i in 0..=160 {
                let a = std::f64::consts::TAU * i as f64 / 160.0;
                let rr = r * (0.9 + 0.1 * (8.0 * a).cos().abs());
                let p = (r + rr * a.cos(), r + rr * a.sin());
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close_path();
            Some((Geom::Path(VPath::from_bez(&b)), size, size))
        }
        7 => Some((Geom::Rect { w: size, h: size, r: size * 0.18, rc: None, ck: None }, size, size)),
        _ => None,
    }
}

fn leaves(n: &Node, out: &mut Vec<u64>) {
    match &n.kind {
        Kind::Group => {
            for c in &n.children {
                leaves(c, out);
            }
        }
        Kind::Shape(_) | Kind::Text(_) => out.push(n.id),
        _ => {}
    }
}

impl App {
    /// The chosen objects' parts that can be embroidered (a group's members, deep).
    fn stitch_leaves(&self) -> Vec<u64> {
        let Some(tab) = self.tab() else { return vec![] };
        let mut out = vec![];
        for id in &tab.sel {
            if let Some(n) = tab.doc.get(*id) {
                leaves(n, &mut out);
            }
        }
        out
    }

    /// The Puntadas tool's press: the object under it becomes embroidery (a picture is
    /// digitized), chosen with the selection tool.
    pub(crate) fn stitch_press(&mut self, page: usize, p: Point) -> bool {
        let Some(tab) = self.tab() else { return true };
        let tol = 4.0 / tab.zoom;
        let hit = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, p, tol, false));
        match hit {
            Some(id) => {
                let pixel = matches!(tab.doc.get(id).map(|n| &n.kind), Some(Kind::Pixel(_)));
                if pixel {
                    self.stitch_autodigitize(id);
                } else {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                    self.stitch_convert(&[id]);
                }
                self.set_tool(Tool::Move);
            }
            None => {
                if let Some(t) = self.tab_mut() {
                    t.sel.clear();
                }
            }
        }
        true
    }

    /// Makes these objects embroidery (each part of a group with the stitch that suits it).
    pub(crate) fn stitch_convert(&mut self, ids: &[u64]) {
        let mut count = 0;
        self.edit("Convertir en bordado", |t| {
            for id in ids {
                if let Some(n) = t.doc.get_mut(*id) {
                    n.walk_mut(&mut |m| {
                        if m.stitch.is_none() && matches!(m.kind, Kind::Shape(_) | Kind::Text(_)) {
                            if let Some(s) = stitch::auto_spec(m) {
                                m.stitch = Some(Box::new(s));
                                count += 1;
                            }
                        }
                    });
                }
            }
        });
        let now = self.stitch.now;
        if count > 0 {
            // The stitches in the optimised order (asked for on 2026-12-28): the same thread's
            // objects one after another, each entered nearest where the last one ended.
            self.stitch.optimize = true;
            let saved = self.stitch_jumps_saved();
            let mut msg = format!("{count} objeto{} ahora se borda{}.", if count == 1 { "" } else { "s" }, if count == 1 { "" } else { "n" });
            if saved > 0 {
                msg.push_str(&format!(" Orden de puntadas optimizado: {saved} salto{} menos.", if saved == 1 { "" } else { "s" }));
            }
            self.notify(msg, now);
        }
    }

    /// How many jumps the optimised order saves over sewing the page as the layers give it.
    pub(crate) fn stitch_jumps_saved(&self) -> usize {
        let Some(tab) = self.tab() else { return 0 };
        let Some(pg) = tab.pages().get(tab.page) else { return 0 };
        let plain: Vec<Block> = stitch::page_blocks(pg, &tab.doc, &tab.layouts).iter().flat_map(|(_, bs)| bs.iter().cloned()).collect();
        let before = Design::from_blocks_with("", &plain, &self.stitch.design_opts()).stats().jumps;
        before.saturating_sub(self.stitch_design().stats().jumps)
    }

    fn stitch_remove(&mut self, ids: &[u64]) {
        self.edit("Quitar el bordado", |t| {
            for id in ids {
                if let Some(n) = t.doc.get_mut(*id) {
                    n.walk_mut(&mut |m| m.stitch = None);
                }
            }
        });
    }

    /// A picture digitized: its colours traced into shapes (the background left out), each one
    /// filled with stitches in its colour, grouped above the picture, which is hidden.
    pub(crate) fn stitch_autodigitize(&mut self, id: u64) {
        let now = self.stitch.now;
        let Some((pm, xf, name)) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| if let Kind::Pixel(p) = &n.kind { Some((p.raster.0.clone(), p.xf.a(), n.name.clone())) } else { None }) else { return };
        // Small enough to trace at once.
        let long = pm.width().max(pm.height()) as f64;
        let k = (420.0 / long).min(1.0);
        let pic = if k < 1.0 {
            let (w, h) = (((pm.width() as f64) * k).round().max(1.0) as u32, ((pm.height() as f64) * k).round().max(1.0) as u32);
            let Some(mut small) = tiny_skia::Pixmap::new(w, h) else { return };
            small.draw_pixmap(0, 0, pm.as_ref().as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, tiny_skia::Transform::from_scale(k as f32, k as f32), None);
            Arc::new(small)
        } else {
            pm.clone()
        };
        let mut opts = crate::trace::TraceOpts::default();
        opts.preset = crate::trace::Preset::Logo;
        opts.colors = self.stitch.colors.clamp(2, 16);
        opts.background = if self.stitch.remove_bg { crate::trace::Background::Edge } else { crate::trace::Background::Keep };
        opts.stacked = false;
        opts.merge = true;
        opts.by_color = false;
        opts.detail = self.stitch.detail;
        opts.smooth = 70.0;
        opts.specks = 35.0;
        opts.gradients = false;
        opts.detect_gradients = false;
        opts.contours = false;
        opts.enlarge = false;
        let Some(res) = crate::trace::trace_now(pic, opts) else {
            self.notify("No se pudo digitalizar la imagen.", now);
            return;
        };
        if res.shapes.is_empty() {
            self.notify("Con estos ajustes no queda nada que bordar: prueba con más colores o sin quitar el fondo.", now);
            return;
        }
        let a = xf * Affine::scale(pm.width() as f64 / res.w.max(1) as f64);
        let mut made = 0;
        self.edit("Autodigitalizar", |t| {
            let gid = t.doc.new_id();
            let mut group = Node::new(gid, &format!("Bordado · {name}"), Kind::Group);
            group.expanded = false;
            for (i, s) in res.shapes.iter().enumerate() {
                let Some(crate::trace::TFill::Solid(c)) = &s.fill else { continue };
                let mut p = s.path.clone();
                p.apply_affine(a);
                let mut n = Node::new(t.doc.new_id(), &format!("Relleno {}", i + 1), Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&p)), fill: Paint::Solid(*c), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
                // Rows at alternate angles so neighbouring areas show apart.
                n.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Fill, angle: if i % 2 == 0 { 45.0 } else { 135.0 }, ..StitchSpec::default() }));
                group.children.push(n);
            }
            let page = t.doc.find(id).map(|p| p.page).unwrap_or(t.page);
            t.sel = vec![id];
            t.insert(page, group);
            if let Some(n) = t.doc.get_mut(id) {
                n.visible = false;
            }
            t.sel = vec![gid];
            made = gid;
        });
        if made != 0 {
            self.set_tool(Tool::Move);
            self.notify(format!("Imagen digitalizada: {} rellenos en {} colores, agrupados sobre ella (la imagen queda oculta).", res.shapes.len(), res.palette.len()), now);
        }
    }

    /// The page's design for machines (and its blocks in order), each closed loop entered where
    /// the needle is when its turn comes (src/stitchmore.rs `with_entries`).
    pub(crate) fn stitch_blocks(&self) -> Vec<(u64, Arc<Vec<Block>>)> {
        let Some(tab) = self.tab() else { return vec![] };
        let Some(pg) = tab.pages().get(tab.page) else { return vec![] };
        crate::stitchcards::entered(stitch::page_blocks(pg, &tab.doc, &tab.layouts), self.stitch.optimize)
    }

    pub(crate) fn stitch_design(&self) -> Design {
        let page = self.stitch_blocks();
        let name = self.tab().map(|t| t.doc.title.clone()).unwrap_or_else(|| "Bordado".into());
        // Kept while nothing that makes it changes (the options are drawn every frame).
        let bk = crate::stitchcards::blocks_key(&page);
        let key = crate::stitchcards::design_key(bk, &name, &self.stitch);
        if let Some(d) = crate::stitchcards::kept_design(key) {
            return (*d).clone();
        }
        // In the order the simulation and the thread's travel show.
        let order = crate::stitchcards::sewn_order(&page, bk, self.stitch.optimize);
        let blocks: Vec<Block> = order.iter().map(|(i, b)| page[*i].1[*b].clone()).collect();
        let d = Design::from_blocks_with(&name, &blocks, &self.stitch.design_opts());
        crate::stitchcards::keep_design(key, &d);
        d
    }

    pub(crate) fn stitch_export(&mut self) {
        let now = self.stitch.now;
        let d = self.stitch_design();
        if d.stitches.len() < 2 {
            self.notify("El Lienzo no tiene nada bordado: convierte objetos en bordado primero.", now);
            return;
        }
        let ext = stitch::FORMATS[self.stitch.format.min(stitch::FORMATS.len() - 1)].0;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let Some(path) = crate::fileio::pick_save(&d.name, ext) else { return };
            match std::fs::write(&path, stitch::write(&d, ext)) {
                Ok(()) => self.notify(format!("Bordado guardado: {}", path.display()), now),
                Err(e) => self.notify(format!("No se pudo guardar el bordado: {e}"), now),
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = ext;
            self.notify("Exportar el bordado llegará pronto a esta plataforma.", now);
        }
    }

    /// Reads a machine file into the page: each colour as stitches exactly where the needle goes.
    pub(crate) fn stitch_import(&mut self) {
        let now = self.stitch.now;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let Some(path) = rfd::FileDialog::new().set_title("Importar bordado").add_filter("Bordados", &["dst", "pes", "pec", "jef", "exp"]).pick_file() else { return };
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let Ok(data) = std::fs::read(&path) else {
                self.notify("No se pudo leer el archivo.", now);
                return;
            };
            match stitch::read(&data, &ext) {
                Some(d) => self.stitch_place(&d, &path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()),
                None => self.notify("Este archivo de bordado no se puede leer.", now),
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.notify("Importar bordados llegará pronto a esta plataforma.", now);
    }

    /// A design read from a file, in the middle of the page, chosen.
    pub(crate) fn stitch_place(&mut self, d: &Design, name: &str) {
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let Some(pg) = tab.pages().get(page) else { return };
        let at = Point::new(pg.w / 2.0, pg.h / 2.0);
        self.edit("Importar bordado", |t| {
            let mut next = || t.doc.new_id();
            let nodes = stitch::design_nodes(d, at, &mut next);
            let gid = t.doc.new_id();
            let mut group = Node::new(gid, if name.is_empty() { "Bordado importado" } else { name }, Kind::Group);
            group.children = nodes;
            t.insert(page, group);
        });
        self.set_tool(Tool::Move);
    }

    /// The hoop: the page as big as it, the design kept in its middle.
    pub(crate) fn stitch_set_hoop(&mut self, w_mm: f64, h_mm: f64) {
        self.edit("Bastidor", |t| {
            let page = t.page;
            let Some(pg) = t.pages_mut().get_mut(page) else { return };
            let (w, h) = (w_mm * MM, h_mm * MM);
            let d = kurbo::Vec2::new((w - pg.w) / 2.0, (h - pg.h) / 2.0);
            pg.w = w;
            pg.h = h;
            pg.keep_own_setup();
            for l in &mut pg.layers {
                for c in &mut l.children {
                    c.transform_by(Affine::translate(d));
                }
            }
            t.need_fit = true;
        });
    }

    /// Each frame in Stitch: the simulation goes on, and what it shows reaches the drawing.
    pub(crate) fn stitch_frame(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let dt = (now - self.stitch.last).clamp(0.0, 0.2);
        self.stitch.last = now;
        self.stitch.now = now;
        let active = self.persona == crate::app::Persona::Stitch && self.stitch.sim.is_some();
        if !active {
            if stitch::SIM.lock().map(|s| s.is_some()).unwrap_or(false) {
                if let Ok(mut s) = stitch::SIM.lock() {
                    *s = None;
                }
                self.stitch.shown = None;
                if let Some(t) = self.tab_mut() {
                    t.canvas.key = None;
                }
            }
            return;
        }
        // Each block starts where the ones sewn before it end, in the order the design sews.
        let (page, order) = self.stitch_sewn();
        let mut starts: HashMap<(u64, usize), usize> = HashMap::new();
        let mut total = 0;
        for (i, bi) in order.iter() {
            starts.insert((page[*i].0, *bi), total);
            total += page[*i].1[*bi].segments();
        }
        let mut n = self.stitch.sim.unwrap_or(0.0);
        if self.stitch.playing {
            n += self.stitch.speed * dt;
            if n >= total as f64 {
                n = total as f64;
                self.stitch.playing = false;
            }
            ctx.request_repaint();
        }
        self.stitch.sim = Some(n.clamp(0.0, total as f64));
        let shown = n as usize;
        if self.stitch.shown != Some(shown) {
            self.stitch.shown = Some(shown);
            if let Ok(mut s) = stitch::SIM.lock() {
                *s = Some((shown, starts));
            }
            if let Some(t) = self.tab_mut() {
                t.canvas.key = None;
            }
        }
    }

    /// The hoop round the page, and the needle where the simulation is.
    pub(crate) fn paint_stitch(&self, painter: &egui::Painter, view: egui::Rect) {
        if self.persona != crate::app::Persona::Stitch {
            return;
        }
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let Some(pg) = tab.pages().get(page) else { return };
        let a = crate::canvas::page_to_screen(tab, view, page, Point::new(0.0, 0.0));
        let b = crate::canvas::page_to_screen(tab, view, page, Point::new(pg.w, pg.h));
        let r = egui::Rect::from_two_pos(a, b);
        let ring = r.expand(9.0);
        let rad = (ring.width().min(ring.height()) * 0.08).clamp(6.0, 40.0);
        painter.rect_stroke(ring, rad, Stroke::new(7.0, Color32::from_rgba_unmultiplied(150, 140, 125, 150)), egui::StrokeKind::Middle);
        painter.rect_stroke(ring.shrink(3.5), rad, Stroke::new(1.0, Color32::from_rgba_unmultiplied(90, 80, 70, 120)), egui::StrokeKind::Middle);
        // The hoop's middle marks.
        let c = r.center();
        let mark = Color32::from_rgba_unmultiplied(120, 120, 128, 120);
        for (from, to) in [(egui::pos2(r.left(), c.y), egui::pos2(r.left() + 8.0, c.y)), (egui::pos2(r.right() - 8.0, c.y), egui::pos2(r.right(), c.y)), (egui::pos2(c.x, r.top()), egui::pos2(c.x, r.top() + 8.0)), (egui::pos2(c.x, r.bottom() - 8.0), egui::pos2(c.x, r.bottom()))] {
            painter.line_segment([from, to], Stroke::new(1.0, mark));
        }
        // How much thread each part of the cloth gets, when it is asked for.
        self.paint_density(painter, view);
        self.paint_flag(painter, view);
        // The thread's travel: where each run of stitches ends to where the next starts (a jump
        // inside an object, from one object or colour to the next), up to the needle while
        // sewing.
        // (In the order the design sews, as the simulation does.)
        let (sewn_page, sewn) = self.stitch_sewn();
        if self.stitch.show_jumps {
            let mut left = self.stitch.shown.unwrap_or(usize::MAX);
            let mut last: Option<Point> = None;
            let mut count = 0usize;
            let ink = Color32::from_rgba_unmultiplied(220, 38, 80, 210);
            'travel: for (oi, bi) in sewn.iter() {
                let bl = &sewn_page[*oi].1[*bi];
                let mut prev: Option<Point> = None;
                for (i, (p, jump)) in bl.pts.iter().enumerate() {
                    let from = if i == 0 { last } else if *jump { prev } else { None };
                    if let Some(q) = from {
                        if q.distance(*p) > 0.6 * crate::stitch::MM && count < 4000 {
                            let (a, b) = (crate::canvas::page_to_screen(tab, view, page, q), crate::canvas::page_to_screen(tab, view, page, *p));
                            painter.add(egui::Shape::dashed_line(&[a, b], Stroke::new(1.1, ink), 4.0, 3.0));
                            painter.circle_stroke(a, 2.6, Stroke::new(1.1, ink));
                            painter.circle_filled(b, 2.2, ink);
                            count += 1;
                        }
                    }
                    if prev.is_some() && !jump {
                        if left == 0 {
                            break 'travel;
                        }
                        left -= 1;
                    }
                    prev = Some(*p);
                }
                if let Some(p) = prev {
                    last = Some(p);
                }
            }
        }
        // The needle.
        if let Some(n) = self.stitch.shown {
            let mut left = n;
            let mut at: Option<Point> = None;
            'outer: for (oi, bi) in sewn.iter() {
                let bl = &sewn_page[*oi].1[*bi];
                let mut prev: Option<Point> = None;
                for (p, jump) in &bl.pts {
                    if prev.is_some() && !jump {
                        if left == 0 {
                            break 'outer;
                        }
                        left -= 1;
                    }
                    prev = Some(*p);
                    at = Some(*p);
                }
            }
            if let Some(p) = at {
                let s = crate::canvas::page_to_screen(tab, view, page, p);
                painter.circle_stroke(s, 7.0, Stroke::new(1.5, self.pal.accent));
                painter.line_segment([s - Vec2::new(11.0, 0.0), s + Vec2::new(11.0, 0.0)], Stroke::new(1.0, self.pal.accent));
                painter.line_segment([s - Vec2::new(0.0, 11.0), s + Vec2::new(0.0, 11.0)], Stroke::new(1.0, self.pal.accent));
            }
        }
    }

    /// Stitch's cards in the options panel.
    pub(crate) fn stitch_options(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{fold_section, section};
        let pal = self.pal;
        self.stitch.now = ui.input(|i| i.time);
        let leaves = self.stitch_leaves();
        let (embroidered, plain): (Vec<u64>, Vec<u64>) = {
            let tab = self.tab();
            leaves.iter().copied().partition(|id| tab.and_then(|t| t.doc.get(*id)).is_some_and(|n| n.stitch.is_some()))
        };
        let pictures: Vec<u64> = self.tab().map(|t| t.sel.iter().copied().filter(|id| matches!(t.doc.get(*id).map(|n| &n.kind), Some(Kind::Pixel(_)))).collect()).unwrap_or_default();
        section(ui, &pal, "Bordado", None, |ui| {
            if leaves.is_empty() && pictures.is_empty() {
                crate::theme::note(ui, "Cualquier objeto del Lienzo se puede bordar: formas, textos con cualquier fuente, un logotipo agrupado o una imagen. Elígelo y conviértelo, o haz clic en él con la herramienta Puntadas.");
                if ui.button("Convertir todo el Lienzo").tip("Todos los objetos del Lienzo pasan a bordarse").clicked() {
                    let ids: Vec<u64> = self.tab().and_then(|t| t.pages().get(t.page).map(|p| p.layers.iter().flat_map(|l| l.children.iter().map(|c| c.id)).collect())).unwrap_or_default();
                    self.stitch_convert(&ids);
                }
            }
            if !plain.is_empty() {
                let n = plain.len();
                if crate::dialogs_ui::primary(ui, &pal, &format!("Convertir en bordado ({n})")) {
                    let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                    self.stitch_convert(&sel);
                }
            }
            if !pictures.is_empty() {
                crate::theme::note(ui, "Una imagen se borda digitalizándola: sus colores pasan a rellenos de puntadas (abajo, «Autodigitalizar»).");
            }
            if let Some(first) = embroidered.first().copied() {
                self.stitch_spec_ui(ui, first, &embroidered);
            }
        });
        fold_section(ui, &pal, "stitch-mono", "Monograma", false, |ui| self.monogram_card(ui));
        if !pictures.is_empty() {
            section(ui, &pal, "Autodigitalizar", None, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Colores");
                    crate::theme::num_field!(ui, &mut self.stitch.colors, 2..=16, ui.add(crate::units::Num::new(&mut self.stitch.colors).range(2..=16)));
                });
                crate::theme::pslider(ui, "Detalle", &mut self.stitch.detail, 0.0..=100.0, "", 0, false);
                crate::theme::checkbox(ui, &mut self.stitch.remove_bg, "Sin bordar el fondo");
                if crate::dialogs_ui::primary(ui, &pal, "Autodigitalizar") {
                    self.stitch_autodigitize(pictures[0]);
                }
            });
        }
        // The design.
        let d = self.stitch_design();
        let st = d.stats_at(self.stitch.spm);
        section(ui, &pal, "Diseño", None, |ui| {
            let line = |ui: &mut egui::Ui, name: &str, value: String| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).size(11.0).color(pal.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(value).size(12.0).color(pal.ink));
                    });
                });
            };
            line(ui, "Puntadas", thousands(st.stitches));
            line(ui, "Colores", st.colors.to_string());
            line(ui, "Saltos y cortes", format!("{} · {}", st.jumps, st.trims));
            line(ui, "Tamaño", format!("{} × {} mm", dec(st.w), dec(st.h)));
            line(ui, "Hilo", format!("{} m", dec(st.thread_m)));
            line(ui, "Tiempo", format!("{} min", dec(st.minutes)));
            self.stitch_hoop_rows(ui, &st);
            self.stitch_fabric_row(ui);
            let mut real = self.stitch.realistic;
            if crate::theme::checkbox(ui, &mut real, "Ver las puntadas como hilo").changed() {
                self.stitch.realistic = real;
                if let Some(t) = self.tab_mut() {
                    t.canvas.key = None;
                }
            }
            crate::theme::checkbox(ui, &mut self.stitch.optimize, "Orden optimizado").tip("Menos cambios de hilo y saltos más cortos: cada objeto se adelanta cuando nada de lo que pisa se borda antes, sin cambiar el dibujo");
            crate::theme::checkbox(ui, &mut self.stitch.show_jumps, "Ver el paso del hilo (saltos)").tip("Una línea discontinua de donde termina cada tramo de puntadas a donde empieza el siguiente: los saltos y cortes que hará la máquina");
        });
        self.stitch_review_card(ui);
        self.stitch_threads_card(ui, &d);
        section(ui, &pal, "Simulación", None, |ui| {
            // The stitches the simulation sews in all, and where each colour begins.
            let (starts, sim_total) = self.stitch_color_starts();
            let total = sim_total as f64;
            let mut n = self.stitch.sim.unwrap_or(total);
            if crate::theme::pslider(ui, "Puntada", &mut n, 0.0..=total.max(1.0), "", 0, false).changed() {
                self.stitch.sim = Some(n);
                self.stitch.playing = false;
            }
            ui.horizontal_wrapped(|ui| {
                let playing = self.stitch.playing;
                if ui.button(if playing { "Pausa" } else { "Bordar" }).tip("Recorre el diseño puntada a puntada").clicked() {
                    if playing {
                        self.stitch.playing = false;
                    } else {
                        if self.stitch.sim.is_none_or(|v| v >= total) {
                            self.stitch.sim = Some(0.0);
                        }
                        self.stitch.playing = true;
                        ui.ctx().request_repaint();
                    }
                }
                if ui.button("Ver todo").clicked() {
                    self.stitch.sim = None;
                    self.stitch.playing = false;
                }
            });
            // From colour to colour.
            let (mut back, mut next) = (false, false);
            ui.horizontal(|ui| {
                let bw = crate::theme::share_w(ui, &[], 2, 6.0);
                ui.add_enabled_ui(starts.len() > 1, |ui| {
                    back = crate::theme::fit_button(ui, bw, "‹ Color").tip("Al principio de este color, o del anterior si ya estás en él").clicked();
                    next = crate::theme::fit_button(ui, bw, "Color ›").tip("Al principio del color siguiente").clicked();
                });
            });
            if back || next {
                let at = self.stitch.sim.unwrap_or(total);
                let to = if next { starts.iter().find(|s| **s as f64 > at + 0.5).map(|s| *s as f64).unwrap_or(total) } else { starts.iter().rev().find(|s| (**s as f64) < at - 0.5).map(|s| *s as f64).unwrap_or(0.0) };
                self.stitch.sim = Some(to);
                self.stitch.playing = false;
            }
            let mut speed = self.stitch.speed;
            crate::theme::segmented(ui, &pal, &mut speed, &[(120.0, "Lenta"), (400.0, "Normal"), (2000.0, "Rápida")], ui.available_width());
            self.stitch.speed = speed;
        });
        self.stitch_machine_card(ui, &d);
    }

    /// The chosen embroidered objects' stitches (what's changed reaches all of them).
    fn stitch_spec_ui(&mut self, ui: &mut egui::Ui, first: u64, ids: &[u64]) {
        let pal = self.pal;
        let Some((s0, has_line)) = self.tab().and_then(|t| t.doc.get(first)).and_then(|n| n.stitch.as_ref().map(|s| ((**s).clone(), matches!(&n.kind, Kind::Shape(sd) if sd.stroke.visible())))) else { return };
        let is_text = self.tab().and_then(|t| t.doc.get(first)).is_some_and(|n| matches!(n.kind, Kind::Text(_)));
        let has_fill_area = self.tab().and_then(|t| t.doc.get(first)).is_some_and(|n| match &n.kind {
            Kind::Shape(sd) => !sd.fill.is_none(),
            Kind::Text(_) => true,
            _ => false,
        });
        let mut s = s0.clone();
        ui.add_space(2.0);
        // What it is now: its stitch's picture and name.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            crate::icons::paint(ui, s.kind.icon(), r, pal.accent);
            let what = if ids.len() > 1 { format!("{} · {} objetos", s.kind.name(), ids.len()) } else { s.kind.name().to_string() };
            ui.label(RichText::new(what).font(crate::theme::semibold(12.0)).color(pal.ink));
        });
        if s.kind == StitchKind::Manual {
            crate::theme::note(ui, "Puntadas a mano: la aguja pasa por cada nodo del trazado. Muévelos, añádelos o quítalos con las herramientas de nodos.");
        }
        {
            let mut k = s.kind;
            ui.horizontal(|ui| {
                ui.label("Puntada");
                crate::theme::combo("stitch-kind").width(ui.available_width()).selected_text(k.name()).show_ui(ui, |ui| {
                    for kind in StitchKind::PICK {
                        ui.selectable_value(&mut k, kind, kind.name());
                    }
                });
            });
            s.kind = k;
        }
        egui::Grid::new("stitch-spec").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Hilo");
            ui.horizontal(|ui| {
                let mut own = s.color.is_none();
                if crate::theme::checkbox(ui, &mut own, "Del objeto").changed() {
                    s.color = if own { None } else { Some(Rgba::hex(0x1D1D1F)) };
                }
                if let Some(c) = &mut s.color {
                    crate::colorui::edit(ui, c);
                }
            });
            ui.end_row();
            let mm = |ui: &mut egui::Ui, name: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| {
                ui.label(name).tip(tip);
                crate::theme::num_field!(ui, v, lo..=hi, ui.add(crate::units::Num::new(v).range(lo..=hi).speed(0.02).max_decimals(2).suffix(" mm")));
                ui.end_row();
            };
            match s.kind {
                StitchKind::Fill => {
                    ui.label("Estilo");
                    let mut fs = s.fill_style;
                    crate::theme::combo("stitch-fillstyle").width(ui.available_width()).selected_text(fs.name()).show_ui(ui, |ui| {
                        for f in crate::stitchpro::FillStyle::ALL {
                            ui.selectable_value(&mut fs, f, f.name()).tip(f.tip());
                        }
                    });
                    s.fill_style = fs;
                    ui.end_row();
                    let rows = matches!(fs, crate::stitchpro::FillStyle::Tatami | crate::stitchpro::FillStyle::Satin);
                    if rows {
                        ui.label("Ángulo");
                        crate::theme::num_field!(ui, &mut s.angle, -180.0..=180.0, ui.add(crate::units::Num::new(&mut s.angle).range(-180.0..=180.0).speed(1.0).suffix("°")));
                        ui.end_row();
                    }
                    mm(ui, "Densidad", &mut s.density, 0.15, 3.0, "La distancia entre filas: menos, más cubierto");
                    if fs != crate::stitchpro::FillStyle::Satin {
                        mm(ui, "Largo de puntada", &mut s.fill_len, 1.0, 8.0, "Cada puntada de una fila");
                    }
                    if fs == crate::stitchpro::FillStyle::Tatami {
                        ui.label("Desfase").tip("Cuánto se desplazan las puntadas de una fila respecto a la anterior: cambia el dibujo del relleno");
                        let mut sg = s.stagger;
                        crate::theme::combo("stitch-stagger").width(ui.available_width()).selected_text(sg.name()).show_ui(ui, |ui| {
                            for g in crate::stitchpro::Stagger::ALL {
                                ui.selectable_value(&mut sg, g, g.name());
                            }
                        });
                        s.stagger = sg;
                        ui.end_row();
                    }
                    if fs == crate::stitchpro::FillStyle::Satin {
                        mm(ui, "Largo máximo", &mut s.split_len, 0.0, 12.0, "Las puntadas más largas se parten en trozos (0: hasta 12 mm)");
                    }
                    if rows {
                        mm(ui, "Compensación", &mut s.pull, 0.0, 1.5, "La tela tira de las puntadas: se alargan esto");
                    }
                }
                StitchKind::Satin => {
                    if !has_line {
                        mm(ui, "Ancho", &mut s.width, 0.5, 12.0, "El ancho de la columna (sin trazo, en el contorno)");
                    }
                    mm(ui, "Densidad", &mut s.density, 0.15, 2.0, "La distancia entre puntadas a lo largo de la columna");
                    mm(ui, "Compensación", &mut s.pull, 0.0, 1.5, "La tela tira de las puntadas: se alargan esto");
                }
                StitchKind::Cross => {
                    mm(ui, "Tamaño de la cruz", &mut s.cell, 0.8, 12.0, "Lo que mide cada cruz");
                    if has_fill_area {
                        ui.label("Ángulo");
                        crate::theme::num_field!(ui, &mut s.angle, -180.0..=180.0, ui.add(crate::units::Num::new(&mut s.angle).range(-180.0..=180.0).speed(1.0).suffix("°")));
                        ui.end_row();
                    }
                }
                StitchKind::Blanket => {
                    mm(ui, "Largo de la púa", &mut s.cell, 0.5, 12.0, "Lo que sobresale cada púa de la línea");
                    mm(ui, "Separación", &mut s.gap, 0.8, 12.0, "La distancia entre púas");
                }
                StitchKind::Run | StitchKind::Manual => {
                    if s.kind == StitchKind::Run {
                        mm(ui, "Largo de puntada", &mut s.run_len, 0.5, 8.0, "Cada puntada a lo largo de la línea");
                    }
                }
                StitchKind::Motif | StitchKind::MotifRun => {
                    ui.label("Motivo");
                    let mut m = s.motif;
                    crate::theme::combo("stitch-motif").width(140.0).selected_text(m.name()).show_ui(ui, |ui| {
                        for mo in crate::stitchmore::Motif::ALL {
                            ui.selectable_value(&mut m, mo, mo.name());
                        }
                    });
                    s.motif = m;
                    ui.end_row();
                    mm(ui, "Tamaño", &mut s.motif_size, 2.0, 40.0, "Lo que mide cada motivo");
                    mm(ui, "Separación", &mut s.motif_gap, 0.0, 20.0, "El espacio entre motivos");
                    if s.kind == StitchKind::Motif {
                        ui.label("Ángulo");
                        crate::theme::num_field!(ui, &mut s.angle, -180.0..=180.0, ui.add(crate::units::Num::new(&mut s.angle).range(-180.0..=180.0).speed(1.0).suffix("°")));
                        ui.end_row();
                        ui.label("Desplazar filas");
                        let mut sh = s.motif_shift * 100.0;
                        if crate::theme::num_field!(ui, &mut sh, 0.0..=100.0, ui.add(crate::units::Num::new(&mut sh).range(0.0..=100.0).speed(1.0).suffix(" %"))).changed() {
                            s.motif_shift = sh / 100.0;
                        }
                        ui.end_row();
                    }
                    mm(ui, "Largo de puntada", &mut s.run_len, 0.5, 6.0, "Cada puntada del contorno de los motivos");
                }
                StitchKind::Split => {
                    ui.label("Dibujo");
                    let mut pt = s.pattern;
                    crate::theme::combo("stitch-pattern").width(140.0).selected_text(pt.name()).show_ui(ui, |ui| {
                        for p in crate::stitchmore::SplitPattern::ALL {
                            ui.selectable_value(&mut pt, p, p.name());
                        }
                    });
                    s.pattern = pt;
                    ui.end_row();
                    if s.pattern == crate::stitchmore::SplitPattern::Stamp {
                        ui.label("Motivo");
                        let mut m = s.motif;
                        crate::theme::combo("stitch-stamp").width(140.0).selected_text(m.name()).show_ui(ui, |ui| {
                            for mo in crate::stitchmore::Motif::ALL {
                                ui.selectable_value(&mut m, mo, mo.name());
                            }
                        });
                        s.motif = m;
                        ui.end_row();
                    }
                    mm(ui, "Tamaño del dibujo", &mut s.pattern_size, 2.0, 120.0, "Lo que mide cada repetición del dibujo (o el sello)");
                    ui.label("Ángulo");
                    crate::theme::num_field!(ui, &mut s.angle, -180.0..=180.0, ui.add(crate::units::Num::new(&mut s.angle).range(-180.0..=180.0).speed(1.0).suffix("°")));
                    ui.end_row();
                    mm(ui, "Densidad", &mut s.density, 0.15, 3.0, "La distancia entre filas");
                    if s.pattern == crate::stitchmore::SplitPattern::Stamp {
                        mm(ui, "Largo de puntada", &mut s.fill_len, 1.0, 8.0, "Cada puntada de una fila del relleno");
                    }
                    mm(ui, "Compensación", &mut s.pull, 0.0, 1.5, "La tela tira de las puntadas: se alargan esto");
                }
                StitchKind::Applique => {
                    mm(ui, "Ancho del satén", &mut s.width, 1.0, 10.0, "El borde de satén que cubre el corte de la tela");
                    mm(ui, "Densidad", &mut s.density, 0.15, 2.0, "La distancia entre puntadas del satén");
                    mm(ui, "Largo de puntada", &mut s.run_len, 0.5, 6.0, "La línea de colocación y la de sujeción");
                }
            }
            // Text: round an arc, by the angle it sweeps.
            if is_text {
                ui.label("Arco").tip("El ángulo que recorre el texto: 180 es medio círculo sea cual sea la palabra; negativo, hacia abajo (para la parte de abajo de un aro)");
                crate::theme::num_field!(ui, &mut s.arc, -360.0..=360.0, ui.add(crate::units::Num::new(&mut s.arc).range(-360.0..=360.0).speed(1.0).suffix("°")));
                ui.end_row();
            }
        });
        if s.kind == StitchKind::Motif {
            crate::theme::checkbox(ui, &mut s.solid, "Motivos rellenos (satén)");
        }
        if s.kind == StitchKind::Applique {
            crate::theme::note(ui, "La máquina para dos veces: tras la línea de colocación (pon la tela) y tras la de sujeción (recorta lo que sobra).");
        }
        if s.kind == StitchKind::Run {
            let mut r = if s.repeats >= 3 { 3 } else { 1 };
            crate::theme::segmented(ui, &pal, &mut r, &[(1u32, "Sencillo"), (3u32, "Triple")], ui.available_width());
            s.repeats = r;
        }
        if s.kind == StitchKind::Satin {
            let mut on = s.split_len > 0.0;
            let mut v = if on { s.split_len } else { 7.0 };
            crate::stitchcards::opt_mm(ui, &mut on, "Dividir largas", "Las puntadas más largas que esto se parten en trozos, con los cortes en sitios distintos para que no se vea la costura", &mut v, 2.0, 12.0);
            s.split_len = if on { v } else { 0.0 };
            crate::theme::checkbox(ui, &mut s.short_curves, "Puntadas cortas en curvas").tip("Por dentro de una curva cerrada las puntadas se amontonan: una de cada dos se queda corta y no se acumula hilo");
        }
        if s.kind == StitchKind::Fill && matches!(s.fill_style, crate::stitchpro::FillStyle::Tatami | crate::stitchpro::FillStyle::Satin) {
            let mut on = s.density_end > 0.0;
            let mut v = if on { s.density_end } else { (s.density * 2.5).clamp(0.3, 3.0) };
            crate::stitchcards::opt_mm(ui, &mut on, "Degradado", "La densidad cambia de un lado al otro del relleno, de la inicial a ésta: el fondo se ve entre las filas", &mut v, 0.15, 3.0);
            s.density_end = if on { v } else { 0.0 };
        }
        if matches!(s.kind, StitchKind::Fill | StitchKind::Satin | StitchKind::Split) {
            crate::theme::checkbox(ui, &mut s.underlay, "Refuerzo (puntadas debajo)");
            if s.underlay && s.kind != StitchKind::Split {
                let satin = s.kind == StitchKind::Satin;
                let kinds: &[crate::stitchpro::UnderlayKind] = if satin { &crate::stitchpro::UnderlayKind::SATIN } else { &crate::stitchpro::UnderlayKind::FILL };
                let cur = if satin { s.underlay_kind.for_satin() } else { s.underlay_kind.for_fill() };
                let mut pick = cur;
                ui.horizontal(|ui| {
                    ui.label("Tipo");
                    crate::theme::combo("stitch-underlay").width(ui.available_width()).selected_text(cur.name()).show_ui(ui, |ui| {
                        for k in kinds {
                            ui.selectable_value(&mut pick, *k, k.name()).tip(k.tip());
                        }
                    });
                });
                s.underlay_kind = pick;
                // The gap of the zigzag or the rows (the others have none).
                if !matches!(pick, crate::stitchpro::UnderlayKind::Centre | crate::stitchpro::UnderlayKind::Edge) {
                    let mut on = s.underlay_gap > 0.0;
                    let mut v = if on { s.underlay_gap } else if satin { 1.8 } else { 2.0 };
                    crate::stitchcards::opt_mm(ui, &mut on, "Separación", "Lo que separa las puntadas del refuerzo (las del zigzag o las filas); apagado, se elige solo", &mut v, 0.6, 6.0);
                    s.underlay_gap = if on { v } else { 0.0 };
                }
            }
        }
        if s.kind == StitchKind::Fill {
            crate::theme::checkbox(ui, &mut s.knockout, "Quitar solapes").tip("Donde otro relleno de encima lo tapa, éste no se cose: menos hilo, sin bultos y menos agujas rotas. Cuenta lo que hay encima en el orden de los objetos");
        }
        if s.kind == StitchKind::Fill && has_line {
            crate::theme::checkbox(ui, &mut s.outline, "Bordar también su contorno");
        }
        if s.kind == StitchKind::Blanket {
            crate::theme::checkbox(ui, &mut s.outward, "Púas hacia fuera");
        }
        if s.kind != StitchKind::Manual {
            let mut lock = s.lock;
            crate::stitchcards::opt_mm(ui, &mut lock, "Remates", "Puntadas pequeñas al empezar y al acabar que sujetan el hilo; lo que miden", &mut s.lock_len, 0.2, 3.0);
            s.lock = lock;
        }
        if s != s0 {
            let changed = s.clone();
            let ids = ids.to_vec();
            let arc = (s.arc != s0.arc).then_some(s.arc);
            self.live_edit("Puntadas", |t| {
                for id in &ids {
                    if let Some(n) = t.doc.get_mut(*id) {
                        if let Some(cur) = &mut n.stitch {
                            apply_changes(cur, &s0, &changed);
                        }
                        if let Some(a) = arc {
                            text_on_arc(n, a);
                        }
                    }
                }
            });
        }
        // What it comes to.
        let (count, meters) = self.stitch_objects_stats(ids);
        ui.label(RichText::new(format!("{} puntadas · {} m de hilo", thousands(count), dec(meters))).size(11.0).color(pal.muted)).tip("Lo que tiene lo elegido, con el hilo de la bobina");
        let editable = !matches!(s.kind, StitchKind::Manual | StitchKind::Applique);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(editable, egui::Button::new("A puntadas editables")).tip("Cada puntada pasa a ser un nodo de un trazado: muévelas, añádelas o quítalas con las herramientas de nodos").clicked() {
                let ids = ids.to_vec();
                self.stitch_to_manual(&ids);
            }
            if ui.button("Quitar el bordado").clicked() {
                let ids = ids.to_vec();
                self.stitch_remove(&ids);
            }
        });
    }

    /// Monograma: two or three initials with an optional frame, laid out the traditional way
    /// (the surname large in the centre) or in order; the frame sewn as satin or a fine line.
    fn monogram_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        egui::Grid::new("stitch-mono").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            for (i, name) in ["Nombre", "Apellido", "Segundo nombre"].iter().enumerate() {
                ui.label(*name);
                ui.add(egui::TextEdit::singleline(&mut self.stitch.mono[i]).desired_width(48.0).char_limit(1));
                ui.end_row();
            }
            ui.label("Marco");
            let mut f = self.stitch.mono_frame.min(MONO_FRAMES.len() - 1);
            crate::theme::combo("stitch-mono-frame").width(ui.available_width().max(120.0)).selected_text(MONO_FRAMES[f]).show_ui(ui, |ui| {
                for (i, n) in MONO_FRAMES.iter().enumerate() {
                    ui.selectable_value(&mut f, i, *n);
                }
            });
            self.stitch.mono_frame = f;
            ui.end_row();
        });
        let mut trad = self.stitch.mono_traditional;
        crate::theme::segmented(ui, &pal, &mut trad, &[(true, "Tradicional"), (false, "En orden")], ui.available_width());
        self.stitch.mono_traditional = trad;
        if self.stitch.mono_frame > 0 {
            let mut satin = self.stitch.mono_satin;
            crate::theme::segmented(ui, &pal, &mut satin, &[(true, "Marco en satén"), (false, "Línea fina")], ui.available_width());
            self.stitch.mono_satin = satin;
        }
        crate::theme::note(ui, "Tradicional: el apellido, más grande, en el centro; el nombre a la izquierda y el segundo nombre a la derecha. Con dos iniciales, las dos iguales.");
        if crate::dialogs_ui::primary(ui, &pal, "Crear monograma") {
            self.monogram_create();
        }
    }

    /// The monogram as embroidery in the middle of the page: its frame and its letters, in a group.
    fn monogram_create(&mut self) {
        let initial = |s: &str| s.trim().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        let (first, last, middle) = (initial(&self.stitch.mono[0]), initial(&self.stitch.mono[1]), initial(&self.stitch.mono[2]));
        if first.is_empty() && last.is_empty() && middle.is_empty() {
            let now = self.stitch.now;
            self.notify("Escribe al menos una inicial para el monograma.", now);
            return;
        }
        let Some(tab) = self.tab() else { return };
        let page = tab.page;
        let Some((pw, ph)) = tab.pages().get(page).map(|p| (p.w, p.h)) else { return };
        let size = (pw.min(ph) * 0.62).min(80.0 * MM).max(20.0 * MM);
        let c = Point::new(pw / 2.0, ph / 2.0);
        // The letters: (letter, its height as a share of the frame, its place across).
        // The letters in order across, each with its height as a share of the frame.
        let pieces: Vec<(String, f64)> = match (middle.is_empty(), self.stitch.mono_traditional) {
            (true, _) => vec![(first, 0.4), (last, 0.4)],
            (false, true) => vec![(first, 0.27), (last, 0.46), (middle, 0.27)],
            (false, false) => vec![(first, 0.32), (middle, 0.32), (last, 0.32)],
        };
        let pieces: Vec<(String, f64)> = pieces.into_iter().filter(|(l, _)| !l.is_empty()).collect();
        let family = ["Didot", "Bodoni 72", "Baskerville", "Times New Roman", "Georgia"].iter().find(|f| self.fonts.families.contains_key(**f)).map(|f| f.to_string()).unwrap_or_else(|| crate::text::DEFAULT_FAMILY.to_string());
        let style = if self.fonts.styles(&family).iter().any(|s| s == "Bold") { "Bold" } else { "Regular" }.to_string();
        let thread = Rgba::hex(0x1E4E8C);
        let face = self.fonts.face(&family, &style);
        let measure = |l: &str, fs: f64| face.as_ref().map(|f| f.shape(l).iter().map(|g| g.adv).sum::<f64>() * fs).unwrap_or(fs * 0.7);
        // Side by side with a small gap, the row no wider than the inside of the frame.
        let mut sizes: Vec<f64> = pieces.iter().map(|(_, share)| size * share / 0.7).collect();
        let gap = size * 0.03;
        let row = |sizes: &[f64]| pieces.iter().zip(sizes).map(|((l, _), fs)| measure(l, *fs)).sum::<f64>() + gap * (pieces.len().saturating_sub(1)) as f64;
        let room = size * 0.78;
        let wide = row(&sizes);
        if wide > room {
            for fs in &mut sizes {
                *fs *= room / wide;
            }
        }
        let total = row(&sizes);
        let mut x = c.x - total / 2.0;
        let texts: Vec<crate::svgtext::SvgText> = pieces
            .iter()
            .zip(&sizes)
            .map(|((letter, _), fs)| {
                let w = measure(letter, *fs);
                let run = crate::svgtext::SvgRun { text: letter.clone(), families: vec![family.clone()], weight: 700, italic: false, size: *fs, color: thread, underline: false, strike: false, tracking: 0.0, family: family.clone(), style: style.clone() };
                let st = crate::svgtext::SvgText { runs: vec![run], opacity: 1.0, xf: kurbo::Affine::translate((x + w / 2.0, c.y + fs * 0.35)), anchor: 0.5, width: Some(w), layer: None };
                x += w + gap;
                st
            })
            .collect();
        let frame = self.stitch.mono_frame;
        let satin = self.stitch.mono_satin;
        self.edit("Monograma", |t| {
            let gid = t.doc.new_id();
            let mut group = Node::new(gid, "Monograma", Kind::Group);
            if let Some((geom, w, h)) = mono_frame_geom(frame, size) {
                let id = t.doc.new_id();
                let line_w = if satin { 2.5 * MM } else { 0.6 * MM };
                let mut n = Node::new(id, "Marco", Kind::Shape(ShapeData { geom, fill: Paint::None, stroke: StrokeStyle::solid(thread, line_w), xf: Xf::translate(c.x - w / 2.0, c.y - h / 2.0), frame: false }));
                n.stitch = Some(Box::new(if satin { StitchSpec { kind: StitchKind::Satin, width: 2.5, density: 0.35, ..StitchSpec::default() } } else { StitchSpec { kind: StitchKind::Run, repeats: 3, run_len: 2.0, ..StitchSpec::default() } }));
                group.children.push(n);
            }
            for st in &texts {
                let mut n = crate::svgtext::text_node(&mut t.doc, st);
                n.name = format!("Inicial {}", st.runs[0].text);
                n.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Fill, angle: 45.0, density: 0.35, fill_len: 2.5, ..StitchSpec::default() }));
                group.children.push(n);
            }
            t.insert(page, group);
            t.sel = vec![gid];
        });
    }

    /// A Draw page as large as a 100 mm hoop, on linen, with an embroidered badge: a filled
    /// circle with its outline in satin, a star, a word and a running line (Stitch's sample).
    pub(crate) fn stitch_sample_tab(&self) -> DocTab {
        let side = 100.0 * MM;
        let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
            title: "Bordado".into(),
            kind: DocKind::Vector,
            w: side,
            h: side,
            pages: 1,
            facing: false,
            margins: 0.0,
            columns: 1,
            gutter: 12.0,
            bleed: 0.0,
            dpi: 300.0,
            unit: Unit::Mm,
            color: ColorMode::Cmyk,
            profile: None,
            transparent: false,
        });
        if let Some(p) = doc.pages.first_mut() {
            p.bg = Some(Rgba::hex(0xEFEAE0));
        }
        let mut tab = DocTab::new(doc, None);
        let c = Point::new(side / 2.0, side / 2.0);
        let mut ids = vec![];
        let mut add = |tab: &mut DocTab, name: &str, geom: Geom, fill: Paint, stroke: StrokeStyle, xf: Xf, spec: StitchSpec| {
            let id = tab.doc.new_id();
            let mut n = Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf, frame: false }));
            n.stitch = Some(Box::new(spec));
            tab.insert(0, n);
            ids.push(id);
        };
        let r = 36.0 * MM;
        add(&mut tab, "Insignia", Geom::Ellipse { w: 2.0 * r, h: 2.0 * r }, Paint::Solid(Rgba::hex(0x1E4E8C)), StrokeStyle::solid(Rgba::hex(0xF2F2F2), 2.4 * MM), Xf::translate(c.x - r, c.y - r), StitchSpec { kind: StitchKind::Fill, angle: 30.0, outline: true, ..StitchSpec::default() });
        let s = 30.0 * MM;
        add(&mut tab, "Estrella", Geom::Polygon { w: s, h: s, sides: 5, star: true, inner: 0.45, round: 0.0, twist: 0.0 }, Paint::Solid(Rgba::hex(0xF2B33D)), StrokeStyle::default(), Xf::translate(c.x - s / 2.0, c.y - s * 0.78), StitchSpec { kind: StitchKind::Fill, angle: 90.0, density: 0.35, ..StitchSpec::default() });
        let mut wave = BezPathBuilder::default();
        let y = c.y + 17.0 * MM;
        wave.points = vec![Point::new(c.x - 24.0 * MM, y), Point::new(c.x - 12.0 * MM, y - 3.0 * MM), Point::new(c.x, y), Point::new(c.x + 12.0 * MM, y - 3.0 * MM), Point::new(c.x + 24.0 * MM, y)];
        let path = VPath { subs: vec![SubPath { nodes: wave.points.iter().map(|p| PNode::corner(p.x, p.y)).collect(), closed: false }] };
        add(&mut tab, "Pespunte", Geom::Path(path), Paint::None, StrokeStyle::solid(Rgba::hex(0xF2B33D), 0.6), Xf::default(), StitchSpec { kind: StitchKind::Run, repeats: 3, run_len: 2.0, ..StitchSpec::default() });
        // A word in the interface's font, filled with stitches.
        let size = 11.0 * MM;
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: Rgba::hex(0xFFFFFF), ..CharFmt::default() };
        let pf = ParaFmt { align: Align::Center, ..ParaFmt::default() };
        let (mut frame, _) = crate::sample::text_node(&mut tab.doc, "Texto", c.x - 34.0 * MM, c.y + 3.0 * MM, 68.0 * MM, size * 1.4, vec![Para::new("BORDA", "[Párrafo básico]", cf, pf)], 1);
        frame.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Fill, angle: 0.0, density: 0.32, fill_len: 2.5, ..StitchSpec::default() }));
        ids.push(frame.id);
        tab.insert(0, frame);
        tab.sel = ids.first().copied().into_iter().collect();
        tab.need_fit = true;
        tab
    }

    /// YADESIGN_TEST=stitchsample / stitchsim / stitchdesign: Stitch's sample (half sewn, or
    /// seen as objects).
    /// YADESIGN_TEST=stitchkinds: a 200 mm hoop with each newer kind of stitch: a motif fill,
    /// a program split, a carving stamp, a motif run, an appliqué, a word on an arc and a
    /// monogram.
    pub(crate) fn test_stitch_kinds(&mut self) {
        self.set_persona(crate::app::Persona::Stitch);
        let side = 200.0 * MM;
        let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
            title: "Puntadas".into(),
            kind: DocKind::Vector,
            w: side,
            h: side,
            pages: 1,
            facing: false,
            margins: 0.0,
            columns: 1,
            gutter: 12.0,
            bleed: 0.0,
            dpi: 300.0,
            unit: Unit::Mm,
            color: ColorMode::Cmyk,
            profile: None,
            transparent: false,
        });
        if let Some(p) = doc.pages.first_mut() {
            p.bg = Some(Rgba::hex(0xEFEAE0));
        }
        let mut tab = DocTab::new(doc, None);
        let add = |tab: &mut DocTab, name: &str, geom: Geom, fill: Paint, stroke: StrokeStyle, xf: Xf, spec: StitchSpec| {
            let id = tab.doc.new_id();
            let mut n = Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf, frame: false }));
            n.stitch = Some(Box::new(spec));
            tab.insert(0, n);
        };
        let d = 50.0 * MM;
        add(&mut tab, "Motivos", Geom::Ellipse { w: d, h: d }, Paint::Solid(Rgba::hex(0xE0457B)), StrokeStyle::default(), Xf::translate(10.0 * MM, 10.0 * MM), StitchSpec { kind: StitchKind::Motif, motif: crate::stitchmore::Motif::Heart, motif_size: 6.0, motif_gap: 1.5, angle: 0.0, ..StitchSpec::default() });
        add(&mut tab, "Dibujo", Geom::Rect { w: 60.0 * MM, h: 45.0 * MM, r: 0.0, rc: None, ck: None }, Paint::Solid(Rgba::hex(0x2E7D6B)), StrokeStyle::default(), Xf::translate(70.0 * MM, 10.0 * MM), StitchSpec { kind: StitchKind::Split, pattern: crate::stitchmore::SplitPattern::Waves, pattern_size: 8.0, angle: 0.0, density: 0.4, ..StitchSpec::default() });
        add(&mut tab, "Sello", Geom::Rect { w: 55.0 * MM, h: 45.0 * MM, r: 4.0 * MM, rc: None, ck: None }, Paint::Solid(Rgba::hex(0x3F5BA9)), StrokeStyle::default(), Xf::translate(138.0 * MM, 10.0 * MM), StitchSpec { kind: StitchKind::Split, pattern: crate::stitchmore::SplitPattern::Stamp, motif: crate::stitchmore::Motif::Star, pattern_size: 30.0, angle: 0.0, density: 0.4, ..StitchSpec::default() });
        let mut b = kurbo::BezPath::new();
        b.move_to((12.0 * MM, 85.0 * MM));
        b.curve_to((50.0 * MM, 65.0 * MM), (80.0 * MM, 105.0 * MM), (120.0 * MM, 80.0 * MM));
        add(&mut tab, "Cenefa", Geom::Path(VPath::from_bez(&b)), Paint::None, StrokeStyle::solid(Rgba::hex(0xC0392B), 0.6), Xf::default(), StitchSpec { kind: StitchKind::MotifRun, motif: crate::stitchmore::Motif::Flower, motif_size: 7.0, motif_gap: 3.0, run_len: 2.0, ..StitchSpec::default() });
        let s = 50.0 * MM;
        add(&mut tab, "Aplicación", Geom::Polygon { w: s, h: s, sides: 6, star: false, inner: 0.5, round: 0.2, twist: 0.0 }, Paint::Solid(Rgba::hex(0xF2B33D)), StrokeStyle::default(), Xf::translate(140.0 * MM, 65.0 * MM), StitchSpec { kind: StitchKind::Applique, width: 3.0, density: 0.35, ..StitchSpec::default() });
        // A word round an arc of 150°.
        let size = 12.0 * MM;
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: Rgba::hex(0x1D1D1F), ..CharFmt::default() };
        let st = crate::svgtext::SvgText { runs: vec![crate::svgtext::SvgRun { text: "BORDADO".into(), families: vec![], weight: 700, italic: false, size, color: Rgba::hex(0x1D1D1F), underline: false, strike: false, tracking: 0.0, family: cf.family.clone(), style: cf.style.clone() }], opacity: 1.0, xf: kurbo::Affine::translate((60.0 * MM, 140.0 * MM)), anchor: 0.5, width: self.fonts.face(&cf.family, "Bold").map(|f| f.shape("BORDADO").iter().map(|g| g.adv).sum::<f64>() * size), layer: None };
        let mut word = crate::svgtext::text_node(&mut tab.doc, &st);
        word.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Fill, angle: 0.0, density: 0.32, fill_len: 2.5, arc: 150.0, ..StitchSpec::default() }));
        text_on_arc(&mut word, 150.0);
        tab.insert(0, word);
        tab.need_fit = true;
        self.docs.push(tab);
        self.active = self.docs.len() - 1;
        // A monogram in the bottom right.
        self.stitch.mono = ["A".into(), "M".into(), "R".into()];
        self.stitch.mono_frame = 1;
        self.monogram_create();
        if let Some(t) = self.tab_mut() {
            if let Some(&g) = t.sel.first() {
                if let Some(n) = t.doc.get_mut(g) {
                    n.transform_by(kurbo::Affine::translate((45.0 * MM, 45.0 * MM)) * kurbo::Affine::scale_about(0.55, kurbo::Point::new(100.0 * MM, 100.0 * MM)));
                }
            }
            t.sel.clear();
            t.touch();
            t.canvas.key = None;
        }
        self.set_tool(Tool::Move);
    }

    pub(crate) fn test_stitch(&mut self, which: &str) {
        self.set_persona(crate::app::Persona::Stitch);
        let has = self.tab().is_some_and(|t| t.doc.title == "Bordado");
        if !has {
            let tab = self.stitch_sample_tab();
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
        }
        self.set_tool(Tool::Move);
        match which {
            "stitchsim" => {
                let total = self.stitch_design().stats().stitches as f64;
                self.stitch.sim = Some(total * 0.55);
            }
            "stitchdesign" => self.stitch.realistic = false,
            _ => {}
        }
        if let Some(t) = self.tab_mut() {
            t.canvas.key = None;
        }
    }
}

#[derive(Default)]
struct BezPathBuilder {
    points: Vec<Point>,
}

/// What changed from `old` to `new`, put on `cur` (the other settings stay its own).
fn apply_changes(cur: &mut StitchSpec, old: &StitchSpec, new: &StitchSpec) {
    if old.kind != new.kind {
        cur.kind = new.kind;
    }
    if old.color != new.color {
        cur.color = new.color;
    }
    if old.run_len != new.run_len {
        cur.run_len = new.run_len;
    }
    if old.repeats != new.repeats {
        cur.repeats = new.repeats;
    }
    if old.density != new.density {
        cur.density = new.density;
    }
    if old.width != new.width {
        cur.width = new.width;
    }
    if old.pull != new.pull {
        cur.pull = new.pull;
    }
    if old.angle != new.angle {
        cur.angle = new.angle;
    }
    if old.fill_len != new.fill_len {
        cur.fill_len = new.fill_len;
    }
    if old.underlay != new.underlay {
        cur.underlay = new.underlay;
    }
    if old.lock != new.lock {
        cur.lock = new.lock;
    }
    if old.outline != new.outline {
        cur.outline = new.outline;
    }
    if old.motif != new.motif {
        cur.motif = new.motif;
    }
    if old.motif_size != new.motif_size {
        cur.motif_size = new.motif_size;
    }
    if old.motif_gap != new.motif_gap {
        cur.motif_gap = new.motif_gap;
    }
    if old.motif_shift != new.motif_shift {
        cur.motif_shift = new.motif_shift;
    }
    if old.solid != new.solid {
        cur.solid = new.solid;
    }
    if old.pattern != new.pattern {
        cur.pattern = new.pattern;
    }
    if old.pattern_size != new.pattern_size {
        cur.pattern_size = new.pattern_size;
    }
    if old.arc != new.arc {
        cur.arc = new.arc;
    }
    if old.underlay_kind != new.underlay_kind {
        cur.underlay_kind = new.underlay_kind;
    }
    if old.underlay_gap != new.underlay_gap {
        cur.underlay_gap = new.underlay_gap;
    }
    if old.split_len != new.split_len {
        cur.split_len = new.split_len;
    }
    if old.short_curves != new.short_curves {
        cur.short_curves = new.short_curves;
    }
    if old.fill_style != new.fill_style {
        cur.fill_style = new.fill_style;
    }
    if old.stagger != new.stagger {
        cur.stagger = new.stagger;
    }
    if old.density_end != new.density_end {
        cur.density_end = new.density_end;
    }
    if old.cell != new.cell {
        cur.cell = new.cell;
    }
    if old.gap != new.gap {
        cur.gap = new.gap;
    }
    if old.outward != new.outward {
        cur.outward = new.outward;
    }
    if old.lock_len != new.lock_len {
        cur.lock_len = new.lock_len;
    }
    if old.knockout != new.knockout {
        cur.knockout = new.knockout;
    }
}

/// Text set round an arc that its letters sweep by `angle` degrees (an arch; negative, a smile
/// for the bottom of a ring; 0 straight), centred where the text was.
pub(crate) fn text_on_arc(n: &mut Node, angle: f64) {
    let Kind::Text(t) = &mut n.kind else { return };
    if t.kind != TextKind::Artistic {
        return;
    }
    let a = t.xf.a();
    let width = match &t.opts.path {
        Some(tp) => tp.path.to_bez().segments().map(|s| kurbo::ParamCurveArclen::arclen(&s, 0.1)).sum::<f64>(),
        None => t.w,
    }
    .max(4.0);
    let centre = a * kurbo::Point::new(t.w / 2.0, t.h / 2.0);
    if angle.abs() < 1.0 {
        // Straight again, as wide as its letters.
        t.opts.path = None;
        t.w = width;
        let shift = centre - a * kurbo::Point::new(t.w / 2.0, t.h / 2.0);
        t.xf.set(kurbo::Affine::translate(shift) * a);
        return;
    }
    let sweep = angle.to_radians();
    let r = width / sweep.abs();
    let (start, turn) = if sweep > 0.0 { (-std::f64::consts::FRAC_PI_2 - sweep / 2.0, sweep) } else { (std::f64::consts::FRAC_PI_2 - sweep / 2.0, sweep) };
    let arc = kurbo::Arc { center: kurbo::Point::ZERO, radii: kurbo::Vec2::new(r, r), start_angle: start, sweep_angle: turn, x_rotation: 0.0 };
    let mut path = kurbo::BezPath::new();
    path.move_to(arc.center + kurbo::Vec2::new(start.cos() * r, start.sin() * r));
    for el in arc.append_iter(0.05) {
        path.push(el);
    }
    let bb = kurbo::Shape::bounding_box(&path);
    let local = kurbo::Affine::translate((-bb.x0, -bb.y0)) * path;
    let mut tp = t.opts.path.clone().unwrap_or_default();
    tp.path = VPath::from_bez(&local);
    tp.start = 0.0;
    tp.end = 1.0;
    t.opts.path = Some(tp);
    t.w = bb.width().max(4.0);
    t.h = bb.height().max(4.0);
    // Its middle stays where the text's middle was.
    let shift = centre - a * kurbo::Point::new(t.w / 2.0, t.h / 2.0);
    t.xf.set(kurbo::Affine::translate(shift) * a);
}

pub(crate) fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn dec(v: f64) -> String {
    format!("{:.1}", v).replace('.', ",")
}
