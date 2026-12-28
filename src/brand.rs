//! The app's name: what people see, and what its program, ids and folders are called.
//!
//! The app was called PressCraft before. Folders it made under that name are used where only they
//! exist (`folder_in`), so a person's settings, recent files, dictionaries and keys stay where they
//! are; new installs use the new name. Its documents keep their data marks (the PDF key and the
//! zip's mimetype, export.rs and fileio.rs), which YA! Font also reads.

use std::path::{Path, PathBuf};

/// The name people see (windows, menus, notices, installers).
pub const NAME: &str = "YA! Design";

/// The stage of this version (asked for on 2026-12-27: the versions are counted from Alfa 1.0.0,
/// then Beta, Release Candidate and the release; the number itself is the package's).
pub const STAGE: &str = "Alfa";
/// This version's build, counted from 1.
pub const BUILD: u32 = 1;

/// The version as the person reads it: «Alfa 1.0.0 · compilación 1».
pub fn version_label() -> String {
    format!("{STAGE} {} · compilación {BUILD}", env!("CARGO_PKG_VERSION"))
}
// The id systems know it by, `app.yadesign`, is written where each system reads it: macbundle.rs,
// the Info.plist files in packaging/ and mobile/Cargo.toml (Android).
/// Its folders' name (settings, dictionaries).
pub const FOLDER: &str = "YA! Design";
/// The folders' name before the app was renamed.
pub const OLD_FOLDER: &str = "PressCraft";
/// The settings folder's name on Linux and other systems (`~/.config/…`), now and before.
pub const CONFIG_FOLDER: &str = "yadesign";
pub const OLD_CONFIG_FOLDER: &str = "presscraft";

/// `new` inside `parent`, or `old` when only that one exists there (nothing is moved).
pub fn pick_folder(parent: &Path, new: &str, old: &str) -> PathBuf {
    let (n, o) = (parent.join(new), parent.join(old));
    if !n.exists() && o.exists() {
        o
    } else {
        n
    }
}

/// The app's folder inside `parent`: the one under the earlier name when only that one exists,
/// else the one under the current name.
pub fn folder_in(parent: &Path) -> PathBuf {
    pick_folder(parent, FOLDER, OLD_FOLDER)
}

/// Where the settings (settings.json, ai.json and, outside macOS, the AI keys) are kept:
/// Application Support on macOS, %APPDATA% on Windows, ~/.config elsewhere.
pub fn settings_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| folder_in(&PathBuf::from(h).join("Library/Application Support")))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|h| folder_in(&PathBuf::from(h)))
    } else {
        std::env::var_os("HOME").map(|h| pick_folder(&PathBuf::from(h).join(".config"), CONFIG_FOLDER, OLD_CONFIG_FOLDER))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_an_existing_folder_under_the_earlier_name() {
        let base = std::env::temp_dir().join(format!("yadesign-brand-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&base);
        assert_eq!(super::folder_in(&base), base.join(super::FOLDER));
        let _ = std::fs::create_dir_all(base.join(super::OLD_FOLDER));
        assert_eq!(super::folder_in(&base), base.join(super::OLD_FOLDER));
        let _ = std::fs::create_dir_all(base.join(super::FOLDER));
        assert_eq!(super::folder_in(&base), base.join(super::FOLDER));
        let _ = std::fs::remove_dir_all(&base);
    }
}
