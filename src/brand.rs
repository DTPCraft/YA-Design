//! The app's name: what people see, and what its program, ids and folders are called.
//!
//! The app was called PressCraft before. Folders it made under that name are used where only they
//! exist (`folder_in`), so a person's settings, recent files, dictionaries and keys stay where they
//! are; new installs use the new name. Its documents keep their data marks (the PDF key and the
//! zip's mimetype, export.rs and fileio.rs), which YA! Font also reads.

use std::path::{Path, PathBuf};

/// The name people see (windows, menus, notices, installers).
pub const NAME: &str = "YA! Design";

/// This build (asked for on 2026-12-29, as YA! Font's and YA! Box's): the stage (A Alfa, B Beta,
/// R release candidate, F the final version), the day it was made (year, month, day) and, after the
/// dash, which build of that day it is: `A20261229-1`. It is kept in BUILD.txt, which every build
/// reads (this program, the installers' scripts through packaging/version.sh, GitHub's builds), so
/// a version shows the same everywhere; packaging/next-build.sh moves it on for each new build.
pub const BUILD: &str = include_str!("../BUILD.txt");

/// The build without the line's end.
pub fn build() -> &'static str {
    BUILD.trim()
}

/// The version as people read it: the package's without a last `.0` ("1.0" for 1.0.0).
pub fn version() -> &'static str {
    let v = env!("CARGO_PKG_VERSION");
    v.strip_suffix(".0").filter(|s| s.contains('.')).unwrap_or(v)
}

/// The build as the number macOS and iPadOS compare ("20261229.1" for A20261229-1).
pub fn build_number() -> String {
    build().get(1..).unwrap_or("").replace('-', ".")
}

/// The version with its build, as the About window and `--version` show it: "1.0 (Build
/// A20261229-1)".
pub fn version_label() -> String {
    format!("{} (Build {})", version(), build())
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
    /// The build is a stage letter, the day and the day's count: A20261229-1.
    #[test]
    fn the_build_reads_as_asked() {
        let b = super::build();
        let (day, count) = b[1..].split_once('-').expect("A<día>-<n>");
        assert!(matches!(&b[..1], "A" | "B" | "R" | "F"), "{b}");
        assert!(day.len() == 8 && day.chars().all(|c| c.is_ascii_digit()), "{b}");
        assert!(count.parse::<u32>().is_ok_and(|n| n >= 1), "{b}");
        assert_eq!(super::version(), "1.0");
        assert!(super::version_label().starts_with("1.0 (Build ") && super::version_label().ends_with(')'));
    }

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
