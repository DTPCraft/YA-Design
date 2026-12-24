//! Keys that do the same on every system: the view's zoom (⌘ or Ctrl with «+» and «−») and Cut,
//! Copy and Paste with the keys of Windows and Linux.
//!
//! Zoom. egui scales the whole interface with those keys unless told not to
//! (`zoom_with_keyboard`, off since src/app.rs): on Windows and Linux every «+» made the windows,
//! bars and text bigger. Now they zoom the view of the Lienzo, a step of 25 %, with the middle of
//! what is chosen (the pixel selection in Pixel, else the chosen objects) kept in the middle of
//! the view — the Lienzo's own middle when nothing is chosen —, in every mode. «Acercar» and
//! «Alejar» of the menus (and the zoom buttons) take the same steps.
//!
//! Cut, Copy and Paste. egui-winit turns Ctrl+C, X and V into events of their own, and a Paste
//! only when the clipboard holds text or a picture: with a copied file or drawing on it, or
//! nothing, the key did nothing at all (and the objects copied here, which never touch the system's
//! clipboard, could not be pasted). The window asks for those keys as plain key events instead
//! (src/lib.rs) and `App::clip_keys` makes the events itself: Copy and Cut as they were, Paste with
//! the clipboard's text for the text being written, or as the document's Paste command when the
//! clipboard has no text (src/pasteext.rs). Ctrl+Insert, Shift+Insert and Shift+Delete work
//! outside Apple systems too.
//!
//! Checks: the `--selftest` ones below, and `YADESIGN_TEST=tool:selección YADESIGN_TECLADO=<what>`
//! (`keyclip_test`), with the key events Windows and Linux send.

use crate::app::{App, DocTab, Persona};
use eframe::egui::{self, Key, Modifiers, Vec2};
use kurbo::{Point, Rect};
use std::sync::atomic::{AtomicBool, Ordering};

/// How much a step of «Acercar» or «Alejar» changes the zoom.
pub const ZOOM_STEP: f64 = 1.25;
/// The nearest and the farthest the view goes (as the pointer's zoom does).
const ZOOM_MIN: f64 = 0.02;
const ZOOM_MAX: f64 = 64.0;

/// What egui is told at the start so those keys are ours: it doesn't scale the interface with
/// ⌘/Ctrl and «+», «−» or «0».
pub(crate) fn configure(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

/// +1 (closer) or −1 (farther) when `key` with `m` is ⌘ (Ctrl elsewhere) with «+» or «−». «=» is
/// the «+» of keyboards where it needs Shift; the numeric pad's keys arrive as the same ones.
pub fn zoom_dir(key: Key, m: Modifiers) -> Option<i32> {
    // Alt with them is another key (AltGr on Windows and Linux is Ctrl and Alt together).
    if !m.command || m.alt {
        return None;
    }
    match key {
        Key::Plus | Key::Equals => Some(1),
        Key::Minus => Some(-1),
        _ => None,
    }
}

/// The point of the pasteboard a zoom step puts in the middle of the view: the middle of the pixel
/// selection (Pixel), else of the chosen objects (each on its own Lienzo), else of the Lienzo in
/// front.
pub fn zoom_focus(tab: &DocTab, pixel: bool) -> Option<Point> {
    let origins = tab.origins();
    if pixel {
        if let Some(s) = &tab.psel {
            if let (Some((x0, y0, x1, y1)), Some(o)) = (s.bounds_px(), origins.get(s.page)) {
                let k = s.scale.max(1e-9);
                let r = Rect::new(x0 as f64 / k, y0 as f64 / k, x1 as f64 / k, y1 as f64 / k);
                return Some(Point::new(o.x + r.center().x, o.y + r.center().y));
            }
        }
    }
    let mut all: Option<Rect> = None;
    for id in &tab.sel {
        let Some(path) = tab.doc.find(*id) else { continue };
        if path.master != tab.masters_view {
            continue;
        }
        let (Some(n), Some(o)) = (tab.doc.get(*id), origins.get(path.page)) else { continue };
        if let Some(b) = n.box_page_bounds() {
            let b = b + o.to_vec2();
            all = Some(all.map_or(b, |a| a.union(b)));
        }
    }
    if let Some(r) = all {
        return Some(r.center());
    }
    let page = tab.page.min(tab.pages().len().saturating_sub(1));
    let (pg, o) = (tab.pages().get(page)?, origins.get(page)?);
    Some(Point::new(o.x + pg.w / 2.0, o.y + pg.h / 2.0))
}

/// The view at zoom `z`, with `zoom_focus` in its middle.
pub fn zoom_on(tab: &mut DocTab, pixel: bool, z: f64) {
    let z = z.clamp(ZOOM_MIN, ZOOM_MAX);
    tab.zoom = z;
    let rect = tab.view_rect;
    if !rect.is_positive() {
        return;
    }
    if let Some(c) = zoom_focus(tab, pixel) {
        tab.pan = Vec2::new(rect.width() / 2.0 - (c.x * z) as f32, rect.height() / 2.0 - (c.y * z) as f32);
    }
}

/// One step closer (`dir` > 0) or farther.
pub fn zoom_step(tab: &mut DocTab, pixel: bool, dir: i32) {
    let z = if dir > 0 { tab.zoom * ZOOM_STEP } else { tab.zoom / ZOOM_STEP };
    zoom_on(tab, pixel, z);
}

impl App {
    /// The zoom keys of this frame, taken out of the input so nothing else answers them: one step
    /// each. Works whatever has the keyboard (the menus' shortcuts do too).
    pub(crate) fn zoom_keys(&mut self, ctx: &egui::Context) -> bool {
        let mut steps: Vec<i32> = vec![];
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Key { key, pressed, modifiers, .. } => match zoom_dir(*key, *modifiers) {
                    Some(d) => {
                        if *pressed {
                            steps.push(d);
                        }
                        false
                    }
                    None => true,
                },
                _ => true,
            })
        });
        if steps.is_empty() {
            return false;
        }
        let pixel = self.persona == Persona::Pixel;
        if let Some(t) = self.tab_mut() {
            for d in steps {
                zoom_step(t, pixel, d);
            }
        }
        ctx.request_repaint();
        true
    }
}

// ---------------------------------------------------------------------------------------------
// Cut, Copy and Paste

/// Outside Apple systems (where the menu bar takes ⌘C, ⌘X and ⌘V) the window sends Ctrl+C, X and V
/// as plain key events: `App::clip_keys` makes of them the events egui's text fields answer.
pub(crate) fn window_keys(options: &mut eframe::NativeOptions) {
    if !crate::keys::APPLE {
        options.clipboard_shortcuts = false;
    }
}

/// What a key press asks of the clipboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipCmd {
    Copy,
    Cut,
    Paste,
}

/// The clipboard command a key press with `m` is, as the system names it: ⌘ or Ctrl with C, X or V
/// alone; the keys of that name; and outside Apple systems Ctrl+Insert (copy), Shift+Insert
/// (paste) and Shift+Delete (cut).
pub fn clip_command(key: Key, m: Modifiers, apple: bool) -> Option<ClipCmd> {
    match key {
        Key::Copy => return Some(ClipCmd::Copy),
        Key::Cut => return Some(ClipCmd::Cut),
        Key::Paste => return Some(ClipCmd::Paste),
        _ => {}
    }
    if m.command_only() {
        match key {
            Key::C => return Some(ClipCmd::Copy),
            Key::X => return Some(ClipCmd::Cut),
            Key::V => return Some(ClipCmd::Paste),
            // (Ctrl is also «command» on Windows and Linux: Ctrl+Insert goes on below.)
            _ => {}
        }
    }
    if apple {
        return None;
    }
    match key {
        Key::Insert if m.ctrl && !m.shift && !m.alt => Some(ClipCmd::Copy),
        Key::Insert if m.shift_only() => Some(ClipCmd::Paste),
        Key::Delete if m.shift_only() => Some(ClipCmd::Cut),
        _ => None,
    }
}

/// Takes the clipboard keys out of `events` (their releases too) and returns each press in order.
pub fn take_clip_keys(events: &mut Vec<egui::Event>) -> Vec<ClipCmd> {
    let mut found = vec![];
    events.retain(|e| match e {
        egui::Event::Key { key, pressed, modifiers, .. } => match clip_command(*key, *modifiers, crate::keys::APPLE) {
            Some(c) => {
                if *pressed {
                    found.push(c);
                }
                false
            }
            None => true,
        },
        _ => true,
    });
    found
}

/// A Paste key pressed while writing on the Lienzo with no text on the clipboard: the document's
/// Paste (a picture, files or a drawing from another program) takes it.
static DOC_PASTE: AtomicBool = AtomicBool::new(false);

/// Whether such a Paste is waiting (and forgets it).
pub fn take_doc_paste() -> bool {
    DOC_PASTE.swap(false, Ordering::Relaxed)
}

/// What the clipboard holds of text, for a Paste key.
enum Clip {
    Text(String),
    NoText,
    /// The system's clipboard can't be opened from here.
    Unreadable,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn read_clip_text() -> Clip {
    let Ok(mut cb) = arboard::Clipboard::new() else { return Clip::Unreadable };
    match cb.get_text() {
        Ok(t) => {
            let t = t.replace("\r\n", "\n");
            if t.is_empty() {
                Clip::NoText
            } else {
                Clip::Text(t)
            }
        }
        Err(_) => Clip::NoText,
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn read_clip_text() -> Clip {
    Clip::Unreadable
}

impl App {
    /// Called with the input before each frame: the Cut, Copy and Paste keys become the events egui
    /// (its text fields) and the text on the Lienzo answer, as egui-winit makes them where it is
    /// asked to; a Paste with no text to give goes to the document (see the module's note).
    pub(crate) fn clip_keys(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let cmds = take_clip_keys(&mut raw.events);
        if cmds.is_empty() {
            return;
        }
        let field = ctx.text_edit_focused();
        let lienzo = self.tab().is_some_and(|t| t.text.is_some()) || self.math_edit.is_some() || crate::richedit::active();
        for c in cmds {
            match c {
                ClipCmd::Copy => raw.events.push(egui::Event::Copy),
                ClipCmd::Cut => raw.events.push(egui::Event::Cut),
                ClipCmd::Paste if field || lienzo => match read_clip_text() {
                    Clip::Text(t) => raw.events.push(egui::Event::Paste(t)),
                    // Not ours to read (a Wayland session without the data-control protocol): egui's
                    // own clipboard answers on the next frame.
                    Clip::Unreadable => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
                    // A picture, files or a drawing while writing on the Lienzo: the document's Paste.
                    Clip::NoText => {
                        if !field && self.dialog.is_none() {
                            DOC_PASTE.store(true, Ordering::Relaxed);
                        }
                    }
                },
                // The document's Paste reads the clipboard itself.
                ClipCmd::Paste => raw.events.push(egui::Event::Paste(String::new())),
            }
        }
        ctx.request_repaint();
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// The modifiers Windows and Linux send with Ctrl held (egui-winit: `command` is Ctrl there).
fn ctrl(shift: bool) -> Modifiers {
    Modifiers { ctrl: true, command: true, shift, ..Default::default() }
}

fn key_event(key: Key, pressed: bool, m: Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m }
}

/// A document of one 600 × 400 Lienzo with two rectangles, in a view of 800 × 600 at (100, 50).
fn test_tab() -> (DocTab, u64, u64) {
    use crate::model::*;
    let doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Prueba".into(),
        kind: DocKind::Vector,
        w: 600.0,
        h: 400.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    });
    let mut tab = DocTab::new(doc, None);
    let mut ids = vec![];
    for (x, y, w, h) in [(50.0, 60.0, 100.0, 40.0), (400.0, 250.0, 80.0, 80.0)] {
        let id = tab.doc.new_id();
        let shape = ShapeData { geom: Geom::Rect { w, h, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(x, y), frame: false };
        tab.insert(0, Node::new(id, "R", Kind::Shape(shape)));
        ids.push(id);
    }
    tab.sel.clear();
    tab.view_rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
    tab.zoom = 1.0;
    tab.pan = Vec2::new(20.0, 10.0);
    tab.need_fit = false;
    (tab, ids[0], ids[1])
}

/// Where the middle of what a zoom step centres is on the screen, and where the view's middle is.
fn focus_on_screen(tab: &DocTab, pixel: bool) -> Option<(egui::Pos2, egui::Pos2)> {
    let c = zoom_focus(tab, pixel)?;
    Some((crate::canvas::board_to_screen(tab, tab.view_rect, c), tab.view_rect.center()))
}

fn near(a: egui::Pos2, b: egui::Pos2) -> bool {
    (a - b).length() < 0.05
}

pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::model::*;
    let mut out: Vec<(String, bool)> = vec![];
    // The zoom keys: ⌘/Ctrl with «+», «=» (with or without Shift) and «−»; nothing else.
    {
        let mac = Modifiers { mac_cmd: true, command: true, ..Default::default() };
        let altgr = Modifiers { ctrl: true, alt: true, command: true, ..Default::default() };
        let dirs = [zoom_dir(Key::Plus, ctrl(false)), zoom_dir(Key::Plus, ctrl(true)), zoom_dir(Key::Equals, ctrl(false)), zoom_dir(Key::Equals, ctrl(true)), zoom_dir(Key::Plus, mac), zoom_dir(Key::Minus, ctrl(false)), zoom_dir(Key::Minus, mac)];
        let none = [zoom_dir(Key::Plus, Modifiers::NONE), zoom_dir(Key::Minus, Modifiers::NONE), zoom_dir(Key::Plus, altgr), zoom_dir(Key::Num0, ctrl(false)), zoom_dir(Key::A, ctrl(false)), zoom_dir(Key::Plus, Modifiers { ctrl: true, ..Default::default() })];
        let ok = dirs == [Some(1), Some(1), Some(1), Some(1), Some(1), Some(-1), Some(-1)] && none.iter().all(|d| d.is_none());
        out.push((format!("teclas de zoom: Ctrl o ⌘ con + (también =) acercan y con − alejan; solas, con AltGr o con otra tecla no ({dirs:?} {none:?})"), ok));
    }
    // egui's own keys for scaling the whole interface (what grew the windows and bars at every «+»
    // on Linux): off as the program sets it up, on by default.
    {
        let scale_after = |ctx: &egui::Context| {
            let plus = egui::RawInput { events: vec![key_event(Key::Plus, true, ctrl(true)), key_event(Key::Plus, false, ctrl(true))], ..Default::default() };
            let eq = egui::RawInput { events: vec![key_event(Key::Equals, true, ctrl(false))], ..Default::default() };
            for input in [plus.clone(), eq, plus, egui::RawInput::default()] {
                ctx.run_ui(input, |_| {}).drop_without_applying_deltas();
            }
            ctx.zoom_factor()
        };
        let ours = egui::Context::default();
        configure(&ours);
        let (kept, scaled) = (scale_after(&ours), scale_after(&egui::Context::default()));
        out.push((format!("«+» con Ctrl ya no agranda la interfaz: queda en {kept} (sin el ajuste, egui la pondría en {scaled})"), (kept - 1.0).abs() < 1e-6 && (scaled - 1.0).abs() > 0.05));
    }
    // A zoom step keeps the middle of the chosen objects in the middle of the view; with nothing
    // chosen, the Lienzo's middle; closer 25 % each step, farther the same back.
    {
        let (mut tab, a, b) = test_tab();
        let centre_a = tab.doc.get(a).and_then(|n| n.box_page_bounds()).map(|r| r.center()).unwrap_or_default();
        tab.sel = vec![a];
        zoom_step(&mut tab, false, 1);
        let one = tab.zoom;
        let c1 = focus_on_screen(&tab, false).is_some_and(|(p, v)| near(p, v)) && near(crate::canvas::board_to_screen(&tab, tab.view_rect, centre_a), tab.view_rect.center());
        zoom_step(&mut tab, false, 1);
        let two = tab.zoom;
        let c2 = near(crate::canvas::board_to_screen(&tab, tab.view_rect, centre_a), tab.view_rect.center());
        tab.sel = vec![a, b];
        zoom_step(&mut tab, false, -1);
        let both = tab.doc.get(a).and_then(|n| n.box_page_bounds()).zip(tab.doc.get(b).and_then(|n| n.box_page_bounds())).map(|(p, q)| p.union(q).center()).unwrap_or_default();
        let c3 = near(crate::canvas::board_to_screen(&tab, tab.view_rect, both), tab.view_rect.center());
        let three = tab.zoom;
        tab.sel.clear();
        zoom_step(&mut tab, false, -1);
        let page_mid = Point::new(300.0, 200.0);
        let c4 = near(crate::canvas::board_to_screen(&tab, tab.view_rect, page_mid), tab.view_rect.center());
        let steps = (one - 1.25).abs() < 1e-9 && (two - 1.5625).abs() < 1e-9 && (three - 1.25).abs() < 1e-9 && (tab.zoom - 1.0).abs() < 1e-9;
        // The limits hold, and the middle still goes there.
        tab.zoom = 63.0;
        zoom_step(&mut tab, false, 1);
        let top = (tab.zoom - 64.0).abs() < 1e-9 && near(crate::canvas::board_to_screen(&tab, tab.view_rect, page_mid), tab.view_rect.center());
        out.push((format!("zoom con el teclado y el menú: un paso de 25 % con el objeto elegido (o los varios, o el Lienzo si no hay nada) en el centro de la vista ({c1} {c2} {c3} {c4} pasos {steps} tope {top})"), c1 && c2 && c3 && c4 && steps && top));
    }
    // Pixel: the pixel selection's middle.
    {
        let (mut tab, a, _) = test_tab();
        tab.sel = vec![a];
        let mut s = crate::raster::Selection::empty(0, 600.0, 400.0, 1.0);
        for y in 300..360 {
            for x in 420..520 {
                s.data[y * s.w as usize + x] = 255;
            }
        }
        tab.psel = Some(s);
        zoom_step(&mut tab, true, 1);
        let on_psel = near(crate::canvas::board_to_screen(&tab, tab.view_rect, Point::new(470.0, 330.0)), tab.view_rect.center());
        zoom_step(&mut tab, false, 1);
        let object = near(crate::canvas::board_to_screen(&tab, tab.view_rect, tab.doc.get(a).and_then(|n| n.box_page_bounds()).map(|r| r.center()).unwrap_or_default()), tab.view_rect.center());
        out.push((format!("zoom en Pixel: con una selección de píxeles, su centro queda en el centro de la vista ({on_psel} {object})"), on_psel && object));
    }
    // Cut, Copy and Paste keys, as Windows and Linux name them.
    {
        let k = |key: Key, m: Modifiers, apple: bool| clip_command(key, m, apple);
        let shift = Modifiers { shift: true, ..Default::default() };
        let ctl = Modifiers { ctrl: true, command: true, ..Default::default() };
        let basic = k(Key::C, ctrl(false), false) == Some(ClipCmd::Copy) && k(Key::X, ctrl(false), false) == Some(ClipCmd::Cut) && k(Key::V, ctrl(false), true) == Some(ClipCmd::Paste) && k(Key::V, Modifiers { mac_cmd: true, command: true, ..Default::default() }, true) == Some(ClipCmd::Paste);
        let other = k(Key::Insert, ctl, false) == Some(ClipCmd::Copy) && k(Key::Insert, shift, false) == Some(ClipCmd::Paste) && k(Key::Delete, shift, false) == Some(ClipCmd::Cut) && k(Key::Insert, shift, true).is_none() && k(Key::Copy, Modifiers::NONE, true) == Some(ClipCmd::Copy);
        let not = k(Key::V, ctrl(true), false).is_none() && k(Key::V, Modifiers::NONE, false).is_none() && k(Key::C, Modifiers { ctrl: true, alt: true, command: true, ..Default::default() }, false).is_none() && k(Key::Z, ctrl(false), false).is_none();
        let mut evs = vec![key_event(Key::V, true, ctrl(false)), key_event(Key::V, false, ctrl(false)), key_event(Key::A, true, ctrl(false)), key_event(Key::C, true, ctrl(false)), key_event(Key::Insert, true, shift)];
        let taken = take_clip_keys(&mut evs);
        // (On a Mac, Shift+Insert isn't a Paste key: it stays with the other events.)
        let taking = if crate::keys::APPLE { taken == vec![ClipCmd::Paste, ClipCmd::Copy] && evs.len() == 2 } else { taken == vec![ClipCmd::Paste, ClipCmd::Copy, ClipCmd::Paste] && evs.len() == 1 };
        out.push((format!("teclas de portapapeles: Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Insertar, Mayús+Insertar y Mayús+Supr se toman del teclado; Ctrl+Mayús+V no ({basic} {other} {not} {taking})"), basic && other && not && taking));
    }
    // Which copy is the latest one: the copy made here until anything else is copied.
    {
        crate::pasteext::set_test_token(Some(10));
        crate::pasteext::mark_own_copy();
        let same = crate::pasteext::own_copy_is_current();
        crate::pasteext::set_test_token(Some(11));
        let changed = !crate::pasteext::own_copy_is_current();
        crate::pasteext::mark_own_copy();
        let again = crate::pasteext::own_copy_is_current();
        crate::pasteext::set_test_token(None);
        out.push((format!("pegar: lo copiado aquí vale mientras no se copie otra cosa en ningún programa ({same} {changed} {again})"), same && changed && again));
    }
    // What a text is: SVG source, a list of files, or plain text.
    {
        use crate::pasteext::{files_in_text, looks_like_svg, percent_decode};
        let svg = r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;
        let dir = std::env::temp_dir().join(format!("yadesign-teclado-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("foto 1.png");
        let _ = std::fs::write(&file, b"png");
        let other = dir.join("notas.xyz");
        let _ = std::fs::write(&other, b"x");
        let uri = format!("file://{}", file.display().to_string().replace(' ', "%20"));
        let svg_ok = looks_like_svg(svg) && looks_like_svg(&format!("\u{feff}\n{svg}\n")) && !looks_like_svg("<p>hola</p>") && !looks_like_svg("hola <svg> mundo") && !looks_like_svg("");
        let files_ok = files_in_text(&uri) == vec![file.clone()] && files_in_text(&format!("{}\n{uri}\n", file.display())).len() == 2 && files_in_text("hola\nmundo").is_empty() && files_in_text(&other.display().to_string()).is_empty() && files_in_text("/no/existe/nada.png").is_empty() && files_in_text("foto.png").is_empty();
        let pct = percent_decode("a%20b%C3%B1%2") == "a bñ%2" && percent_decode("sin") == "sin";
        let _ = std::fs::remove_dir_all(&dir);
        out.push((format!("pegar texto: se distingue el código SVG, una lista de archivos (file:// o rutas que existen) y el texto corriente ({svg_ok} {files_ok} {pct})"), svg_ok && files_ok && pct));
    }
    // A drawing, a PDF and a picture from another program: placed centred where the view is, as one
    // undo step.
    {
        use crate::pasteext::{picture_in, pdf_in, svg_in};
        let at = Point::new(250.0, 150.0);
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300" viewBox="0 0 400 300"><rect x="10" y="20" width="60" height="30" fill="#c00"/><circle cx="90" cy="60" r="20" fill="#06c"/></svg>"##;
        let (mut tab, _, _) = test_tab();
        let before = tab.pages()[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
        let svg_done = svg_in(&mut tab, fonts, svg, "SVG pegado", 0, at).is_ok();
        let g = tab.sel.first().and_then(|id| tab.doc.get(*id)).cloned();
        let svg_at = g.as_ref().and_then(|n| n.box_page_bounds()).is_some_and(|b| (b.center() - at).hypot() < 0.5);
        let svg_kids = g.as_ref().is_some_and(|n| matches!(n.kind, Kind::Group) && n.children.len() == 2);
        let bad = svg_in(&mut tab, fonts, b"<svg", "x", 0, at).is_err();
        // The same drawing as a PDF.
        let (mut src, a, b) = test_tab();
        src.sel = vec![a, b];
        let pdf = crate::pdfwrite::vector_pdf(&src, fonts, &[0], None, None);
        let pdf_done = pdf_in(&mut tab, &pdf, "PDF pegado", 0, at).is_ok();
        let pg = tab.sel.first().and_then(|id| tab.doc.get(*id)).cloned();
        let pdf_at = pg.as_ref().and_then(|n| n.box_page_bounds()).is_some_and(|b| (b.center() - at).hypot() < 1.0);
        let pdf_kids = pg.as_ref().is_some_and(|n| matches!(n.kind, Kind::Group) && !n.children.is_empty());
        let junk = pdf_in(&mut tab, b"no es un PDF", "x", 0, at).is_err();
        // A picture of 300 × 200 pixels at 72 dpi.
        let mut pm = tiny_skia::Pixmap::new(300, 200).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(200, 30, 30, 255));
        let pic = picture_in(&mut tab, pm, "Imagen pegada", 0, at);
        let node = tab.sel.first().and_then(|id| tab.doc.get(*id)).cloned();
        let pic_at = node.as_ref().and_then(|n| n.box_page_bounds()).is_some_and(|b| (b.center() - at).hypot() < 0.5 && (b.width() - 300.0).abs() < 0.5);
        let is_pic = node.as_ref().is_some_and(|n| matches!(n.kind, Kind::Pixel(_)));
        // One undo step each.
        let after = tab.pages()[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
        let (u1, u2, u3) = (tab.undo(), tab.undo(), tab.undo());
        let undone = u1 && u2 && u3 && tab.pages()[0].layers.iter().map(|l| l.children.len()).sum::<usize>() == before;
        out.push((format!("pegar desde otros programas: un dibujo SVG, un PDF y una imagen quedan centrados donde está la vista, en un solo paso para deshacer (SVG {svg_done} {svg_at} {svg_kids} {bad}; PDF {pdf_done} {pdf_at} {pdf_kids} {junk}; imagen {pic} {pic_at} {is_pic}; {before}→{after} objetos, deshecho {undone})"), svg_done && svg_at && svg_kids && bad && pdf_done && pdf_at && pdf_kids && junk && pic && pic_at && is_pic && after == before + 3 && undone));
    }
    // Objects from another document: their texts keep their own stories.
    {
        let (mut tab, _, _) = test_tab();
        let mut src = crate::sample::sample_document();
        let mut nodes = vec![];
        let stories = src.stories.clone();
        if let Some(p) = src.pages.first_mut() {
            for l in &mut p.layers {
                nodes.extend(l.children.iter().filter(|n| matches!(n.kind, Kind::Text(_))).take(2).cloned());
            }
        }
        let n = nodes.len();
        let before = tab.doc.stories.len();
        crate::pasteext::nodes_in(&mut tab, 0, nodes, &stories, Point::new(300.0, 200.0), None);
        let added = tab.doc.stories.len() - before;
        let own = tab.sel.iter().all(|id| match tab.doc.get(*id).map(|x| &x.kind) {
            Some(Kind::Text(t)) => tab.doc.story(t.story).is_some_and(|s| s.frames.contains(id)),
            _ => false,
        });
        out.push((format!("pegar objetos de otro documento: cada texto trae su historia ({n} textos, {added} historias nuevas, propias {own})"), n >= 1 && added == n && own && tab.sel.len() == n));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The window's checks

/// How many objects (groups' members too) the Lienzo in front holds.
fn objects_on_page(app: &App) -> usize {
    let Some(t) = app.tab() else { return 0 };
    let mut n = 0;
    if let Some(p) = t.pages().get(t.page) {
        for l in &p.layers {
            l.walk(&mut |_| n += 1);
        }
    }
    n
}

/// What the object chosen is, in a word.
fn chosen_kind(app: &App) -> String {
    use crate::model::Kind;
    let Some(n) = app.tab().and_then(|t| t.first_selected()) else { return "nada".into() };
    match &n.kind {
        Kind::Text(_) => format!("texto «{}»", n.name),
        Kind::Pixel(p) => format!("imagen {}×{}", p.raster.w(), p.raster.h()),
        Kind::Group => format!("grupo «{}» de {}", n.name, n.children.len()),
        Kind::Shape(_) => format!("forma «{}»", n.name),
        _ => format!("«{}»", n.name),
    }
}

impl App {
    /// `YADESIGN_TEST=tool:selección YADESIGN_TECLADO=<what>` (the key events are those Windows and
    /// Linux send; each result is printed as `YADESIGN_TECLADO: ✓ …` or `✗ …`):
    /// - `zoom`: Ctrl+«+», Ctrl+Mayús+«=», Ctrl+«−» and the menu's «Acercar» with an object chosen
    ///   and with nothing chosen: the zoom steps, where the middle of what is chosen (or of the
    ///   Lienzo) falls in the view, and that the interface's own scale stays as it was;
    /// - `copiar`: Copy, Cut and Paste with the keys and events of Windows and Linux, the copy made
    ///   here against what another program copies (text, a picture, a drawing, files, a PDF).
    pub(crate) fn keyclip_test(&mut self, ctx: &egui::Context) {
        let Ok(what) = std::env::var("YADESIGN_TECLADO") else { return };
        match what.as_str() {
            "zoom" => self.zoom_test(ctx),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            "copiar" => self.clip_test(ctx),
            _ => {}
        }
    }

    fn first_object(&self) -> Option<u64> {
        let t = self.tab()?;
        t.pages().get(t.page)?.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.box_page_bounds().is_some()).map(|n| n.id)
    }

    fn zoom_test(&mut self, ctx: &egui::Context) {
        let f = self.frame_no;
        let pixel = self.persona == Persona::Pixel;
        let (z_id, fail_id) = (egui::Id::unique("teclado-z"), egui::Id::unique("teclado-fail"));
        let ui_scale = ctx.zoom_factor();
        // The middle of what is chosen, on the screen, and the view's middle; the Lienzo's when
        // nothing is.
        let state = |app: &App| -> Option<(f64, egui::Pos2, egui::Pos2)> {
            let t = app.tab()?;
            let (page, at) = match (pixel, t.psel.as_ref().and_then(|s| s.bounds_px().map(|b| (s.page, s.scale, b)))) {
                (true, Some((page, k, (x0, y0, x1, y1)))) => (page, Point::new((x0 + x1) as f64 / 2.0 / k, (y0 + y1) as f64 / 2.0 / k)),
                _ => match t.sel_bounds().zip(t.sel_page()) {
                    Some((b, page)) => (page, b.center()),
                    None => {
                        let pg = t.pages().get(t.page)?;
                        (t.page, Point::new(pg.w / 2.0, pg.h / 2.0))
                    }
                },
            };
            Some((t.zoom, crate::canvas::page_to_screen(t, t.view_rect, page, at), t.view_rect.center()))
        };
        let report = |app: &App, ctx: &egui::Context, label: &str, factor: Option<f64>| {
            let Some((z, p, v)) = state(app) else { return };
            let prev: Option<f64> = ctx.data(|d| d.get_temp(z_id));
            ctx.data_mut(|d| d.insert_temp(z_id, z));
            let steps = match (prev, factor) {
                (Some(a), Some(k)) => (z - a * k).abs() < 1e-6 * z.max(1.0),
                _ => true,
            };
            // (The first line is only the starting point.)
            let centred = factor.is_none() || near(p, v);
            let scale_ok = (ui_scale - 1.0).abs() < 1e-6 && !ctx.options(|o| o.zoom_with_keyboard);
            let ok = steps && centred && scale_ok;
            if !ok {
                ctx.data_mut(|d| d.insert_temp(fail_id, true));
            }
            println!("YADESIGN_TECLADO: {} {label}: zoom {z:.4}, centro elegido en ({:.1}, {:.1}), centro de la vista ({:.1}, {:.1}), interfaz {ui_scale:.2}", if ok { "✓" } else { "✗" }, p.x, p.y, v.x, v.y);
        };
        let key = |k: Key, shift: bool| [key_event(k, true, ctrl(shift)), key_event(k, false, ctrl(shift))];
        match f {
            30 => {
                if let Some(id) = self.first_object() {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
                println!("YADESIGN_TECLADO: modo {} · {} objetos · elegido: {}", self.persona.name(), objects_on_page(self), chosen_kind(self));
                report(self, ctx, "inicio", None);
            }
            40 => self.pending_events.extend(key(Key::Plus, false)),
            44 => report(self, ctx, "Ctrl++ (objeto elegido)", Some(1.25)),
            48 => self.pending_events.extend(key(Key::Equals, true)),
            52 => report(self, ctx, "Ctrl+Mayús+= (objeto elegido)", Some(1.25)),
            56 => self.pending_events.extend(key(Key::Minus, false)),
            60 => report(self, ctx, "Ctrl+− (objeto elegido)", Some(0.8)),
            64 => {
                if let Some(t) = self.tab_mut() {
                    t.sel.clear();
                    t.psel = None;
                    // Somewhere else, so the Lienzo's middle has to be brought back.
                    t.pan += Vec2::new(-137.0, 61.0);
                }
            }
            66 => self.pending_events.extend(key(Key::Plus, false)),
            70 => report(self, ctx, "Ctrl++ (nada elegido: el Lienzo)", Some(1.25)),
            74 => self.pending_events.extend(key(Key::Minus, false)),
            78 => report(self, ctx, "Ctrl+− (nada elegido: el Lienzo)", Some(0.8)),
            82 => {
                if let Some(id) = self.first_object() {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
                // The menu's own item and the zoom buttons.
                self.action(crate::menus::Action::ZoomIn, ctx);
            }
            86 => report(self, ctx, "menú Acercar (objeto elegido)", Some(1.25)),
            88 => self.action(crate::menus::Action::ZoomOut, ctx),
            92 => report(self, ctx, "menú Alejar (objeto elegido)", Some(0.8)),
            96 => {
                let bad = ctx.data(|d| d.get_temp::<bool>(fail_id)).unwrap_or(false);
                println!("YADESIGN_TECLADO: {} zoom", if bad { "✗ FALLÓ" } else { "✓ todo bien:" });
            }
            _ => {}
        }
    }

    /// Copy, Cut and Paste, step by step (see `keyclip_test`).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn clip_test(&mut self, ctx: &egui::Context) {
        use eframe::egui::Event;
        let f = self.frame_no;
        let (fail_id, n_id) = (egui::Id::unique("teclado-fail"), egui::Id::unique("teclado-n"));
        let dir = std::env::temp_dir().join(format!("yadesign-teclado-{}", std::process::id()));
        let png = dir.join("foto copiada.png");
        let check = |app: &App, ctx: &egui::Context, label: &str, expect: Option<isize>, what: &str| {
            let n = objects_on_page(app) as isize;
            let prev: Option<isize> = ctx.data(|d| d.get_temp(n_id));
            ctx.data_mut(|d| d.insert_temp(n_id, n));
            let count_ok = match (prev, expect) {
                (Some(p), Some(e)) => n - p == e,
                _ => true,
            };
            let kind = chosen_kind(app);
            let ok = count_ok && (what.is_empty() || kind.contains(what));
            if !ok {
                ctx.data_mut(|d| d.insert_temp(fail_id, true));
            }
            println!("YADESIGN_TECLADO: {} {label}: {n} objetos ({}), elegido: {kind}{}", if ok { "✓" } else { "✗" }, prev.map(|p| format!("{:+}", n - p)).unwrap_or_default(), if app.clipboard.is_empty() { "" } else { ", copia interna" });
        };
        let ctrl_v = [key_event(Key::V, true, ctrl(false)), key_event(Key::V, false, ctrl(false))];
        let set_text = |t: &str| {
            if let Ok(mut c) = arboard::Clipboard::new() {
                let _ = c.set_text(t.to_string());
            }
        };
        match f {
            30 => {
                let _ = std::fs::create_dir_all(&dir);
                let _ = image::RgbaImage::from_pixel(32, 24, image::Rgba([30, 120, 200, 255])).save(&png);
                if let Some(id) = self.first_object() {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
                println!("YADESIGN_TECLADO: modo {} · elegido: {}", self.persona.name(), chosen_kind(self));
                check(self, ctx, "inicio", None, "");
            }
            // Ctrl+C: Linux's own egui-winit sends the Copy event; with the window's keys, the key.
            40 => self.pending_events.push(Event::Copy),
            44 => println!("YADESIGN_TECLADO: {} Ctrl+C: copia interna de {} objeto(s)", if self.clipboard.is_empty() { "✗" } else { "✓" }, self.clipboard.len()),
            // Ctrl+V as the window sends it (a key, the system's clipboard has no text).
            50 => self.pending_events.extend(ctrl_v.clone()),
            54 => check(self, ctx, "Ctrl+V pega la copia", Some(1), ""),
            // Ctrl+X on what was pasted, then Shift+Insert.
            58 => self.pending_events.push(Event::Cut),
            62 => check(self, ctx, "Ctrl+X corta lo pegado", Some(-1), ""),
            66 => self.pending_events.push(key_event(Key::Insert, true, Modifiers { shift: true, ..Default::default() })),
            70 => check(self, ctx, "Mayús+Insertar pega", Some(1), ""),
            // Another program copies text: it wins over the copy made here.
            74 => set_text("Texto copiado en otro programa"),
            76 => self.pending_events.extend(ctrl_v.clone()),
            80 => check(self, ctx, "Ctrl+V con texto de otro programa", Some(1), "texto"),
            84 => set_text("Primera línea del párrafo copiado.\nSegunda línea del párrafo, con más texto para que no quepa en una sola.\nTercera línea."),
            // (This one as egui-winit sends it where it takes the key itself: a Paste with the text.)
            86 => self.pending_events.push(Event::Paste("Primera línea del párrafo copiado.\nSegunda línea del párrafo, con más texto para que no quepa en una sola.\nTercera línea.".into())),
            90 => check(self, ctx, "Paste con un párrafo (marco de texto)", Some(1), "texto"),
            // A picture.
            94 => {
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.set_image(arboard::ImageData { width: 40, height: 30, bytes: std::borrow::Cow::Owned([200u8, 40, 40, 255].repeat(40 * 30)) });
                }
            }
            96 => self.pending_events.extend(ctrl_v.clone()),
            100 => check(self, ctx, "Ctrl+V con una imagen de otro programa", Some(1), "imagen"),
            // A drawing as SVG text.
            104 => set_text(r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><rect width="120" height="80" fill="#0a6"/><circle cx="60" cy="40" r="25" fill="#fc0"/></svg>"##),
            106 => self.pending_events.extend(ctrl_v.clone()),
            110 => check(self, ctx, "Ctrl+V con un dibujo SVG", Some(3), "grupo"),
            // Files copied in a file manager.
            114 => {
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.set().file_list(&[png.clone()]);
                }
            }
            116 => self.pending_events.extend(ctrl_v.clone()),
            120 => check(self, ctx, "Ctrl+V con un archivo copiado", Some(1), "imagen 32×24"),
            // A PDF (macOS: the pasteboard's PDF type).
            124 => {
                #[cfg(target_os = "macos")]
                {
                    let pdf = self.tab().map(|t| crate::pdfwrite::vector_pdf(t, &self.fonts, &[t.page], None, None)).unwrap_or_default();
                    use objc2_app_kit::NSPasteboard;
                    use objc2_foundation::{NSData, NSString};
                    let pb = NSPasteboard::generalPasteboard();
                    pb.clearContents();
                    pb.setData_forType(Some(&NSData::with_bytes(&pdf)), &NSString::from_str("com.adobe.pdf"));
                }
            }
            126 => self.pending_events.extend(ctrl_v.clone()),
            130 => check(self, ctx, "Ctrl+V con un PDF", None, "grupo"),
            // The copy made here again, after all that.
            134 => {
                if let Some(id) = self.first_object() {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
                self.pending_events.push(Event::Copy);
            }
            138 => self.pending_events.extend(ctrl_v.clone()),
            142 => check(self, ctx, "Ctrl+C y Ctrl+V otra vez: la copia de aquí", Some(1), ""),
            // Text being written takes the clipboard's text itself.
            146 => {
                set_text("¡pegado dentro!");
                let text = self.tab().and_then(|t| t.pages().get(t.page)).and_then(|p| p.layers.iter().flat_map(|l| l.children.iter()).find(|n| matches!(n.kind, crate::model::Kind::Text(_))).map(|n| n.id));
                if let Some(id) = text {
                    self.begin_text_edit(id, None, false);
                }
            }
            148 => self.pending_events.extend(ctrl_v.clone()),
            152 => {
                let inside = self.tab().and_then(|t| t.text.as_ref().and_then(|te| t.doc.story(te.story))).map(|s| s.plain_text().contains("¡pegado dentro!")).unwrap_or(false);
                let n = objects_on_page(self);
                println!("YADESIGN_TECLADO: {} Ctrl+V escribiendo en un texto: va dentro del texto ({n} objetos)", if inside { "✓" } else { "✗" });
                if !inside {
                    ctx.data_mut(|d| d.insert_temp(fail_id, true));
                }
                ctx.data_mut(|d| d.insert_temp(n_id, n as isize));
            }
            // A picture while writing: it goes on the Lienzo and the writing ends.
            156 => {
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.set_image(arboard::ImageData { width: 20, height: 20, bytes: std::borrow::Cow::Owned([20u8, 20, 200, 255].repeat(20 * 20)) });
                }
            }
            158 => self.pending_events.extend(ctrl_v.clone()),
            164 => {
                check(self, ctx, "Ctrl+V con una imagen mientras se escribe", Some(1), "imagen 20×20");
                let ended = self.tab().is_some_and(|t| t.text.is_none());
                println!("YADESIGN_TECLADO: {} el texto dejó de escribirse", if ended { "✓" } else { "✗" });
            }
            // Everything undoable.
            170 => {
                let before = objects_on_page(self);
                let mut steps = 0;
                while steps < 40 && self.tab_mut().is_some_and(|t| t.undo()) {
                    steps += 1;
                }
                println!("YADESIGN_TECLADO: {} {steps} pasos deshechos: {} → {} objetos", if steps >= 8 { "✓" } else { "✗" }, before, objects_on_page(self));
                let bad = ctx.data(|d| d.get_temp::<bool>(fail_id)).unwrap_or(false);
                println!("YADESIGN_TECLADO: {} portapapeles", if bad { "✗ FALLÓ" } else { "✓ todo bien:" });
                let _ = std::fs::remove_dir_all(&dir);
            }
            _ => {}
        }
    }
}
