//! macOS: YA! Design started from its bare program file (as Craft Anything and `cargo run` start
//! it) runs again from an app bundle beside that file, so the system knows it as YA! Design (bundle
//! id `app.yadesign`). YA! Font finds the running YA! Design by that id (and by the one it had as
//! PressCraft); a bare program has none, and YA! Font never found it. The first process waits for
//! the bundled one and ends with it; the bundled one ends if the first is stopped. The bundle's
//! Info.plist also declares the documents the app owns and opens (src/macopen.rs), which the system
//! learns once the bundle is registered with Launch Services (`lsregister -f`, or the Finder).

use std::path::Path;

/// The bundle's Info.plist: the installed app's, the same text (assets/macos-Info.plist, with the
/// document types YA! Design owns and opens: src/macopen.rs).
pub(crate) fn info_plist() -> String {
    crate::macopen::info_plist(env!("CARGO_PKG_VERSION"))
}

/// Whether two paths are the same file (a hard link of it).
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// Runs YA! Design again from `YA! Design.app` beside its program file when it was started from the
/// bare file for the person to use (with its arguments: the documents named on the command line
/// open in the bundled run); returns the bundled run's exit code (None: carry on here — already in
/// a bundle, a check or a command-line use, or the bundle couldn't be made).
pub fn relaunch_in_bundle(args: &[String]) -> Option<i32> {
    for var in ["YADESIGN_BUNDLED", "YADESIGN_TEST", "YADESIGN_NO_BUNDLE"] {
        if std::env::var_os(var).is_some() {
            return None;
        }
    }
    // Checks and command-line uses (pictures, self-tests, versions, icons) run as they are.
    if args.iter().skip(1).any(|a| matches!(a.as_str(), "--screenshot" | "--selftest" | "--fonttest" | "--version" | "--write-icons") || a.starts_with("--test")) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    if exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return None;
    }
    let bundle = exe.parent()?.join("YA! Design.app");
    let contents = bundle.join("Contents");
    let inner = contents.join("MacOS/YADesign");
    std::fs::create_dir_all(contents.join("MacOS")).ok()?;
    std::fs::create_dir_all(contents.join("Resources")).ok()?;
    let plist = info_plist();
    let plist_path = contents.join("Info.plist");
    if std::fs::read_to_string(&plist_path).ok().as_deref() != Some(plist.as_str()) {
        std::fs::write(&plist_path, &plist).ok()?;
    }
    // The program inside it: this very file (a hard link), else a copy of it.
    if !same_file(&exe, &inner) {
        let _ = std::fs::remove_file(&inner);
        if std::fs::hard_link(&exe, &inner).is_err() {
            std::fs::copy(&exe, &inner).ok()?;
        }
    }
    // Its icon in the Dock and the Finder, and the one the Finder shows for its documents.
    let icns = contents.join("Resources/YADesign.icns");
    let document_icns = contents.join("Resources/YADesignDocument.icns");
    if !icns.is_file() || !document_icns.is_file() {
        let tmp = std::env::temp_dir().join(format!("yadesign-icons-{}", std::process::id()));
        if crate::icons::write_app_icons(&tmp).is_ok() {
            let _ = std::fs::copy(tmp.join("yadesign.icns"), &icns);
            let _ = std::fs::copy(tmp.join("yadesign-document.icns"), &document_icns);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
    let mut child = std::process::Command::new(&inner).args(&args[1..]).env("YADESIGN_BUNDLED", "1").env("YADESIGN_PARENT", std::process::id().to_string()).spawn().ok()?;
    let status = child.wait().ok()?;
    Some(status.code().unwrap_or(0))
}

/// In the bundled run: when the first process is stopped (Craft Anything closes what it started),
/// this one ends too.
pub fn follow_parent() {
    let Some(parent) = std::env::var("YADESIGN_PARENT").ok().and_then(|p| p.parse::<u32>().ok()) else { return };
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(800));
        if std::os::unix::process::parent_id() != parent {
            std::process::exit(0);
        }
    });
}
