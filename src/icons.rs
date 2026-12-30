//! Interface icons: the Lucide line icons (assets/icons, ISC licence),
//! drawn from their SVG files with resvg at the size and screen density they are shown at, white,
//! and tinted when painted (like template images on macOS). Also YA! Design's own app icon.
//! The tools bar's icons are the app's own solid silhouettes (assets/icons/tool-*.svg); some
//! tools' icons are also their pointer on the Lienzo (`paint_pointer`).

use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, Ui};
use std::cell::RefCell;
use std::collections::HashMap;

include!(concat!(env!("OUT_DIR"), "/icons_table.rs"));

/// The app icon, light and dark: the person's drawing on the tile YA! Font's icon uses, to its
/// specification (app/target/iconos-ya/make.py writes them from the drawings in «YA! Iconos»).
/// The drawing itself is the group `<g id="dibujo"`.
pub const APP_ICON_SVG: &str = include_str!("../assets/yadesign-icon.svg");
pub const APP_ICON_DARK_SVG: &str = include_str!("../assets/yadesign-icon-dark.svg");
/// The drawing of the document icon (a page with a folded corner), light and dark; `@APP_ICON@`
/// would stand where the app's own icon goes (see `document_icon_svg`).
const DOCUMENT_ICON_SVG: &str = include_str!("../assets/yadesign-document-icon.svg");
const DOCUMENT_ICON_DARK_SVG: &str = include_str!("../assets/yadesign-document-icon-dark.svg");
/// The icon of YA! Design's libraries (.ydl files, 2026-12-29): a page with «YDL», light and dark.
const LIBRARY_ICON_SVG: &str = include_str!("../assets/yadesign-library-icon.svg");
const LIBRARY_ICON_DARK_SVG: &str = include_str!("../assets/yadesign-library-icon-dark.svg");

/// The library icon's drawing, light or dark.
pub fn library_icon_svg_for(dark: bool) -> &'static str {
    if dark {
        LIBRARY_ICON_DARK_SVG
    } else {
        LIBRARY_ICON_SVG
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<(String, u32), Option<TextureHandle>>> = RefCell::new(HashMap::new());
}

/// Pack's later kinds of package, drawn in the line of assets/icons/pack-*.svg (24 units, 1.75
/// strokes, round ends).
macro_rules! pack_icon {
    ($($el:expr),+) => {
        concat!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">", $($el),+, "</svg>")
    };
}

pub(crate) const PACK_ICONS: &[(&str, &str)] = &[
    // A bottom that opens out by itself: four flaps turning round its middle.
    ("pack-autobottom", pack_icon!("<path d=\"M4 4h16v16H4z\"/>", "<path d=\"M4 4l8.5 6M20 4l-6 8.5M20 20l-8.5-6M4 20l6-8.5\"/>")),
    // A 1-2-3 bottom: side flaps slanting in and a tongue locking into a notch.
    ("pack-snapbottom", pack_icon!("<path d=\"M4 4h16v16H4z\"/>", "<path d=\"M4 13h4.5v-3h7v3H20\"/>", "<path d=\"M4 4l4 4M20 4l-4 4\"/>")),
    // A carton with its four flaps open.
    ("pack-slotted", pack_icon!("<path d=\"M5 10h14v11H5z\"/>", "<path d=\"M5 10 2 6M19 10l3-4\"/>", "<path d=\"M7.5 10 9 5h6l1.5 5\"/>")),
    // A mailer open, its lid standing up at the back.
    ("pack-rollmailer", pack_icon!("<path d=\"M3 13h13v8H3z\"/>", "<path d=\"M16 13l5-3v8l-5 3\"/>", "<path d=\"M3 13l5-3h13\"/>", "<path d=\"M8 10V3h13v7\"/>")),
    // A box with a handle on top.
    ("pack-handle", pack_icon!("<path d=\"M4 12h16v9H4z\"/>", "<path d=\"M4 12l4-3h8l4 3\"/>", "<path d=\"M9 9V3h6v6\"/>", "<path d=\"M10.75 5.5h2.5\"/>")),
    // A box hanging from its tab.
    ("pack-hanging", pack_icon!("<path d=\"M6 9h12v12H6z\"/>", "<path d=\"M8.5 9V3h7v6\"/>", "<path d=\"M10.5 6h3\"/>", "<path d=\"M12 6V4.8\"/>")),
    // A counter display: low front, sloping sides, tall back.
    ("pack-display", pack_icon!("<path d=\"M3 16h12v5H3z\"/>", "<path d=\"M15 21l6-4V3l-6 13\"/>", "<path d=\"M3 16 9 3h12\"/>")),
    // A cone cut short (a cup).
    ("pack-cone", pack_icon!("<ellipse cx=\"12\" cy=\"5\" rx=\"7\" ry=\"2\"/>", "<path d=\"M5 5l3 14.5M19 5l-3 14.5\"/>", "<path d=\"M8 19.5a4 1.3 0 0 0 8 0\"/>")),
    // A slice of cake.
    ("pack-cake", pack_icon!("<path d=\"M3 11 18 5l3 4z\"/>", "<path d=\"M3 11v6l18-4V9\"/>", "<path d=\"M18 5v4\"/>")),
    // A gem.
    ("pack-gem", pack_icon!("<path d=\"M7 3h10l4 6-9 12L3 9z\"/>", "<path d=\"M3 9h18\"/>", "<path d=\"M12 21 8.5 9 10 3M12 21l3.5-12L14 3\"/>")),
    // A base with its walls fallen open.
    ("pack-exploding", pack_icon!("<path d=\"M9 9h6v6H9z\"/>", "<path d=\"M9 9 7.5 3h9L15 9M15 9l6-1.5v9L15 15M15 15l1.5 6h-9L9 15M9 15l-6 1.5v-9L9 9\"/>")),
    // A shopping bag with a cord handle.
    ("pack-shopbag", pack_icon!("<path d=\"M4 9h16v12H4z\"/>", "<path d=\"M4 12.5h16\"/>", "<path d=\"M8.5 11V7.5a3.5 3.5 0 0 1 7 0V11\"/>")),
    // A sleeve: a band round a box, open at both ends, with a notch for a finger.
    ("pack-sleeve", pack_icon!("<path d=\"M3 7h18v10H3z\"/>", "<path d=\"M7 7v10M17 7v10\"/>", "<path d=\"M9.5 7a2.5 2.5 0 0 0 5 0\"/>")),
    // A hang tag folded over its hole.
    ("pack-tag", pack_icon!("<path d=\"M6 10h12v9a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2z\"/>", "<path d=\"M9 10V6a3 3 0 0 1 6 0v4\"/>", "<circle cx=\"12\" cy=\"14\" r=\"1\"/>")),
];

/// The options' own icons, in the same line (asked for on 2026-12-27): a stroke's corners, ends and
/// place, a dash and a gap, where a dimension's text goes, and the paragraph's alignments.
pub(crate) const UI_ICONS: &[(&str, &str)] = &[
    // Corners: a thick bend, its outer corner sharp, round or cut.
    ("join-miter", pack_icon!("<path d=\"M4 20V4h16v6H10v10z\"/>")),
    ("join-round", pack_icon!("<path d=\"M4 20V9a5 5 0 0 1 5-5h11v6H10v10z\"/>")),
    ("join-bevel", pack_icon!("<path d=\"M4 20V9l5-5h11v6H10v10z\"/>")),
    // Ends: a thick line stopping at the path's end (the thin upright), round past it, or square past it.
    ("cap-butt", pack_icon!("<path d=\"M3 8h12v8H3\"/>", "<path d=\"M15 4v16\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>")),
    ("cap-round", pack_icon!("<path d=\"M3 8h12a4 4 0 0 1 0 8H3\"/>", "<path d=\"M15 4v16\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>")),
    ("cap-square", pack_icon!("<path d=\"M3 8h16v8H3\"/>", "<path d=\"M15 4v16\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>")),
    // Where a stroke goes: inside the shape's edge (the dashed square), on it, or outside it.
    ("stroke-inside", pack_icon!("<rect x=\"4\" y=\"4\" width=\"16\" height=\"16\" rx=\"1\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>", "<rect x=\"7.5\" y=\"7.5\" width=\"9\" height=\"9\" stroke-width=\"3\"/>")),
    ("stroke-center", pack_icon!("<rect x=\"4.5\" y=\"4.5\" width=\"15\" height=\"15\" stroke-width=\"1.2\"/>", "<rect x=\"9.5\" y=\"9.5\" width=\"5\" height=\"5\" stroke-width=\"1.2\"/>", "<rect x=\"7\" y=\"7\" width=\"10\" height=\"10\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>")),
    ("stroke-outside", pack_icon!("<rect x=\"8\" y=\"8\" width=\"8\" height=\"8\" stroke-width=\"1\" stroke-dasharray=\"1.6 1.6\"/>", "<rect x=\"4.5\" y=\"4.5\" width=\"15\" height=\"15\" stroke-width=\"3\"/>")),
    // A dash (its length between the ticks) and a gap (the room between two dashes).
    ("dash-dash", pack_icon!("<path d=\"M6 14h12\" stroke-width=\"3.2\"/>", "<path d=\"M6 6v4M18 6v4M6 8h12\" stroke-width=\"1\"/>")),
    ("dash-gap", pack_icon!("<path d=\"M1.5 14h6M16.5 14h6\" stroke-width=\"3.2\"/>", "<path d=\"M8.5 6v4M15.5 6v4M8.5 8h7\" stroke-width=\"1\"/>")),
    // A dimension's text above its line, on it (the line broken round it), or below it.
    ("dim-above", pack_icon!("<path d=\"M3 16h18M3 13v6M21 13v6\"/>", "<path d=\"M8 9h8\" stroke-width=\"3\"/>")),
    ("dim-on", pack_icon!("<path d=\"M3 12h4M17 12h4M3 9v6M21 9v6\"/>", "<path d=\"M9.5 12h5\" stroke-width=\"3\"/>")),
    ("dim-below", pack_icon!("<path d=\"M3 8h18M3 5v6M21 5v6\"/>", "<path d=\"M8 15h8\" stroke-width=\"3\"/>")),
    // A paragraph justified, its last line at the left, centred, at the right, or spread out too.
    ("text-justify-left", pack_icon!("<path d=\"M3 5h18M3 10h18M3 15h18M3 20h9\"/>")),
    ("text-justify-center", pack_icon!("<path d=\"M3 5h18M3 10h18M3 15h18M7.5 20h9\"/>")),
    ("text-justify-right", pack_icon!("<path d=\"M3 5h18M3 10h18M3 15h18M12 20h9\"/>")),
    ("text-justify-all", pack_icon!("<path d=\"M3 5h18M3 10h18M3 15h18M3 20h4M10 20h4M17 20h4\"/>")),
    // Two facing pages: the lines towards the spine between them, or away from it.
    ("text-to-spine", pack_icon!("<path d=\"M12 3v18\" stroke-width=\"1.2\"/>", "<path d=\"M3 7h7M5 11h5M3 15h7M7 19h3M14 7h7M14 11h5M14 15h7M14 19h3\"/>")),
    ("text-from-spine", pack_icon!("<path d=\"M12 3v18\" stroke-width=\"1.2\"/>", "<path d=\"M3 7h7M3 11h5M3 15h7M3 19h3M14 7h7M16 11h5M14 15h7M18 19h3\"/>")),
    // Solid padlocks (2026-12-28: easier to see), closed and open: the body filled, the shackle a
    // thick line.
    ("lock-solid", pack_icon!("<path d=\"M7.5 11V7.5a4.5 4.5 0 0 1 9 0V11\" stroke-width=\"2.6\"/>", "<rect x=\"4.5\" y=\"10.5\" width=\"15\" height=\"11\" rx=\"2.2\" fill=\"currentColor\" stroke=\"none\"/>")),
    ("lock-open-solid", pack_icon!("<path d=\"M7.5 11V7.5a4.5 4.5 0 0 1 8.7-1.6\" stroke-width=\"2.6\"/>", "<rect x=\"4.5\" y=\"10.5\" width=\"15\" height=\"11\" rx=\"2.2\" fill=\"currentColor\" stroke=\"none\"/>")),
];

fn svg_source(name: &str) -> Option<String> {
    let s = ICONS.iter().chain(PACK_ICONS.iter()).chain(UI_ICONS.iter()).find(|(n, _)| *n == name)?.1;
    // White strokes, a touch thinner than Lucide's 2 px for a calmer, Apple-like line.
    Some(s.replace("currentColor", "#ffffff").replace("stroke-width=\"2\"", "stroke-width=\"1.8\""))
}

pub fn rasterize(svg: &str, px: u32) -> Option<resvg::tiny_skia::Pixmap> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &opt).ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    Some(pm)
}

fn texture(ctx: &egui::Context, name: &str, px: u32) -> Option<TextureHandle> {
    let key = (name.to_string(), px);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let shape = crate::model::ShapeKind::from_icon(name).map(|k| (k, false)).or_else(|| name.strip_prefix("tool-").and_then(crate::model::ShapeKind::from_icon).map(|k| (k, true)));
    let made = if let Some((kind, filled)) = shape {
        shape_icon(kind, px, filled).map(|data| {
            let img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &data);
            ctx.load_texture(format!("icon-{name}-{px}"), img, egui::TextureOptions::LINEAR)
        })
    } else {
        svg_source(name).and_then(|svg| rasterize(&svg, px)).map(|pm| {
            let img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data());
            ctx.load_texture(format!("icon-{name}-{px}"), img, egui::TextureOptions::LINEAR)
        })
    };
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made
}

/// A shape tool's icon in the tools bar and its lists: the shape filled (`tool-` and the shape's
/// icon), in the family of the other tools' icons; the Layers panel keeps the outline.
pub fn tool_shape_icon(kind: crate::model::ShapeKind) -> &'static str {
    static NAMES: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| crate::model::ShapeKind::ALL.iter().map(|k| &*Box::leak(format!("tool-{}", k.icon()).into_boxed_str())).collect());
    NAMES[kind.idx()]
}

/// A shape tool's icon: the shape's own outline, drawn as a line icon in Lucide's proportions
/// (a 24-unit box with a margin and a 1.8-unit line), so the icon is always the shape it makes.
/// `filled` (the tools bar): the shape as a solid silhouette on the 18-unit grid of the tools'
/// icons, its inner lines (a cube's edges, a cylinder's top, the marks inside a flowchart shape)
/// cut out of it; the spiral, which doesn't close, as a heavier line.
fn shape_icon(kind: crate::model::ShapeKind, px: u32, filled: bool) -> Option<Vec<u8>> {
    if filled {
        return filled_shape_icon(kind, px);
    }
    use crate::model::ShapeKind as K;
    let a = match kind {
        K::Spiral => 2.4,
        K::Cog => 8.0,
        K::Cloud => 6.0,
        K::Burst => 10.0,
        k => k.default_param(),
    };
    let path = kind.unit_path(a);
    let u = px as f64 / 24.0;
    // Wide or tall shapes keep a squarish look inside the icon.
    let (w, h) = match kind {
        K::Arrow | K::DoubleArrow | K::FlowProcess | K::FlowTerminator | K::FlowData | K::FlowDocument | K::FlowPredefined | K::FlowManualInput | K::FlowPreparation | K::FlowDelay | K::FlowManualOp | K::FlowDisplay => (19.0, 14.0),
        K::Callout | K::CalloutRound | K::CalloutCloud | K::Cloud => (19.0, 16.0),
        K::FlowDatabase => (15.0, 19.0),
        _ => (18.0, 18.0),
    };
    let m = kurbo::Affine::scale(u) * kurbo::Affine::translate(((24.0 - w) / 2.0, (24.0 - h) / 2.0)) * kurbo::Affine::scale_non_uniform(w, h);
    let mut p = path.clone();
    p.apply_affine(m);
    let sp = crate::render::to_skia_path(&p)?;
    let mut pm = tiny_skia::Pixmap::new(px, px)?;
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    paint.set_color(tiny_skia::Color::WHITE);
    let stroke = tiny_skia::Stroke { width: (1.8 * u) as f32, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    pm.stroke_path(&sp, &paint, &stroke, tiny_skia::Transform::identity(), None);
    Some(pm.data().to_vec())
}

fn filled_shape_icon(kind: crate::model::ShapeKind, px: u32) -> Option<Vec<u8>> {
    use crate::model::ShapeKind as K;
    let a = match kind {
        K::Spiral => 2.4,
        K::Cog => 8.0,
        K::Cloud => 6.0,
        K::Burst => 10.0,
        k => k.default_param(),
    };
    let u = px as f64 / 18.0;
    // The same boxes as the outlines', in 18 units: wide shapes stay wide, the rest squarish.
    let (w, h) = match kind {
        K::Arrow | K::DoubleArrow | K::FlowProcess | K::FlowTerminator | K::FlowData | K::FlowDocument | K::FlowPredefined | K::FlowManualInput | K::FlowPreparation | K::FlowDelay | K::FlowManualOp | K::FlowDisplay => (15.0, 11.0),
        K::Callout | K::CalloutRound | K::CalloutCloud | K::Cloud => (15.0, 12.5),
        K::FlowDatabase => (11.5, 15.0),
        _ => (14.0, 14.0),
    };
    let m = kurbo::Affine::scale(u) * kurbo::Affine::translate(((18.0 - w) / 2.0, (18.0 - h) / 2.0)) * kurbo::Affine::scale_non_uniform(w, h);
    let mut p = kind.unit_path(a);
    p.apply_affine(m);
    let sp = crate::render::to_skia_path(&p)?;
    let mut pm = tiny_skia::Pixmap::new(px, px)?;
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    paint.set_color(tiny_skia::Color::WHITE);
    let id = tiny_skia::Transform::identity();
    if !kind.closed() {
        let stroke = tiny_skia::Stroke { width: (2.0 * u) as f32, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        pm.stroke_path(&sp, &paint, &stroke, id, None);
        return Some(pm.data().to_vec());
    }
    // Filled as the Lienzo fills it; then the outlines inside the first one (the shape's inner
    // lines and holes, not its separate pieces such as the sun's rays) are cut out as thin gaps.
    pm.fill_path(&sp, &paint, tiny_skia::FillRule::Winding, id, None);
    let mut inner: Vec<kurbo::BezPath> = vec![];
    for el in p.elements() {
        if matches!(el, kurbo::PathEl::MoveTo(_)) {
            inner.push(kurbo::BezPath::new());
        }
        if let Some(last) = inner.last_mut() {
            last.push(*el);
        }
    }
    let clear = tiny_skia::Paint { anti_alias: true, blend_mode: tiny_skia::BlendMode::Clear, ..Default::default() };
    let gap = tiny_skia::Stroke { width: (1.1 * u) as f32, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    let Some(outer) = inner.first().cloned() else { return Some(pm.data().to_vec()) };
    let ob = kurbo::Shape::bounding_box(&outer).inflate(0.01, 0.01);
    for b in inner.iter().skip(1) {
        let bb = kurbo::Shape::bounding_box(b);
        let inside = ob.contains(bb.origin()) && ob.contains(kurbo::Point::new(bb.x1, bb.y1)) && kurbo::Shape::winding(&outer, bb.center()) != 0;
        if !inside {
            continue;
        }
        if let Some(q) = crate::render::to_skia_path(b) {
            pm.stroke_path(&q, &clear, &gap, id, None);
        }
    }
    Some(pm.data().to_vec())
}

pub fn exists(name: &str) -> bool {
    ICONS.iter().any(|(n, _)| *n == name) || PACK_ICONS.iter().any(|(n, _)| *n == name) || crate::model::ShapeKind::from_icon(name).is_some() || name.strip_prefix("tool-").and_then(crate::model::ShapeKind::from_icon).is_some()
}

/// The size of a tool's icon as its pointer on the Lienzo (points: the tools bar's size, so it is
/// as sharp) and the width of the light edge round it.
const POINTER_PT: f32 = 18.0;
const POINTER_EDGE: f32 = 1.5;

/// Icon `name` as a pointer: dark, with a light edge round it so it shows on light and dark
/// colours alike, the point `tip` (in the icon's 18 units) on `at`, on whole pixels.
pub fn paint_pointer(p: &egui::Painter, ctx: &egui::Context, name: &str, at: Pos2, tip: egui::Vec2) {
    let ppp = ctx.pixels_per_point();
    let px = (POINTER_PT * ppp).round().clamp(8.0, 128.0) as u32;
    let Some((tex, pad)) = pointer_texture(ctx, name, px) else { return };
    let unit = px as f32 / 18.0 / ppp;
    let min = at - tip * unit - egui::Vec2::splat(pad as f32 / ppp);
    let min = Pos2::new((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
    let rect = Rect::from_min_size(min, egui::Vec2::splat((px + 2 * pad) as f32 / ppp));
    p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// The pointer's picture, `px` wide plus the room its edge takes on each side (returned too):
/// the icon in near-black over the same shape grown by the edge, in white.
fn pointer_texture(ctx: &egui::Context, name: &str, px: u32) -> Option<(TextureHandle, u32)> {
    let edge = POINTER_EDGE * px as f32 / POINTER_PT;
    let pad = edge.ceil() as u32 + 1;
    let key = (format!("pointer:{name}"), px);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t.map(|t| (t, pad));
    }
    let made = svg_source(name).and_then(|svg| rasterize(&svg, px)).map(|icon| {
        let n = (px + 2 * pad) as usize;
        let mut a = vec![0f32; n * n];
        for (i, c) in icon.pixels().iter().enumerate() {
            let (x, y) = (i % px as usize + pad as usize, i / px as usize + pad as usize);
            a[y * n + x] = c.alpha() as f32 / 255.0;
        }
        // The edge: the icon grown by a round brush `edge` pixels wide.
        let reach = edge.ceil() as i32 + 1;
        let mut out = vec![0u8; n * n * 4];
        for y in 0..n as i32 {
            for x in 0..n as i32 {
                let mut halo = 0f32;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let (sx, sy) = (x + dx, y + dy);
                        if sx < 0 || sy < 0 || sx >= n as i32 || sy >= n as i32 {
                            continue;
                        }
                        let cover = (edge + 0.5 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
                        halo = halo.max(a[sy as usize * n + sx as usize] * cover);
                    }
                }
                let i = y as usize * n + x as usize;
                let ink = a[i];
                let all = halo.max(ink);
                // Premultiplied: near-black where the icon is, white in the edge round it.
                let v = (28.0 * ink + 255.0 * (all - ink)).round().clamp(0.0, 255.0) as u8;
                out[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, (all * 255.0).round() as u8]);
            }
        }
        let img = egui::ColorImage::from_rgba_premultiplied([n, n], &out);
        ctx.load_texture(format!("pointer-{name}-{px}"), img, egui::TextureOptions::LINEAR)
    });
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made.map(|t| (t, pad))
}

/// Paints icon `name` filling `rect`, tinted with `color`.
pub fn paint(ui: &Ui, name: &str, rect: Rect, color: Color32) {
    paint_with(ui.painter(), ui.ctx(), name, rect, color);
}

pub fn paint_with(p: &egui::Painter, ctx: &egui::Context, name: &str, rect: Rect, color: Color32) {
    let ppp = ctx.pixels_per_point();
    let px = ((rect.width().max(rect.height())) * ppp).round().clamp(8.0, 256.0) as u32;
    if let Some(tex) = texture(ctx, name, px) {
        p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), color);
    }
}

/// YA! Design's logotype (the person's drawing).
pub const LOGO_SVG: &str = include_str!("../assets/yadesign-logo.svg");

/// The logotype as a texture `px` pixels wide, and its width over its height; in the dark look its
/// violet lighter, as the dark icon's, so it reads on dark backgrounds.
pub fn logo(ctx: &egui::Context, px: u32, dark: bool) -> Option<(TextureHandle, f32)> {
    let key = (if dark { "__logo_dark" } else { "__logo" }.to_string(), px);
    let opt = resvg::usvg::Options::default();
    // (YA! Box's dark violet.)
    let svg = if dark { std::borrow::Cow::Owned(LOGO_SVG.replace("fill:#6432c8", "fill:#9C7DFF")) } else { std::borrow::Cow::Borrowed(LOGO_SVG) };
    let tree = resvg::usvg::Tree::from_str(&svg, &opt).ok()?;
    let size = tree.size();
    let aspect = size.width() / size.height().max(1.0);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t.map(|t| (t, aspect));
    }
    let h = ((px as f32) / aspect).round().max(1.0) as u32;
    let made = resvg::tiny_skia::Pixmap::new(px, h).map(|mut pm| {
        let k = px as f32 / size.width();
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
        let img = egui::ColorImage::from_rgba_premultiplied([px as usize, h as usize], pm.data());
        ctx.load_texture(if dark { "yadesign-logo-dark" } else { "yadesign-logo" }, img, egui::TextureOptions::LINEAR)
    });
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made.map(|t| (t, aspect))
}

/// The app icon's drawing, light or dark (YA! Font's dark plate, the drawing's violet light).
pub fn app_icon_svg(dark: bool) -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Borrowed(if dark { APP_ICON_DARK_SVG } else { APP_ICON_SVG })
}

/// YA! Design's icon as a texture (About window, start screen), dark in the dark look.
pub fn app_icon(ctx: &egui::Context, px: u32, dark: bool) -> Option<TextureHandle> {
    let key = (if dark { "__app_dark" } else { "__app" }.to_string(), px);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let made = rasterize(&app_icon_svg(dark), px).map(|pm| {
        let img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data());
        ctx.load_texture(if dark { "yadesign-icon-dark" } else { "yadesign-icon" }, img, egui::TextureOptions::LINEAR)
    });
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made
}

/// The app's icon as PNG bytes, `px` wide.
fn icon_png(px: u32) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    let pm = rasterize(APP_ICON_SVG, px).ok_or("no se pudo dibujar el icono")?;
    let rgba = pm.take_demultiplied();
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out).write_image(&rgba, px, px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The document icon's drawing (light): a page with a folded corner, «PDF», the nib and the flower
/// (an `@APP_ICON@` in it would take the app icon's drawing).
pub fn document_icon_svg() -> String {
    document_icon_svg_for(false)
}

/// The document icon's drawing, light or dark (the page dark, its violet light).
pub fn document_icon_svg_for(dark: bool) -> String {
    let inner = APP_ICON_SVG.split_once('>').map(|(_, rest)| rest).unwrap_or("");
    let inner = inner.rsplit_once("</svg>").map(|(body, _)| body).unwrap_or(inner);
    (if dark { DOCUMENT_ICON_DARK_SVG } else { DOCUMENT_ICON_SVG }).replace("@APP_ICON@", inner)
}


/// The Mac's .icns, written here because `iconutil` refuses every icon set on macOS 26: one PNG
/// (made by `png` for a width in pixels) per size, each under the code the Mac reads it by (16 to
/// 512 points at 1× and 2×).
fn icns_of(png: impl Fn(u32) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let mut entries = vec![];
    for (code, px) in [(b"icp4", 16u32), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)] {
        let png = png(px)?;
        entries.extend(code);
        entries.extend((png.len() as u32 + 8).to_be_bytes());
        entries.extend(png);
    }
    let mut icns = b"icns".to_vec();
    icns.extend((entries.len() as u32 + 8).to_be_bytes());
    icns.extend(entries);
    Ok(icns)
}

/// The icon for iPhone and iPad (light or dark): the tile's colour filling the whole square with
/// the drawing on it as on the tile, because iOS rounds the corners itself and shows transparent
/// pixels as black (the tile's own rounded corners left black slivers at its corners).
fn ios_icon_svg(dark: bool) -> String {
    let svg = app_icon_svg(dark);
    let defs = match (svg.find("<defs>"), svg.find("</defs>")) {
        (Some(a), Some(b)) => &svg[a..b + "</defs>".len()],
        _ => "",
    };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"100 100 824 824\">{defs}<rect x=\"100\" y=\"100\" width=\"824\" height=\"824\" fill=\"url(#placa)\"/>{}</svg>\n", drawing_group(&svg))
}

/// The drawing's own group in an app icon's SVG (`<g id="dibujo"` to the end).
fn drawing_group(svg: &str) -> &str {
    let start = svg.find("<g id=\"dibujo\"").unwrap_or(0);
    let end = svg.rfind("</svg>").unwrap_or(svg.len());
    svg[start..end].trim_end()
}

/// The iPhone and iPad icon's pixels, `px` wide, without transparency (red, green, blue).
fn ios_icon_rgb(px: u32, dark: bool) -> Result<Vec<u8>, String> {
    let rgba = rasterize(&ios_icon_svg(dark), px).ok_or("no se pudo dibujar el icono")?.take_demultiplied();
    Ok(rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect())
}

/// The Android launcher icon's sizes: its folder under res/ and its width in pixels.
pub const ANDROID_ICONS: [(&str, u32); 5] = [("mipmap-mdpi", 48), ("mipmap-hdpi", 72), ("mipmap-xhdpi", 96), ("mipmap-xxhdpi", 144), ("mipmap-xxxhdpi", 192)];

/// The sizes of the icon theme on Linux (every view of the file managers and menus: lists, icons
/// small to huge; the drawing itself, scalable, for the rest).
pub const LINUX_SIZES: [u32; 11] = [16, 22, 24, 32, 48, 64, 96, 128, 256, 512, 1024];

/// The sizes in the Windows .ico files: Explorer's views (details, lists, small to extra-large
/// icons, tiles) at every screen scale from 100 to 400 %.
pub const ICO_SIZES: [u32; 15] = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256];

/// The colour behind the drawing where Android draws the tile itself (its adaptive icon), by day
/// and by night: YA! Box's plates.
pub const ANDROID_BACKGROUND: &str = "#FFFFFF";
pub const ANDROID_BACKGROUND_NIGHT: &str = "#23212A";

/// A drawing in one colour (Android's themed icons tint it): its white parts left open, every
/// other fill and line white.
fn one_colour(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find('#') {
        let (head, tail) = rest.split_at(i);
        out.push_str(head);
        let hex: String = tail[1..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        let paint = ["fill:", "fill=\"", "stroke:", "stroke=\""].iter().any(|p| head.ends_with(p));
        if paint && (hex.len() == 6 || hex.len() == 3) {
            let white = hex.eq_ignore_ascii_case("FFFFFF") || hex.eq_ignore_ascii_case("FFF");
            out.push_str(if white { "none" } else { "#FFFFFF" });
        } else {
            out.push('#');
            out.push_str(&hex);
        }
        rest = &tail[1 + hex.len()..];
    }
    out.push_str(rest);
    out
}

/// The app icon's drawing alone (light or dark), without its tile and shadow, on a 1024 canvas,
/// the tile's 824 mapped to `tile` units round the centre.
fn icon_drawing_svg(tile: f64, mono: bool, dark: bool) -> String {
    let mut drawing = drawing_group(&app_icon_svg(dark)).to_string();
    if mono {
        drawing = one_colour(&drawing);
    }
    let k = tile / 824.0;
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1024 1024\"><g transform=\"translate(512 512) scale({k:.6}) translate(-512 -512)\">{drawing}</g></svg>\n")
}

/// The layered icon (Icon Composer's .icon, asked for on 2026-12-28): macOS and iOS 26 draw its
/// tile and light, and make its dark, tinted and clear looks by themselves. Its drawing layer is
/// the app icon's drawing filling the canvas as the tile did.
pub fn layered_icon_drawing() -> String {
    icon_drawing_svg(1024.0, false, false)
}

/// The layered icon's description (icon.json): YA! Box's light plate (#FFFFFF to #F1EEF8), one
/// layer (the drawing) with a soft shadow, for every square icon (Mac, iPhone, iPad).
pub const LAYERED_ICON_JSON: &str = r#"{
  "fill" : {
    "linear-gradient" : [
      "srgb:1.00000,1.00000,1.00000,1.00000",
      "srgb:0.94510,0.93333,0.97255,1.00000"
    ]
  },
  "groups" : [
    {
      "layers" : [
        {
          "image-name" : "dibujo.svg",
          "name" : "dibujo"
        }
      ],
      "shadow" : {
        "kind" : "neutral",
        "opacity" : 0.5
      },
      "translucency" : {
        "enabled" : false,
        "value" : 0.5
      }
    }
  ],
  "supported-platforms" : {
    "squares" : "shared"
  }
}
"#;

/// Android's adaptive icon (its launcher masks it to its own shape) with its monochrome layer for
/// themed icons, which follow the light and dark themes (Android 13 and later).
pub const ANDROID_ADAPTIVE_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background"/>
    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome"/>
</adaptive-icon>
"#;

/// The adaptive icon's background colour (by night: the dark one), as an Android resource.
pub fn android_background_xml(night: bool) -> String {
    let c = if night { ANDROID_BACKGROUND_NIGHT } else { ANDROID_BACKGROUND };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"ic_launcher_background\">{c}</color>\n</resources>\n")
}

/// How big the tile is on an adaptive icon's layer (dp of its 108): the launcher shows the middle
/// 72 (as the tile is shown elsewhere) and keeps a circle of 66 whole, which the drawing stays in.
const ANDROID_TILE_DP: f64 = 72.0;

/// An adaptive icon's layer, `px` wide: the drawing as on the tile (by night, the dark drawing).
fn android_layer_png(px: u32, mono: bool, night: bool) -> Result<Vec<u8>, String> {
    png_of_svg(&icon_drawing_svg(1024.0 * ANDROID_TILE_DP / 108.0, mono, night), px)
}

/// Any drawing as PNG bytes, `px` wide.
fn png_of_svg(svg: &str, px: u32) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    let rgba = rasterize(svg, px).ok_or("no se pudo dibujar el icono")?.take_demultiplied();
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out).write_image(&rgba, px, px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The app's and its documents' icons at every size the installers use (`--write-icons
/// <folder>`), for every system and every view of its files (the documents' ones, the sizes of
/// every view and the dark looks asked for on 2026-12-28):
/// - Linux: `yadesign-<n>.png` and `yadesign-document-<n>.png` at `LINUX_SIZES` (the icon theme's
///   apps and mimetypes, for .presscraft files), and `yadesign.svg` and `yadesign-document.svg`
///   (scalable, for any other size);
/// - Windows: `yadesign.ico` and `yadesign-document.ico` at `ICO_SIZES` (up to 48 as 32-bit
///   bitmaps, which every Windows tool reads, the larger ones as PNG); the first is also kept as
///   assets/yadesign.ico, which build.rs puts inside YADesign.exe;
/// - the Mac: `yadesign.icns` and `yadesign-document.icns` (16 to 512 points, 1× and 2×), and
///   `YADesign.icon` (layered: macOS 26 makes its dark, tinted and clear looks from it; kept as
///   assets/YADesign.icon);
/// - iPhone and iPad: `yadesign-ios-1024.png`, `yadesign-ios-dark-1024.png` (the dark look of
///   iOS 18 and later) and `yadesign-document-1024.png` (kept as packaging/ipados/AppIcon-1024.png,
///   AppIcon-Dark-1024.png and DocumentIcon-1024.png, since GitHub's iOS build has no YA! Design
///   to draw them), and the same layered icon for iOS 26's dark and tinted looks;
/// - every system, as YA! Font's: the same files dark (`yadesign-dark…` and
///   `yadesign-document-dark…`: PNG at every size, .ico, .icns and .svg); the window's and the
///   Dock's icon while YA! Design runs follow the system's look with them;
/// - Android: `android/<mipmap-…>/ic_launcher.png` (older launchers), the adaptive icon's
///   foreground and monochrome layers (`ic_launcher_foreground.png`, `ic_launcher_monochrome.png`),
///   their night versions (`android/mipmap-night-…`, the dark drawing and launcher icon, and the
///   dark background in `android/values-night`), `android/mipmap-anydpi-v26/ic_launcher.xml` and
///   `android/values/ic_launcher_background.xml` (all kept in mobile/res, for the same reason).
pub fn write_app_icons(dir: &std::path::Path) -> Result<(), String> {
    use image::ImageEncoder as _;
    let write = |p: std::path::PathBuf, bytes: &[u8]| -> Result<(), String> {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(p, bytes).map_err(|e| e.to_string())
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Light and dark: the app's, the documents' and the libraries' icons at every size, .ico,
    // .icns and .svg.
    for dark in [false, true] {
        let suffix = if dark { "-dark" } else { "" };
        let app = app_icon_svg(dark);
        let doc = document_icon_svg_for(dark);
        let lib = library_icon_svg_for(dark);
        for (name, svg) in [("yadesign", app.as_ref()), ("yadesign-document", doc.as_str()), ("yadesign-library", lib)] {
            for px in LINUX_SIZES {
                write(dir.join(format!("{name}{suffix}-{px}.png")), &png_of_svg(svg, px)?)?;
            }
            write(dir.join(format!("{name}{suffix}.svg")), svg.as_bytes())?;
            write(dir.join(format!("{name}{suffix}.ico")), &ico_of(svg)?)?;
            // The Mac's .icns (the app's, and the ones the Finder shows for its documents).
            write(dir.join(format!("{name}{suffix}.icns")), &icns_of(|px| png_of_svg(svg, px))?)?;
        }
    }
    // iPhone and iPad: the light icon, and the dark one (iOS 18 and later, in the dark look).
    for (dark, name) in [(false, "yadesign-ios-1024.png"), (true, "yadesign-ios-dark-1024.png")] {
        let mut ios = vec![];
        image::codecs::png::PngEncoder::new(&mut ios).write_image(&ios_icon_rgb(1024, dark)?, 1024, 1024, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        write(dir.join(name), &ios)?;
    }
    // The layered icon (light, dark, tinted and clear on macOS and iOS 26).
    write(dir.join("YADesign.icon").join("icon.json"), LAYERED_ICON_JSON.as_bytes())?;
    write(dir.join("YADesign.icon").join("Assets").join("dibujo.svg"), layered_icon_drawing().as_bytes())?;
    // Android: the launcher icon at every density, and the adaptive one with its themed layer, by
    // day and by night.
    let android = dir.join("android");
    for (folder, px) in ANDROID_ICONS {
        // The layers are 108 dp to the icon's 48.
        let layer = px * 108 / 48;
        let night = folder.replacen("mipmap-", "mipmap-night-", 1);
        write(android.join(folder).join("ic_launcher.png"), &icon_png(px)?)?;
        write(android.join(folder).join("ic_launcher_foreground.png"), &android_layer_png(layer, false, false)?)?;
        write(android.join(folder).join("ic_launcher_monochrome.png"), &android_layer_png(layer, true, false)?)?;
        write(android.join(&night).join("ic_launcher.png"), &png_of_svg(&app_icon_svg(true), px)?)?;
        write(android.join(&night).join("ic_launcher_foreground.png"), &android_layer_png(layer, false, true)?)?;
    }
    write(android.join("mipmap-anydpi-v26").join("ic_launcher.xml"), ANDROID_ADAPTIVE_XML.as_bytes())?;
    write(android.join("values").join("ic_launcher_background.xml"), android_background_xml(false).as_bytes())?;
    write(android.join("values-night").join("ic_launcher_background.xml"), android_background_xml(true).as_bytes())
}

/// A Windows .ico of `svg` at `ICO_SIZES`: up to 48 pixels as 32-bit bitmaps (which every
/// Windows tool reads), the larger sizes as PNG.
fn ico_of(svg: &str) -> Result<Vec<u8>, String> {
    let sizes = ICO_SIZES;
    let mut images: Vec<Vec<u8>> = vec![];
    for &px in &sizes {
        if px > 48 {
            images.push(png_of_svg(svg, px)?);
            continue;
        }
        let rgba = rasterize(svg, px).ok_or("no se pudo dibujar el icono")?.take_demultiplied();
        // BITMAPINFOHEADER (the height counts the colour rows and the mask's), the pixels in BGRA
        // from the bottom row up, then the 1-bit mask (empty: the alpha channel says it all).
        let mask_row = px.div_ceil(32) * 4;
        let mut b = vec![];
        for v in [40u32, px, px * 2] {
            b.extend(v.to_le_bytes());
        }
        b.extend(1u16.to_le_bytes());
        b.extend(32u16.to_le_bytes());
        for v in [0u32, px * px * 4 + mask_row * px, 0, 0, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        for y in (0..px).rev() {
            for x in 0..px {
                let i = ((y * px + x) * 4) as usize;
                b.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        b.resize(b.len() + (mask_row * px) as usize, 0);
        images.push(b);
    }
    let mut ico = vec![];
    for v in [0u16, 1, sizes.len() as u16] {
        ico.extend(v.to_le_bytes());
    }
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (px, data) in sizes.iter().zip(&images) {
        let d = if *px >= 256 { 0 } else { *px as u8 };
        ico.extend([d, d, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for data in &images {
        ico.extend(data);
    }
    Ok(ico)
}

/// The window icon (straight RGBA), light or dark (the taskbar's and the window's when the system
/// is dark, 2026-12-28), at 512 pixels as YA! Font's.
pub fn window_icon(dark: bool) -> egui::IconData {
    match rasterize(&app_icon_svg(dark), 512) {
        Some(pm) => egui::IconData { rgba: pm.take_demultiplied(), width: 512, height: 512 },
        None => egui::IconData::default(),
    }
}

/// The Mac: the Dock's icon while YA! Design runs, light or dark as the system's look (as YA!
/// Font's: NSApp's application icon image; eframe sets it once at start). The picture goes as TIFF
/// (an image made from PNG data can load a stray libpng on some macOS versions). Main thread only.
#[cfg(target_os = "macos")]
pub fn set_dock_icon(dark: bool) {
    use std::ffi::{c_char, c_void};
    // (The same declarations as src/maccolor.rs's.)
    type Id = *mut c_void;
    type Sel = *const c_void;
    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_getClass(name: *const c_char) -> Id;
        fn objc_msgSend();
    }
    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}
    let Some(pm) = rasterize(&app_icon_svg(dark), 512) else { return };
    let rgba = pm.take_demultiplied();
    let Some(img) = image::RgbaImage::from_raw(512, 512, rgba) else { return };
    let mut tiff = std::io::Cursor::new(Vec::new());
    if img.write_to(&mut tiff, image::ImageFormat::Tiff).is_err() {
        return;
    }
    let tiff = tiff.into_inner();
    unsafe {
        let send_cls_data: unsafe extern "C" fn(Id, Sel, *const c_void, usize) -> Id = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_id: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_with: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_set: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let (data_cls, image_cls, app_cls) = (objc_getClass(c"NSData".as_ptr()), objc_getClass(c"NSImage".as_ptr()), objc_getClass(c"NSApplication".as_ptr()));
        if data_cls.is_null() || image_cls.is_null() || app_cls.is_null() {
            return;
        }
        let data = send_cls_data(data_cls, sel_registerName(c"dataWithBytes:length:".as_ptr()), tiff.as_ptr() as *const c_void, tiff.len());
        if data.is_null() {
            return;
        }
        let alloc = send_id(image_cls, sel_registerName(c"alloc".as_ptr()));
        let image = send_with(alloc, sel_registerName(c"initWithData:".as_ptr()), data);
        let app = send_id(app_cls, sel_registerName(c"sharedApplication".as_ptr()));
        if !image.is_null() && !app.is_null() {
            send_set(app, sel_registerName(c"setApplicationIconImage:".as_ptr()), image);
        }
    }
}

#[cfg(test)]
mod tests {
    /// packaging/ipados/AppIcon-1024.png and AppIcon-Dark-1024.png (the iPhone and iPad icon,
    /// light and dark) are the app's current icon. After changing assets/yadesign-icon.svg, write
    /// them again: `YADesign --write-icons <carpeta>` and copy its yadesign-ios-1024.png and
    /// yadesign-ios-dark-1024.png there.
    #[test]
    fn ios_icon_is_the_current_one() {
        for (dark, file) in [(false, "packaging/ipados/AppIcon-1024.png"), (true, "packaging/ipados/AppIcon-Dark-1024.png")] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
            let kept = image::open(&path).expect(file).to_rgb8();
            assert_eq!(kept.dimensions(), (1024, 1024));
            let now = super::ios_icon_rgb(1024, dark).unwrap();
            let diff: u64 = kept.as_raw().iter().zip(&now).map(|(a, b)| a.abs_diff(*b) as u64).sum();
            let mean = diff as f64 / now.len() as f64;
            assert!(mean < 0.5, "{file} no es el icono actual (diferencia media {mean:.2}): escríbelo otra vez con --write-icons");
            // Nothing black in its corners (iOS rounds them itself).
            assert!(now[..3].iter().all(|v| *v > 20), "{file}: la esquina no debe quedar negra");
        }
    }

    /// How far a kept picture is from what's drawn now (the mean difference of its RGBA values).
    fn mean_diff(kept: &image::RgbaImage, now: &[u8]) -> f64 {
        let diff: u64 = kept.as_raw().iter().zip(now).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        diff as f64 / now.len().max(1) as f64
    }

    /// The other icons kept in the sources (2026-12-28) are the current ones: the iPhone and iPad
    /// document icon, the Android launcher icons (and the adaptive icon's layers), the .ico
    /// build.rs puts in YADesign.exe and the layered icon. After changing the drawings, write them
    /// again with `--write-icons <carpeta>` and copy them there.
    #[test]
    fn kept_icons_are_the_current_ones() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = image::open(root.join("packaging/ipados/DocumentIcon-1024.png")).expect("packaging/ipados/DocumentIcon-1024.png").to_rgba8();
        let now = super::rasterize(&super::document_icon_svg(), 1024).unwrap().take_demultiplied();
        let m = mean_diff(&doc, &now);
        assert!(m < 0.5, "DocumentIcon-1024.png no es el icono actual de los documentos ({m:.2})");
        let lib = image::open(root.join("packaging/ipados/LibraryIcon-1024.png")).expect("packaging/ipados/LibraryIcon-1024.png").to_rgba8();
        let now = super::rasterize(super::library_icon_svg_for(false), 1024).unwrap().take_demultiplied();
        let m = mean_diff(&lib, &now);
        assert!(m < 0.5, "LibraryIcon-1024.png no es el icono actual de las librerías ({m:.2})");
        for (folder, px) in super::ANDROID_ICONS {
            let kept = image::open(root.join("mobile/res").join(folder).join("ic_launcher.png")).expect("mobile/res/…/ic_launcher.png").to_rgba8();
            assert_eq!(kept.dimensions(), (px, px));
            let now = super::rasterize(super::APP_ICON_SVG, px).unwrap().take_demultiplied();
            let m = mean_diff(&kept, &now);
            assert!(m < 0.5, "mobile/res/{folder}/ic_launcher.png no es el icono actual ({m:.2})");
            // The adaptive icon's layers (108 dp to the icon's 48), by day and by night.
            let night = folder.replacen("mipmap-", "mipmap-night-", 1);
            for (dir, file, mono, dark) in [(folder.to_string(), "ic_launcher_foreground.png", false, false), (folder.to_string(), "ic_launcher_monochrome.png", true, false), (night.clone(), "ic_launcher_foreground.png", false, true)] {
                let layer = px * 108 / 48;
                let kept = image::open(root.join("mobile/res").join(&dir).join(file)).expect("mobile/res/…/ic_launcher_*.png").to_rgba8();
                let now = super::rasterize(&super::icon_drawing_svg(1024.0 * super::ANDROID_TILE_DP / 108.0, mono, dark), layer).unwrap().take_demultiplied();
                let m = mean_diff(&kept, &now);
                assert!(m < 0.5, "mobile/res/{dir}/{file} no es la capa actual ({m:.2})");
            }
            let kept = image::open(root.join("mobile/res").join(&night).join("ic_launcher.png")).expect("mobile/res/mipmap-night-…/ic_launcher.png").to_rgba8();
            let now = super::rasterize(super::APP_ICON_DARK_SVG, px).unwrap().take_demultiplied();
            let m = mean_diff(&kept, &now);
            assert!(m < 0.5, "mobile/res/{night}/ic_launcher.png no es el icono oscuro actual ({m:.2})");
        }
        let text = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
        assert_eq!(text("mobile/res/mipmap-anydpi-v26/ic_launcher.xml"), super::ANDROID_ADAPTIVE_XML);
        assert_eq!(text("mobile/res/values/ic_launcher_background.xml"), super::android_background_xml(false));
        assert_eq!(text("mobile/res/values-night/ic_launcher_background.xml"), super::android_background_xml(true));
        // The layered icon (macOS and iOS 26: light, dark, tinted and clear).
        assert_eq!(text("assets/YADesign.icon/icon.json"), super::LAYERED_ICON_JSON);
        assert_eq!(text("assets/YADesign.icon/Assets/dibujo.svg"), super::layered_icon_drawing());
        // The .ico's 256-pixel picture (a PNG inside it).
        let ico = std::fs::read(root.join("assets/yadesign.ico")).expect("assets/yadesign.ico");
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let big = (0..count).map(|i| &ico[6 + 16 * i..6 + 16 * (i + 1)]).find(|e| e[0] == 0).expect("una imagen de 256");
        let (len, at) = (u32::from_le_bytes([big[8], big[9], big[10], big[11]]) as usize, u32::from_le_bytes([big[12], big[13], big[14], big[15]]) as usize);
        let kept = image::load_from_memory(&ico[at..at + len]).expect("el PNG del .ico").to_rgba8();
        let now = super::rasterize(super::APP_ICON_SVG, 256).unwrap().take_demultiplied();
        let m = mean_diff(&kept, &now);
        assert!(m < 0.5, "assets/yadesign.ico no es el icono actual ({m:.2})");
    }
}
