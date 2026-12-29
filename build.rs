// Builds the table of interface icons (assets/icons/*.svg) that src/icons.rs embeds, and, for
// Windows, YADesign.exe's own icon (what Explorer shows for the program).
use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension().and_then(|x| x.to_str()) == Some("svg")).then(|| p.file_stem().unwrap().to_string_lossy().to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut out = String::from("pub static ICONS: &[(&str, &str)] = &[\n");
    for n in &names {
        let path = dir.join(format!("{n}.svg"));
        let _ = writeln!(out, "    ({n:?}, include_str!({:?})),", path.display().to_string());
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("icons_table.rs");
    std::fs::write(dest, out).unwrap();
    windows_icon();
}

/// YADesign.exe's icon (2026-12-28): assets/yadesign.ico (written by `YADesign --write-icons`)
/// made into a compiled resource file, which Microsoft's linker (and LLVM's) takes as it is.
fn windows_icon() {
    let ico_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/yadesign.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "msvc" {
        return;
    }
    let Some(res) = std::fs::read(&ico_path).ok().and_then(|ico| res_of_ico(&ico)) else {
        println!("cargo:warning=assets/yadesign.ico falta o no se puede leer: YADesign.exe queda sin icono propio");
        return;
    };
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("yadesign-icon.res");
    std::fs::write(&dest, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", dest.display());
}

/// A compiled resource file (.res) with an .ico's pictures (icons 1 to n) and their group (icon
/// group 1, the one Windows shows for the program).
fn res_of_ico(ico: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |i: usize| -> Option<u16> { Some(u16::from_le_bytes([*ico.get(i)?, *ico.get(i + 1)?])) };
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(ico.get(i..i + 4)?.try_into().ok()?)) };
    if u16_at(0)? != 0 || u16_at(2)? != 1 {
        return None;
    }
    let count = usize::from(u16_at(4)?);
    if count == 0 {
        return None;
    }
    let mut res = vec![];
    // Every .res file begins with an empty entry.
    entry(&mut res, 0, 0, 0, &[]);
    // The group: reserved, type 1 (icons), how many; then one row per picture.
    let mut group = vec![];
    for v in [0u16, 1, count as u16] {
        group.extend(v.to_le_bytes());
    }
    for i in 0..count {
        let e = 6 + 16 * i;
        let (w, h, colors) = (*ico.get(e)?, *ico.get(e + 1)?, *ico.get(e + 2)?);
        let (planes, bits) = (u16_at(e + 4)?, u16_at(e + 6)?);
        let (len, at) = (u32_at(e + 8)? as usize, u32_at(e + 12)? as usize);
        let data = ico.get(at..at.checked_add(len)?)?;
        let id = (i + 1) as u16;
        // RT_ICON (3), moveable and discardable.
        entry(&mut res, 3, id, 0x1010, data);
        group.extend([w, h, colors, 0]);
        group.extend(planes.to_le_bytes());
        group.extend(bits.to_le_bytes());
        group.extend((len as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    // RT_GROUP_ICON (14).
    entry(&mut res, 14, 1, 0x1030, &group);
    Some(res)
}

/// One resource: its 32-byte header (its type and name as numbers, no language), its data, and
/// zeros up to the next four bytes.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend([0xFF, 0xFF]);
    out.extend(kind.to_le_bytes());
    out.extend([0xFF, 0xFF]);
    out.extend(name.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}
