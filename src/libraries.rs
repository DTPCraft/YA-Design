//! Librerías (asked for on 2026-12-29): YA! Design documents saved with the extension .ydl
//! («YA! Design Library») that keep motifs along the path, symbols, fill patterns, corners,
//! shapes and arrowheads, to bring into any other document.
//!
//! «Crear librería», beside each place those are made, saves the document's own ones of that
//! kind into a new library. «Abrir librería» (and opening a .ydl file) adds the library's ones of
//! every kind to the document, leaving out those it has already; one named like another but
//! different comes in as «nombre 2». Shapes are the person's own («Formas personalizadas», in
//! every document), so they go into YA! Design's settings instead of the document. With no
//! document open, a library opens as a document of its own.

use crate::app::{App, DocTab, FileWhat};
use crate::model::*;
use crate::shapelib::UserShape;
use eframe::egui;
use std::collections::HashMap;
use std::path::Path;

/// The extension of library files.
pub const EXT: &str = "ydl";

/// What a library is made of, by the place it is made from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LibKind {
    Motifs,
    Symbols,
    Patterns,
    Corners,
    Shapes,
    Arrows,
}

impl LibKind {
    pub const ALL: [LibKind; 6] = [LibKind::Motifs, LibKind::Symbols, LibKind::Patterns, LibKind::Corners, LibKind::Shapes, LibKind::Arrows];

    /// Its things, in plural («motivos»).
    pub fn plural(self) -> &'static str {
        match self {
            LibKind::Motifs => "motivos",
            LibKind::Symbols => "símbolos",
            LibKind::Patterns => "patrones",
            LibKind::Corners => "esquinas",
            LibKind::Shapes => "formas",
            LibKind::Arrows => "puntas",
        }
    }

    /// «propios» or «propias», as its things are.
    fn own(self) -> &'static str {
        match self {
            LibKind::Corners | LibKind::Shapes | LibKind::Arrows => "propias",
            _ => "propios",
        }
    }

    /// The name a new library of it is offered.
    pub fn default_name(self) -> String {
        format!("Librería de {}", self.plural())
    }

    /// «Crear librería»'s help.
    pub fn save_tip(self) -> String {
        match self {
            LibKind::Shapes => "Crear librería: guarda tus formas personalizadas en una librería (.ydl)".to_string(),
            _ => format!("Crear librería: guarda los {} {} de este documento en una librería (.ydl)", self.plural(), self.own()).replace("los esquinas", "las esquinas").replace("los formas", "las formas").replace("los puntas", "las puntas"),
        }
    }

    /// «Abrir librería»'s help.
    pub fn open_tip(self) -> String {
        format!("Abrir librería: añade a este documento los {} de una librería (.ydl)", self.plural()).replace("los esquinas", "las esquinas").replace("los formas", "las formas").replace("los puntas", "las puntas")
    }
}

/// What came in from a library (or what one holds), by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub motifs: usize,
    pub symbols: usize,
    pub patterns: usize,
    pub corners: usize,
    pub shapes: usize,
    pub arrows: usize,
}

impl Counts {
    /// What a library document holds.
    pub fn of(doc: &Document) -> Counts {
        Counts { motifs: doc.library.motifs.len(), symbols: doc.symbols.len(), patterns: doc.library.patterns.len(), corners: doc.library.corners.len(), shapes: doc.shapes.len(), arrows: doc.library.arrows.len() }
    }
    pub fn total(&self) -> usize {
        self.motifs + self.symbols + self.patterns + self.corners + self.shapes + self.arrows
    }
    /// «3 motivos y 1 símbolo».
    pub fn describe(&self) -> String {
        let word = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut parts = vec![];
        for (n, one, many) in [(self.motifs, "motivo", "motivos"), (self.symbols, "símbolo", "símbolos"), (self.patterns, "patrón", "patrones"), (self.corners, "esquina", "esquinas"), (self.shapes, "forma", "formas"), (self.arrows, "punta", "puntas")] {
            if n > 0 {
                parts.push(word(n, one, many));
            }
        }
        match parts.len() {
            0 => String::new(),
            1 => parts.remove(0),
            _ => {
                let last = parts.pop().unwrap_or_default();
                format!("{} y {last}", parts.join(", "))
            }
        }
    }
}

/// How many of `kind` the document has of its own (`shapes`: the person's).
pub fn own_count(doc: &Document, shapes: &[UserShape], kind: LibKind) -> usize {
    match kind {
        LibKind::Motifs => doc.library.motifs.len(),
        LibKind::Symbols => doc.symbols.len(),
        LibKind::Patterns => doc.library.patterns.len(),
        LibKind::Corners => doc.library.corners.len(),
        LibKind::Shapes => shapes.len(),
        LibKind::Arrows => doc.library.arrows.len(),
    }
}

/// The library of `kind`: a document named `name` holding the document's own ones of that kind
/// (symbols with the texts their objects show; `shapes`: the person's).
pub fn library_document(doc: &Document, kind: LibKind, shapes: &[UserShape], name: &str) -> Document {
    let nd = crate::sample::NewDoc {
        title: name.to_string(),
        kind: DocKind::Vector,
        w: 595.0,
        h: 842.0,
        pages: 1,
        facing: false,
        margins: 36.0,
        columns: 1,
        gutter: 12.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: doc.unit,
        color: doc.color_mode,
        profile: doc.profile.clone(),
        transparent: false,
    };
    let mut lib = crate::sample::new_document(&nd);
    // Its own Lienzo's numbers after the document's, so they never meet the symbols' objects.
    let mut next = lib.next_id.max(doc.next_id) + 1;
    for p in &mut lib.pages {
        p.id = next;
        next += 1;
        for l in &mut p.layers {
            l.reassign_ids(&mut next);
        }
    }
    lib.next_id = next;
    match kind {
        LibKind::Motifs => lib.library.motifs = doc.library.motifs.clone(),
        LibKind::Patterns => lib.library.patterns = doc.library.patterns.clone(),
        LibKind::Corners => lib.library.corners = doc.library.corners.clone(),
        LibKind::Arrows => lib.library.arrows = doc.library.arrows.clone(),
        LibKind::Shapes => lib.shapes = shapes.to_vec(),
        LibKind::Symbols => {
            lib.symbols = doc.symbols.clone();
            let mut wanted = vec![];
            for s in &doc.symbols {
                for n in &s.nodes {
                    n.walk(&mut |c| {
                        if let Kind::Text(t) = &c.kind {
                            wanted.push(t.story);
                        }
                    });
                }
            }
            lib.stories.extend(doc.stories.iter().filter(|s| wanted.contains(&s.id)).cloned());
            // The text styles and colour swatches their objects may name.
            lib.para_styles = doc.para_styles.clone();
            lib.char_styles = doc.char_styles.clone();
            lib.swatches = doc.swatches.clone();
        }
    }
    lib
}

/// The library as a file (a YA! Design document's zip).
pub fn library_bytes(lib: &Document) -> Result<Vec<u8>, String> {
    crate::fileio::document_bytes(lib)
}

/// Whether `p` is a library file (by its extension).
pub fn is_library(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// A library file read back (a YA! Design PDF works too: its document is taken as the library).
pub fn read_library(bytes: &[u8]) -> Result<Document, String> {
    if bytes.starts_with(b"%PDF") {
        let zip = crate::fileio::pdf_document_bytes(bytes).ok_or_else(|| "no es una librería de YA! Design".to_string())?;
        return crate::fileio::document_from_bytes(&zip);
    }
    crate::fileio::document_from_bytes(bytes)
}

/// A name like `base` that `taken` doesn't hold: `base`, else «base 2», «base 3»…
pub fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} {n}")).find(|c| !taken(c)).unwrap_or_else(|| base.to_string())
}

/// Adds each of `from` that `to` doesn't hold already (under any name); one named like another
/// gets a free name. How many came in.
fn merge_named<T: Clone + PartialEq>(to: &mut Vec<T>, from: &[T], name: impl Fn(&T) -> String, set_name: impl Fn(&mut T, String)) -> usize {
    let unnamed = |t: &T| {
        let mut c = t.clone();
        set_name(&mut c, String::new());
        c
    };
    let mut came = 0;
    for it in from {
        let bare = unnamed(it);
        if to.iter().any(|x| unnamed(x) == bare) {
            continue;
        }
        let mut it = it.clone();
        let base = name(&it);
        let fresh = free_name(&base, |c| to.iter().any(|x| name(x) == c));
        set_name(&mut it, fresh);
        to.push(it);
        came += 1;
    }
    came
}

/// The number of objects in some nodes, inside groups too.
fn deep_count(nodes: &[Node]) -> usize {
    let mut n = 0;
    for x in nodes {
        x.walk(&mut |_| n += 1);
    }
    n
}

/// Whether two symbols are the same one (name, size and objects).
fn same_symbol(a: &Symbol, b: &Symbol) -> bool {
    a.name == b.name && (a.w - b.w).abs() < 1e-6 && (a.h - b.h).abs() < 1e-6 && deep_count(&a.nodes) == deep_count(&b.nodes)
}

/// Adds the library's symbols `doc` doesn't have: their objects get numbers of their own, their
/// texts stories of their own, and the symbols they hold point at their copies.
fn merge_symbols(doc: &mut Document, lib: &Document) -> usize {
    let mut map: HashMap<u64, u64> = HashMap::new();
    let mut fresh: Vec<&Symbol> = vec![];
    for s in &lib.symbols {
        if let Some(d) = doc.symbols.iter().find(|d| same_symbol(d, s)) {
            map.insert(s.id, d.id);
            continue;
        }
        let id = doc.new_id();
        map.insert(s.id, id);
        fresh.push(s);
    }
    for s in &fresh {
        let mut nodes = s.nodes.clone();
        let mut next = doc.next_id + 1;
        for n in &mut nodes {
            n.reassign_ids(&mut next);
        }
        doc.next_id = next;
        for n in &mut nodes {
            n.walk_mut(&mut |c| {
                if let Some(l) = c.symbol.as_mut() {
                    if let Some(&to) = map.get(&l.id) {
                        l.id = to;
                    }
                }
                if let Kind::Text(t) = &mut c.kind {
                    if let Some(st) = lib.story(t.story).cloned() {
                        let sid = doc.new_id();
                        doc.stories.push(Story { id: sid, paras: st.paras, frames: vec![c.id], notes: st.notes });
                        t.story = sid;
                    }
                }
            });
        }
        let name = free_name(&s.name, |c| doc.symbols.iter().any(|x| x.name == c));
        let id = map.get(&s.id).copied().unwrap_or_else(|| doc.new_id());
        doc.symbols.push(Symbol { id, name, nodes, w: s.w, h: s.h });
    }
    fresh.len()
}

/// Adds the library's motifs, symbols, patterns, corners and arrowheads to `doc` and its shapes to
/// `shapes`, each one not there yet. What came in.
pub fn merge(doc: &mut Document, shapes: &mut Vec<UserShape>, lib: &Document) -> Counts {
    let motifs = merge_named(&mut doc.library.motifs, &lib.library.motifs, |m| m.name.clone(), |m, n| m.name = n);
    let patterns = merge_named(&mut doc.library.patterns, &lib.library.patterns, |m| m.name.clone(), |m, n| m.name = n);
    let corners = merge_named(&mut doc.library.corners, &lib.library.corners, |m| m.name.clone(), |m, n| m.name = n);
    crate::model_ext::register_corners(&doc.library.corners);
    let arrows = merge_named(&mut doc.library.arrows, &lib.library.arrows, |m| m.name.clone(), |m, n| m.name = n);
    let symbols = merge_symbols(doc, lib);
    let shapes = merge_named(shapes, &lib.shapes, |s| s.name.clone(), |s, n| s.name = n);
    Counts { motifs, symbols, patterns, corners, shapes, arrows }
}

impl App {
    /// The person's own shapes («Formas personalizadas»).
    pub(crate) fn custom_shapes(&self) -> Vec<UserShape> {
        self.settings.shape_libs.iter().flat_map(|l| l.shapes.iter().cloned()).collect()
    }

    /// «Crear librería» for `kind`: where to save it is asked, then the document's own ones are
    /// saved there (nothing to save: a note says so).
    pub(crate) fn create_library(&mut self, kind: LibKind, now: f64) {
        let shapes = self.custom_shapes();
        let have = match self.tab() {
            Some(t) => own_count(&t.doc, &shapes, kind),
            None if kind == LibKind::Shapes => shapes.len(),
            None => 0,
        };
        if have == 0 {
            let msg = match kind {
                LibKind::Shapes => "Todavía no tienes formas personalizadas para guardar en una librería.".to_string(),
                _ => format!("Este documento no tiene {} {} para guardar en una librería.", kind.plural(), kind.own()),
            };
            self.notify(msg, now);
            return;
        }
        self.ask_file(FileWhat::SaveLibrary(kind));
    }

    /// «Abrir librería»: a library file to add to the document.
    pub(crate) fn open_library(&mut self, kind: LibKind) {
        self.ask_file(FileWhat::OpenLibrary(kind));
    }

    /// Writes the library of `kind` at `path`.
    pub(crate) fn write_library(&mut self, kind: LibKind, path: &Path, now: f64) {
        let mut path = path.to_path_buf();
        if !is_library(&path) {
            path.set_extension(EXT);
        }
        let shapes = self.custom_shapes();
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| kind.default_name());
        let lib = match self.tab() {
            Some(t) => library_document(&t.doc, kind, &shapes, &name),
            None => {
                let blank = crate::sample::new_document(&crate::sample::NewDoc { title: name.clone(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false });
                library_document(&blank, kind, &shapes, &name)
            }
        };
        let what = Counts::of(&lib).describe();
        match library_bytes(&lib).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            Ok(()) => self.notify(format!("Librería «{name}» guardada: {what}."), now),
            Err(e) => self.notify(format!("No se pudo guardar la librería: {e}"), now),
        }
    }

    /// Adds the library at `path` to the document (its shapes to the person's); with no document
    /// open, it opens as one.
    pub(crate) fn import_library(&mut self, path: &Path, now: f64) -> bool {
        let lib = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| read_library(&b)) {
            Ok(l) => l,
            Err(e) => {
                self.notify(format!("No se pudo abrir la librería {}: {e}", path.display()), now);
                return false;
            }
        };
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Librería".into());
        crate::shapelib::one_library(&mut self.settings.shape_libs);
        if self.tab().is_none() {
            crate::model_ext::register_corners(&lib.library.corners);
            let mut shapes = self.custom_shapes();
            let came = merge_named(&mut shapes, &lib.shapes, |s| s.name.clone(), |s, n| s.name = n);
            if came > 0 {
                self.set_custom_shapes(shapes);
            }
            self.docs.push(DocTab::new(lib, None));
            self.active = self.docs.len() - 1;
            self.notify(format!("Librería «{name}» abierta como documento."), now);
            return true;
        }
        let mut shapes = self.custom_shapes();
        let mut got = Counts::default();
        self.edit("Abrir librería", |t| got = merge(&mut t.doc, &mut shapes, &lib));
        if got.shapes > 0 {
            self.set_custom_shapes(shapes);
        }
        let msg = if got.total() == 0 {
            if Counts::of(&lib).total() == 0 {
                format!("La librería «{name}» está vacía.")
            } else {
                format!("Todo lo de la librería «{name}» ya está en este documento.")
            }
        } else {
            format!("Librería «{name}»: se añadieron {}.", got.describe())
        };
        self.notify(msg, now);
        true
    }

    /// Keeps `shapes` as the person's «Formas personalizadas».
    pub(crate) fn set_custom_shapes(&mut self, shapes: Vec<UserShape>) {
        crate::shapelib::one_library(&mut self.settings.shape_libs);
        if self.settings.shape_libs.is_empty() {
            self.settings.shape_libs.push(crate::shapelib::UserLibrary { name: crate::shapelib::CUSTOM.into(), shapes: vec![] });
        }
        self.settings.shape_libs[0].shapes = shapes;
        self.settings.save();
    }

    /// The two icons «Crear librería» and «Abrir librería» for `kind`, in the row being laid out.
    pub(crate) fn library_icons(&mut self, ui: &mut egui::Ui, kind: LibKind) {
        let pal = self.pal;
        let now = ui.input(|i| i.time);
        if crate::theme::icon_button(ui, &pal, "book-plus", 22.0, false, &kind.save_tip()).clicked() {
            self.create_library(kind, now);
        }
        if crate::theme::icon_button(ui, &pal, "book-open", 22.0, false, &kind.open_tip()).clicked() {
            self.open_library(kind);
        }
    }
}

/// The self test's checks of libraries: saved and read back, added to another document once
/// (opening it again adds nothing), names kept apart, symbols with objects of their own.
pub fn selftest(ck: &mut dyn FnMut(&str, bool)) {
    let mut doc = crate::sample::sample_document();
    let tile = PatternTile { name: "Rombos".into(), w: 10.0, h: 10.0, shapes: vec![], image: None };
    doc.library.patterns.push(tile.clone());
    doc.library.motifs.push(Motif { name: "Hojas".into(), ..Default::default() });
    doc.library.arrows.push(Marker { name: "Mi punta".into(), ..Default::default() });
    let sq = {
        let mut b = kurbo::BezPath::new();
        b.move_to((0.0, 0.0));
        b.line_to((1.0, 0.0));
        b.line_to((1.0, 1.0));
        b.close_path();
        VPath::from_bez(&b)
    };
    doc.library.corners.push(CustomCorner { name: "Muesca".into(), path: sq.clone(), repeat: 2, mirror: false });
    let shapes = vec![UserShape { name: "Triángulo mío".into(), path: sq, aspect: 1.0 }];
    // A symbol with a shape in it.
    let shape = crate::sample::shape_node(&mut doc, "Cuadro", Geom::Rect { w: 20.0, h: 10.0, r: 0.0, rc: None, ck: None }, 0.0, 0.0, Paint::Solid(Rgba::hex(0x6432C8)), StrokeStyle::default());
    let sid = doc.new_id();
    doc.symbols.push(Symbol { id: sid, name: "Sello".into(), nodes: vec![shape], w: 20.0, h: 10.0 });
    for kind in LibKind::ALL {
        let lib = library_document(&doc, kind, &shapes, &kind.default_name());
        let bytes = library_bytes(&lib);
        let back = bytes.as_ref().ok().and_then(|b| read_library(b).ok());
        let c = back.as_ref().map(Counts::of).unwrap_or_default();
        let only = c.total() == own_count(&doc, &shapes, kind) && c.total() > 0;
        ck(&format!("Librería de {}: se guarda y se lee con lo suyo", kind.plural()), back.is_some() && only);
    }
    // Into another document: everything once.
    let mut other = crate::sample::sample_document();
    let mut mine: Vec<UserShape> = vec![];
    let mut total = Counts::default();
    for kind in LibKind::ALL {
        let lib = library_document(&doc, kind, &shapes, "x");
        let got = merge(&mut other, &mut mine, &lib);
        total.motifs += got.motifs;
        total.symbols += got.symbols;
        total.patterns += got.patterns;
        total.corners += got.corners;
        total.shapes += got.shapes;
        total.arrows += got.arrows;
    }
    ck("Abrir librería: cada cosa llega una vez", total == Counts { motifs: 1, symbols: 1, patterns: 1, corners: 1, shapes: 1, arrows: 1 } && other.library.patterns.iter().any(|p| p.name == "Rombos"));
    let again = LibKind::ALL.iter().map(|k| merge(&mut other, &mut mine, &library_document(&doc, *k, &shapes, "x")).total()).sum::<usize>();
    ck("Abrir la misma librería otra vez no añade nada", again == 0);
    // One named like another but different comes in as «nombre 2».
    let mut third = crate::sample::sample_document();
    third.library.patterns.push(PatternTile { name: "Rombos".into(), w: 30.0, ..tile.clone() });
    let got = merge(&mut third, &mut vec![], &library_document(&doc, LibKind::Patterns, &[], "x"));
    ck("Un patrón distinto con el mismo nombre llega como «Rombos 2»", got.patterns == 1 && third.library.patterns.iter().any(|p| p.name == "Rombos 2"));
    // The symbol's objects have numbers of their own in the document.
    let mut ids = std::collections::HashSet::new();
    let mut unique = true;
    other.all_nodes(&mut |n: &Node| unique &= ids.insert(n.id));
    for s in &other.symbols {
        for n in &s.nodes {
            n.walk(&mut |c| unique &= ids.insert(c.id));
        }
    }
    ck("Los símbolos de una librería tienen números propios en el documento", unique && other.symbols.iter().any(|s| s.name == "Sello"));
    ck("Las librerías se reconocen por su extensión .ydl", is_library(Path::new("/tmp/Mis motivos.YDL")) && !is_library(Path::new("/tmp/a.pdf")));
}

#[cfg(test)]
mod tests {
    #[test]
    fn libraries_round_trip() {
        let mut fails = vec![];
        super::selftest(&mut |name, ok| {
            if !ok {
                fails.push(name.to_string());
            }
        });
        assert!(fails.is_empty(), "{fails:?}");
    }
}
