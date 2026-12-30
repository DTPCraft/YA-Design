//! Paste from other programs, on every system. Paste (⌘V, Ctrl+V, the menu) puts on the Lienzo in
//! front what was copied last, here or elsewhere:
//! - what was copied here (objects, a table, a merged copy) while it is still what the system's
//!   clipboard holds — nothing has been copied since, anywhere (`own_copy_is_current`);
//! - else what another program put there, richest first: files copied in a file manager (placed
//!   one by one), drawings (SVG text or data, PDF), a picture, rich text (with its fonts) and plain
//!   text (SVG source and a list of file paths are told apart from it).
//!
//! Elements come in at the middle of the view (kept on the Lienzo), as one undo step; a
//! picture in Pixel goes into the opened picture as a layer, else it is a new picture on the Lienzo.
//! Text being written takes the clipboard's text itself (src/textedit.rs).
//!
//! Which copy is the latest: macOS and Windows count the changes of the system's clipboard
//! (`changeCount`, the sequence number); elsewhere a fingerprint of what is on it is kept.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::richtext::RichRun;
use kurbo::{Affine, Point, Rect};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// What the clipboard was when the last copy was made here (see `clipboard_token`).
static OWN: Mutex<Option<u64>> = Mutex::new(None);

/// The checks' own clipboard counter (u64::MAX: the system's).
static TEST_TOKEN: AtomicU64 = AtomicU64::new(u64::MAX);

/// A number that changes whenever something is copied, here or in another program.
pub fn clipboard_token() -> u64 {
    let t = TEST_TOKEN.load(Ordering::Relaxed);
    if t != u64::MAX {
        return t;
    }
    system_token().filter(|t| *t != 0).unwrap_or_else(content_token)
}

/// The checks set (Some) or give back (None) the clipboard counter.
pub fn set_test_token(t: Option<u64>) {
    TEST_TOKEN.store(t.unwrap_or(u64::MAX), Ordering::Relaxed);
}

#[cfg(target_os = "macos")]
fn system_token() -> Option<u64> {
    use objc2_app_kit::NSPasteboard;
    // An unusual pasteboard never takes YA! Design down with it.
    std::panic::catch_unwind(|| NSPasteboard::generalPasteboard().changeCount() as u64).ok()
}

#[cfg(windows)]
fn system_token() -> Option<u64> {
    // SAFETY: a call with no arguments that only reads the system's counter.
    Some(unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() } as u64)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_token() -> Option<u64> {
    None
}

/// Where the system has no counter: a fingerprint of the text, the files or the picture on it.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn content_token() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Ok(mut cb) = arboard::Clipboard::new() {
        match cb.get_text() {
            Ok(t) => {
                1u8.hash(&mut h);
                t.hash(&mut h);
            }
            Err(_) => match cb.get().file_list() {
                Ok(f) if !f.is_empty() => {
                    2u8.hash(&mut h);
                    f.hash(&mut h);
                }
                _ => match cb.get_image() {
                    Ok(img) => {
                        3u8.hash(&mut h);
                        (img.width, img.height, img.bytes.len()).hash(&mut h);
                        img.bytes.iter().step_by(97).for_each(|b| b.hash(&mut h));
                    }
                    Err(_) => 0u8.hash(&mut h),
                },
            },
        }
    }
    h.finish()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn content_token() -> u64 {
    0
}

/// A copy was just made here: it is what the system's clipboard holds now.
pub fn mark_own_copy() {
    let t = clipboard_token();
    if let Ok(mut o) = OWN.lock() {
        *o = Some(t);
    }
}

/// Nothing has been copied (anywhere) since the last copy made here.
pub fn own_copy_is_current() -> bool {
    OWN.lock().ok().and_then(|o| *o) == Some(clipboard_token())
}

// ---------------------------------------------------------------------------------------------
// What another program put on the clipboard

/// What was found on the clipboard, richest first.
pub enum Foreign {
    Files(Vec<PathBuf>),
    /// A drawing as SVG text.
    Svg(Vec<u8>),
    Pdf(Vec<u8>),
    Image(tiny_skia::Pixmap),
    /// Text with its fonts where it has them.
    Text(Vec<RichRun>),
}

/// Whether `t` is the source of an SVG drawing.
pub fn looks_like_svg(t: &str) -> bool {
    let s = t.trim_start_matches('\u{feff}').trim();
    if !s.starts_with('<') || !s.to_ascii_lowercase().ends_with("</svg>") {
        return false;
    }
    let head: String = s.chars().take(3000).collect();
    head.to_ascii_lowercase().contains("<svg")
}

/// A text with percent-escapes (a `file://` address) as it reads.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'%'));
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The path a `file://` address names (what follows the two slashes).
fn uri_path(rest: &str) -> PathBuf {
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let p = percent_decode(rest);
    // «/C:/Users/…» on Windows.
    let b = p.as_bytes();
    if b.len() > 2 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        return PathBuf::from(&p[1..]);
    }
    PathBuf::from(p)
}

/// Whether a file is one this paste can place: a picture, SVG, PDF, a drawing of another program
/// or a word processor's text.
pub fn placeable(p: &Path) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ext == "svg" || ext == "pdf" || ext == "ai" || ext == "emz" || ext == "wmz" || crate::imgformats::READ_EXTS.contains(&ext.as_str()) || crate::vectorimport::formats().iter().any(|(e, _)| *e == ext) || crate::textimport::is_text_file(p)
}

/// The files a text names, one on each line (`file://` addresses or paths of files that exist and
/// can be placed); empty when any line is something else.
pub fn files_in_text(t: &str) -> Vec<PathBuf> {
    let lines: Vec<&str> = t.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() || lines.len() > 50 {
        return vec![];
    }
    let mut out = vec![];
    for l in lines {
        let p = match l.strip_prefix("file://") {
            Some(rest) => uri_path(rest),
            None => {
                let q = PathBuf::from(l.trim_matches('"'));
                if !q.is_absolute() {
                    return vec![];
                }
                q
            }
        };
        if !p.is_file() || !placeable(&p) {
            return vec![];
        }
        out.push(p);
    }
    out
}

/// Data of a kind other programs put on the clipboard that the common clipboard libraries don't
/// give: drawings as SVG or PDF.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn vector_data() -> Option<Foreign> {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSPasteboard;
        use objc2_foundation::NSString;
        return std::panic::catch_unwind(|| {
            let pb = NSPasteboard::generalPasteboard();
            let get = |uti: &str| -> Option<Vec<u8>> {
                let ty = NSString::from_str(uti);
                let data = pb.dataForType(&ty)?;
                let v = data.to_vec();
                (!v.is_empty()).then_some(v)
            };
            if let Some(b) = get("public.svg-image") {
                return Some(Foreign::Svg(b));
            }
            get("com.adobe.pdf").or_else(|| get("Apple PDF pasteboard type")).map(Foreign::Pdf)
        })
        .ok()
        .flatten();
    }
    #[cfg(windows)]
    {
        if let Some(b) = windows_format(&["image/svg+xml", "image/x-inkscape-svg"]) {
            return Some(Foreign::Svg(b));
        }
        return windows_format(&["application/pdf", "Portable Document Format"]).map(Foreign::Pdf);
    }
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    {
        let types = linux_targets()?;
        for (mime, svg) in [("image/svg+xml", true), ("image/x-inkscape-svg", true), ("application/pdf", false)] {
            if types.iter().any(|t| t == mime) {
                if let Some(b) = linux_get(mime) {
                    return Some(if svg { Foreign::Svg(b) } else { Foreign::Pdf(b) });
                }
            }
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

/// The bytes of the first of these clipboard formats that is there (Windows).
#[cfg(windows)]
fn windows_format(names: &[&str]) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    // SAFETY: the clipboard is opened and closed here, and the memory the system hands out is
    // locked only while it is copied.
    unsafe {
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !opened {
            return None;
        }
        let mut out = None;
        for n in names {
            let wide: Vec<u16> = n.encode_utf16().chain(std::iter::once(0)).collect();
            let f = RegisterClipboardFormatW(wide.as_ptr());
            if f == 0 || IsClipboardFormatAvailable(f) == 0 {
                continue;
            }
            let h = GetClipboardData(f);
            if h.is_null() {
                continue;
            }
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                continue;
            }
            let mut bytes = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
            GlobalUnlock(h);
            while bytes.last() == Some(&0) {
                bytes.pop();
            }
            if !bytes.is_empty() {
                out = Some(bytes);
                break;
            }
        }
        CloseClipboard();
        out
    }
}

/// The kinds of data the clipboard offers (Linux and the BSDs), by the system's own tools:
/// `wl-paste` in a Wayland session, `xclip` otherwise. None when neither is there.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
fn linux_targets() -> Option<Vec<String>> {
    let out = if std::env::var_os("WAYLAND_DISPLAY").is_some() { tool_output("wl-paste", &["--list-types"]) } else { None };
    let out = out.or_else(|| tool_output("xclip", &["-selection", "clipboard", "-t", "TARGETS", "-o"]))?;
    Some(String::from_utf8_lossy(&out).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}

/// The clipboard's data of kind `mime` (Linux and the BSDs).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
fn linux_get(mime: &str) -> Option<Vec<u8>> {
    let out = if std::env::var_os("WAYLAND_DISPLAY").is_some() { tool_output("wl-paste", &["--no-newline", "--type", mime]) } else { None };
    out.or_else(|| tool_output("xclip", &["-selection", "clipboard", "-t", mime, "-o"]))
}

/// What a program writes to its output, if it ends well (within two seconds: a clipboard whose owner
/// doesn't answer never holds the window).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
fn tool_output(program: &str, args: &[&str]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut child = std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut v = vec![];
        let _ = stdout.read_to_end(&mut v);
        v
    });
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let v = reader.join().ok()?;
                return (status.success() && !v.is_empty()).then_some(v);
            }
            Ok(None) if started.elapsed() > std::time::Duration::from_secs(2) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
}

/// A picture the clipboard offers in a format of its own (JPEG, WebP, TIFF, GIF…), which the clipboard
/// libraries don't turn into pixels: read by the picture decoders (Windows and Linux; macOS gives
/// every picture as pixels).
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn encoded_image() -> Option<tiny_skia::Pixmap> {
    #[cfg(windows)]
    let bytes = windows_format(&["PNG", "JFIF", "GIF", "image/png", "image/jpeg"]);
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    let bytes = {
        let types = linux_targets()?;
        ["image/png", "image/jpeg", "image/webp", "image/tiff", "image/bmp", "image/gif"].into_iter().find(|m| types.iter().any(|t| t == m)).and_then(linux_get)
    };
    #[cfg(target_os = "macos")]
    let bytes: Option<Vec<u8>> = None;
    let img = image::load_from_memory(&bytes?).ok()?.to_rgba8();
    crate::fileio::pixmap_from_rgba(img.width(), img.height(), img.as_raw())
}

/// What the clipboard holds that this paste can bring in, richest first; None when there is
/// nothing (or it can't be read).
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn read_foreign() -> Option<Foreign> {
    let mut cb = arboard::Clipboard::new().ok();
    // Files copied in a file manager.
    if let Some(c) = cb.as_mut() {
        if let Ok(files) = c.get().file_list() {
            let files: Vec<PathBuf> = files.into_iter().filter(|p| p.exists()).collect();
            if !files.is_empty() {
                return Some(Foreign::Files(files));
            }
        }
    }
    // Drawings (SVG, PDF).
    if let Some(v) = vector_data() {
        return Some(v);
    }
    let text = cb.as_mut().and_then(|c| c.get_text().ok()).filter(|t| !t.trim().is_empty());
    // A picture, unless the text comes with a table (cells copied from a spreadsheet carry a picture
    // of themselves too: their text is what is wanted).
    let table = cb.as_mut().and_then(|c| c.get().html().ok()).is_some_and(|h| h.to_ascii_lowercase().contains("<table"));
    if !(table && text.is_some()) {
        if let Some(c) = cb.as_mut() {
            if let Ok(img) = c.get_image() {
                if let Some(pm) = crate::fileio::pixmap_from_rgba(img.width as u32, img.height as u32, &img.bytes) {
                    return Some(Foreign::Image(pm));
                }
            }
        }
        if let Some(pm) = encoded_image() {
            return Some(Foreign::Image(pm));
        }
    }
    if let Some(t) = &text {
        if looks_like_svg(t) {
            return Some(Foreign::Svg(t.clone().into_bytes()));
        }
        let files = files_in_text(t);
        if !files.is_empty() {
            return Some(Foreign::Files(files));
        }
    }
    // Rich text keeps its fonts; plain text comes as it is.
    if let Some(runs) = crate::richtext::read_clipboard() {
        return Some(Foreign::Text(runs));
    }
    text.map(|t| Foreign::Text(vec![RichRun { text: t.replace("\r\n", "\n"), ..Default::default() }]))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn read_foreign() -> Option<Foreign> {
    None
}

// ---------------------------------------------------------------------------------------------
// Putting it on the Lienzo

/// The Lienzo in front and the point of it that pasted elements are centred on: the middle of the
/// view, kept on the Lienzo (or the Lienzo's middle for «Pegar en el mismo lugar», or when no view
/// is shown).
pub fn paste_target(tab: &DocTab, in_place: bool) -> (usize, Point) {
    let page = tab.page.min(tab.pages().len().saturating_sub(1));
    let Some(pg) = tab.pages().get(page) else { return (page, Point::ZERO) };
    let middle = Point::new(pg.w / 2.0, pg.h / 2.0);
    if in_place || !tab.view_rect.is_positive() {
        return (page, middle);
    }
    let b = crate::canvas::screen_to_board(tab, tab.view_rect, tab.view_rect.center());
    let o = tab.origins().get(page).copied().unwrap_or(Point::ZERO);
    (page, Point::new((b.x - o.x).clamp(0.0, pg.w), (b.y - o.y).clamp(0.0, pg.h)))
}

/// Pastes what another program copied. False when the clipboard is the copy made here, or holds
/// nothing this can bring in (the older ways of Paste go on).
pub fn paste_outside(app: &mut App, in_place: bool, now: f64) -> bool {
    if !app.clipboard.is_empty() && own_copy_is_current() {
        return false;
    }
    let Some(tab) = app.tab() else { return false };
    let (page, at) = paste_target(tab, in_place);
    let writing = tab.text.is_some();
    let Some(content) = read_foreign() else { return false };
    // Text being written takes the text (a menu's Paste while typing, as a key does).
    if let (true, Foreign::Text(runs)) = (writing, &content) {
        app.pending_events.push(eframe::egui::Event::Paste(crate::richtext::plain(runs)));
        return true;
    }
    place(app, content, page, at, now)
}

/// Puts `content` on `page`, centred on `at`. True when something went on.
pub fn place(app: &mut App, content: Foreign, page: usize, at: Point, now: f64) -> bool {
    // Pasting elements ends the text being written.
    if let Some(t) = app.tab_mut() {
        t.text = None;
    }
    match content {
        Foreign::Files(files) => {
            let mut any = false;
            for (i, f) in files.iter().enumerate().take(24) {
                let d = 16.0 * i as f64;
                any |= place_file(app, f, page, Point::new(at.x + d, at.y + d), now);
            }
            any
        }
        Foreign::Svg(bytes) => place_svg(app, &bytes, "SVG pegado", page, at, now),
        Foreign::Pdf(bytes) => place_pdf(app, &bytes, "PDF pegado", page, at, now),
        Foreign::Image(pm) => app.tab_mut().is_some_and(|t| picture_in(t, pm, "Imagen pegada", page, at)),
        Foreign::Text(runs) => place_text(app, &runs, page, at),
    }
}

fn place_svg(app: &mut App, data: &[u8], name: &str, page: usize, at: Point, now: f64) -> bool {
    let active = app.active;
    let fonts = &app.fonts;
    let Some(tab) = app.docs.get_mut(active) else { return false };
    match svg_in(tab, fonts, data, name, page, at) {
        Ok(()) => true,
        Err(e) => {
            app.notify(format!("No se pudo pegar el dibujo: {e}"), now);
            false
        }
    }
}

fn place_pdf(app: &mut App, data: &[u8], name: &str, page: usize, at: Point, now: f64) -> bool {
    let Some(tab) = app.tab_mut() else { return false };
    match pdf_in(tab, data, name, page, at) {
        Ok(()) => true,
        Err(e) => {
            app.notify(format!("No se pudo pegar el dibujo: {e}"), now);
            false
        }
    }
}

fn place_file(app: &mut App, p: &Path, page: usize, at: Point, now: f64) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Archivo".into());
    let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let bytes = match std::fs::read(p) {
        Ok(b) => b,
        Err(e) => {
            app.notify(format!("No se pudo pegar {name}: {e}"), now);
            return false;
        }
    };
    match ext.as_str() {
        "svg" => place_svg(app, &bytes, &stem, page, at, now),
        // YA! Design's own documents (its PDFs: the document they carry, not their drawing), and
        // other programs' drawings, as «Colocar» brings them (2026-12-28).
        "pdf" | "ai" if crate::fileio::pdf_document_bytes(&bytes).is_some() => app.place_document(p, page, Some(at), now),
        "presscraft" | "vectorcraft" | "tdraw" | "cdr" | "cdt" | "cmx" => app.place_document(p, page, Some(at), now),
        "pdf" | "ai" => bytes.windows(5).take(1024).any(|w| w == b"%PDF-") && place_pdf(app, &bytes, &stem, page, at, now),
        e if crate::vectorimport::formats().iter().any(|(x, _)| *x == e) || matches!(e, "emz" | "wmz") => match crate::vectorimport::to_svg(&bytes, e) {
            Ok(svg) => place_svg(app, svg.as_bytes(), &stem, page, at, now),
            Err(m) => {
                app.notify(format!("No se pudo pegar {name}: {m}"), now);
                false
            }
        },
        // A word processor's text: its own window asks how it comes in.
        _ if crate::textimport::is_text_file(p) => {
            app.place_path(p, page, now);
            true
        }
        _ => match crate::fileio::load_image(p) {
            Ok(pm) => app.tab_mut().is_some_and(|t| picture_in(t, pm, &name, page, at)),
            Err(e) => {
                app.notify(format!("No se pudo pegar {name}: {e}"), now);
                false
            }
        },
    }
}

/// A picture as a new object (a layer of the opened picture in Pixel), at the document's
/// resolution and kept whole on the Lienzo, centred on `at`. One undo step.
pub fn picture_in(tab: &mut DocTab, pm: tiny_skia::Pixmap, name: &str, page: usize, at: Point) -> bool {
    let Some(pg) = tab.pages().get(page).cloned() else { return false };
    let dpi = tab.doc.dpi.max(1.0);
    let (w, h) = (pm.width() as f64, pm.height() as f64);
    let mut s = 72.0 / dpi;
    let fit = ((pg.w * 0.9) / (w * s)).min((pg.h * 0.9) / (h * s));
    if fit < 1.0 {
        s *= fit;
    }
    let xf = Affine::translate((at.x - w * s / 2.0, at.y - h * s / 2.0)) * Affine::scale(s);
    tab.snapshot("Pegar");
    let id = tab.doc.new_id();
    tab.insert(page, Node::new(id, name, Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(xf), source: None })));
    tab.touch();
    true
}

/// An SVG drawing as one group (its texts editable), centred on `at`. One undo step.
pub fn svg_in(tab: &mut DocTab, fonts: &crate::text::FontDb, data: &[u8], name: &str, page: usize, at: Point) -> Result<(), String> {
    let mut s = crate::fileio::read_svg_data(data)?;
    if tab.pages().get(page).is_none() {
        return Err("no hay Lienzo".into());
    }
    crate::svgtext::resolve(&mut s.texts, fonts);
    tab.snapshot("Pegar");
    let id = tab.doc.new_id();
    let mut g = Node::new(id, name, Kind::Group);
    let texts: Vec<Node> = s.texts.iter().map(|x| crate::svgtext::text_node(&mut tab.doc, x)).collect();
    let mut next = tab.doc.next_id + 1;
    for mut n in s.nodes {
        n.reassign_ids(&mut next);
        g.children.push(n);
    }
    g.children.extend(texts);
    tab.doc.next_id = next;
    // Its drawing, not its page, is centred.
    let b = g.box_page_bounds().unwrap_or(Rect::new(0.0, 0.0, s.w, s.h));
    g.transform_by(Affine::translate(at - b.center()));
    tab.insert(page, g);
    tab.touch();
    Ok(())
}

/// The first page of a PDF as one group of objects, centred on `at`. One undo step.
pub fn pdf_in(tab: &mut DocTab, bytes: &[u8], name: &str, page: usize, at: Point) -> Result<(), String> {
    let doc = crate::foreign::import_pdf(bytes, name)?;
    let first = doc.pages.first().ok_or("el PDF no tiene Lienzos")?;
    let mut nodes: Vec<Node> = vec![];
    for l in first.layers.iter().filter(|l| l.visible) {
        if l.is_group() {
            nodes.extend(l.children.iter().cloned());
        } else {
            nodes.push(l.clone());
        }
    }
    if nodes.is_empty() {
        return Err("el PDF no tiene nada que pegar".into());
    }
    nodes_in(tab, page, nodes, &doc.stories, at, Some(name));
    Ok(())
}

/// Objects from another document on `page`: new ids, their texts' stories copied, centred on
/// `at`, as one group named `group` or each by itself (all chosen). One undo step.
pub fn nodes_in(tab: &mut DocTab, page: usize, nodes: Vec<Node>, stories: &[Story], at: Point, group: Option<&str>) {
    nodes_in_as(tab, page, nodes, stories, at, group, "Pegar");
}

/// The same, its undo step named `label` («Colocar»).
pub fn nodes_in_as(tab: &mut DocTab, page: usize, nodes: Vec<Node>, stories: &[Story], at: Point, group: Option<&str>, label: &str) {
    if tab.pages().get(page).is_none() {
        return;
    }
    tab.snapshot(label);
    nodes_in_quiet(tab, page, nodes, stories, at, group);
}

/// The same within an undo step already taken (several pages placed at once).
pub fn nodes_in_quiet(tab: &mut DocTab, page: usize, mut nodes: Vec<Node>, stories: &[Story], at: Point, group: Option<&str>) {
    if tab.pages().get(page).is_none() {
        return;
    }
    let mut next = tab.doc.next_id + 1;
    for n in &mut nodes {
        n.reassign_ids(&mut next);
    }
    tab.doc.next_id = next;
    for n in &mut nodes {
        let mut frames = vec![];
        n.walk(&mut |x| {
            if let Kind::Text(td) = &x.kind {
                frames.push((x.id, td.story));
            }
        });
        let mut remap = vec![];
        for (fid, sid) in frames {
            if let Some(s) = stories.iter().find(|s| s.id == sid) {
                let nsid = tab.doc.new_id();
                tab.doc.stories.push(Story { id: nsid, paras: s.paras.clone(), frames: vec![fid], notes: s.notes.clone() });
                remap.push((fid, nsid));
            }
        }
        n.walk_mut(&mut |x| {
            if let Kind::Text(td) = &mut x.kind {
                if let Some((_, nsid)) = remap.iter().find(|(f, _)| *f == x.id) {
                    td.story = *nsid;
                }
            }
        });
    }
    let bounds = nodes.iter().filter_map(|n| n.box_page_bounds()).reduce(|a, b| a.union(b));
    let d = bounds.map(|b| at - b.center()).unwrap_or_default();
    for n in &mut nodes {
        n.transform_by(Affine::translate(d));
    }
    match group {
        Some(name) => {
            let id = tab.doc.new_id();
            let mut g = Node::new(id, name, Kind::Group);
            g.children = nodes;
            tab.insert(page, g);
        }
        None => {
            let mut ids = vec![];
            for n in nodes {
                ids.push(n.id);
                tab.insert(page, n);
            }
            tab.sel = ids;
        }
    }
    tab.touch();
}

/// Text as a new text object: one line as artistic text, paragraphs in a frame that grows with
/// its text; rich text keeps its fonts. It stays chosen.
pub fn place_text(app: &mut App, runs: &[RichRun], page: usize, at: Point) -> bool {
    let plain = crate::richtext::plain(runs);
    if plain.trim().is_empty() || app.tab().is_none() {
        return false;
    }
    let long = plain.trim().contains('\n') || plain.trim().chars().count() > 60;
    let fmt = CharFmt { color: app.fill.main_color().unwrap_or(Rgba::BLACK), ..app.text_fmt.clone() };
    if long {
        let Some(pg) = app.tab().and_then(|t| t.pages().get(page).cloned()) else { return false };
        let w = (pg.w * 0.7).clamp(80.0, 420.0);
        let tab = &mut app.docs[app.active];
        tab.snapshot("Pegar");
        let sid = tab.doc.new_id();
        let id = tab.doc.new_id();
        tab.doc.stories.push(Story::new(sid, vec![Para::new("", "[Párrafo básico]", fmt.clone(), ParaFmt::default())], vec![id]));
        let td = TextData { kind: TextKind::Frame, w, h: fmt.size * 1.2, xf: Xf::translate(at.x - w / 2.0, at.y), story: sid, columns: 1, gutter: 12.0, inset: 0.0, valign: VAlign::Top, fill: Paint::None, stroke: StrokeStyle::default(), opts: FrameOpts { autosize: true, ..Default::default() } };
        tab.insert(page, Node::new(id, "Texto pegado", Kind::Text(td)));
        tab.text = Some(crate::app::TextEdit { node: id, story: sid, caret: (0, 0), anchor: (0, 0) });
        tab.typing_snap = true;
    } else {
        app.create_art_text(page, at);
    }
    app.paste_rich(runs);
    let fonts = &app.fonts;
    let tab = &mut app.docs[app.active];
    let Some(te) = tab.text.take() else { return false };
    tab.touch();
    tab.relayout(fonts);
    // Centred on `at` once its size is known.
    if let Some(b) = tab.doc.get(te.node).and_then(|n| n.box_page_bounds()) {
        let d = at - b.center();
        if let Some(n) = tab.doc.get_mut(te.node) {
            n.transform_by(Affine::translate(d));
        }
    }
    tab.sel = vec![te.node];
    tab.typing_snap = false;
    tab.touch();
    true
}
