//! What this round's additions to the secondary modes (Graph, Board, Code, Math and Trace) share:
//! files asked for in a window that leaves the app running (on macOS a sheet, as «Abrir» is),
//! and the once-a-frame step that takes the answers.

use crate::app::App;
use eframe::egui;
use std::cell::RefCell;
use std::path::PathBuf;

/// What a file window was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A CSV for a new table (Board).
    TableCsvIn,
    /// Where to write a table's CSV (the table's id).
    TableCsvOut(u64),
    /// A list for a series of codes (Code).
    CodeList,
    /// A logo for a QR's clear area (the code's id).
    CodeLogo(u64),
}

thread_local! {
    /// A list of codes' data read from a file, until the series' card takes it.
    static CODE_LIST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The list the person loaded for a series of codes, once.
pub fn take_code_list() -> Option<String> {
    CODE_LIST.with(|c| c.borrow_mut().take())
}

type Answer = std::pin::Pin<Box<dyn std::future::Future<Output = Option<PathBuf>>>>;

thread_local! {
    static PENDING: RefCell<Option<(Answer, Ask)>> = const { RefCell::new(None) };
}

/// A file to open (one at a time: asking again while one is open does nothing).
pub fn ask_open(what: Ask, title: &str, filter: &str, exts: &[&str]) {
    if PENDING.with(|p| p.borrow().is_some()) {
        return;
    }
    #[cfg(target_os = "macos")]
    let fut: Answer = {
        let d = rfd::AsyncFileDialog::new().set_title(title).add_filter(filter, exts);
        Box::pin(async move { d.pick_file().await.map(|h| h.path().to_path_buf()) })
    };
    #[cfg(all(not(target_os = "macos"), not(any(target_os = "android", target_os = "ios"))))]
    let fut: Answer = Box::pin(std::future::ready(rfd::FileDialog::new().set_title(title).add_filter(filter, exts).pick_file()));
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let fut: Answer = {
        let _ = (title, filter, exts);
        Box::pin(std::future::ready(None))
    };
    PENDING.with(|p| *p.borrow_mut() = Some((fut, what)));
}

/// Where to save a file.
pub fn ask_save(what: Ask, title: &str, name: &str, filter: &str, exts: &[&str]) {
    if PENDING.with(|p| p.borrow().is_some()) {
        return;
    }
    #[cfg(target_os = "macos")]
    let fut: Answer = {
        let d = rfd::AsyncFileDialog::new().set_title(title).set_file_name(name).add_filter(filter, exts);
        Box::pin(async move { d.save_file().await.map(|h| h.path().to_path_buf()) })
    };
    #[cfg(all(not(target_os = "macos"), not(any(target_os = "android", target_os = "ios"))))]
    let fut: Answer = Box::pin(std::future::ready(rfd::FileDialog::new().set_title(title).set_file_name(name).add_filter(filter, exts).save_file()));
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let fut: Answer = {
        let _ = (title, name, filter, exts);
        Box::pin(std::future::ready(None))
    };
    PENDING.with(|p| *p.borrow_mut() = Some((fut, what)));
}

/// The answer of the file window, once it closes (None while it is open or cancelled).
fn poll(ctx: &egui::Context) -> Option<(Ask, PathBuf)> {
    PENDING.with(|p| {
        let mut slot = p.borrow_mut();
        let (fut, what) = slot.as_mut()?;
        let what = *what;
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(answer) => {
                *slot = None;
                answer.map(|path| (what, path))
            }
            std::task::Poll::Pending => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                None
            }
        }
    })
}

/// A text file as text: UTF-8, or Latin-1 when it isn't (older spreadsheets' CSV).
pub fn read_text(path: &std::path::Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => e.into_bytes().iter().map(|b| *b as char).collect(),
    })
}

/// Text on the system clipboard.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn clipboard_text() -> Option<String> {
    None
}

impl App {
    /// Once a frame: takes the answers of the file windows the secondary modes asked for.
    pub(crate) fn modulos1_step(&mut self, ctx: &egui::Context) {
        let Some((what, path)) = poll(ctx) else { return };
        let now = self.graph.now;
        match what {
            Ask::TableCsvIn => match read_text(&path) {
                Ok(text) => self.board_table_from_text(&text, &path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()),
                Err(e) => self.notify(format!("No se pudo leer el archivo: {e}"), now),
            },
            Ask::TableCsvOut(id) => {
                let Some(t) = self.table_of(id).map(|x| x.0.clone()) else { return };
                let csv = format!("\u{feff}{}", crate::boardfmt::to_csv(&t, self.board_csv_sep()));
                match std::fs::write(&path, csv) {
                    Ok(()) => self.notify(format!("Guardado: {}", path.display()), now),
                    Err(e) => self.notify(format!("No se pudo guardar: {e}"), now),
                }
            }
            Ask::CodeList => match read_text(&path) {
                Ok(text) => CODE_LIST.with(|c| *c.borrow_mut() = Some(text)),
                Err(e) => self.notify(format!("No se pudo leer el archivo: {e}"), now),
            },
            Ask::CodeLogo(id) => self.code_logo_loaded(id, &path),
        }
    }
}
