//! Inks: the exact percentages colours print with.
//!
//! - Muestras' process colours (Negro, Registro, Cian, Magenta, Amarillo, Rojo, Verde, Azul,
//!   Naranja and, in a CMYK document, the others too) are defined in inks; their screen colour
//!   comes from the document's CMYK profile. Older documents' get their inks when they open.
//! - A swatch added in a CMYK document keeps the inks it was typed with, or whole percentages
//!   worked out through the profile (its colour then comes from them), and is named after them.
//! - The definitions typed in the colour editor go into the document in front every frame, and
//!   those of colours pasted from another document go with it when it is saved.
//! - Pictures of pages in CMYK (TIFF and JPEG): each plate drawn with every colour's exact inks
//!   (colormgmt.rs `plates`), pictures through the profile, the profile embedded.
//! - Its checks for the self test, and YADESIGN_TEST=tintas… for screenshots.

use crate::colorui::ColorModel;
use crate::model::*;
use crate::text::FontDb;
use std::collections::HashSet;

/// The CMYK profile a document's inks go through: a CMYK document's own, else its CMYK working
/// space, else the usual printing condition.
pub fn ink_profile(doc: &Document) -> Option<String> {
    if doc.color_mode == ColorMode::Cmyk {
        doc.profile.clone().or_else(crate::icc::default_cmyk)
    } else {
        doc.color_mgmt.cmyk.clone().or_else(crate::icc::default_cmyk)
    }
}

/// A colour defined in inks for `doc`: its colour is what its profile prints them as.
pub fn ink_def(doc: &Document, cmyk: [f32; 4], registration: bool) -> ColorDef {
    let rgba = crate::colormgmt::cmyk_to_rgb_in(ink_profile(doc).as_deref(), cmyk);
    ColorDef { rgba, cmyk, hsb: rgba.to_hsv(), lab: crate::colormgmt::rgb_to_lab(rgba), typed: Some(ColorModel::Cmyk), registration }
}

/// Keeps a definition in the document (and makes it known) at a colour of its own (a float step
/// away when its colour already means other inks); returns that colour.
pub fn add_def(doc: &mut Document, d: ColorDef) -> Rgba {
    crate::colormgmt::load_defs(&doc.color_defs);
    let rgba = crate::colormgmt::free_color(&d);
    put_def(doc, ColorDef { rgba, ..d });
    rgba
}

/// Keeps a definition in the document at its own colour (what is painted with it prints so).
fn put_def(doc: &mut Document, d: ColorDef) {
    let key = crate::colormgmt::def_key(d.rgba);
    doc.color_defs.retain(|x| crate::colormgmt::def_key(x.rgba) != key);
    doc.color_defs.push(d);
    crate::colormgmt::load_defs(&[d]);
}

/// The inks a default swatch is made of (in a CMYK document the others too), and whether it is
/// the registration colour.
fn default_inks(name: &str, cmyk_doc: bool) -> Option<([f32; 4], bool)> {
    PROCESS_SWATCHES.iter().find(|(n, _)| *n == name).map(|(_, k)| (*k, name == "Registro")).or_else(|| if cmyk_doc { OTHER_SWATCHES.iter().find(|(n, _, _)| *n == name).map(|(_, _, k)| (*k, false)) } else { None })
}

/// A new document's default swatches with their exact inks, shown as its profile prints them.
pub fn define_defaults(doc: &mut Document) {
    let cmyk_doc = doc.color_mode == ColorMode::Cmyk;
    for i in 0..doc.swatches.len() {
        let name = doc.swatches[i].name.clone();
        let Some((k, reg)) = default_inks(&name, cmyk_doc) else { continue };
        let d = ink_def(doc, k, reg);
        let c = add_def(doc, d);
        let s = &mut doc.swatches[i];
        s.color = c;
        s.cmyk = true;
    }
}

/// The colours the default process swatches had before they were defined in inks.
const OLD_DEFAULTS: [(&str, u32); 9] = [("[Negro]", 0x000000), ("Registro", 0x1A1A1A), ("Cian", 0x00A0E3), ("Magenta", 0xE4007C), ("Amarillo", 0xFFED00), ("Rojo", 0xE30613), ("Verde", 0x009640), ("Azul", 0x312783), ("Naranja", 0xF39200)];

/// The inks in a swatch name such as «C12 M85 Y0 K3» (0..1 each).
pub fn parse_inks(name: &str) -> Option<[f32; 4]> {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.len() != 4 {
        return None;
    }
    let mut v = [0f32; 4];
    for (i, (p, l)) in parts.iter().zip(['C', 'M', 'Y', 'K']).enumerate() {
        let n: f32 = p.strip_prefix(l)?.replace(',', ".").parse().ok()?;
        if !(0.0..=100.0).contains(&n) {
            return None;
        }
        v[i] = n / 100.0;
    }
    Some(v)
}

/// A document made before swatches were defined in inks: its default process swatches (and the
/// CMYK swatches named after their inks) get exactly those inks, and so does what is painted with
/// them.
pub fn upgrade(doc: &mut Document) {
    crate::colormgmt::load_defs(&doc.color_defs);
    for i in 0..doc.swatches.len() {
        let s = doc.swatches[i].clone();
        let key = crate::colormgmt::def_key(s.color);
        if s.color.a <= 0.0 || doc.color_defs.iter().any(|d| crate::colormgmt::def_key(d.rgba) == key) {
            continue;
        }
        let old = OLD_DEFAULTS.iter().zip(PROCESS_SWATCHES.iter()).find(|((n, h), _)| *n == s.name && Rgba::hex(*h) == s.color.with_a(1.0)).map(|(_, (_, k))| *k);
        if let Some(k) = old {
            let reg = s.name == "Registro";
            if crate::colormgmt::is_black(s.color) {
                // Plain black keeps its own meaning (black ink alone in a CMYK document): the
                // swatch gets a colour of its own.
                let d = ink_def(doc, k, reg);
                let c = add_def(doc, d);
                doc.swatches[i].color = c;
            } else {
                put_def(doc, ColorDef { rgba: s.color.with_a(1.0), cmyk: k, hsb: s.color.to_hsv(), lab: crate::colormgmt::rgb_to_lab(s.color), typed: Some(ColorModel::Cmyk), registration: reg });
            }
            continue;
        }
        // In a CMYK document the other default colours are their inks too.
        let other = OTHER_SWATCHES.iter().find(|(n, h, _)| *n == s.name && Rgba::hex(*h) == s.color.with_a(1.0)).map(|(_, _, k)| *k).filter(|_| doc.color_mode == ColorMode::Cmyk);
        let named = if s.cmyk && !s.spot { parse_inks(&s.name) } else { None };
        if let Some(k) = other.or(named) {
            put_def(doc, ColorDef { rgba: s.color.with_a(1.0), cmyk: k, hsb: s.color.to_hsv(), lab: crate::colormgmt::rgb_to_lab(s.color), typed: Some(ColorModel::Cmyk), registration: false });
            doc.swatches[i].cmyk = true;
        }
    }
}

/// Every frame: the colours defined in the colour editor go into the document in front exactly as
/// typed, and the document's own become known.
pub fn sync_frame(doc: Option<&mut Document>) {
    let defs = crate::colormgmt::take_new_defs();
    let Some(doc) = doc else { return };
    if !defs.is_empty() {
        for d in defs {
            let key = crate::colormgmt::def_key(d.rgba);
            doc.color_defs.retain(|x| crate::colormgmt::def_key(x.rgba) != key);
            doc.color_defs.push(d);
        }
        // The oldest go (the swatches' stay).
        let keep: HashSet<[u32; 3]> = doc.swatches.iter().map(|s| crate::colormgmt::def_key(s.color)).collect();
        while doc.color_defs.len() > 600 {
            match doc.color_defs.iter().position(|d| !keep.contains(&crate::colormgmt::def_key(d.rgba))) {
                Some(i) => {
                    doc.color_defs.remove(i);
                }
                None => break,
            }
        }
    }
    crate::colormgmt::load_defs(&doc.color_defs);
}

/// Every colour anywhere in a document, by key (shapes, text, styles, charts, tables...).
fn used_colors(doc: &Document) -> HashSet<[u32; 3]> {
    fn walk(v: &serde_json::Value, out: &mut HashSet<[u32; 3]>) {
        match v {
            serde_json::Value::Object(m) => {
                if m.len() == 4 {
                    let f = |k: &str| m.get(k).and_then(|x| x.as_f64()).map(|x| x as f32);
                    if let (Some(r), Some(g), Some(b), Some(_)) = (f("r"), f("g"), f("b"), f("a")) {
                        out.insert(crate::colormgmt::def_key(Rgba { r, g, b, a: 1.0 }));
                        return;
                    }
                }
                for x in m.values() {
                    walk(x, out);
                }
            }
            serde_json::Value::Array(a) => {
                for x in a {
                    walk(x, out);
                }
            }
            _ => {}
        }
    }
    let mut out = HashSet::new();
    if let Ok(v) = serde_json::to_value(doc) {
        walk(&v, &mut out);
    }
    out
}

/// The definitions of colours a document uses that it doesn't keep yet (pasted from another
/// document, typed while another was in front): they go with it when it is saved.
pub fn unsaved_defs(doc: &Document) -> Vec<ColorDef> {
    let own: HashSet<[u32; 3]> = doc.color_defs.iter().map(|d| crate::colormgmt::def_key(d.rgba)).collect();
    let extra: Vec<ColorDef> = crate::colormgmt::all_defs().into_iter().filter(|d| !own.contains(&crate::colormgmt::def_key(d.rgba))).collect();
    if extra.is_empty() {
        return vec![];
    }
    let used = used_colors(doc);
    extra.into_iter().filter(|d| used.contains(&crate::colormgmt::def_key(d.rgba))).collect()
}

/// One ink percentage as Muestras shows it: whole, or with its tenth when it has one.
fn pct(v: f32) -> String {
    let p = (v * 1000.0).round() / 10.0;
    if (p - p.round()).abs() < 0.05 {
        format!("{:.0}", p)
    } else {
        format!("{p:.1}")
    }
}

/// Inks as a swatch name: «C0 M50 Y100 K0».
pub fn inks_name(v: [f32; 4]) -> String {
    format!("C{} M{} Y{} K{}", pct(v[0]), pct(v[1]), pct(v[2]), pct(v[3]))
}

/// A colour's inks as Muestras and its tips show them (exactly as defined).
pub fn values_text(c: Rgba) -> String {
    if crate::colormgmt::defined(c).is_some_and(|d| d.registration) {
        return "C100 M100 Y100 K100 · todas las planchas".into();
    }
    inks_name(crate::colormgmt::rgb_to_cmyk(c))
}

/// The inks a new swatch of colour `c` gets in a CMYK document: those it was defined with, or
/// whole percentages worked out through the profile.
fn swatch_inks(c: Rgba) -> [f32; 4] {
    match crate::colormgmt::defined_inks(c) {
        Some(i) => i.cmyk(),
        None => crate::colormgmt::rgb_to_cmyk(c).map(|v| (v.clamp(0.0, 1.0) * 100.0).round() / 100.0),
    }
}

/// Whether Muestras has colour `c` already (in a CMYK document: a swatch with its inks).
pub fn has_swatch(doc: &Document, c: Rgba) -> bool {
    let c = c.with_a(1.0);
    if doc.swatches.iter().any(|s| s.color.with_a(1.0) == c) {
        return true;
    }
    if doc.color_mode != ColorMode::Cmyk {
        return false;
    }
    let k = swatch_inks(c);
    doc.swatches.iter().any(|s| !s.spot && s.color.a > 0.0 && crate::colormgmt::defined_inks(s.color).is_some_and(|i| i.cmyk() == k && i != crate::colormgmt::Inks::Registration))
}

/// Keeps colour `c` among the document's swatches: in a CMYK document with the inks it was typed
/// with, or whole percentages worked out through the profile (its colour then comes from them),
/// named after them; elsewhere named after its Hex. False when it's there already.
pub fn add_swatch(doc: &mut Document, c: Rgba) -> bool {
    let c = c.with_a(1.0);
    if has_swatch(doc, c) {
        return false;
    }
    if doc.color_mode != ColorMode::Cmyk {
        doc.swatches.push(Swatch { name: format!("#{}", c.to_hex()), color: c, cmyk: false, spot: false });
        return true;
    }
    let inks = swatch_inks(c);
    let color = if crate::colormgmt::defined_inks(c).is_some() {
        c
    } else {
        let d = ink_def(doc, inks, false);
        add_def(doc, d)
    };
    doc.swatches.push(Swatch { name: inks_name(inks), color, cmyk: true, spot: false });
    true
}

/// Colours as the vector formats written from the SVG take them (EPS, PS, CDR, CMX in CMYK): a
/// colour defined in inks as exactly those (the registration colour all four), plain black as
/// black ink alone, white as none, any other through the document's profile.
pub fn cmyk_fn(doc: &Document) -> crate::vecexport::CmykFn {
    use std::collections::HashMap;
    let rgb8 = |c: Rgba| -> [u8; 3] {
        let [r, g, b, _] = c.to_u8();
        [r, g, b]
    };
    let mut table: HashMap<[u8; 3], [f32; 4]> = HashMap::new();
    let cmyk_doc = doc.color_mode == ColorMode::Cmyk;
    for d in doc.color_defs.iter().copied().chain(crate::colormgmt::all_defs()) {
        let inks = if d.registration {
            Some([1.0; 4])
        } else if crate::colormgmt::in_inks(&d) || cmyk_doc {
            Some(d.cmyk)
        } else {
            None
        };
        if let Some(v) = inks {
            table.entry(rgb8(d.rgba)).or_insert(v);
        }
    }
    let cache = std::sync::Mutex::new(table);
    std::sync::Arc::new(move |c: [f32; 3]| {
        let col = Rgba { r: c[0], g: c[1], b: c[2], a: 1.0 };
        let key = rgb8(col);
        if let Some(v) = cache.lock().ok().and_then(|t| t.get(&key).copied()) {
            return v;
        }
        let v = crate::colormgmt::print_inks(col).map(|i| i.cmyk()).unwrap_or_else(|| crate::colormgmt::profile_cmyk(col));
        if let Ok(mut t) = cache.lock() {
            t.insert(key, v);
        }
        v
    })
}

// ---------------------------------------------------------------------------------------------
// Pictures in CMYK

/// Whether an export writes CMYK pixels (TIFF and JPEG with «CMYK» chosen).
pub fn cmyk_raster(st: &crate::dialogs::ExportState) -> bool {
    st.img.cmyk && matches!(st.kind, crate::menus::ExportKind::Tiff | crate::menus::ExportKind::Jpeg)
}

/// A page as CMYK pixels (4 a pixel, 255 full ink) at `dpi` over white paper: its plates drawn
/// with each colour's exact inks, pictures through the document's profile.
pub fn page_cmyk(tab: &crate::app::DocTab, fonts: &FontDb, i: usize, dpi: f64) -> Option<(u32, u32, Vec<u8>)> {
    let page = tab.doc.pages.get(i)?;
    crate::colormgmt::with_doc(&tab.doc, || {
        let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(tab.doc.page_number(i))), grid: None, stitches: false };
        let (cmy, k) = crate::colormgmt::plates(|| crate::render::render_page_image(&ctx, page, dpi / 72.0, true));
        let (cmy, k) = (cmy?, k?);
        Some((cmy.width(), cmy.height(), crate::colormgmt::cmyk_of_plates(&cmy, &k)))
    })
}

/// Writes a TIFF or JPEG export in CMYK: one file a page.
pub fn export_cmyk(tab: &crate::app::DocTab, fonts: &FontDb, st: &crate::dialogs::ExportState, path: &std::path::Path) -> Result<usize, String> {
    let pages: Vec<usize> = if st.all_pages { (0..tab.doc.pages.len()).collect() } else { vec![st.page.min(tab.doc.pages.len().saturating_sub(1))] };
    let many = pages.len() > 1;
    let icc = ink_profile(&tab.doc).and_then(|n| crate::icc::bytes(&n));
    for (k, &i) in pages.iter().enumerate() {
        let (w, h, px) = page_cmyk(tab, fonts, i, st.dpi).ok_or("Lienzo vacío")?;
        let data = match st.kind {
            crate::menus::ExportKind::Jpeg => cmyk_jpeg(w, h, &px, st.quality, icc.as_deref())?,
            _ => cmyk_tiff(w, h, &px, st.dpi, st.img.tiff, icc.as_deref())?,
        };
        let out = if many {
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let ext = path.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            path.with_file_name(format!("{stem}-{}.{ext}", k + 1))
        } else {
            path.to_path_buf()
        };
        std::fs::write(out, data).map_err(|e| e.to_string())?;
    }
    Ok(pages.len())
}

/// A printed sheet's pages as plates with each colour's exact inks (Imprimir ▸ separations): the
/// drawings of the cyan, magenta and yellow plates and of the black one, and the pages' areas
/// on the sheet (pixels).
pub struct SheetPlates {
    cmy: tiny_skia::Pixmap,
    k: tiny_skia::Pixmap,
    areas: Vec<(u32, u32, u32, u32)>,
}

/// Draws a sheet (`draw`, over white paper) as its plates; `shows` are its pages' areas in
/// points, `k` pixels a point.
pub fn sheet_plates(doc: &Document, mut draw: impl FnMut() -> Option<tiny_skia::Pixmap>, shows: &[kurbo::Rect], k: f64) -> Option<SheetPlates> {
    let (cmy, kk) = crate::colormgmt::with_doc(doc, || crate::colormgmt::plates(&mut draw));
    let (cmy, kk) = (cmy?, kk?);
    let areas = shows
        .iter()
        .map(|r| {
            let (x0, y0) = ((r.x0 * k).round().max(0.0), (r.y0 * k).round().max(0.0));
            let (x1, y1) = ((r.x1 * k).round().max(x0), (r.y1 * k).round().max(y0));
            (x0 as u32, y0 as u32, x1 as u32, y1 as u32)
        })
        .collect();
    Some(SheetPlates { cmy, k: kk, areas })
}

/// Plate `plate` (0 cyan, 1 magenta, 2 yellow, 3 black) of a separated sheet (dark where the ink
/// goes) with its pages' areas from the exact drawings; the marks round them stay as they are.
pub fn exact_plate(sep: &mut tiny_skia::Pixmap, plate: usize, p: Option<&SheetPlates>) {
    let Some(p) = p else { return };
    let (w, h) = (sep.width(), sep.height());
    let src = if plate == 3 { &p.k } else { &p.cmy };
    if src.width() != w || src.height() != h || plate > 3 {
        return;
    }
    let from = src.pixels();
    let to = sep.pixels_mut();
    for &(x0, y0, x1, y1) in &p.areas {
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                let i = (y * w + x) as usize;
                let s = from[i];
                let v = match plate {
                    1 => s.green(),
                    2 => s.blue(),
                    _ => s.red(),
                };
                // Over the paper: what isn't covered has no ink.
                let light = (v as u32 + 255 - s.alpha() as u32).min(255) as u8;
                to[i] = tiny_skia::PremultipliedColorU8::from_rgba(light, light, light, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
            }
        }
    }
}

/// A tag's bytes of TIFF type UNDEFINED (the colour profile's).
struct Undefined<'a>(&'a [u8]);

impl tiff::encoder::TiffValue for Undefined<'_> {
    const BYTE_LEN: u8 = 1;
    const FIELD_TYPE: tiff::tags::Type = tiff::tags::Type::UNDEFINED;
    fn count(&self) -> usize {
        self.0.len()
    }
    fn data(&self) -> std::borrow::Cow<'_, [u8]> {
        std::borrow::Cow::Borrowed(self.0)
    }
}

/// A CMYK TIFF (0 is no ink, as the format has it), with its resolution and colour profile.
pub fn cmyk_tiff(w: u32, h: u32, cmyk: &[u8], dpi: f64, c: crate::imgformats::TiffCompression, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    use crate::imgformats::TiffCompression;
    use tiff::encoder::{colortype, Compression, DeflateLevel, Predictor, Rational, TiffEncoder};
    use tiff::tags::{ResolutionUnit, Tag};
    let (compression, predictor) = match c {
        TiffCompression::None => (Compression::Uncompressed, Predictor::None),
        TiffCompression::Lzw => (Compression::Lzw, Predictor::Horizontal),
        TiffCompression::Deflate => (Compression::Deflate(DeflateLevel::Balanced), Predictor::Horizontal),
        TiffCompression::PackBits => (Compression::Packbits, Predictor::None),
    };
    let res = Rational { n: (dpi.max(1.0) * 100.0).round() as u32, d: 100 };
    let mut cur = std::io::Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut cur).map_err(|e| e.to_string())?.with_compression(compression).with_predictor(predictor);
        let mut img = enc.new_image::<colortype::CMYK8>(w, h).map_err(|e| e.to_string())?;
        // Ink set (tag 332) 1: cyan, magenta, yellow and black.
        img.encoder().write_tag(Tag::Unknown(332), 1u16).map_err(|e| e.to_string())?;
        if let Some(p) = icc {
            img.encoder().write_tag(Tag::IccProfile, Undefined(p)).map_err(|e| e.to_string())?;
        }
        img.resolution(ResolutionUnit::Inch, res);
        img.write_data(cmyk).map_err(|e| e.to_string())?;
    }
    Ok(cur.into_inner())
}

/// A JPEG's parts this needs: its quantization table, its Huffman tables (class, id, the rest),
/// its restart interval, the tables its scan uses and the scan's coded data.
struct Gray {
    quant: Vec<u8>,
    huff: Vec<(u8, u8, Vec<u8>)>,
    restart: Option<Vec<u8>>,
    dc: u8,
    ac: u8,
    data: Vec<u8>,
}

/// The parts of a baseline greyscale JPEG.
fn gray_parts(b: &[u8]) -> Option<Gray> {
    if b.get(0..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    let mut quants: Vec<(u8, Vec<u8>)> = vec![];
    let mut huff = vec![];
    let mut restart = None;
    let mut tq = 0u8;
    loop {
        while *b.get(i)? == 0xFF && *b.get(i + 1)? == 0xFF {
            i += 1;
        }
        if *b.get(i)? != 0xFF {
            return None;
        }
        let m = *b.get(i + 1)?;
        i += 2;
        let len = u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize;
        let p = b.get(i + 2..i + len)?;
        i += len;
        match m {
            0xDB => {
                let mut j = 0;
                while j < p.len() {
                    let (pq, id) = (p[j] >> 4, p[j] & 15);
                    let n = if pq == 0 { 64 } else { 128 };
                    quants.push((id, p.get(j..j + 1 + n)?.to_vec()));
                    j += 1 + n;
                }
            }
            0xC4 => {
                let mut j = 0;
                while j < p.len() {
                    let (class, id) = (p[j] >> 4, p[j] & 15);
                    let counts = p.get(j + 1..j + 17)?;
                    let n: usize = counts.iter().map(|&c| c as usize).sum();
                    huff.push((class, id, p.get(j + 1..j + 17 + n)?.to_vec()));
                    j += 17 + n;
                }
            }
            0xDD => restart = Some(p.to_vec()),
            0xC0 => {
                // One component: its quantization table.
                if *p.get(5)? != 1 {
                    return None;
                }
                tq = *p.get(8)?;
            }
            0xC1..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDA => {
                let td_ta = *p.get(2)?;
                let start = i;
                let mut j = i;
                while j + 1 < b.len() {
                    if b[j] == 0xFF && b[j + 1] != 0x00 && !(0xD0..=0xD7).contains(&b[j + 1]) {
                        break;
                    }
                    j += if b[j] == 0xFF { 2 } else { 1 };
                }
                let quant = quants.into_iter().find(|(id, _)| *id == tq).map(|(_, t)| t)?;
                return Some(Gray { quant, huff, restart, dc: td_ta >> 4, ac: td_ta & 15, data: b[start..j].to_vec() });
            }
            _ => {}
        }
    }
}

/// A CMYK JPEG as print apps write them (the inks stored inverted, 255 for no ink, under the
/// marker that says so), made from one greyscale JPEG an ink at the same quality: their tables
/// and scans become the four components of one baseline picture, one scan each.
pub fn cmyk_jpeg(w: u32, h: u32, cmyk: &[u8], quality: u8, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    if w > 65535 || h > 65535 {
        return Err("JPEG admite como mucho 65 535 píxeles de lado".into());
    }
    let mut parts = vec![];
    for ch in 0..4 {
        let plane: Vec<u8> = cmyk.chunks_exact(4).map(|p| 255 - p[ch]).collect();
        let mut buf = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100)).encode(&plane, w, h, image::ExtendedColorType::L8).map_err(|e| e.to_string())?;
        parts.push(gray_parts(&buf).ok_or("JPEG: no se pudo leer la plancha")?);
    }
    let seg = |out: &mut Vec<u8>, marker: u8, payload: &[u8]| {
        out.extend_from_slice(&[0xFF, marker]);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(payload);
    };
    let mut out = vec![0xFF, 0xD8];
    // The inks' marker: CMYK as stored (no colour transform).
    seg(&mut out, 0xEE, b"Adobe\x00\x64\x00\x00\x00\x00\x00");
    if let Some(p) = icc {
        let chunks: Vec<&[u8]> = p.chunks(65_000).collect();
        for (n, c) in chunks.iter().enumerate() {
            let mut payload = b"ICC_PROFILE\0".to_vec();
            payload.extend_from_slice(&[(n + 1) as u8, chunks.len() as u8]);
            payload.extend_from_slice(c);
            seg(&mut out, 0xE2, &payload);
        }
    }
    // Each ink's quantization table, as table 0..3.
    for (i, p) in parts.iter().enumerate() {
        let mut t = p.quant.clone();
        t[0] = (t[0] & 0xF0) | i as u8;
        seg(&mut out, 0xDB, &t);
    }
    let mut sof = vec![8];
    sof.extend_from_slice(&(h as u16).to_be_bytes());
    sof.extend_from_slice(&(w as u16).to_be_bytes());
    sof.push(4);
    for i in 0..4u8 {
        sof.extend_from_slice(&[i + 1, 0x11, i]);
    }
    seg(&mut out, 0xC0, &sof);
    if let Some(r) = &parts[0].restart {
        seg(&mut out, 0xDD, r);
    }
    for (i, p) in parts.iter().enumerate() {
        // This ink's Huffman tables as tables 0, then its scan.
        let mut dht = vec![];
        for (class, id) in [(0u8, p.dc), (1u8, p.ac)] {
            let (_, _, t) = p.huff.iter().find(|(c, d, _)| *c == class && *d == id).ok_or("JPEG: faltan tablas")?;
            dht.push(class << 4);
            dht.extend_from_slice(t);
        }
        seg(&mut out, 0xC4, &dht);
        seg(&mut out, 0xDA, &[1, i as u8 + 1, 0x00, 0, 63, 0]);
        out.extend_from_slice(&p.data);
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Checks

/// A new A4 document in `mode` with the usual profile.
fn test_doc(mode: ColorMode) -> Document {
    crate::sample::new_document(&crate::sample::NewDoc {
        title: "Tintas".into(),
        kind: DocKind::Layout,
        w: 595.0,
        h: 842.0,
        pages: 1,
        facing: false,
        margins: 36.0,
        columns: 1,
        gutter: 12.0,
        bleed: 9.0,
        dpi: 300.0,
        unit: Unit::Mm,
        color: mode,
        profile: None,
        transparent: false,
    })
}

/// A swatch's colour by name.
fn swatch(doc: &Document, name: &str) -> Option<Rgba> {
    doc.swatches.iter().find(|s| s.name == name).map(|s| s.color)
}

/// A square of `fill` at (x, y) on the first page.
fn square(doc: &mut Document, name: &str, x: f64, y: f64, side: f64, fill: Rgba) -> u64 {
    let n = crate::sample::shape_node(doc, name, Geom::Rect { w: side, h: side, r: 0.0, rc: None, ck: None }, x, y, Paint::Solid(fill), StrokeStyle::default());
    let id = n.id;
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(n);
    }
    id
}

/// Every stream of a PDF, inflated when it is compressed: its dictionary and its bytes.
fn pdf_streams(pdf: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(p) = pdf[i..].windows(7).position(|w| w == b"stream\n") {
        let at = i + p;
        let dict_start = pdf[..at].windows(2).rposition(|w| w == b"<<").unwrap_or(0);
        let dict = String::from_utf8_lossy(&pdf[dict_start..at]).to_string();
        let data_start = at + 7;
        let Some(end) = pdf[data_start..].windows(10).position(|w| w == b"\nendstream") else { break };
        let raw = &pdf[data_start..data_start + end];
        let data = if dict.contains("/FlateDecode") { miniz_oxide::inflate::decompress_to_vec_zlib(raw).unwrap_or_default() } else { raw.to_vec() };
        out.push((dict, data));
        i = data_start + end + 10;
    }
    out
}

/// The text of every stream of a PDF and of its objects, together.
fn pdf_text(pdf: &[u8]) -> String {
    let mut s = String::from_utf8_lossy(pdf).to_string();
    for (_, d) in pdf_streams(pdf) {
        s.push('\n');
        s.push_str(&String::from_utf8_lossy(&d));
    }
    s
}

/// The self test's checks: swatches' exact inks, PDF operators, save and open, TIFF and JPEG in
/// CMYK, the colour editor and the screen.
pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut r: Vec<(String, bool)> = vec![];
    let dir = std::env::temp_dir().join("yadesign-selftest");
    let _ = std::fs::create_dir_all(&dir);
    let has_profile = crate::icc::default_cmyk().is_some();
    // 1. Muestras: each process colour's stored inks, exactly, in a CMYK and an RGB document.
    let want: [(&str, [f32; 4], bool); 9] = [
        ("[Negro]", [0.0, 0.0, 0.0, 1.0], false),
        ("Registro", [1.0, 1.0, 1.0, 1.0], true),
        ("Cian", [1.0, 0.0, 0.0, 0.0], false),
        ("Magenta", [0.0, 1.0, 0.0, 0.0], false),
        ("Amarillo", [0.0, 0.0, 1.0, 0.0], false),
        ("Rojo", [0.0, 1.0, 1.0, 0.0], false),
        ("Verde", [1.0, 0.0, 1.0, 0.0], false),
        ("Azul", [1.0, 1.0, 0.0, 0.0], false),
        ("Naranja", [0.0, 0.5, 1.0, 0.0], false),
    ];
    let mut doc = test_doc(ColorMode::Cmyk);
    let rgb_doc = test_doc(ColorMode::Rgb);
    let mut report = vec![];
    let mut all = true;
    for d in [&doc, &rgb_doc] {
        crate::colormgmt::with_doc(d, || {
            for (name, k, reg) in want {
                let c = swatch(d, name);
                let def = c.and_then(|c| d.color_defs.iter().find(|x| crate::colormgmt::def_key(x.rgba) == crate::colormgmt::def_key(c)).copied());
                let ok = def.is_some_and(|x| x.cmyk == k && x.registration == reg && x.typed == Some(ColorModel::Cmyk)) && c.is_some_and(|c| crate::colormgmt::rgb_to_cmyk(c) == k);
                if d.color_mode == ColorMode::Cmyk {
                    report.push(format!("{name} {}", c.map(values_text).unwrap_or_default()));
                }
                all &= ok;
            }
            // The others, in a CMYK document, in whole percentages.
            if d.color_mode == ColorMode::Cmyk {
                for (name, _, k) in OTHER_SWATCHES {
                    all &= swatch(d, name).is_some_and(|c| crate::colormgmt::rgb_to_cmyk(c) == k && k.iter().all(|v| ((v * 100.0) - (v * 100.0).round()).abs() < 1e-4));
                }
            }
        });
    }
    r.push((format!("muestras con sus tintas exactas ({})", report.join(" · ")), all));
    // 2. Their colour on screen comes from the profile (never the other way round).
    let from_profile = crate::colormgmt::with_doc(&doc, || {
        let prof = ink_profile(&doc);
        want.iter().all(|(name, k, _)| {
            let Some(c) = swatch(&doc, name) else { return false };
            let p = crate::colormgmt::cmyk_to_rgb_in(prof.as_deref(), *k);
            (c.r - p.r).abs() < 1.5 / 255.0 && (c.g - p.g).abs() < 1.5 / 255.0 && (c.b - p.b).abs() < 1.5 / 255.0
        }) && (!has_profile || swatch(&doc, "Cian").is_some_and(|c| c != Rgba::from_cmyk([1.0, 0.0, 0.0, 0.0])))
    });
    r.push(("muestras: su color en pantalla sale del perfil del documento".into(), from_profile));
    // 3. PDF: exact process operators, registration on every plate, spot inks, plain black.
    let naranja = swatch(&doc, "Naranja").unwrap_or(Rgba::BLACK);
    let registro = swatch(&doc, "Registro").unwrap_or(Rgba::BLACK);
    let cian = swatch(&doc, "Cian").unwrap_or(Rgba::BLACK);
    let ink = Rgba::hex(0x00A86B);
    doc.swatches.push(Swatch { name: "Verde de marca".into(), color: ink, cmyk: true, spot: true });
    square(&mut doc, "Naranja", 40.0, 40.0, 100.0, naranja);
    square(&mut doc, "Registro", 160.0, 40.0, 30.0, registro);
    square(&mut doc, "Cian", 200.0, 40.0, 60.0, cian);
    let k100 = square(&mut doc, "Negro", 40.0, 200.0, 100.0, Rgba::BLACK);
    square(&mut doc, "Tinta plana", 160.0, 200.0, 60.0, ink);
    square(&mut doc, "Matiz", 240.0, 200.0, 60.0, crate::spot::tint(ink, 0.4));
    let mut tab = crate::app::DocTab::new(doc.clone(), None);
    tab.relayout(fonts);
    let pdf = crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None);
    let text = pdf_text(&pdf);
    let naranja_ok = text.contains("0 0.5 1 0 k");
    let k_ok = text.contains("0 0 0 1 k") && text.contains("1 0 0 0 k");
    r.push((format!("PDF: Naranja «0 0.5 1 0 k», Cian «1 0 0 0 k» y el negro puro «0 0 0 1 k» ({naranja_ok} {k_ok})"), naranja_ok && k_ok));
    let reg_ok = text.contains("[/Separation /All /DeviceCMYK") && text.contains("/CSReg cs 1 scn");
    r.push(("PDF: Registro en todas las planchas (Separation /All)".into(), reg_ok));
    let spot_ok = text.contains("[/Separation /Verde#20de#20marca /DeviceCMYK") && text.contains("cs 1 scn") && text.contains("cs 0.4 scn");
    r.push(("PDF: la tinta plana como Separation con su alternativa CMYK, y su matiz".into(), spot_ok));
    // 4. Save and open: the values stay.
    let f = dir.join("tintas.pdf");
    let saved = crate::export::save_native(&tab, fonts, &f).is_ok();
    let back = crate::fileio::open_any(&f).ok();
    let kept = back.as_ref().is_some_and(|d| {
        let n = swatch(d, "Naranja");
        n == Some(naranja) && d.color_defs.iter().any(|x| Some(x.rgba) == n && x.cmyk == [0.0, 0.5, 1.0, 0.0]) && d.color_defs.iter().any(|x| x.registration && x.cmyk == [1.0; 4])
    });
    let again = back.map(|d| {
        let mut t = crate::app::DocTab::new(d, None);
        t.relayout(fonts);
        pdf_text(&crate::pdfwrite::vector_pdf(&t, fonts, &[0], None, None)).contains("0 0.5 1 0 k")
    });
    r.push(("guardar y abrir conserva las tintas exactas".into(), saved && kept && again == Some(true)));
    // 5. TIFF in CMYK: the black square only on the black plate, Naranja as M50 Y100.
    let mut st = crate::dialogs::ExportState::new(&tab);
    st.kind = crate::menus::ExportKind::Tiff;
    st.dpi = 72.0;
    st.all_pages = false;
    st.page = 0;
    let tif = dir.join("tintas.tif");
    let wrote = st.img.cmyk && crate::export::export(&tab, fonts, &st, &tif).is_ok();
    let px = std::fs::read(&tif).ok().and_then(|b| {
        let mut dec = tiff::decoder::Decoder::new(std::io::Cursor::new(b)).ok()?;
        let (w, _) = dec.dimensions().ok()?;
        let cmyk = matches!(dec.colortype().ok()?, tiff::ColorType::CMYK(8));
        let tiff::decoder::DecodingResult::U8(v) = dec.read_image().ok()? else { return None };
        let at = |x: usize, y: usize| -> [u8; 4] { let i = (y * w as usize + x) * 4; [v[i], v[i + 1], v[i + 2], v[i + 3]] };
        Some((cmyk, at(90, 250), at(90, 90), at(400, 600)))
    });
    let tiff_ok = wrote && px.is_some_and(|(cmyk, k, n, paper)| cmyk && k == [0, 0, 0, 255] && n[0] == 0 && n[1].abs_diff(128) <= 1 && n[2] == 255 && n[3] == 0 && paper == [0, 0, 0, 0]);
    r.push((format!("TIFF en CMYK: un cuadrado K100 da solo la plancha negra y Naranja M50 Y100 ({px:?})"), tiff_ok));
    // 6. JPEG in CMYK: four components under the inks' marker; read back as colours.
    st.kind = crate::menus::ExportKind::Jpeg;
    st.quality = 95;
    let jpg = dir.join("tintas.jpg");
    let wrote = crate::export::export(&tab, fonts, &st, &jpg).is_ok();
    let bytes = std::fs::read(&jpg).unwrap_or_default();
    // The frame's header found by walking the file's segments (an embedded colour profile can
    // hold the same two bytes anywhere: a printing condition's profile did).
    let sof_components = |b: &[u8]| -> Option<u8> {
        let mut i = 2;
        while i + 4 <= b.len() {
            if b[i] != 0xFF {
                return None;
            }
            let m = b[i + 1];
            if m == 0xC0 || m == 0xC1 || m == 0xC2 {
                return b.get(i + 9).copied();
            }
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            i += 2 + len;
        }
        None
    };
    let marked = bytes.windows(7).any(|w| w == b"Adobe\x00\x64") && sof_components(&bytes) == Some(4);
    let rgb = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok().map(|i| i.to_rgb8());
    let read = rgb.as_ref().map(|i| (i.get_pixel(90, 250).0, i.get_pixel(90, 90).0, i.get_pixel(400, 600).0));
    let jpeg_ok = wrote && marked && read.is_some_and(|(k, n, paper)| k.iter().all(|v| *v < 12) && n[0] > 243 && n[1].abs_diff(128) < 10 && n[2] < 12 && paper.iter().all(|v| *v > 243));
    r.push((format!("JPEG en CMYK: cuatro tintas, negro solo en su plancha ({read:?})"), jpeg_ok));
    // 7. The colour editor's CMYK sliders show exactly what is stored; a colour typed there keeps
    // its inks.
    let editor_ok = crate::colormgmt::with_doc(&doc, || {
        let ctx = eframe::egui::Context::default();
        let typed = crate::colormgmt::define(ColorDef { rgba: crate::colormgmt::cmyk_to_rgb([0.123, 0.456, 0.789, 0.1]), cmyk: [0.123, 0.456, 0.789, 0.1], hsb: [0.0; 3], lab: [0.0; 3], typed: Some(ColorModel::Cmyk), registration: false });
        crate::colorui::cmyk_of(&ctx, naranja) == [0.0, 0.5, 1.0, 0.0] && crate::colorui::cmyk_of(&ctx, registro) == [1.0; 4] && crate::colorui::cmyk_of(&ctx, typed) == [0.123, 0.456, 0.789, 0.1] && crate::colormgmt::rgb_to_cmyk(Rgba::BLACK) == [0.0, 0.0, 0.0, 1.0]
    });
    let _ = crate::colormgmt::take_new_defs();
    r.push(("editor de color: los deslizadores CMYK muestran los valores guardados".into(), editor_ok));
    // 8. The screen: the Lienzo, the chips and the colour editor's tracks show every colour defined
    // in inks (every swatch, one typed to a tenth, plain black) exactly as the profile prints them
    // (within 2 levels); a colour in RGB still shows as it would print.
    let screen = {
        let mut d = test_doc(ColorMode::Cmyk);
        let mut inks: Vec<(String, [f32; 4], Rgba)> = PROCESS_SWATCHES.iter().map(|(n, k)| (*n, *k)).chain(OTHER_SWATCHES.iter().map(|(n, _, k)| (*n, *k))).filter_map(|(n, k)| swatch(&d, n).map(|c| (n.to_string(), k, c))).collect();
        let typed = [0.123, 0.456, 0.789, 0.1];
        let def = ink_def(&d, typed, false);
        let tc = add_def(&mut d, def);
        inks.push(("C12,3 M45,6 Y78,9 K10".into(), typed, tc));
        inks.push(("negro puro".into(), [0.0, 0.0, 0.0, 1.0], Rgba::BLACK));
        let rgb = Rgba::hex(0xFF8000);
        let spot = |i: usize| (20.0 + (i % 4) as f64 * 140.0, 20.0 + (i / 4) as f64 * 140.0);
        for (i, (name, _, c)) in inks.iter().enumerate() {
            square(&mut d, name, spot(i).0, spot(i).1, 100.0, *c);
        }
        let (rx, ry) = spot(inks.len());
        square(&mut d, "RGB", rx, ry, 100.0, rgb);
        let mut t = crate::app::DocTab::new(d, None);
        t.relayout(fonts);
        crate::colormgmt::with_doc(&t.doc, || {
            let v = crate::colormgmt::active();
            let ctx = crate::render::Ctx { doc: &t.doc, fonts, layouts: &t.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(1)), grid: None, stitches: false };
            let mut pm = crate::render::render_page_image(&ctx, &t.doc.pages[0], 1.0, false)?;
            crate::colormgmt::proof_pixmap(&v, &mut pm);
            let level = |c: [f32; 3]| c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as i32);
            let got = |(x, y): (f64, f64)| pm.pixel(x as u32 + 50, y as u32 + 50).map(|p| [p.red() as i32, p.green() as i32, p.blue() as i32]);
            let off = |a: [i32; 3], b: [i32; 3]| a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).max().unwrap_or(0);
            let mut worst = (0, String::new());
            for (i, (name, k, c)) in inks.iter().enumerate() {
                // What the profile prints them as (the view's black point compensation taken in).
                let p = crate::colormgmt::cmyk_to_rgb(*k);
                let want = level(v.lut.as_ref().map(|l| l.compensate([p.r, p.g, p.b])).unwrap_or([p.r, p.g, p.b]));
                let chip = crate::colormgmt::screen(*c);
                let track = crate::colormgmt::screen_inks(*k);
                let lienzo = got(spot(i))?;
                let o = off(lienzo, want).max(off(level([chip.r, chip.g, chip.b]), want)).max(off(level([track.r, track.g, track.b]), want));
                if o >= worst.0 {
                    worst = (o, format!("{name}: Lienzo {lienzo:?}, perfil {want:?}"));
                }
            }
            // A colour in RGB: through the simulation of printing, as before.
            let proofed = v.lut.as_ref().map(|l| level(l.map([rgb.r, rgb.g, rgb.b]))).unwrap_or(level([rgb.r, rgb.g, rgb.b]));
            let rgb_off = off(got((rx, ry))?, proofed);
            Some((worst.0 <= 2 && rgb_off <= 1, worst.0, worst.1, rgb_off))
        })
    };
    r.push((format!("pantalla: el Lienzo, las muestras y el editor enseñan cada color en tintas como lo imprime el perfil ({} colores; peor diferencia {:?})", PROCESS_SWATCHES.len() + OTHER_SWATCHES.len() + 2, screen.as_ref().map(|s| (s.1, s.2.clone(), s.3))), screen.is_some_and(|s| s.0)));
    // 9. Vector formats: EPS in CMYK with the exact inks; SVG with the profile's colours.
    let eps_ok = {
        let mut st = crate::dialogs::ExportState::new(&tab);
        st.kind = crate::menus::ExportKind::Eps;
        st.all_pages = false;
        let f = dir.join("tintas.eps");
        crate::export::export(&tab, fonts, &st, &f).is_ok() && std::fs::read_to_string(&f).is_ok_and(|s| s.contains("0 0.5 1 0 k") && s.contains("0 0 0 1 k"))
    };
    r.push(("EPS en CMYK con las tintas exactas".into(), eps_ok));
    let svg_ok = crate::colormgmt::with_doc(&tab.doc, || {
        let svg = crate::export::svg_page(&tab, 0);
        svg.contains(&format!("#{}", crate::colormgmt::file_rgb(naranja).to_hex()))
    });
    r.push(("SVG con el color que da el perfil".into(), svg_ok));
    // 10. Printed separations: the black square only on the black plate, Naranja half magenta and
    // full yellow.
    let seps = {
        let mut ps = crate::print::PrintState::new(&tab);
        ps.range = 1;
        ps.color = 2;
        ps.halftone = false;
        let sheets = crate::print::compose(fonts, &tab, &ps, 36.0);
        let pl = crate::print::plan(&tab, &ps);
        let trim = pl.sheets.first().and_then(|s| s.cells.first()).map(|c| c.trim).unwrap_or_default();
        let px = |x: f64, y: f64| (((trim.x0 + x * pl.s) * 0.5) as u32, ((trim.y0 + y * pl.s) * 0.5) as u32);
        let at = |plate: &str, (x, y): (u32, u32)| sheets.iter().find(|s| s.3.ends_with(plate)).and_then(|s| s.2.pixel(x, y)).map(|c| c.red()).unwrap_or(1);
        let (kp, np) = (px(90.0, 250.0), px(90.0, 90.0));
        let k_only = [at("Cian", kp), at("Magenta", kp), at("Amarillo", kp), at("Negro", kp)];
        let naranja = [at("Cian", np), at("Magenta", np), at("Amarillo", np), at("Negro", np)];
        (k_only, naranja)
    };
    let seps_ok = seps.0 == [255, 255, 255, 0] && seps.1[0] == 255 && seps.1[1].abs_diff(127) <= 1 && seps.1[2] == 0 && seps.1[3] == 255;
    r.push((format!("imprimir separaciones con las tintas exactas (negro {:?}, naranja {:?})", seps.0, seps.1), seps_ok));
    // A composite print shows Naranja as the screen does (as the profile prints it).
    let composite = {
        let mut ps = crate::print::PrintState::new(&tab);
        ps.range = 1;
        ps.color = 0;
        ps.halftone = false;
        let sheets = crate::print::compose(fonts, &tab, &ps, 36.0);
        let pl = crate::print::plan(&tab, &ps);
        let trim = pl.sheets.first().and_then(|s| s.cells.first()).map(|c| c.trim).unwrap_or_default();
        let (x, y) = (((trim.x0 + 90.0 * pl.s) * 0.5) as u32, ((trim.y0 + 90.0 * pl.s) * 0.5) as u32);
        let got = sheets.first().and_then(|s| s.2.pixel(x, y)).map(|p| [p.red() as i32, p.green() as i32, p.blue() as i32]);
        let want = crate::colormgmt::with_doc(&tab.doc, || crate::colormgmt::screen(naranja).to_u8()).map(|v| v as i32);
        (got, [want[0], want[1], want[2]])
    };
    let composite_ok = composite.0.is_some_and(|g| g.iter().zip(composite.1.iter()).all(|(a, b)| (a - b).abs() <= 2));
    r.push((format!("imprimir en compuesto: Naranja como en pantalla ({:?} y {:?})", composite.0, composite.1), composite_ok));
    // 11. PDF in CMYK: a drop shadow under an object that stays vectors goes in inks (plain black:
    // black ink alone); the object keeps its exact inks.
    let shadow = {
        let mut d = test_doc(ColorMode::Cmyk);
        let n = swatch(&d, "Naranja").unwrap_or(Rgba::BLACK);
        let id = square(&mut d, "Con sombra", 100.0, 100.0, 100.0, n);
        if let Some(node) = d.pages[0].layers.first_mut().and_then(|l| l.children.iter_mut().find(|c| c.id == id)) {
            let s = &mut node.effects.drop_shadow;
            (s.on, s.dx, s.dy, s.blur) = (true, 150.0, 150.0, 4.0);
        }
        let mut t = crate::app::DocTab::new(d, None);
        t.relayout(fonts);
        let pdf = crate::pdfwrite::vector_pdf(&t, fonts, &[0], None, None);
        let streams = pdf_streams(&pdf);
        // The pictures' rows (PNG filters, 4 channels: CMYK).
        let cmyk: Vec<(usize, Vec<u8>)> = streams.iter().filter(|(d, _)| d.contains("/Colors 4")).filter_map(|(d, data)| Some((d.split("/Columns ").nth(1)?.split_whitespace().next()?.parse().ok()?, data.clone()))).collect();
        let rgb = streams.iter().any(|(d, _)| d.contains("/Colors 3"));
        // Pixels of the shadow (full black ink, its opacity in the picture's mask), and those of
        // them with any other ink.
        let inks = cmyk.first().map(|(w, data)| {
            let px = unpredict(data, *w, 4);
            let black: Vec<&[u8]> = px.chunks_exact(4).filter(|p| p[3] >= 250).collect();
            (black.len(), black.iter().filter(|p| p[0].max(p[1]).max(p[2]) > 2).count())
        });
        let vector = pdf_text(&pdf).contains("0 0.5 1 0 k");
        (vector && !rgb && cmyk.len() == 1 && inks.is_some_and(|(k, other)| k > 1000 && other * 100 <= k), inks)
    };
    r.push((format!("PDF en CMYK: la sombra de un objeto va en tintas, negra solo en la plancha negra (píxeles de sombra y con otras tintas: {:?})", shadow.1), shadow.0));
    let _ = k100;
    r
}

/// Rows written with PNG's filters (pdfwrite.rs `predict`) back as they were.
fn unpredict(data: &[u8], w: usize, bpp: usize) -> Vec<u8> {
    let row = w * bpp;
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut prev = vec![0u8; row];
    for chunk in data.chunks_exact(row + 1) {
        let mut cur = chunk[1..].to_vec();
        for i in 0..row {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let (b, c) = (prev[i], if i >= bpp { prev[i - bpp] } else { 0 });
            let p = match chunk[0] {
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                4 => {
                    let q = a as i16 + b as i16 - c as i16;
                    let (pa, pb, pc) = ((q - a as i16).abs(), (q - b as i16).abs(), (q - c as i16).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => 0,
            };
            cur[i] = cur[i].wrapping_add(p);
        }
        out.extend_from_slice(&cur);
        prev = cur;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Screenshots

impl crate::app::App {
    /// YADESIGN_TEST=tintas (and =tintas:<model>, =tintas:muestras): a CMYK document with a square
    /// in each process colour, Naranja's chosen, and the Color palette open on its CMYK values
    /// (or <model>'s), or the Muestras palette.
    pub(crate) fn inks_test_step(&mut self) {
        let Ok(t) = std::env::var("YADESIGN_TEST") else { return };
        let Some(rest) = t.strip_prefix("tintas") else { return };
        if self.frame_no == 12 {
            let mut doc = test_doc(ColorMode::Cmyk);
            let mut pick = 0;
            for (i, (name, _)) in PROCESS_SWATCHES.iter().enumerate() {
                let Some(c) = swatch(&doc, name) else { continue };
                let id = square(&mut doc, name, 40.0 + (i % 3) as f64 * 150.0, 60.0 + (i / 3) as f64 * 150.0, 120.0, c);
                if *name == "Naranja" {
                    pick = id;
                }
            }
            let mut tab = crate::app::DocTab::new(doc, None);
            tab.sel = vec![pick];
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            let model = rest.trim_start_matches(':');
            self.settings.color_model = Some(ColorModel::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(model)).map(|(m, _)| *m).unwrap_or(ColorModel::Cmyk));
        }
        if self.frame_no == 14 {
            self.open_palette(if rest.contains("muestras") { crate::studio::P_SWATCHES } else { crate::studio::P_COLOR });
        }
    }
}
