//! The Font mode, in YA! Design's look: a font is a document whose Lienzos are its
//! glyphs (each as wide as the glyph's advance and as tall as the font's ascender to descender,
//! its ascender, cap height, x-height, baseline and descender as named guides), drawn with the
//! drawing tools. Its options
//! hold the font's names and metrics, the glyph set, kerning pairs, a preview of any text in it,
//! importing a font to edit and exporting it as TTF, OTF or WOFF (fontfile.rs).

use crate::app::App;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText, Vec2};
use serde::{Deserialize, Serialize};

/// One glyph: its Lienzo (by id), its PostScript name and its characters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlyphMeta {
    pub page: u64,
    pub name: String,
    pub unicodes: Vec<u32>,
}

/// A font being made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontProject {
    pub family: String,
    pub style: String,
    pub version: String,
    pub designer: String,
    pub copyright: String,
    pub license: String,
    pub description: String,
    /// Units per em, and the vertical metrics (font units; a unit is a point on the Lienzo).
    pub upm: f64,
    pub ascender: f64,
    pub descender: f64,
    pub x_height: f64,
    pub cap_height: f64,
    pub line_gap: f64,
    pub glyphs: Vec<GlyphMeta>,
    /// Kerning pairs: the two glyphs' names and the space between them (font units).
    pub kerning: Vec<(String, String, f64)>,
    /// The text of the preview.
    pub preview: String,
    /// Its weight class (100–900; 0: the one its style's name says), whether it is the italic of
    /// its family and its slant (degrees, negative leaning right), as «Exportar familia» sets them.
    pub weight: u16,
    pub italic: bool,
    pub italic_angle: f64,
    /// The OpenType features' rules: the feature's tag («liga», «smcp», «ss01»…), the glyphs it
    /// replaces (by name) and the glyph that takes their place (src/fontmore.rs).
    pub features: Vec<(String, Vec<String>, String)>,
}

impl Default for FontProject {
    fn default() -> Self {
        FontProject {
            family: "Mi fuente".into(),
            style: "Regular".into(),
            version: "1.000".into(),
            designer: String::new(),
            copyright: String::new(),
            license: String::new(),
            description: String::new(),
            upm: 1000.0,
            ascender: 800.0,
            descender: -200.0,
            x_height: 500.0,
            cap_height: 700.0,
            line_gap: 0.0,
            glyphs: vec![],
            kerning: vec![],
            preview: "Hamburgo quijote VAT".into(),
            weight: 0,
            italic: false,
            italic_angle: 0.0,
            features: vec![],
        }
    }
}

impl FontProject {
    /// The guides of a glyph's Lienzo, named, from the top: the ascender (its top edge), the cap
    /// height, the x-height, the baseline and the descender (its bottom edge). Each height once:
    /// two metrics at one height share a guide, named after the first of the baseline, the
    /// ascender, the descender, the cap height and the x-height.
    pub(crate) fn guides(&self) -> Vec<Guide> {
        let base = self.ascender;
        let metric = [
            (METRIC_GUIDES[3], base),
            (METRIC_GUIDES[0], 0.0),
            (METRIC_GUIDES[4], base - self.descender),
            (METRIC_GUIDES[1], base - self.cap_height),
            (METRIC_GUIDES[2], base - self.x_height),
        ];
        let mut v: Vec<Guide> = vec![];
        for (name, y) in metric {
            let g = Guide { name: GuideName::new(name), ..Guide::new(false, y) };
            if !v.iter().any(|h| h.same_line(&g)) {
                v.push(g);
            }
        }
        // From the top down, as they show in the guides' editor.
        v.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        v
    }
    pub(crate) fn height(&self) -> f64 {
        (self.ascender - self.descender).max(10.0)
    }
}

/// The names of a glyph Lienzo's metric guides, from the top.
pub const METRIC_GUIDES: [&str; 5] = ["Ascendente", "Altura de mayúsculas", "Altura de X", "Línea base", "Descendente"];

/// The glyph sets the options add.
pub const SETS: [(&str, &str); 4] = [
    ("Latín básico", " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,;:!?¡¿-()'\"&@#%/"),
    ("Español", "ÁÉÍÓÚÜÑáéíóúüñ«»"),
    ("Números y monedas", "0123456789+−×÷=<>€$£¥%‰"),
    ("Puntuación", ".,;:!?¡¿-–—()[]{}'\"‘’“”«»…·/\\|*•"),
];

/// A new font document: a Lienzo per character of `chars`.
pub fn new_font_document(title: &str, chars: &str) -> Document {
    let fp = FontProject { family: title.to_string(), ..Default::default() };
    let nd = crate::sample::NewDoc {
        title: title.to_string(),
        kind: DocKind::Vector,
        w: 600.0,
        h: fp.height(),
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    };
    let mut doc = crate::sample::new_document(&nd);
    doc.pages.clear();
    doc.font = Some(Box::new(fp));
    let mut seen = std::collections::HashSet::new();
    for c in chars.chars() {
        if seen.insert(c) {
            add_glyph(&mut doc, c);
        }
    }
    if doc.pages.is_empty() {
        add_glyph(&mut doc, 'A');
    }
    doc
}

/// The advance a new glyph starts with.
fn start_width(c: char, fp: &FontProject) -> f64 {
    let em = fp.upm;
    match c {
        ' ' => em * 0.25,
        '.' | ',' | ':' | ';' | '!' | '¡' | '\'' | '|' | 'i' | 'j' | 'l' => em * 0.28,
        c if c.is_uppercase() => em * 0.66,
        c if c.is_ascii_digit() => em * 0.56,
        _ => em * 0.52,
    }
}

/// Adds a glyph for `c` at the end (its Lienzo empty, with the font's guides).
pub fn add_glyph(doc: &mut Document, c: char) -> Option<usize> {
    let fp = doc.font.as_deref()?.clone();
    if fp.glyphs.iter().any(|g| g.unicodes.contains(&(c as u32))) {
        return None;
    }
    let id = doc.new_id();
    let name = crate::fontfile::glyph_name_for(c);
    let mut pg = Page::new(id, &glyph_label(c), start_width(c, &fp), fp.height());
    pg.margins = [0.0; 4];
    pg.guides = fp.guides();
    pg.bg = Some(Rgba::WHITE);
    let lid = doc.new_id();
    pg.layers.push(Node::new(lid, "Capa 1", Kind::Group));
    doc.pages.push(pg);
    if let Some(f) = doc.font.as_deref_mut() {
        f.glyphs.push(GlyphMeta { page: id, name, unicodes: vec![c as u32] });
    }
    Some(doc.pages.len() - 1)
}

/// Puts a glyph Lienzo's guides right: the metric guides of `fp` there once each, named (each
/// found by its name, else on its line, goes to its metric's height keeping its lock), those of
/// the `old` metrics gone, the person's own guides kept, and no guide twice.
pub fn sync_glyph_guides(p: &mut Page, old: Option<&FontProject>, fp: &FontProject) {
    let metric = fp.guides();
    let stale = old.map(|o| o.guides()).unwrap_or_default();
    let mut taken = vec![false; p.guides.len()];
    let mut out: Vec<Guide> = vec![];
    for m in &metric {
        // An older document's metric guides have no name: they are found on their line.
        let n = p.guides.len();
        let found = (0..n).find(|&i| !taken[i] && p.guides[i].name == m.name).or_else(|| (0..n).find(|&i| !taken[i] && p.guides[i].same_line(m)));
        out.push(match found {
            Some(i) => {
                taken[i] = true;
                let g = p.guides[i];
                Guide { locked: g.locked, name: if g.name.is_empty() { m.name } else { g.name }, ..*m }
            }
            None => *m,
        });
    }
    for (i, g) in p.guides.iter().enumerate() {
        // Copies of a metric guide, and a metric's guide that now shares another's height, go.
        let gone = stale.iter().any(|s| s.same_line(g)) || METRIC_GUIDES.contains(&g.name.as_str());
        if !taken[i] && !gone && !out.iter().any(|h| h.same_line(g)) {
            out.push(*g);
        }
    }
    p.guides = out;
}

/// Every glyph Lienzo of a font document with its guides once (see `sync_glyph_guides`); `old`:
/// the metrics they had. True when something changed.
pub fn sync_guides(doc: &mut Document, old: Option<&FontProject>) -> bool {
    let Some(fp) = doc.font.as_deref().cloned() else { return false };
    let mut changed = false;
    for p in doc.pages.iter_mut().filter(|p| fp.glyphs.iter().any(|g| g.page == p.id)) {
        let before = p.guides.clone();
        sync_glyph_guides(p, old, &fp);
        changed |= p.guides != before;
    }
    changed
}

/// How a glyph's Lienzo is named: its character (or its code when it doesn't show).
fn glyph_label(c: char) -> String {
    if c == ' ' {
        "espacio".into()
    } else if c.is_control() {
        format!("U+{:04X}", c as u32)
    } else {
        c.to_string()
    }
}

/// A glyph's outline in font units (y up, the baseline at 0): the filled shapes of its Lienzo,
/// joined.
pub(crate) fn glyph_outline(doc: &Document, page: usize, fp: &FontProject) -> kurbo::BezPath {
    let Some(pg) = doc.pages.get(page) else { return kurbo::BezPath::new() };
    let mut items: Vec<Vec<Vec<[f64; 2]>>> = vec![];
    let mut single: Option<kurbo::BezPath> = None;
    for l in pg.layers.iter().filter(|l| l.visible) {
        l.walk(&mut |n| {
            if !n.visible {
                return;
            }
            if let Kind::Shape(s) = &n.kind {
                if s.fill.is_none() && !s.stroke.visible() {
                    return;
                }
                let mut b = s.geom.to_bez();
                b.apply_affine(s.xf.a());
                single = if items.is_empty() { Some(b.clone()) } else { None };
                items.push(crate::booleans::flatten(&b));
            }
        });
    }
    let page_path = match items.len() {
        0 => kurbo::BezPath::new(),
        1 => single.unwrap_or_default(),
        _ => {
            let mut out = kurbo::BezPath::new();
            for p in crate::booleans::run(crate::booleans::BoolOp::Add, &items) {
                out.extend(p);
            }
            out
        }
    };
    // From the Lienzo (y down, the ascender at the top) to font units (y up from the baseline).
    kurbo::Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, fp.ascender]) * page_path
}

/// The font as written by fontfile.rs: its glyphs, names, metrics and kerning.
pub fn font_data(doc: &Document) -> Option<crate::fontfile::FontData> {
    let fp = doc.font.as_deref()?;
    let mut info = crate::fontfile::FontInfo::new(&fp.family, &fp.style);
    info.version = fp.version.clone();
    info.designer = fp.designer.clone();
    info.copyright = fp.copyright.clone();
    info.license = fp.license.clone();
    info.description = fp.description.clone();
    info.upm = fp.upm.round().clamp(16.0, 16384.0) as u16;
    info.ascender = fp.ascender.round() as i16;
    info.descender = fp.descender.round() as i16;
    info.line_gap = fp.line_gap.round() as i16;
    info.x_height = fp.x_height.round() as i16;
    info.cap_height = fp.cap_height.round() as i16;
    if fp.weight > 0 {
        info.weight = fp.weight;
    }
    info.italic = fp.italic;
    info.italic_angle = fp.italic_angle as f32;
    let mut glyphs = vec![];
    for g in &fp.glyphs {
        let Some(page) = doc.pages.iter().position(|p| p.id == g.page) else { continue };
        let outline = glyph_outline(doc, page, fp);
        glyphs.push(crate::fontfile::Glyph { name: g.name.clone(), unicodes: g.unicodes.clone(), advance: doc.pages[page].w.round().clamp(0.0, 65535.0) as u16, outline });
    }
    let kerning = fp.kerning.iter().map(|(a, b, v)| (a.clone(), b.clone(), v.round().clamp(-32768.0, 32767.0) as i16)).collect();
    // The features' rules: those that join letters (ligatures) and those that swap one glyph.
    let ligatures = fp.features.iter().filter(|(t, from, _)| t == "liga" && from.len() >= 2).map(|(_, from, to)| (from.clone(), to.clone())).collect();
    let features = fp.features.iter().filter(|(t, from, _)| !(t == "liga" && from.len() >= 2)).cloned().collect();
    Some(crate::fontfile::FontData { info, glyphs, kerning, ligatures, features })
}

/// The formats a font is exported in: name, extension and what it's for.
pub const FONT_FORMATS: [(&str, &str, &str); 8] = [
    ("TrueType (TTF)", "ttf", "La fuente para cualquier sistema"),
    ("OpenType CFF (OTF)", "otf", "OpenType con curvas cúbicas (PostScript)"),
    ("WOFF", "woff", "Para páginas web, comprimida"),
    ("WOFF 2.0", "woff2", "Para páginas web, la más pequeña"),
    ("Embedded OpenType (EOT)", "eot", "Para navegadores web antiguos"),
    ("Fuente SVG", "svg", "Glifos como trazados SVG"),
    ("PostScript Type 1 (PFA)", "pfa", "Para programas antiguos de PostScript"),
    ("UFO comprimido (UFOZ)", "ufoz", "Para seguir editándola en otros editores de fuentes"),
];

/// What «Exportar» writes: the format and its options.
#[derive(Clone, Debug, PartialEq)]
pub struct FontExport {
    pub format: usize,
    pub glyph_names: bool,
    pub quality: u8,
    pub transform: bool,
    pub meta: crate::fontfile::WoffMeta,
    pub sites: String,
    pub kerning: bool,
}

impl Default for FontExport {
    fn default() -> Self {
        FontExport { format: 0, glyph_names: true, quality: 11, transform: true, meta: Default::default(), sites: String::new(), kerning: true }
    }
}

/// A font file opened to edit: a Lienzo per glyph with its outline as a shape (the tests' way in;
/// the app calls `import_font_as`).
#[cfg(test)]
pub fn import_font(bytes: &[u8], title: &str) -> Result<Document, String> {
    import_font_as(bytes, "", title)
}

/// A font file of any format the Font mode reads (TTF, OTF, TTC, WOFF, WOFF2, EOT, SVG fonts,
/// PostScript Type 1, UFO zipped), told by its content and then by its extension `ext`.
pub fn import_font_as(bytes: &[u8], ext: &str, title: &str) -> Result<Document, String> {
    let fd = crate::fontfile::read_any(bytes, ext, 0)?;
    font_document(fd, title)
}

/// A font as a document to edit: a Lienzo per glyph with its outline as a shape.
pub fn font_document(fd: crate::fontfile::FontData, title: &str) -> Result<Document, String> {
    let mut doc = new_font_document(title, "");
    doc.pages.clear();
    let fp = FontProject {
        family: fd.info.family.clone(),
        style: fd.info.style.clone(),
        version: fd.info.version.clone(),
        designer: fd.info.designer.clone(),
        copyright: fd.info.copyright.clone(),
        license: fd.info.license.clone(),
        description: fd.info.description.clone(),
        upm: fd.info.upm as f64,
        ascender: fd.info.ascender as f64,
        descender: fd.info.descender as f64,
        x_height: fd.info.x_height as f64,
        cap_height: fd.info.cap_height as f64,
        line_gap: fd.info.line_gap as f64,
        glyphs: vec![],
        kerning: fd.kerning.iter().map(|(a, b, v)| (a.clone(), b.clone(), *v as f64)).collect(),
        preview: FontProject::default().preview,
        weight: fd.info.weight,
        italic: fd.info.italic,
        italic_angle: fd.info.italic_angle as f64,
        // The font's ligatures and the other features it has, as rules to keep and add to.
        features: fd.ligatures.iter().map(|(from, to)| ("liga".to_string(), from.clone(), to.clone())).chain(fd.features.iter().cloned()).collect(),
    };
    doc.font = Some(Box::new(fp.clone()));
    for g in fd.glyphs.iter().filter(|g| g.name != ".notdef").take(1500) {
        let id = doc.new_id();
        let label = g.unicodes.first().and_then(|u| char::from_u32(*u)).map(glyph_label).unwrap_or_else(|| g.name.clone());
        let mut pg = Page::new(id, &label, (g.advance as f64).max(1.0), fp.height());
        pg.margins = [0.0; 4];
        pg.guides = fp.guides();
        let lid = doc.new_id();
        let mut layer = Node::new(lid, "Capa 1", Kind::Group);
        if !g.outline.elements().is_empty() {
            let outline = kurbo::Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, fp.ascender]) * g.outline.clone();
            let sid = doc.new_id();
            layer.children.push(Node::new(sid, &label, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&outline)), fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false })));
        }
        pg.layers.push(layer);
        doc.pages.push(pg);
        if let Some(f) = doc.font.as_deref_mut() {
            f.glyphs.push(GlyphMeta { page: id, name: g.name.clone(), unicodes: g.unicodes.clone() });
        }
    }
    if doc.pages.is_empty() {
        return Err("La fuente no tiene glifos que se puedan editar.".into());
    }
    Ok(doc)
}

impl App {
    /// The font's glyphs in a grid of cells as the Glifos panel shows a font's (src/studio2.rs):
    /// each glyph's shapes drawn as they are on its Lienzo (one picture, made again when the
    /// document changes), an empty one by its character, `cur` marked, the cell under the pointer
    /// ringed with its name and code. The glyph clicked.
    pub(crate) fn font_glyph_grid(&mut self, ui: &mut egui::Ui, fp: &FontProject, cur: Option<usize>) -> Option<usize> {
        let pal = self.pal;
        let cell = 30.0f32;
        let n = fp.glyphs.len().min(400);
        if n == 0 {
            return None;
        }
        let cols = (ui.available_width() / cell).floor().max(1.0) as usize;
        let rows = n.div_ceil(cols);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(cols as f32 * cell, rows as f32 * cell), egui::Sense::click());
        let cell_rect = |i: usize| egui::Rect::from_min_size(egui::pos2(r.left() + (i % cols) as f32 * cell, r.top() + (i / cols) as f32 * cell), Vec2::splat(cell));
        if let Some(i) = cur.filter(|i| *i < n) {
            ui.painter().rect_filled(cell_rect(i).shrink(1.0), egui::CornerRadius::same(5), pal.sel);
        }
        // The glyphs' picture, white (tinted with the ink as it's drawn), kept until the document
        // changes.
        let tab = self.tab()?;
        let ppp = ui.ctx().pixels_per_point();
        let key = egui::Id::unique(("font-glyph-grid", tab.rev, cols, n, (ppp * 100.0) as u32));
        let mut empty: Vec<bool> = ui.data(|d| d.get_temp::<Vec<bool>>(key.with("empty"))).unwrap_or_default();
        let tex: Option<egui::TextureHandle> = ui.data(|d| d.get_temp(key));
        let tex = tex.or_else(|| {
            let (w, h) = (((cols as f32 * cell) * ppp).ceil() as u32, ((rows as f32 * cell) * ppp).ceil() as u32);
            let mut pm = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
            let mut paint = tiny_skia::Paint::default();
            paint.set_color(tiny_skia::Color::WHITE);
            paint.anti_alias = true;
            empty = vec![true; n];
            for (i, g) in fp.glyphs.iter().enumerate().take(n) {
                let Some(pg) = tab.doc.pages.iter().find(|p| p.id == g.page) else { continue };
                let mut glyph = kurbo::BezPath::new();
                for l in pg.layers.iter().filter(|l| l.visible) {
                    l.walk(&mut |nd| {
                        if let Kind::Shape(s) = &nd.kind {
                            if nd.visible && !(s.fill.is_none() && !s.stroke.visible()) {
                                glyph.extend(s.xf.a() * s.geom.to_bez());
                            }
                        }
                    });
                }
                if glyph.elements().is_empty() {
                    continue;
                }
                empty[i] = false;
                // The Lienzo's height (ascender to descender) in 0.78 of the cell, the advance
                // centred.
                let k = (cell as f64 * 0.78) / pg.h.max(1.0);
                let (cx, cy) = ((i % cols) as f64 * cell as f64, (i / cols) as f64 * cell as f64);
                let ox = cx + (cell as f64 - pg.w * k) / 2.0;
                let oy = cy + cell as f64 * 0.11;
                let a = kurbo::Affine::scale(ppp as f64) * kurbo::Affine::translate((ox, oy)) * kurbo::Affine::scale(k);
                if let Some(p) = crate::render::to_skia_path(&(a * glyph)) {
                    pm.fill_path(&p, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                }
            }
            let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
            let t = ui.ctx().load_texture("font-glyph-grid", img, egui::TextureOptions::LINEAR);
            ui.data_mut(|d| {
                d.insert_temp(key, t.clone());
                d.insert_temp(key.with("empty"), empty.clone());
            });
            Some(t)
        });
        if let Some(t) = &tex {
            ui.painter().image(t.id(), r, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), pal.ink);
        }
        // Glyphs not drawn yet: their character, faint.
        for (i, g) in fp.glyphs.iter().enumerate().take(n) {
            if empty.get(i).copied().unwrap_or(true) {
                let label = g.unicodes.first().and_then(|u| char::from_u32(*u)).map(|c| if c == ' ' { "␣".to_string() } else { c.to_string() }).unwrap_or_else(|| g.name.chars().take(3).collect());
                ui.painter().text(cell_rect(i).center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(14.0), pal.faint);
            }
        }
        let mut picked = None;
        if let Some(p) = resp.hover_pos() {
            let (c, rr) = (((p.x - r.left()) / cell) as usize, ((p.y - r.top()) / cell) as usize);
            let i = rr * cols + c;
            if c < cols && i < n {
                ui.painter().rect_stroke(cell_rect(i), egui::CornerRadius::same(4), egui::Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
                let g = &fp.glyphs[i];
                let resp = resp.clone().tip(format!("{} · U+{:04X}", g.name, g.unicodes.first().copied().unwrap_or(0)));
                if resp.clicked() {
                    picked = Some(i);
                }
            }
        }
        picked
    }

    /// The font of the document in view, if it is one.
    pub(crate) fn font_project(&self) -> Option<FontProject> {
        self.tab().and_then(|t| t.doc.font.as_deref().cloned())
    }

    /// The Font mode's cards, above the tool's options.
    pub(crate) fn font_options(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{fold_section, section};
        let pal = self.pal;
        let Some(mut fp) = self.font_project() else {
            section(ui, &pal, "Fuente", None, |ui| {
                crate::theme::note(ui, "Un documento de fuente tiene un Lienzo por glifo: dibuja cada letra con la pluma, las formas y las operaciones, y expórtala como fuente.");
                if crate::dialogs_ui::primary(ui, &pal, "Nueva fuente") {
                    let doc = new_font_document("Mi fuente", SETS[0].1);
                    self.docs.push(crate::app::DocTab::new(doc, None));
                    self.active = self.docs.len() - 1;
                }
                if ui.button("Abrir una fuente para editarla…").tip("TTF, OTF o TTC: sus glifos pasan a Lienzos editables").clicked() {
                    self.font_import();
                }
            });
            return;
        };
        let before = fp.clone();
        let page = self.tab().map(|t| t.page).unwrap_or(0);
        let glyph_at = |fp: &FontProject, id: Option<u64>| id.and_then(|id| fp.glyphs.iter().position(|g| g.page == id));
        let page_id = self.tab().and_then(|t| t.pages().get(page).map(|p| p.id));
        let mut go_to: Option<usize> = None;
        let mut add: Vec<char> = vec![];
        let mut remove_glyph = false;
        let mut new_width: Option<f64> = None;
        section(ui, &pal, "Fuente", None, |ui| {
            egui::Grid::new("font-names").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                for (label, v) in [("Familia", &mut fp.family), ("Estilo", &mut fp.style), ("Versión", &mut fp.version), ("Diseño", &mut fp.designer), ("Derechos", &mut fp.copyright), ("Licencia", &mut fp.license)] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(v).desired_width(ui.available_width()));
                    ui.end_row();
                }
            });
        });
        fold_section(ui, &pal, "font-metrics", "Métricas", false, |ui| {
            egui::Grid::new("font-metrics").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                for (label, v, tip) in [
                    ("Unidades por eme", &mut fp.upm, "El tamaño del cuadratín en unidades de la fuente"),
                    ("Ascendente", &mut fp.ascender, "Lo más alto de las letras (el borde de arriba de cada Lienzo)"),
                    ("Descendente", &mut fp.descender, "Lo más bajo (negativo: bajo la línea base)"),
                    ("Altura de la x", &mut fp.x_height, "La altura de las minúsculas sin trazos ascendentes"),
                    ("Altura de las mayúsculas", &mut fp.cap_height, "La altura de las letras mayúsculas"),
                    ("Interlineado extra", &mut fp.line_gap, "Espacio añadido entre líneas"),
                ] {
                    ui.label(label).tip(tip);
                    crate::theme::num_field!(ui, v, ui.add(crate::units::Num::new(v).speed(1.0).max_decimals(0)));
                    ui.end_row();
                }
            });
        });
        section(ui, &pal, "Glifos", None, |ui| {
            crate::theme::note(ui, "Cada glifo es un Lienzo: elígelo aquí o en la lista de Lienzos. Su ancho es el avance de la letra; las guías marcan el ascendente, la altura de las mayúsculas y la de la x, la línea base y el descendente.");
            let cur = glyph_at(&fp, page_id);
            // The glyphs as the Glifos panel shows a font (asked for on 2026-12-29): a grid of
            // cells, each glyph drawn as it is on its Lienzo, the chosen one marked, the one under
            // the pointer ringed; its name and code on hover.
            if let Some(i) = self.font_glyph_grid(ui, &fp, cur) {
                go_to = Some(i);
            }
            ui.horizontal_wrapped(|ui| {
                crate::theme::combo("font-add-set").selected_text("Añadir…").show_ui(ui, |ui| {
                    for (name, chars) in SETS {
                        if ui.selectable_label(false, name).clicked() {
                            add.extend(chars.chars());
                        }
                    }
                });
                let key = egui::Id::unique("font-add-chars");
                let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
                let r = ui.add(egui::TextEdit::singleline(&mut typed).desired_width(70.0).hint_text("letras")).tip("Escribe letras y pulsa Intro para añadir sus glifos");
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    add.extend(typed.chars());
                    typed.clear();
                }
                ui.data_mut(|d| d.insert_temp(key, typed));
                if ui.add_enabled(cur.is_some() && fp.glyphs.len() > 1, egui::Button::new("Quitar este glifo")).clicked() {
                    remove_glyph = true;
                }
            });
            if let (Some(i), Some(t)) = (cur, self.tab()) {
                let g = &fp.glyphs[i];
                let w = t.pages().get(page).map(|p| p.w).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("«{}» {}", g.unicodes.first().and_then(|u| char::from_u32(*u)).unwrap_or(' '), g.name)).font(crate::theme::semibold(12.0)));
                });
                let mut adv = w;
                ui.horizontal(|ui| {
                    ui.label("Avance").tip("El ancho del glifo: lo que avanza la letra (el ancho de su Lienzo)");
                    if crate::theme::num_field!(ui, &mut adv, 0.0..=10000.0, ui.add(crate::units::Num::new(&mut adv).range(0.0..=10000.0).speed(1.0).max_decimals(0))).changed() {
                        new_width = Some(adv);
                    }
                });
            }
        });
        // Spacing, kerning, the OpenType features, accented letters and SVG drawings (src/fontmore.rs
        // and src/fontmoreui.rs): what changes the Lienzos is asked for and done once all are drawn.
        let mut acts: Vec<crate::fontmoreui::FontAct> = vec![];
        self.font_spacing_card(ui, &fp, &mut acts);
        self.font_kerning_card(ui, &mut fp);
        self.font_features_card(ui, &mut fp, &mut acts);
        self.font_accents_card(ui, &fp, &mut acts);
        self.font_svg_card(ui, &fp, &mut acts);
        section(ui, &pal, "Vista previa", None, |ui| {
            self.font_preview_card(ui, &mut fp);
        });
        section(ui, &pal, "Exportar", None, |ui| {
            // The format, then its own options (each format's, as font editors offer them).
            let key = egui::Id::unique("font-export-options");
            let mut ex: FontExport = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let (label, _, tip) = FONT_FORMATS[ex.format.min(FONT_FORMATS.len() - 1)];
            ui.horizontal(|ui| {
                ui.label("Formato");
                crate::theme::combo("font-export-format").width((ui.available_width() - 4.0).max(120.0)).selected_text(label).show_ui(ui, |ui| {
                    for (i, (l, _, t)) in FONT_FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut ex.format, i, *l).on_hover_text(*t);
                    }
                });
            }).response.on_hover_text(tip);
            match FONT_FORMATS[ex.format.min(FONT_FORMATS.len() - 1)].1 {
                "ttf" => {
                    crate::theme::checkbox(ui, &mut ex.glyph_names, "Nombres de glifos");
                }
                "woff" | "woff2" => {
                    if FONT_FORMATS[ex.format].1 == "woff2" {
                        let mut q = ex.quality as f32;
                        if crate::theme::pslider(ui, "Compresión", &mut q, 0.0..=11.0, "", 0, false).tip("11: el archivo más pequeño (tarda más)").changed() {
                            ex.quality = q.round() as u8;
                        }
                        crate::theme::checkbox(ui, &mut ex.transform, "Transformar los contornos").on_hover_text("La transformación de WOFF 2.0: alrededor de una décima parte más pequeño");
                    }
                    crate::theme::fold_section(ui, &pal, "font-woff-meta", "Metadatos", false, |ui| {
                        for (l, v) in [("Fabricante", &mut ex.meta.vendor), ("Web del fabricante", &mut ex.meta.vendor_url), ("Licencia", &mut ex.meta.license), ("Web de la licencia", &mut ex.meta.license_url), ("Descripción", &mut ex.meta.description)] {
                            ui.label(RichText::new(l).size(11.0).color(pal.muted));
                            ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY));
                        }
                    });
                }
                "eot" => {
                    ui.label(RichText::new("Sitios permitidos").size(11.0).color(pal.muted));
                    ui.add(egui::TextEdit::singleline(&mut ex.sites).desired_width(f32::INFINITY).hint_text("https://ejemplo.com, https://otro.es")).tip("Las webs que pueden usar la fuente (vacío: cualquiera)");
                }
                "svg" => {
                    crate::theme::checkbox(ui, &mut ex.kerning, "Interletraje");
                }
                _ => {}
            }
            ui.horizontal_wrapped(|ui| {
                if crate::dialogs_ui::primary(ui, &pal, "Exportar…") {
                    self.font_export_with(&ex);
                }
                if ui.button("Exportar familia…").tip("Los documentos de fuente abiertos como estilos de una familia (Regular, Cursiva, Negrita…), cada uno en su archivo").clicked() {
                    let ctx = ui.ctx().clone();
                    self.family_open(&ctx);
                }
                if ui.button("Abrir una fuente…").tip("TTF, OTF, TTC, WOFF, WOFF2, EOT, SVG, Type 1 o UFO: sus glifos pasan a Lienzos editables").clicked() {
                    self.font_import();
                }
            });
            ui.data_mut(|d| d.insert_temp(key, ex));
        });
        // Changes: the font's names and metrics; the glyphs added, removed, gone to or resized.
        if fp != before {
            let metrics_changed = (fp.ascender, fp.descender, fp.x_height, fp.cap_height) != (before.ascender, before.descender, before.x_height, before.cap_height);
            let fp2 = fp.clone();
            self.live_edit("Fuente", |t| {
                if metrics_changed {
                    // The metric guides move (each glyph keeps them once, and its own guides).
                    for p in t.doc.pages.iter_mut().filter(|p| fp2.glyphs.iter().any(|g| g.page == p.id)) {
                        p.h = fp2.height();
                        sync_glyph_guides(p, Some(&before), &fp2);
                    }
                    t.need_fit = true;
                }
                t.doc.font = Some(Box::new(fp2.clone()));
            });
        }
        if !add.is_empty() {
            self.edit("Añadir glifos", |t| {
                for c in add {
                    add_glyph(&mut t.doc, c);
                }
            });
        }
        if let Some(i) = go_to {
            let id = fp.glyphs[i].page;
            if let Some(t) = self.tab_mut() {
                if let Some(pi) = t.doc.pages.iter().position(|p| p.id == id) {
                    t.page = pi;
                    t.need_fit = true;
                }
            }
        }
        if let Some(w) = new_width {
            self.live_edit("Avance del glifo", |t| {
                if let Some(p) = t.doc.pages.get_mut(page) {
                    p.w = w.max(0.0);
                }
            });
        }
        if remove_glyph {
            let id = page_id;
            self.edit("Quitar el glifo", |t| {
                if let Some(id) = id {
                    if let Some(pi) = t.doc.pages.iter().position(|p| p.id == id) {
                        if t.doc.pages.len() > 1 {
                            t.doc.pages.remove(pi);
                            t.page = t.page.min(t.doc.pages.len() - 1);
                        }
                    }
                    if let Some(f) = t.doc.font.as_deref_mut() {
                        f.glyphs.retain(|g| g.page != id);
                    }
                }
            });
        }
        for a in acts {
            self.font_act(a);
        }
    }

    /// Writes the font as `ext` (ttf, otf or woff) where the person chooses.
    #[allow(dead_code)]
    fn font_export(&mut self, ext: &str) {
        let ex = FontExport { format: FONT_FORMATS.iter().position(|f| f.1 == ext).unwrap_or(0), ..Default::default() };
        self.font_export_with(&ex);
    }

    /// Writes the font in the format and with the options chosen, where the person chooses.
    fn font_export_with(&mut self, ex: &FontExport) {
        let now = self.graph.now;
        let Some(fd) = self.tab().and_then(|t| font_data(&t.doc)) else { return };
        let (_, ext, _) = FONT_FORMATS[ex.format.min(FONT_FORMATS.len() - 1)];
        let meta = (ex.meta != crate::fontfile::WoffMeta::default()).then(|| ex.meta.clone());
        let ttf = || crate::fontfile::write_ttf_with(&fd, &crate::fontfile::TtfOptions { glyph_names: ex.glyph_names });
        let bytes = match ext {
            "otf" => crate::fontfile::write_otf(&fd),
            "woff" => ttf().and_then(|b| crate::fontfile::write_woff_with(&b, meta.as_ref())),
            "woff2" => ttf().and_then(|b| crate::fontfile::write_woff2(&b, &crate::fontfile::Woff2Options { quality: ex.quality.min(11), meta: meta.clone(), transform: ex.transform })),
            "eot" => {
                let sites: Vec<String> = ex.sites.split([',', ' ', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                ttf().and_then(|b| crate::fontfile::write_eot(&b, &sites))
            }
            "svg" => Ok(crate::fontfile::write_svg_font(&fd, ex.kerning).into_bytes()),
            "pfa" => crate::fontfile::write_type1(&fd),
            "ufoz" => crate::fontfile::write_ufoz(&fd),
            _ => ttf(),
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => {
                self.notify(format!("No se pudo exportar la fuente: {e}"), now);
                return;
            }
        };
        let name = format!("{}-{}", fd.info.family.replace(' ', ""), fd.info.style.replace(' ', ""));
        let Some(path) = crate::fileio::pick_save(&name, ext) else { return };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.notify(format!("Fuente guardada: {}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), now),
            Err(e) => self.notify(format!("No se pudo guardar la fuente: {e}"), now),
        }
    }

    /// Opens a font file as a font document to edit.
    fn font_import(&mut self) {
        let now = self.graph.now;
        let Some(paths) = crate::fileio::pick_fonts() else { return };
        for path in paths {
            let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Fuente".into());
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| import_font_as(&b, &ext, &title)) {
                Ok(doc) => {
                    self.docs.push(crate::app::DocTab::new(doc, None));
                    self.active = self.docs.len() - 1;
                }
                Err(e) => self.notify(format!("No se pudo abrir la fuente: {e}"), now),
            }
        }
    }
}

/// The formats «Exportar familia» writes: their place in `FONT_FORMATS` and their short names.
const FAMILY_FORMATS: [(usize, &str); 4] = [(0, "TTF"), (1, "OTF"), (2, "WOFF"), (3, "WOFF2")];

/// The weights «Exportar familia» offers, with their names.
const WEIGHTS: [(u16, &str); 9] = [(100, "Fina"), (200, "Extraligera"), (300, "Ligera"), (400, "Normal"), (500, "Media"), (600, "Seminegrita"), (700, "Negrita"), (800, "Extranegrita"), (900, "Negra")];

/// One style of a family being exported: its font document (its place among the open ones),
/// whether it goes, and the style it is written as.
#[derive(Clone, Debug, PartialEq)]
pub struct FamilyMember {
    pub doc: usize,
    pub on: bool,
    pub style: String,
    pub weight: u16,
    pub italic: bool,
    /// Its slant in degrees (negative leaning right), for an italic.
    pub angle: f64,
}

/// «Exportar familia»: the family's name, its styles and the format they are written in (its
/// place in `FAMILY_FORMATS`).
#[derive(Clone, Debug, PartialEq)]
pub struct FamilyExport {
    pub family: String,
    pub members: Vec<FamilyMember>,
    pub format: usize,
}

/// The style's name a weight and an italic give: "Regular", "Italic", "Bold Italic", "Light"…
pub fn auto_style(weight: u16, italic: bool) -> String {
    match (crate::fontfile::weight_name(weight), italic) {
        ("Regular", true) => "Italic".into(),
        (w, true) => format!("{w} Italic"),
        (w, false) => w.into(),
    }
}

/// A font named and weighted as style `m` of `family` (of normal width).
fn family_font(mut fd: crate::fontfile::FontData, family: &str, m: &FamilyMember) -> crate::fontfile::FontData {
    fd.info.family = family.trim().to_string();
    fd.info.style = m.style.trim().to_string();
    fd.info.weight = m.weight.clamp(1, 1000);
    fd.info.width = 5;
    fd.info.italic = m.italic;
    fd.info.italic_angle = if m.italic { m.angle.clamp(-89.0, 89.0) as f32 } else { 0.0 };
    fd
}

/// What keeps the styles `members` of `family` from being written, if anything: no family name,
/// no style, a style without a name, or two styles systems would take for one (one PostScript
/// name, or one four-style family and style).
pub fn family_problem(family: &str, members: &[&FamilyMember]) -> Option<String> {
    if family.trim().is_empty() {
        return Some("Escribe el nombre de la familia.".into());
    }
    if members.is_empty() {
        return Some("Elige al menos un estilo.".into());
    }
    if members.iter().any(|m| m.style.trim().is_empty()) {
        return Some("Cada estilo necesita un nombre.".into());
    }
    let mut seen: Vec<(String, String)> = vec![];
    for m in members {
        let (f1, f2, ps) = crate::fontfile::known_names(&family_font(Default::default(), family, m).info);
        let (legacy, ps) = (format!("{f1}\n{f2}").to_lowercase(), ps.to_lowercase());
        if seen.iter().any(|(l, p)| *l == legacy || *p == ps) {
            return Some(format!("Dos estilos se tomarían por el mismo: «{}».", m.style.trim()));
        }
        seen.push((legacy, ps));
    }
    None
}

/// The files of a family: each font as its style, in format `ext` (ttf, otf, woff or woff2), named
/// after its PostScript name.
pub fn write_family(family: &str, fonts: Vec<(crate::fontfile::FontData, FamilyMember)>, ext: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = vec![];
    for (fd, m) in fonts {
        let fd = family_font(fd, family, &m);
        let ttf = || crate::fontfile::write_ttf(&fd);
        let bytes = match ext {
            "otf" => crate::fontfile::write_otf(&fd),
            "woff" => ttf().and_then(|b| crate::fontfile::write_woff(&b)),
            "woff2" => ttf().and_then(|b| crate::fontfile::write_woff2(&b, &Default::default())),
            _ => ttf(),
        }
        .map_err(|e| format!("«{}»: {e}", m.style.trim()))?;
        let (_, _, ps) = crate::fontfile::known_names(&fd.info);
        out.push((format!("{ps}.{ext}"), bytes));
    }
    Ok(out)
}

/// Where the «Exportar familia» window keeps what it shows while it is open.
fn family_key() -> egui::Id {
    egui::Id::unique("font-family-export")
}

impl App {
    /// «Exportar familia…»: every open font document as a style, those of the family in front
    /// chosen, each with the style, weight and slant it has (or its name says).
    fn family_open(&mut self, ctx: &egui::Context) {
        let Some(front) = self.font_project() else { return };
        let same = |f: &str| f.trim().to_lowercase() == front.family.trim().to_lowercase();
        let members = self
            .docs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let fp = t.doc.font.as_deref()?;
                let weight = if fp.weight > 0 { fp.weight } else { crate::fontfile::weight_from_style(&fp.style) };
                let italic = fp.italic || crate::fontfile::italic_style(&fp.style);
                let angle = if italic && fp.italic_angle == 0.0 { -12.0 } else { fp.italic_angle };
                Some(FamilyMember { doc: i, on: same(&fp.family), style: fp.style.clone(), weight, italic, angle })
            })
            .collect();
        let st = FamilyExport { family: front.family.clone(), members, format: 0 };
        ctx.data_mut(|d| d.insert_temp(family_key(), Some(st)));
    }

    /// The «Exportar familia» window while it is open (once a frame): the family's name, a row
    /// per open font document (whether it goes, its style's name, weight, italic and slant), the
    /// format, and «Exportar…», which asks for the folder the files go to.
    pub(crate) fn font_family_window(&mut self, ctx: &egui::Context) {
        self.font_family_test(ctx);
        self.font_preview_window(ctx);
        let Some(mut st) = ctx.data(|d| d.get_temp::<Option<FamilyExport>>(family_key())).flatten() else { return };
        let pal = self.pal;
        let titles: Vec<String> = st.members.iter().map(|m| self.docs.get(m.doc).map(|t| t.title()).unwrap_or_default()).collect();
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut go = false;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(20)).corner_radius(14);
        crate::movewin::show(ctx, egui::Id::unique("font-family-modal"), "family", frame, |ui| {
            ui.set_width(620.0);
            ui.label(RichText::new("Exportar familia").font(crate::theme::semibold(16.0)).color(pal.ink));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Familia");
                ui.add(egui::TextEdit::singleline(&mut st.family).desired_width(ui.available_width())).tip("El nombre que agrupa sus estilos en los menús de fuentes");
            });
            ui.add_space(8.0);
            crate::theme::section_title(ui, &pal, "Estilos");
            egui::Grid::new("font-family-styles").num_columns(5).spacing([12.0, 6.0]).show(ui, |ui| {
                for h in ["Documento", "Estilo", "Peso", "Cursiva", "Inclinación"] {
                    ui.label(RichText::new(h).size(11.0).color(pal.muted));
                }
                ui.end_row();
                for (k, (m, title)) in st.members.iter_mut().zip(&titles).enumerate() {
                    let short = if title.chars().count() > 22 { format!("{}…", title.chars().take(21).collect::<String>()) } else { title.clone() };
                    crate::theme::checkbox(ui, &mut m.on, short).tip("Exportarlo como un estilo de la familia");
                    let auto = auto_style(m.weight, m.italic);
                    // Sized: in a grid a field would keep the narrow width of the first frame.
                    ui.add_enabled_ui(m.on, |ui| ui.add_sized([140.0, 22.0], egui::TextEdit::singleline(&mut m.style))).inner.tip("Su nombre en los menús de fuentes: Regular, Italic, Bold, Light Italic…");
                    let (mut w, mut it) = (m.weight, m.italic);
                    ui.add_enabled_ui(m.on, |ui| {
                        let shown = WEIGHTS.iter().find(|x| x.0 == w).map_or_else(|| w.to_string(), |x| format!("{} · {}", x.0, x.1));
                        crate::theme::combo(("font-family-weight", k)).width(150.0).selected_text(shown).show_ui(ui, |ui| {
                            for (v, name) in WEIGHTS {
                                ui.selectable_value(&mut w, v, format!("{v} · {name}"));
                            }
                        });
                    });
                    ui.add_enabled(m.on, crate::theme::Check::new(&mut it, "")).tip("La cursiva de su peso");
                    ui.add_enabled_ui(m.on && m.italic, |ui| {
                        crate::theme::num_field!(ui, &mut m.angle, -45.0..=45.0, ui.add(crate::units::Num::new(&mut m.angle).range(-45.0..=45.0).speed(0.5).max_decimals(1).suffix("°"))).tip("Lo que se inclinan sus letras (negativo: hacia la derecha)");
                    });
                    if (w, it) != (m.weight, m.italic) {
                        // A name that followed the weight and the italic keeps following them.
                        if m.style.trim().is_empty() || m.style.trim() == auto {
                            m.style = auto_style(w, it);
                        }
                        if it && !m.italic && m.angle == 0.0 {
                            m.angle = -12.0;
                        }
                        (m.weight, m.italic) = (w, it);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Formato");
                let opts: Vec<(usize, &str)> = FAMILY_FORMATS.iter().enumerate().map(|(i, f)| (i, f.1)).collect();
                crate::theme::segmented(ui, &pal, &mut st.format, &opts, 280.0);
            });
            ui.add_space(14.0);
            let chosen: Vec<&FamilyMember> = st.members.iter().filter(|m| m.on).collect();
            let problem = family_problem(&st.family, &chosen);
            let label = if chosen.len() == 1 { "Exportar 1 estilo…".to_string() } else { format!("Exportar {} estilos…", chosen.len()) };
            ui.horizontal(|ui| {
                if let Some(p) = &problem {
                    ui.label(RichText::new(p).size(11.5).color(pal.warn));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled_ui(problem.is_none(), |ui| crate::dialogs_ui::primary(ui, &pal, &label)).inner {
                        go = true;
                    }
                    if crate::dialogs_ui::secondary(ui, "Cancelar") {
                        close = true;
                    }
                });
            });
        });
        if go && self.family_write(&st) {
            close = true;
        }
        ctx.data_mut(|d| d.insert_temp(family_key(), if close { None } else { Some(st) }));
    }

    /// Writes the family's styles where the person chooses (a folder), each in its own file; the
    /// documents keep the family, style, weight and slant they were written as. True when written.
    fn family_write(&mut self, st: &FamilyExport) -> bool {
        let now = self.graph.now;
        let chosen: Vec<FamilyMember> = st.members.iter().filter(|m| m.on).cloned().collect();
        let fonts: Vec<(crate::fontfile::FontData, FamilyMember)> = chosen.iter().filter_map(|m| Some((self.docs.get(m.doc).and_then(|t| font_data(&t.doc))?, m.clone()))).collect();
        let ext = FONT_FORMATS[FAMILY_FORMATS[st.format.min(FAMILY_FORMATS.len() - 1)].0].1;
        let files = match write_family(&st.family, fonts, ext) {
            Ok(f) => f,
            Err(e) => {
                self.notify(format!("No se pudo exportar la familia: {e}"), now);
                return false;
            }
        };
        let Some(dir) = crate::fileio::pick_dir("Exportar la familia en…") else { return false };
        for (name, bytes) in &files {
            if let Err(e) = std::fs::write(dir.join(name), bytes) {
                self.notify(format!("No se pudo guardar «{name}»: {e}"), now);
                return false;
            }
        }
        for m in &chosen {
            let Some(t) = self.docs.get_mut(m.doc) else { continue };
            let Some(fp) = t.doc.font.as_deref() else { continue };
            let new = FontProject { family: st.family.trim().to_string(), style: m.style.trim().to_string(), weight: m.weight, italic: m.italic, italic_angle: if m.italic { m.angle } else { 0.0 }, ..fp.clone() };
            if new != *fp {
                t.snapshot("Estilo de la familia");
                t.doc.font = Some(Box::new(new));
                t.dirty = true;
                t.touch();
            }
        }
        let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.notify(format!("Familia «{}»: {} fuentes guardadas en «{folder}»", st.family.trim(), files.len()), now);
        true
    }

    /// YADESIGN_TEST=fontfamily: the Font sample and three more styles of its family (bold,
    /// italic and bold italic), with «Exportar familia» open over them.
    fn font_family_test(&mut self, ctx: &egui::Context) {
        if std::env::var("YADESIGN_TEST").as_deref() != Ok("fontfamily") {
            return;
        }
        match self.frame_no {
            10 => {
                self.open_sample(crate::app::Persona::Font);
                self.set_persona(crate::app::Persona::Font);
            }
            20 => {
                let Some(base) = self.tab().map(|t| t.doc.clone()) else { return };
                let front = self.active;
                for (style, weight, italic) in [("Bold", 700, false), ("Italic", 400, true), ("Bold Italic", 700, true)] {
                    let mut doc = base.clone();
                    doc.title = format!("Mi fuente {style}");
                    if let Some(f) = doc.font.as_deref_mut() {
                        (f.style, f.weight, f.italic) = (style.into(), weight, italic);
                    }
                    self.docs.push(crate::app::DocTab::new(doc, None));
                }
                self.active = front;
            }
            30 => self.family_open(ctx),
            _ => {}
        }
    }
}

/// The checks of --selftest: a family's styles written in every format and read back share their
/// family and have their own, right styles (name IDs 1, 2, 4, 6, 16 and 17, the OS/2 weight, width
/// and fsSelection, the head's macStyle, the post's italicAngle); styles that would clash are
/// caught. The files are left in the temporary folder's «familia-prueba».
pub fn self_checks() -> Vec<(String, bool)> {
    use ttf_parser::{Face, Tag};
    let mut doc = new_font_document("Prueba", "AHx");
    // A box in «H», so the fonts have an outline.
    let id = doc.new_id();
    let square = kurbo::Shape::to_path(&kurbo::Rect::new(100.0, 100.0, 500.0, 800.0), 0.1);
    doc.pages[1].layers[0].children.push(Node::new(id, "H", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&square)), fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false })));
    let Some(fd) = font_data(&doc) else { return vec![("familia de fuentes: la fuente no se escribe".into(), false)] };
    let member = |style: &str, weight: u16, italic: bool| FamilyMember { doc: 0, on: true, style: style.into(), weight, italic, angle: if italic { -12.0 } else { 0.0 } };
    let members = vec![member("Regular", 400, false), member("Italic", 400, true), member("Bold", 700, false), member("Bold Italic", 700, true), member("Light", 300, false), member("Black Italic", 900, true)];
    let family = "Prueba Familia";
    let fine = family_problem(family, &members.iter().collect::<Vec<_>>()).is_none();
    // Clashes: «Bold» twice, «Bold» and «Negrita» (both the family's bold), no family's name.
    let twice = [member("Bold", 700, false), member("bold", 700, false)];
    let negrita = [member("Bold", 700, false), member("Negrita", 700, false)];
    let clash = family_problem(family, &twice.iter().collect::<Vec<_>>()).is_some() && family_problem(family, &negrita.iter().collect::<Vec<_>>()).is_some() && family_problem(" ", &members.iter().collect::<Vec<_>>()).is_some();
    // Each style's four-style family and style (IDs 1 and 2), fsSelection's italic, bold and
    // regular bits, and macStyle's bold and italic bits.
    let expected = |style: &str| -> (&str, &str, u16, u16) {
        match style {
            "Regular" => (family, "Regular", 0x40, 0),
            "Italic" => (family, "Italic", 0x01, 2),
            "Bold" => (family, "Bold", 0x20, 1),
            "Bold Italic" => (family, "Bold Italic", 0x21, 3),
            "Light" => ("Prueba Familia Light", "Regular", 0x40, 0),
            _ => ("Prueba Familia Black", "Italic", 0x01, 2),
        }
    };
    let dir = std::env::temp_dir().join("familia-prueba");
    let mut ok = fine && clash;
    let mut wrong: Vec<String> = vec![];
    for ext in ["ttf", "otf", "woff", "woff2"] {
        let fonts = members.iter().map(|m| (fd.clone(), m.clone())).collect();
        let files = match write_family(family, fonts, ext) {
            Ok(f) => f,
            Err(e) => {
                wrong.push(format!("{ext}: {e}"));
                continue;
            }
        };
        let _ = std::fs::create_dir_all(dir.join(ext));
        let mut ps_seen = std::collections::HashSet::new();
        for ((file, bytes), m) in files.iter().zip(&members) {
            let _ = std::fs::write(dir.join(ext).join(file), bytes);
            let sfnt = crate::fontfile::sfnt_of(bytes).unwrap_or_default();
            let Ok(face) = Face::parse(&sfnt, 0) else {
                wrong.push(format!("{file}: no se lee"));
                continue;
            };
            let name = |id| crate::fontfile::read_name(&face, id).unwrap_or_default();
            let (f1, f2, sel_bits, mac_bits) = expected(&m.style);
            let typo_family = crate::fontfile::read_name(&face, 16).unwrap_or_else(|| name(1));
            let typo_style = crate::fontfile::read_name(&face, 17).unwrap_or_else(|| name(2));
            let ps = format!("PruebaFamilia-{}", m.style.replace(' ', ""));
            let raw = |tag: &[u8; 4], at: usize| face.raw_face().table(Tag::from_bytes(tag)).and_then(|t| t.get(at..at + 2)).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
            let checks = [
                ("16", typo_family == family),
                ("17", typo_style == m.style),
                ("1", name(1) == f1),
                ("2", name(2) == f2),
                ("4", name(4) == format!("{family} {}", m.style)),
                ("6", name(6) == ps && ps_seen.insert(ps.clone()) && *file == format!("{ps}.{ext}")),
                ("usWeightClass", face.weight().to_number() == m.weight),
                ("usWidthClass", face.width().to_number() == 5),
                ("fsSelection", raw(b"OS/2", 62) & 0x61 == sel_bits),
                ("macStyle", raw(b"head", 44) & 3 == mac_bits),
                ("italicAngle", face.italic_angle() == if m.italic { -12.0 } else { 0.0 }),
            ];
            for (what, good) in checks {
                if !good {
                    wrong.push(format!("{file} {what}"));
                }
            }
        }
    }
    ok &= wrong.is_empty();
    vec![(format!("Font: una familia de 6 estilos en TTF, OTF, WOFF y WOFF2 comparte su familia y cada estilo tiene sus nombres (1, 2, 4, 6, 16, 17), peso, anchura, fsSelection, macStyle e italicAngle propios; estilos que chocan se avisan {clash} ({})", if wrong.is_empty() { "todo bien".to_string() } else { wrong.join(", ") }), ok)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_made_and_written() {
        let mut doc = new_font_document("Prueba", "AB ");
        assert_eq!(doc.pages.len(), 3);
        // A triangle for A.
        let mut b = kurbo::BezPath::new();
        b.move_to((50.0, 800.0));
        b.line_to((300.0, 100.0));
        b.line_to((550.0, 800.0));
        b.close_path();
        let id = doc.new_id();
        doc.pages[0].layers[0].children.push(Node::new(id, "A", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&b)), fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false })));
        let fd = font_data(&doc).unwrap();
        let ttf = crate::fontfile::write_ttf(&fd).unwrap();
        let back = import_font(&ttf, "Prueba").unwrap();
        assert!(back.pages.len() >= 3);
        assert!(crate::fontfile::write_otf(&fd).is_ok());
    }
}
