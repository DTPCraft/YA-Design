//! The colour themes every mode that has themes shares — Chart's charts and Graph's diagrams
//! (asked for on 2026-12-27: twenty, new and elegant, each one in harmony, the same wherever they
//! show, under the name «Temas»). A theme holds eight colours in the order a chart's series and
//! slices and a diagram's branches take them (lighter and darker ones alternate, so neighbours stay
//! apart), the dark colour of a diagram's central idea and the colour of its lines.
//!
//! A chart keeps its theme as `Chart::palette` and a diagram as `Diagram::theme`: the index in
//! [`THEMES`] (the first, «Sistema», is the one both start with).

use crate::theme::{Pal, Tip};
use eframe::egui::{self, Color32, Sense, Stroke, Vec2};

/// One theme.
pub struct Theme {
    pub name: &'static str,
    /// A diagram's central idea (its darkest).
    pub root: u32,
    /// The series', slices' and branches' colours, in order.
    pub colors: [u32; 8],
    /// A diagram's lines.
    pub line: u32,
}

/// The twenty themes, in the order their tiles show.
pub const THEMES: [Theme; 20] = [
    Theme { name: "Sistema", root: 0x1C1C1E, colors: [0x007AFF, 0x34C759, 0xFF9500, 0xFF3B30, 0xAF52DE, 0x5AC8FA, 0xFFCC00, 0xFF2D55], line: 0x8E8E93 },
    Theme { name: "Grafito", root: 0x111111, colors: [0x2C2C2E, 0x8E8E93, 0x48484A, 0xAEAEB2, 0x636366, 0xC7C7CC, 0x3A3A3C, 0xD1D1D6], line: 0x8E8E93 },
    Theme { name: "Océano", root: 0x03045E, colors: [0x0B3C5D, 0x328CC1, 0x0E9AA7, 0x5FB3D9, 0x1D6A96, 0x86C5C2, 0x3DA5A0, 0x8FD1E8], line: 0x5A7A9A },
    Theme { name: "Bosque", root: 0x1B4332, colors: [0x2D6A4F, 0x74C69D, 0x40916C, 0xB7E4C7, 0x1B4332, 0x95D5B2, 0x52B788, 0x081C15], line: 0x6B8F71 },
    Theme { name: "Atardecer", root: 0x370617, colors: [0xF94144, 0xF8961E, 0xF9C74F, 0x90BE6D, 0x43AA8B, 0x577590, 0xF3722C, 0x9B5DE5], line: 0x9A6B5A },
    Theme { name: "Pastel", root: 0x4A4E69, colors: [0x9DB9F2, 0xF2B5D4, 0xB5E3AE, 0xF7CC9A, 0xB8ABEB, 0x9EDCE6, 0xF5A9A9, 0xEFE39A], line: 0x9CA3AF },
    Theme { name: "Tierra", root: 0x3A2E25, colors: [0x8C5E3C, 0xA5A58D, 0xC08552, 0x6B705C, 0xDAB49D, 0x7F5539, 0xB7B7A4, 0x9C6644], line: 0x9C8C7A },
    Theme { name: "Lavanda", root: 0x240046, colors: [0x5A189A, 0xC77DFF, 0x7B2CBF, 0xE0AAFF, 0x9D4EDD, 0xB185DB, 0x3C096C, 0xD6C4F0], line: 0x7B6F95 },
    Theme { name: "Neón", root: 0x10002B, colors: [0xF72585, 0x4CC9F0, 0x7209B7, 0x4361EE, 0xB5179E, 0x4895EF, 0x3A0CA3, 0x56CFE1], line: 0x7B6F95 },
    Theme { name: "Nórdico", root: 0x2E3440, colors: [0x5E81AC, 0xA3BE8C, 0xD08770, 0xB48EAD, 0x88C0D0, 0xEBCB8B, 0xBF616A, 0x81A1C1], line: 0x4C566A },
    Theme { name: "Mediterráneo", root: 0x264653, colors: [0x2A9D8F, 0xE9C46A, 0xE76F51, 0x264653, 0xF4A261, 0x8AB17D, 0x287271, 0xF6BD60], line: 0x7A8B8C },
    Theme { name: "Joyas", root: 0x001219, colors: [0x005F73, 0xEE9B00, 0x9B2226, 0x0A9396, 0xCA6702, 0xAE2012, 0x94D2BD, 0xBB3E03], line: 0x5C6B73 },
    Theme { name: "Borgoña", root: 0x3D0C1F, colors: [0x6D2E46, 0xC9A96E, 0xA26769, 0xD5B9B2, 0x8C7B6B, 0xE0C9A6, 0x8E3B46, 0x4A1C2C], line: 0x8C7B75 },
    Theme { name: "Marino", root: 0x1D3557, colors: [0x457B9D, 0xE63946, 0xA8DADC, 0x1D3557, 0xF4A261, 0x2A9D8F, 0xE76F51, 0x6D8EA0], line: 0x6B7280 },
    Theme { name: "Fresco", root: 0x073B4C, colors: [0x06D6A0, 0x118AB2, 0xFFD166, 0xEF476F, 0x26547C, 0x8ECAE6, 0xF78C6B, 0x7DCFB6], line: 0x6C8A96 },
    Theme { name: "Oliva", root: 0x283618, colors: [0x606C38, 0xDDA15E, 0xA3B18A, 0xBC6C25, 0x588157, 0xE9C46A, 0x3A5A40, 0xC9B79C], line: 0x8A8F6A },
    Theme { name: "Rosa antiguo", root: 0x4A3B3F, colors: [0xB5838D, 0x6D6875, 0xE5989B, 0xA5A58D, 0xFFB4A2, 0x9D8189, 0xCB997E, 0xD8A7B1], line: 0x9D8189 },
    Theme { name: "Aurora", root: 0x0B132B, colors: [0x5BC0BE, 0x9B5DE5, 0xF15BB5, 0x00BBF9, 0xFEE440, 0x00F5D4, 0x3A506B, 0xFF8FAB], line: 0x5C677D },
    Theme { name: "Medianoche", root: 0x0D1321, colors: [0x3D5A80, 0xFCA311, 0x98C1D9, 0xEE6C4D, 0x5E548E, 0xF2CC8F, 0x81B29A, 0x293241], line: 0x6B7A90 },
    Theme { name: "Accesible (fácil de distinguir)", root: 0x1D1D1F, colors: [0x0072B2, 0xE69F00, 0x009E73, 0xCC79A7, 0x56B4E9, 0xD55E00, 0xF0E442, 0x1D1D1F], line: 0x8E8E93 },
];

/// A theme's index kept in range.
pub fn get(i: usize) -> &'static Theme {
    &THEMES[i % THEMES.len()]
}

fn c32(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// A theme's tile, the same in every mode: its first five colours side by side on a rounded
/// card, ringed in the accent while it's the one in use. Its pop-up help is its name.
pub fn tile(ui: &mut egui::Ui, pal: &Pal, t: &Theme, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(54.0, 22.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, pal.field);
    let cw = (r.width() - 8.0) / 5.0;
    for (k, col) in t.colors.iter().take(5).enumerate() {
        let cr = egui::Rect::from_min_size(egui::pos2(r.left() + 4.0 + k as f32 * cw, r.top() + 4.0), Vec2::new(cw - 1.0, r.height() - 8.0));
        ui.painter().rect_filled(cr, 2.0, c32(*col));
    }
    ui.painter().rect_stroke(r, 6.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { pal.accent } else { pal.line }), egui::StrokeKind::Inside);
    resp.tip(t.name)
}

/// The checks of `--selftest`: twenty themes, each named once, eight distinct colours each, and
/// neighbours told apart (no two colours next to each other too alike).
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut names: Vec<&str> = THEMES.iter().map(|t| t.name).collect();
    names.sort();
    names.dedup();
    let distinct = THEMES.iter().all(|t| {
        let mut v = t.colors.to_vec();
        v.sort();
        v.dedup();
        v.len() == 8
    });
    // Neighbours apart: their colours differ by more than a little (sum of channel differences).
    let apart = |a: u32, b: u32| {
        let d = |s: u32| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF);
        d(16) + d(8) + d(0) > 60
    };
    let neighbours = THEMES.iter().all(|t| t.colors.windows(2).all(|w| apart(w[0], w[1])));
    vec![(format!("temas: {} con nombre propio, ocho colores distintos cada uno ({distinct}), vecinos que se distinguen ({neighbours})", names.len()), THEMES.len() == 20 && names.len() == 20 && distinct && neighbours)]
}
