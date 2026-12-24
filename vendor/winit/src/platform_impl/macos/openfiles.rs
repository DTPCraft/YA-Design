//! YA! Design: the documents the system asks the app to open — double-clicked in the Finder,
//! dropped on the Dock icon, or sent by `open -a` — reach the application delegate as
//! `application:openURLs:` (or `application:openFiles:`), also at launch, before the window
//! exists. winit has no event for them, so their paths are kept here, in order, for the app to
//! read once a frame ([`crate::platform::macos::take_opened_files`]); the app can also ask to be
//! woken when some arrive while it is idle ([`crate::platform::macos::set_opened_files_waker`]).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use objc2::msg_send_id;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSString};

/// The paths not read yet, oldest first.
static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// What the app asked to be run whenever paths arrive (it wakes the idle window).
static WAKER: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

/// Keeps `paths` for the app, each once (the same file twice before a read is one request), and
/// wakes it. `via` is the delegate method the system asked through.
pub(crate) fn push(via: &str, paths: Vec<PathBuf>) {
    // YADESIGN_LOG_OPEN=<file>: a line for each request, as the system delivered it (the app adds
    // its own for what it opened); for checking how files reach the app.
    if let Some(log) = std::env::var_os("YADESIGN_LOG_OPEN") {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            for p in &paths {
                let _ = writeln!(f, "recibido\tpid={}\tvia={via}\t{}", std::process::id(), p.display());
            }
        }
    }
    if paths.is_empty() {
        return;
    }
    if let Ok(mut kept) = OPENED.lock() {
        for p in paths {
            if !kept.contains(&p) {
                kept.push(p);
            }
        }
    }
    // Outside the lock: the app's function may read the paths at once.
    let waker = WAKER.lock().ok().and_then(|w| w.clone());
    if let Some(wake) = waker {
        wake();
    }
}

/// The file paths among `urls` (the delegate's `application:openURLs:`; other kinds of address,
/// such as a web page, give none).
pub(crate) fn paths_from_urls(urls: &NSArray<AnyObject>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for url in urls.iter() {
        // `filePathURL` is nil for anything but a file and turns a file reference URL
        // (`/.file/id=…`) into the path-based one that `path` can answer for.
        let path_url: Option<Retained<AnyObject>> = unsafe { msg_send_id![url, filePathURL] };
        let path: Option<Retained<NSString>> = path_url.and_then(|u| unsafe { msg_send_id![&*u, path] });
        if let Some(path) = path {
            out.push(PathBuf::from(path.to_string()));
        }
    }
    out
}

/// The paths in `names` (the delegate's `application:openFiles:`).
pub(crate) fn paths_from_names(names: &NSArray<NSString>) -> Vec<PathBuf> {
    names.iter().map(|n| PathBuf::from(n.to_string())).collect()
}

/// The paths the system asked the app to open since the last call, oldest first.
pub fn take_opened_files() -> Vec<PathBuf> {
    OPENED.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

/// Runs `wake` (from the main thread, right after the paths are kept) whenever the system asks
/// the app to open files: the app uses it to draw a frame, which is where it reads them.
pub fn set_opened_files_waker(wake: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut w) = WAKER.lock() {
        *w = Some(Arc::new(wake));
    }
}
