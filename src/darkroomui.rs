//! The Cuarto oscuro's palette (src/darkroom.rs develops): what to develop (a RAW or TIFF file, the
//! chosen picture), a preview with its histogram — as a printing condition would print it, if
//! asked —, the stack of modules (each on or off, its settings, taken away; added; the whole
//! development copied, pasted on other pictures or reset), the profile it goes out in, and photos
//! taken in from cameras and memory cards plugged in or from a watched folder, by hand or by
//! themselves, developed as the chosen picture is if asked. Shown in Pixel only, as the tab after
//! Capas, opened from Imagen › Cuarto oscuro.

use crate::app::{App, DocTab, Persona};
use crate::darkroom::*;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText, Sense, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_skia::Pixmap;

/// Cameras and memory cards plugged in: each one's name and its DCIM folder.
pub fn devices() -> Vec<(String, PathBuf)> {
    #[allow(unused_mut)]
    let mut roots: Vec<PathBuf> = vec![];
    #[cfg(target_os = "macos")]
    roots.push(PathBuf::from("/Volumes"));
    #[cfg(target_os = "linux")]
    if let Some(user) = std::env::var_os("USER") {
        roots.push(Path::new("/media").join(&user));
        roots.push(Path::new("/run/media").join(&user));
    }
    #[allow(unused_mut)]
    let mut out = vec![];
    for r in roots {
        let Ok(rd) = std::fs::read_dir(&r) else { continue };
        for e in rd.flatten() {
            let dcim = e.path().join("DCIM");
            if dcim.is_dir() {
                out.push((e.file_name().to_string_lossy().to_string(), dcim));
            }
        }
    }
    #[cfg(target_os = "windows")]
    for letter in b'D'..=b'Z' {
        let dcim = PathBuf::from(format!("{}:\\DCIM", letter as char));
        if dcim.is_dir() {
            out.push((format!("{}:", letter as char), dcim));
        }
    }
    out
}

/// The photos in `dir` and the folders in it (three levels down), oldest first.
pub fn photos_in(dir: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, depth: u32, out: &mut Vec<(std::time::SystemTime, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                continue;
            }
            if p.is_dir() {
                if depth < 3 {
                    walk(&p, depth + 1, out);
                }
            } else if is_photo(&p) {
                let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                out.push((t, p));
            }
        }
    }
    let mut v = vec![];
    walk(dir, 0, &mut v);
    v.sort();
    v.into_iter().map(|(_, p)| p).collect()
}

/// The Cuarto oscuro palette's state.
#[derive(Default)]
pub struct DarkroomUi {
    /// Its tab is shown (opened from Imagen › Cuarto oscuro).
    pub open: bool,
    /// The preview as a printing condition (CMYK profile) would print it.
    pub proof: bool,
    pub proof_profile: Option<String>,
    /// New photos from cameras, cards and the watched folder come in by themselves.
    pub watch: bool,
    /// The folder watched (a tethered camera's program writes its photos there).
    pub folder: Option<PathBuf>,
    /// Photos that come in are developed as the chosen picture is.
    pub apply_stack: bool,
    /// Photos already seen (taken in, or there when watching started).
    pub seen: HashSet<PathBuf>,
    pub last_scan: f64,
    /// The modules whose settings are shown (by their place in the stack).
    pub expanded: HashSet<usize>,
    /// The development copied, for «Pegar revelado».
    pub copied: Option<Vec<Module>>,
    /// The preview: developed pixels it shows, proof, profile; its picture and its histogram.
    preview: Option<(usize, bool, Option<String>, egui::TextureHandle, Vec<u32>)>,
    /// The folder window's answer (watched folder).
    folder_ask: Option<crate::fileio::FileAnswer>,
    /// The file window's answer (photos to develop).
    files_ask: Option<crate::fileio::FileAnswer>,
}

/// A tone curve's points edited in a square: dragged, added with a double click, taken away with
/// a right click (the ends stay). True when they changed.
fn curve_editor(ui: &mut egui::Ui, pal: &crate::theme::Pal, points: &mut Vec<[f64; 2]>) -> bool {
    let side = ui.available_width().min(220.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let p = ui.painter().clone();
    p.rect_filled(r, 6.0, pal.field);
    for k in 1..4 {
        let t = k as f32 / 4.0;
        p.line_segment([egui::pos2(r.left() + t * side, r.top()), egui::pos2(r.left() + t * side, r.bottom())], egui::Stroke::new(0.5, pal.line));
        p.line_segment([egui::pos2(r.left(), r.top() + t * side), egui::pos2(r.right(), r.top() + t * side)], egui::Stroke::new(0.5, pal.line));
    }
    p.line_segment([r.left_bottom(), r.right_top()], egui::Stroke::new(0.5, pal.faint));
    let to_screen = |q: [f64; 2]| egui::pos2(r.left() + q[0] as f32 * side, r.bottom() - q[1] as f32 * side);
    let from_screen = |s: egui::Pos2| [((s.x - r.left()) / side).clamp(0.0, 1.0) as f64, ((r.bottom() - s.y) / side).clamp(0.0, 1.0) as f64];
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let t = curve_table(points);
    let line: Vec<egui::Pos2> = (0..=64)
        .map(|i| {
            let x = i as f64 / 64.0;
            to_screen([x, t[((x * 1023.0) as usize).min(1023)] as f64])
        })
        .collect();
    p.add(egui::Shape::line(line, egui::Stroke::new(1.6, pal.accent)));
    let key = ui.scope_id().with("curve-drag");
    let mut drag: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(key)).flatten();
    let mut changed = false;
    let near = |s: egui::Pos2, pts: &[[f64; 2]]| pts.iter().enumerate().map(|(i, q)| (i, to_screen(*q).distance(s))).filter(|(_, d)| *d < 9.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
    if resp.drag_started() {
        drag = resp.interact_pointer_pos().and_then(|s| near(s, points));
    }
    if let (Some(i), Some(s)) = (drag, resp.interact_pointer_pos()) {
        if resp.dragged() && i < points.len() {
            let mut q = from_screen(s);
            let last = points.len() - 1;
            // The ends keep their place across; the others stay between their neighbours.
            if i == 0 {
                q[0] = 0.0;
            } else if i == last {
                q[0] = 1.0;
            } else {
                q[0] = q[0].clamp(points[i - 1][0] + 0.01, points[i + 1][0] - 0.01);
            }
            points[i] = q;
            changed = true;
        }
    }
    if resp.drag_stopped() {
        drag = None;
    }
    ui.data_mut(|d| d.insert_temp::<Option<usize>>(key, drag));
    if resp.double_clicked() {
        if let Some(s) = resp.interact_pointer_pos() {
            if near(s, points).is_none() {
                let q = from_screen(s);
                points.push([q[0], t[((q[0] * 1023.0) as usize).min(1023)] as f64]);
                points.sort_by(|a, b| a[0].total_cmp(&b[0]));
                changed = true;
            }
        }
    }
    if resp.secondary_clicked() {
        if let Some(i) = resp.interact_pointer_pos().and_then(|s| near(s, points)) {
            if i > 0 && i + 1 < points.len() {
                points.remove(i);
                changed = true;
            }
        }
    }
    for q in points.iter() {
        p.circle_filled(to_screen(*q), 4.0, pal.card);
        p.circle_stroke(to_screen(*q), 4.0, egui::Stroke::new(1.5, pal.accent));
    }
    changed
}

/// A module's settings; true when they changed.
fn module_settings(ui: &mut egui::Ui, pal: &crate::theme::Pal, m: &mut ModKind) -> bool {
    use crate::theme::right_num;
    let mut ch = false;
    match m {
        ModKind::Exposure { ev, black } => {
            ch |= right_num(ui, "Exposición", ev, -5.0..=5.0, " EV", 2, Some(0.01)).changed();
            ch |= right_num(ui, "Punto negro", black, 0.0..=0.5, "", 3, Some(0.001)).changed();
        }
        ModKind::WhiteBalance { temp, tint } => {
            ch |= right_num(ui, "Temperatura", temp, 2000.0..=12000.0, " K", 0, Some(10.0)).changed();
            ch |= right_num(ui, "Tinte", tint, -100.0..=100.0, "", 0, Some(0.5)).changed();
        }
        ModKind::Color { saturation, vibrance } => {
            ch |= right_num(ui, "Saturación", saturation, -100.0..=100.0, " %", 0, Some(0.5)).changed();
            ch |= right_num(ui, "Viveza", vibrance, -100.0..=100.0, " %", 0, Some(0.5)).changed();
        }
        ModKind::Curves { points } => {
            ch |= curve_editor(ui, pal, points);
            if ui.small_button("Recta").tip("La curva sin cambios").clicked() {
                *points = vec![[0.0, 0.0], [1.0, 1.0]];
                ch = true;
            }
        }
        ModKind::Sharpen { amount, radius } => {
            ch |= right_num(ui, "Cantidad", amount, 0.0..=300.0, " %", 0, Some(1.0)).changed();
            ch |= right_num(ui, "Radio", radius, 0.3..=10.0, " px", 1, Some(0.05)).changed();
        }
        ModKind::Perspective { vertical, horizontal, rotate } => {
            ch |= right_num(ui, "Vertical", vertical, -100.0..=100.0, " %", 0, Some(0.5)).changed();
            ch |= right_num(ui, "Horizontal", horizontal, -100.0..=100.0, " %", 0, Some(0.5)).changed();
            ch |= right_num(ui, "Girar", rotate, -45.0..=45.0, "°", 1, Some(0.1)).changed();
        }
        ModKind::Denoise { luma, chroma } => {
            ch |= right_num(ui, "Luminosidad", luma, 0.0..=100.0, " %", 0, Some(0.5)).changed();
            ch |= right_num(ui, "Color", chroma, 0.0..=100.0, " %", 0, Some(0.5)).changed();
        }
    }
    ch
}

/// The file window for photos to develop (RAW, TIFF and the rest).
fn ask_photos() -> crate::fileio::FileAnswer {
    let mut exts: Vec<&str> = RAW_EXTS.to_vec();
    exts.extend(["tif", "tiff", "jpg", "jpeg", "heic", "heif", "png"]);
    #[cfg(target_os = "macos")]
    {
        let d = rfd::AsyncFileDialog::new().set_title("Revelar en el Cuarto oscuro").add_filter("Fotos RAW, TIFF y otras", &exts);
        Box::pin(async move { d.pick_files().await.map(|v| v.into_iter().map(|h| h.path().to_path_buf()).collect()) })
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let r = rfd::FileDialog::new().set_title("Revelar en el Cuarto oscuro").add_filter("Fotos RAW, TIFF y otras", &exts).pick_files();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let r: Option<Vec<PathBuf>> = {
            let _ = exts;
            None
        };
        Box::pin(std::future::ready(r))
    }
}

/// The folder window for the watched folder.
fn ask_folder() -> crate::fileio::FileAnswer {
    #[cfg(target_os = "macos")]
    {
        let d = rfd::AsyncFileDialog::new().set_title("Carpeta vigilada");
        Box::pin(async move { d.pick_folder().await.map(|h| vec![h.path().to_path_buf()]) })
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let r = rfd::FileDialog::new().set_title("Carpeta vigilada").pick_folder().map(|p| vec![p]);
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let r: Option<Vec<PathBuf>> = None;
        Box::pin(std::future::ready(r))
    }
}

/// A file window's answer, once it closes (None while it's open).
fn poll_answer(slot: &mut Option<crate::fileio::FileAnswer>) -> Option<Option<Vec<PathBuf>>> {
    let fut = slot.as_mut()?;
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match fut.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(a) => {
            *slot = None;
            Some(a)
        }
        std::task::Poll::Pending => None,
    }
}

impl App {
    /// Imagen › Cuarto oscuro: its tab, right after Capas (Pixel).
    pub(crate) fn open_darkroom(&mut self) {
        self.to_pixel_mode();
        self.darkroom_ui.open = true;
        self.left_tab = 5;
        self.settings.left_open = true;
    }

    fn to_pixel_mode(&mut self) {
        if !self.settings.modes.contains(&Persona::Pixel) {
            self.settings.modes.push(Persona::Pixel);
        }
        self.persona = Persona::Pixel;
    }

    /// The picture the Cuarto oscuro develops: the pixels chosen (in the picture being edited
    /// too), else the picture chosen or being edited.
    pub(crate) fn darkroom_pic(&self) -> Option<u64> {
        self.channel_pic()
    }

    fn darkroom_of(&self, pic: u64) -> Option<Darkroom> {
        self.tab()?.doc.get(pic)?.pixfx.as_deref()?.darkroom.as_deref().cloned()
    }

    /// Keeps `dr` as picture `pic`'s development (a burst of changes as one undo step with `live`).
    fn put_darkroom(&mut self, pic: u64, dr: Option<Darkroom>, live: bool, label: &str) {
        let f = move |t: &mut DocTab| {
            if let Some(n) = t.doc.get_mut(pic) {
                crate::pixfx::extra_mut(n).darkroom = dr.map(Box::new);
                crate::pixfx::tidy(n);
            }
        };
        if live {
            self.live_edit(label, f);
        } else {
            self.edit(label, f);
        }
    }

    /// «Revelar la imagen elegida»: picture `pic` starts a development (its file read in float
    /// when it's at hand and is the same picture), with Exposición and Balance de blancos.
    fn start_darkroom(&mut self, pic: u64, now: f64) {
        let Some(n) = self.tab().and_then(|t| t.doc.get(pic)) else { return };
        let Kind::Pixel(p) = &n.kind else { return };
        let mut dr = Darkroom::basic();
        if let Some(src) = p.source.clone().filter(|s| Path::new(s).exists() && is_photo(Path::new(s))) {
            if source_image(&src).is_some_and(|f| f.w == p.raster.w() && f.h == p.raster.h()) {
                dr.source = Some(src);
                dr.negative = negative_key(&p.raster.0);
            }
        }
        self.put_darkroom(pic, Some(dr), false, "Cuarto oscuro");
        self.notify("La imagen se revela en el Cuarto oscuro: añade o cambia sus módulos.", now);
    }

    /// A photo (RAW, TIFF…) read in float: its negative and its development (its modules `mods`,
    /// else Exposición and Balance de blancos).
    fn photo_node(&mut self, path: &Path, mods: Option<Vec<Module>>) -> Result<(Pixmap, Darkroom), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (w, h, v) = crate::imgformats::decode_linear(&bytes)?;
        let f = Arc::new(FImg::from_values(w, h, v));
        let neg = as_shot(&f).ok_or("no se pudo preparar la imagen")?;
        let src = path.display().to_string();
        keep_source(&src, f);
        let mut dr = Darkroom::basic();
        if let Some(m) = mods {
            dr.modules = m;
        }
        dr.source = Some(src);
        dr.negative = negative_key(&neg);
        Ok((neg, dr))
    }

    /// A photo document of its own: `neg` (named `name`) developed with `dr`, in Pixel.
    fn photo_document(&mut self, neg: Pixmap, name: &str, dr: Darkroom) {
        let mut doc = crate::fileio::doc_from_pixmap(neg, name);
        if let Some(n) = doc.pages[0].layers.first_mut().and_then(|l| l.children.last_mut()) {
            n.name = name.to_string();
            if let Kind::Pixel(p) = &mut n.kind {
                p.source = dr.source.clone();
            }
            crate::pixfx::extra_mut(n).darkroom = Some(Box::new(dr));
        }
        self.docs.push(DocTab::new(doc, None));
        self.active = self.docs.len() - 1;
        self.to_pixel_mode();
    }

    /// A RAW or TIFF file opened to develop: a Pixel document of its own, in the Cuarto oscuro.
    pub(crate) fn develop_file(&mut self, path: &Path, now: f64) -> bool {
        match self.photo_node(path, None) {
            Ok((neg, dr)) => {
                let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Foto".into());
                self.photo_document(neg, &title, dr);
                self.darkroom_ui.open = true;
                self.left_tab = 5;
                self.settings.add_recent(path);
                true
            }
            Err(e) => {
                self.notify(format!("No se pudo revelar {}: {e}", path.display()), now);
                false
            }
        }
    }

    /// Photos taken in (from a camera, a card or the watched folder): each on a Lienzo of its own
    /// in the Pixel document in view (a new one when there's none), developed as the chosen picture
    /// is if asked.
    pub(crate) fn import_photos(&mut self, paths: &[PathBuf], now: f64) {
        let mods = if self.darkroom_ui.apply_stack { self.darkroom_pic().and_then(|p| self.darkroom_of(p)).map(|d| d.modules) } else { None };
        let mut done = 0;
        for path in paths {
            self.darkroom_ui.seen.insert(path.clone());
            let Ok((neg, dr)) = self.photo_node(path, mods.clone()) else { continue };
            let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Foto".into());
            let pixel_doc = self.tab().is_some_and(|t| t.doc.kind == DocKind::Pixel && !t.masters_view);
            done += 1;
            if !pixel_doc {
                self.photo_document(neg, &name, dr);
                continue;
            }
            let src = dr.source.clone();
            self.edit("Importar fotos", |t| {
                let dpi = t.doc.dpi.max(1.0);
                let (w, h) = (neg.width() as f64 * 72.0 / dpi, neg.height() as f64 * 72.0 / dpi);
                let end = t.doc.pages.len();
                let at = crate::formpages::insert_pages(&mut t.doc, end, 1, None, end.saturating_sub(1));
                if let Some(pg) = t.doc.pages.get_mut(at) {
                    pg.w = w;
                    pg.h = h;
                }
                let id = t.doc.new_id();
                let mut node = Node::new(id, &name, Kind::Pixel(PixelData { raster: Raster(Arc::new(neg)), xf: Xf::from(kurbo::Affine::scale(72.0 / dpi)), source: src }));
                crate::pixfx::extra_mut(&mut node).darkroom = Some(Box::new(dr));
                t.page = at;
                t.layer = None;
                t.sel.clear();
                t.insert(at, node);
                t.need_fit = true;
            });
        }
        if done > 0 {
            self.notify(format!("{done} {} al Cuarto oscuro.", if done == 1 { "foto llegó" } else { "fotos llegaron" }), now);
        }
    }

    /// The photos a scan finds that haven't been seen: on the cameras and cards plugged in and in
    /// the watched folder (written over a second ago: complete).
    fn new_photos(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = devices().into_iter().map(|(_, d)| d).collect();
        if let Some(f) = &self.darkroom_ui.folder {
            dirs.push(f.clone());
        }
        let fresh = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e.as_secs_f64() > 1.0);
        dirs.iter().flat_map(|d| photos_in(d)).filter(|p| !self.darkroom_ui.seen.contains(p) && fresh(p)).collect()
    }

    /// Every frame: the file windows' answers and, while watching, new photos every few seconds.
    pub(crate) fn darkroom_tick(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(a) = poll_answer(&mut self.darkroom_ui.folder_ask) {
            if let Some(d) = a.and_then(|v| v.into_iter().next()) {
                // What's in it already isn't new.
                for p in photos_in(&d) {
                    self.darkroom_ui.seen.insert(p);
                }
                self.darkroom_ui.folder = Some(d);
            }
        }
        if let Some(a) = poll_answer(&mut self.darkroom_ui.files_ask) {
            for p in a.unwrap_or_default() {
                self.develop_file(&p, now);
            }
        }
        if self.darkroom_ui.folder_ask.is_some() || self.darkroom_ui.files_ask.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        if !self.darkroom_ui.watch {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(3));
        if now - self.darkroom_ui.last_scan < 3.0 {
            return;
        }
        self.darkroom_ui.last_scan = now;
        let found = self.new_photos();
        if !found.is_empty() {
            self.import_photos(&found, now);
        }
    }

    /// The preview: the developed picture small, as a printing condition would print it when
    /// asked, and its histogram.
    fn darkroom_preview(&mut self, ui: &mut egui::Ui, shown: &Arc<Pixmap>) {
        let pal = self.pal;
        let ptr = Arc::as_ptr(shown) as usize;
        let proof = self.darkroom_ui.proof;
        let prof = self.darkroom_ui.proof_profile.clone();
        let fresh = !matches!(&self.darkroom_ui.preview, Some((p, pr, pp, _, _)) if *p == ptr && *pr == proof && *pp == prof);
        if fresh {
            let side = 280.0f32;
            let k = (side / shown.width().max(shown.height()) as f32).min(1.0);
            let (w, h) = (((shown.width() as f32 * k).round() as u32).max(1), ((shown.height() as f32 * k).round() as u32).max(1));
            if let Some(mut small) = Pixmap::new(w, h) {
                small.draw_pixmap(0, 0, shown.as_ref().as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, tiny_skia::Transform::from_scale(k, k), None);
                if proof {
                    let name = prof.clone().or_else(crate::icc::default_cmyk);
                    if let Some(lut) = name.and_then(|n| crate::colormgmt::lut_with(ColorMode::Cmyk, &n, crate::model::RenderIntent::RelativeColorimetric, true)) {
                        for px in small.pixels_mut() {
                            let c = px.demultiply();
                            if c.alpha() == 0 {
                                continue;
                            }
                            let m = lut.map([c.red() as f32 / 255.0, c.green() as f32 / 255.0, c.blue() as f32 / 255.0]);
                            let a = c.alpha() as f32 / 255.0;
                            let q = |v: f32| ((v.clamp(0.0, 1.0) * a) * 255.0 + 0.5) as u8;
                            *px = tiny_skia::PremultipliedColorU8::from_rgba(q(m[0]), q(m[1]), q(m[2]), c.alpha()).unwrap_or(*px);
                        }
                    }
                }
                let mut hist = vec![0u32; 64];
                for px in small.pixels() {
                    let c = px.demultiply();
                    if c.alpha() > 0 {
                        let l = (0.2126 * c.red() as f32 + 0.7152 * c.green() as f32 + 0.0722 * c.blue() as f32) / 255.0;
                        hist[((l * 63.0).round() as usize).min(63)] += 1;
                    }
                }
                let img = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], small.data());
                let tex = ui.ctx().load_texture("darkroom-preview", img, egui::TextureOptions::LINEAR);
                self.darkroom_ui.preview = Some((ptr, proof, prof.clone(), tex, hist));
            }
        }
        let Some((_, _, _, tex, hist)) = &self.darkroom_ui.preview else { return };
        let sz = tex.size_vec2();
        let w = ui.available_width();
        let k = (w / sz.x).min(220.0 / sz.y).min(1.0);
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((tex.id(), sz * k)).corner_radius(4));
        });
        // The histogram of the lightness.
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::hover());
        ui.painter().rect_filled(r, 4.0, pal.field);
        let top = *hist.iter().max().unwrap_or(&1) as f32;
        let bw = r.width() / 64.0;
        for (i, v) in hist.iter().enumerate() {
            let hgt = (*v as f32 / top.max(1.0)).sqrt() * (r.height() - 4.0);
            let x = r.left() + i as f32 * bw;
            ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(x, r.bottom() - 2.0 - hgt), egui::pos2(x + bw, r.bottom() - 2.0)), 0.0, pal.muted);
        }
    }

    /// The Cuarto oscuro palette.
    pub(crate) fn darkroom_panel(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{fold_section, section};
        let pal = self.pal;
        let now = ui.input(|i| i.time);
        // A setting dragged: the picture follows it, developed smaller until let go.
        let dragging = ui.ui_contains_pointer() && ui.input(|i| i.pointer.primary_down());
        if set_draft(dragging) && !dragging {
            ui.ctx().request_repaint();
        }
        let pic = self.darkroom_pic();
        let name = pic.and_then(|id| self.tab().and_then(|t| t.doc.get(id)).map(|n| n.name.clone()));
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, &pal, "x", 18.0, false, "Cerrar el Cuarto oscuro").clicked() {
                    self.darkroom_ui.open = false;
                    self.left_tab = 0;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if let Some(n) = &name {
                        ui.add(egui::Label::new(RichText::new(n).font(crate::theme::semibold(13.0)).color(pal.ink)).truncate());
                    }
                });
            });
        });
        // Revelar: a file to develop, or the chosen picture.
        let has_dr = pic.and_then(|p| self.darkroom_of(p)).is_some();
        let mut act: Option<u8> = None;
        section(ui, &pal, "Revelar", None, |ui| {
            crate::theme::note(ui, "Un RAW de cámara o un TIFF se revela en coma flotante de 32 bits con todos sus valores; las ediciones nunca cambian la imagen: se guardan como una pila de módulos.");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::theme::icon_button(ui, &pal, "file-image", 22.0, false, "Abrir un RAW o un TIFF para revelarlo").clicked() {
                    act = Some(0);
                }
                let can = pic.is_some() && !has_dr;
                let off = if pic.is_none() { "Elige una imagen en el Lienzo" } else { "La imagen elegida ya se revela aquí" };
                if ui.add_enabled_ui(can, |ui| crate::theme::icon_button(ui, &pal, "aperture", 22.0, false, "Revelar la imagen elegida")).inner.on_disabled_hover_text(off).clicked() {
                    act = Some(1);
                }
            });
        });
        match act {
            Some(0) => {
                if self.darkroom_ui.files_ask.is_none() {
                    self.darkroom_ui.files_ask = Some(ask_photos());
                }
            }
            Some(1) => {
                if let Some(p) = pic {
                    self.start_darkroom(p, now);
                }
            }
            _ => {}
        }
        if let (Some(p), Some(mut dr)) = (pic, pic.and_then(|p| self.darkroom_of(p))) {
            // What it looks like developed (and printed, if asked).
            let shown = self.tab().and_then(|t| t.doc.get(p)).and_then(|n| if let Kind::Pixel(px) = &n.kind { Some(crate::pixfx::shown(n, px)) } else { None });
            section(ui, &pal, "Vista previa", None, |ui| {
                if let Some(s) = &shown {
                    self.darkroom_preview(ui, s);
                }
                let mut proof = self.darkroom_ui.proof;
                if crate::theme::checkbox(ui, &mut proof, "Prueba de impresión").tip("La vista previa como la imprimiría el perfil de impresión elegido").changed() {
                    self.darkroom_ui.proof = proof;
                }
                if proof {
                    let current = self.darkroom_ui.proof_profile.clone().or_else(crate::icc::default_cmyk).unwrap_or_default();
                    let mut pick = None;
                    crate::theme::combo("darkroom-proof").width(ui.available_width()).selected_text(current.clone()).show_ui(ui, |ui| {
                        for n in crate::icc::choices(ColorMode::Cmyk) {
                            if ui.selectable_label(n == current, &n).clicked() {
                                pick = Some(n);
                            }
                        }
                    });
                    if pick.is_some() {
                        self.darkroom_ui.proof_profile = pick;
                    }
                }
            });
            // The stack of modules, in the order they were added.
            let mut changed = false;
            let mut structural: Option<&'static str> = None;
            section(ui, &pal, "Módulos", None, |ui| {
                let mut remove = None;
                for (i, m) in dr.modules.iter_mut().enumerate() {
                    let open = self.darkroom_ui.expanded.contains(&i);
                    ui.horizontal(|ui| {
                        let mut on = m.on;
                        if crate::theme::checkbox(ui, &mut on, "").tip("Encender o apagar el módulo").changed() {
                            m.on = on;
                            changed = true;
                            structural = Some("Encender o apagar módulo");
                        }
                        let (r, resp) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 26.0).max(40.0), 20.0), Sense::click());
                        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, m.kind.name(), crate::theme::semibold(12.0), if m.on { pal.ink } else { pal.faint });
                        crate::theme::chevron(ui.painter(), egui::pos2(r.right() - 6.0, r.center().y), 8.0, if open { crate::theme::Dir::Down } else { crate::theme::Dir::Right }, pal.muted);
                        if resp.tip(m.kind.tip()).clicked() {
                            if open {
                                self.darkroom_ui.expanded.remove(&i);
                            } else {
                                self.darkroom_ui.expanded.insert(i);
                            }
                        }
                        if crate::theme::icon_button(ui, &pal, "trash-2", 20.0, false, "Quitar el módulo").clicked() {
                            remove = Some(i);
                        }
                    });
                    if open {
                        ui.indent(("darkroom-mod", i), |ui| {
                            if module_settings(ui, &pal, &mut m.kind) {
                                changed = true;
                            }
                        });
                    }
                }
                if let Some(i) = remove {
                    dr.modules.remove(i);
                    self.darkroom_ui.expanded.clear();
                    changed = true;
                    structural = Some("Quitar módulo");
                }
                let mut add = None;
                crate::theme::combo("darkroom-add").width(ui.available_width()).selected_text("Añadir módulo…").show_ui(ui, |ui| {
                    for k in 0..ModKind::COUNT {
                        let m = ModKind::new(k);
                        if ui.selectable_label(false, m.name()).tip(m.tip()).clicked() {
                            add = Some(k);
                        }
                    }
                });
                if let Some(k) = add {
                    dr.modules.push(Module { on: true, kind: ModKind::new(k) });
                    self.darkroom_ui.expanded.insert(dr.modules.len() - 1);
                    changed = true;
                    structural = Some("Añadir módulo");
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if crate::theme::icon_button(ui, &pal, "copy", 22.0, false, "Copiar el revelado (sus módulos) para pegarlo en otras fotos").clicked() {
                        self.darkroom_ui.copied = Some(dr.modules.clone());
                    }
                    let can_paste = self.darkroom_ui.copied.is_some();
                    if ui.add_enabled_ui(can_paste, |ui| crate::theme::icon_button(ui, &pal, "replace", 22.0, false, "Pegar el revelado copiado en las imágenes elegidas")).inner.clicked() {
                        if let Some(c) = self.darkroom_ui.copied.clone() {
                            dr.modules = c;
                            changed = true;
                            structural = Some("Pegar revelado");
                        }
                    }
                    if crate::theme::icon_button(ui, &pal, "rotate-ccw", 22.0, false, "Restablecer: quita todos los módulos (la imagen vuelve a como llegó)").clicked() {
                        dr.modules.clear();
                        self.darkroom_ui.expanded.clear();
                        changed = true;
                        structural = Some("Restablecer revelado");
                    }
                });
            });
            // Where its colours go.
            section(ui, &pal, "Salida", None, |ui| {
                crate::theme::note(ui, "sRGB para la pantalla; otro perfil RGB para imprimir (los valores de la imagen pasan a él).");
                let current = dr.output.clone().unwrap_or_else(|| crate::icc::SRGB.to_string());
                let mut pick = None;
                crate::theme::combo("darkroom-output").width(ui.available_width()).selected_text(current.clone()).show_ui(ui, |ui| {
                    for n in crate::icc::choices(ColorMode::Rgb) {
                        if ui.selectable_label(n == current, &n).clicked() {
                            pick = Some(n);
                        }
                    }
                });
                if let Some(n) = pick {
                    dr.output = (n != crate::icc::SRGB).then_some(n);
                    changed = true;
                    structural = Some("Perfil de salida");
                }
            });
            if changed {
                // Several pictures chosen: a pasted development goes to all of them.
                let targets: Vec<u64> = if structural == Some("Pegar revelado") { self.tab().map(|t| t.selected().iter().filter(|n| matches!(n.kind, Kind::Pixel(_))).map(|n| n.id).collect()).unwrap_or_default() } else { vec![] };
                if targets.len() > 1 {
                    let mods = dr.modules.clone();
                    self.edit("Pegar revelado", |t| {
                        for id in &targets {
                            if let Some(n) = t.doc.get_mut(*id) {
                                let x = crate::pixfx::extra_mut(n);
                                let mut d = x.darkroom.take().map(|b| *b).unwrap_or_default();
                                d.modules = mods.clone();
                                x.darkroom = Some(Box::new(d));
                            }
                        }
                    });
                } else {
                    self.put_darkroom(p, Some(dr), structural.is_none(), structural.unwrap_or("Cuarto oscuro"));
                }
            }
        } else if pic.is_none() {
            crate::theme::empty_state(ui, &pal, "Elige una imagen en el Lienzo, o abre un RAW o un TIFF.", "Sus módulos de revelado aparecen aquí.");
        }
        // Photos in: cameras and cards plugged in, a watched folder.
        fold_section(ui, &pal, "darkroom-import", "Importar", false, |ui| {
            let devs = devices();
            if devs.is_empty() {
                ui.label(RichText::new("Ninguna cámara ni tarjeta conectada").size(11.0).color(pal.muted)).tip("Conecta una cámara (como disco) o una tarjeta de memoria: sus fotos están en su carpeta DCIM");
            }
            for (n, d) in &devs {
                let count = photos_in(d).len();
                ui.label(RichText::new(format!("{n}: {count} fotos")).size(12.0));
            }
            if let Some(f) = &self.darkroom_ui.folder {
                ui.label(RichText::new(format!("Carpeta vigilada: {}", f.display())).size(11.0).color(pal.muted));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::theme::icon_button(ui, &pal, "download", 22.0, false, "Importar las fotos nuevas de las cámaras, las tarjetas y la carpeta vigilada").clicked() {
                    let found = self.new_photos();
                    if found.is_empty() {
                        self.notify("No hay fotos nuevas que importar.", now);
                    } else {
                        self.import_photos(&found, now);
                    }
                }
                if crate::theme::icon_button(ui, &pal, "folder-open", 22.0, false, "Elegir la carpeta vigilada (donde el programa de la cámara guarda las fotos al disparar)").clicked() && self.darkroom_ui.folder_ask.is_none() {
                    self.darkroom_ui.folder_ask = Some(ask_folder());
                }
            });
            let mut apply = self.darkroom_ui.apply_stack;
            if crate::theme::checkbox(ui, &mut apply, "Revelar como la imagen elegida").tip("Las fotos que llegan toman los módulos de la imagen elegida").changed() {
                self.darkroom_ui.apply_stack = apply;
            }
            let mut watch = self.darkroom_ui.watch;
            if crate::theme::checkbox(ui, &mut watch, "Traer las fotos nuevas solas").tip("Cada pocos segundos mira las cámaras, las tarjetas y la carpeta vigilada, y trae las fotos nuevas").changed() {
                if watch {
                    // What's there now isn't new.
                    let mut dirs: Vec<PathBuf> = devices().into_iter().map(|(_, d)| d).collect();
                    dirs.extend(self.darkroom_ui.folder.clone());
                    for d in dirs {
                        for p in photos_in(&d) {
                            self.darkroom_ui.seen.insert(p);
                        }
                    }
                }
                self.darkroom_ui.watch = watch;
            }
        });
    }
}

/// The self test's checks: each module does what it says on a small picture, in float; the stack
/// is kept with the picture and nothing of the picture itself changes; developing from a file's
/// values keeps what 8 bits would lose.
pub fn selftest(ck: &mut dyn FnMut(&str, bool)) {
    let grey = |v: f32| FImg { w: 8, h: 8, px: vec![[v, v, v, 1.0]; 64] };
    let one = |m: ModKind| Darkroom { modules: vec![Module { on: true, kind: m }], ..Default::default() };
    // +1 EV doubles the light.
    let d = develop(&grey(0.2), &one(ModKind::Exposure { ev: 1.0, black: 0.0 }));
    ck("Cuarto oscuro: +1 EV duplica la luz (en coma flotante)", (d.px[10][0] - 0.4).abs() < 1e-5);
    // Correcting tungsten light makes the picture bluer, the lightness kept.
    let g = wb_gains(3200.0, 0.0);
    ck(&format!("Cuarto oscuro: corregir luz de 3200 K azula la imagen ({:.2} {:.2} {:.2})", g[0], g[1], g[2]), g[2] > g[0] && (0.2126 * g[0] + 0.7152 * g[1] + 0.0722 * g[2] - 1.0).abs() < 1e-4);
    // A straight curve leaves it; a raised one brightens.
    let flat = develop(&grey(0.18), &one(ModKind::Curves { points: vec![[0.0, 0.0], [1.0, 1.0]] }));
    let up = develop(&grey(0.18), &one(ModKind::Curves { points: vec![[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]] }));
    ck("Cuarto oscuro: curva recta sin cambios; curva subida aclara", (flat.px[0][0] - 0.18).abs() < 2e-3 && up.px[0][0] > 0.25);
    // Saturation -100 %: colour loses its colour.
    let red = FImg { w: 4, h: 4, px: vec![[0.5, 0.1, 0.1, 1.0]; 16] };
    let bw = develop(&red, &one(ModKind::Color { saturation: -100.0, vibrance: 0.0 }));
    ck("Cuarto oscuro: saturación -100 % deja la imagen en grises", (bw.px[0][0] - bw.px[0][1]).abs() < 1e-5 && (bw.px[0][1] - bw.px[0][2]).abs() < 1e-5);
    // Perspective at 0 leaves it; a turn moves the corners out (transparent).
    let p0 = develop(&grey(0.5), &one(ModKind::Perspective { vertical: 0.0, horizontal: 0.0, rotate: 0.0 }));
    let turned = develop(&FImg { w: 32, h: 32, px: vec![[0.5, 0.5, 0.5, 1.0]; 1024] }, &one(ModKind::Perspective { vertical: 0.0, horizontal: 0.0, rotate: 20.0 }));
    ck("Cuarto oscuro: perspectiva y giro", (p0.px[9][0] - 0.5).abs() < 1e-5 && turned.px[0][3] < 0.5 && turned.px[16 * 32 + 16][3] > 0.99);
    // Noise reduction: a noisy grey gets less noisy.
    let noisy = FImg {
        w: 32,
        h: 32,
        px: (0..1024)
            .map(|i| {
                let n = ((i * 7919 % 97) as f32 / 97.0 - 0.5) * 0.06;
                [0.3 + n, 0.3 - n, 0.3 + n * 0.5, 1.0]
            })
            .collect(),
    };
    let spread = |f: &FImg| {
        let m = f.px.iter().map(|p| p[1]).sum::<f32>() / f.px.len() as f32;
        f.px.iter().map(|p| (p[1] - m).powi(2)).sum::<f32>() / f.px.len() as f32
    };
    let clean = develop(&noisy, &one(ModKind::Denoise { luma: 80.0, chroma: 80.0 }));
    ck(&format!("Cuarto oscuro: la reducción de ruido baja el ruido ({:.2e} → {:.2e})", spread(&noisy), spread(&clean)), spread(&clean) < spread(&noisy) * 0.7);
    // Sharpening adds contrast at an edge.
    let mut edge = FImg { w: 16, h: 4, px: vec![[0.1, 0.1, 0.1, 1.0]; 64] };
    for y in 0..4 {
        for x in 8..16 {
            edge.px[y * 16 + x] = [0.6, 0.6, 0.6, 1.0];
        }
    }
    let sharp = develop(&edge, &one(ModKind::Sharpen { amount: 150.0, radius: 1.0 }));
    ck("Cuarto oscuro: la nitidez marca los bordes", sharp.px[16 + 8][0] > 0.6 && sharp.px[16 + 7][0] < 0.1);
    // The stack is kept with the picture (saved and read back).
    let dr = Darkroom { modules: vec![Module { on: true, kind: ModKind::new(4) }, Module { on: false, kind: ModKind::new(0) }, Module { on: true, kind: ModKind::new(3) }], source: Some("/tmp/foto.dng".into()), negative: 42, output: None };
    let back: Option<Darkroom> = serde_json::to_string(&dr).ok().and_then(|s| serde_json::from_str(&s).ok());
    ck("Cuarto oscuro: la pila de módulos (su historial) se guarda con la imagen", back.as_ref() == Some(&dr));
    // From a file's float values a dark shadow keeps steps 8 bits would merge.
    let deep = FImg { w: 4, h: 1, px: vec![[0.0005, 0.0005, 0.0005, 1.0], [0.0007, 0.0007, 0.0007, 1.0], [0.0009, 0.0009, 0.0009, 1.0], [0.0011, 0.0011, 0.0011, 1.0]] };
    let lifted = develop(&deep, &one(ModKind::Exposure { ev: 6.0, black: 0.0 }));
    let distinct = lifted.px.windows(2).all(|w| w[1][0] > w[0][0] + 1e-4);
    ck("Cuarto oscuro: revelado en 32 bits: las sombras guardan sus pasos al aclararlas", distinct);
    // Developing doesn't change the picture's pixels: what shows is made apart.
    let pm = encoded(&grey(0.2), None);
    let ok = pm.as_ref().is_some_and(|pm| {
        let mut n = Node::new(1, "Foto", Kind::Pixel(PixelData { raster: Raster(Arc::new(pm.clone())), xf: Xf::default(), source: None }));
        crate::pixfx::extra_mut(&mut n).darkroom = Some(Box::new(one(ModKind::Exposure { ev: 1.0, black: 0.0 })));
        let Kind::Pixel(p) = &n.kind else { return false };
        let shown = crate::pixfx::shown(&n, p);
        shown.pixels()[0].red() > p.raster.0.pixels()[0].red() + 20 && p.raster.0.pixels()[0] == pm.pixels()[0]
    });
    ck("Cuarto oscuro: no destructivo (la imagen queda igual; se ve revelada)", ok);
    ck("Cuarto oscuro: reconoce los RAW de cámara", is_raw(Path::new("/tmp/IMG_0001.CR3")) && is_raw(Path::new("a.dng")) && !is_raw(Path::new("a.png")));
}
