//! Pack, más herramientas: la hoja de producción (varios troqueles juntos en un pliego), la
//! exportación a cortadoras y plotters con capas separadas (corte, hendido, pegado, sangrado y
//! marcas de registro, en PDF, DXF, SVG y HPGL) y el arte por cara (color o imagen sobre cada cara
//! del troquel, debajo de él, que se ve también en la vista 3D).

use crate::app::{App, DocTab};
use crate::model::*;
use crate::pack::{Net, Package, MM};
use crate::theme::Tip;
use eframe::egui::{self, Color32, Pos2, RichText, Vec2};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape};

// ---------------------------------------------------------------------------------------------
// Qué se escribe

/// Qué capas se escriben además del corte (que va siempre).
#[derive(Clone, Debug, PartialEq)]
pub struct ExportOpts {
    pub crease: bool,
    pub glue: bool,
    pub bleed: bool,
    pub marks: bool,
}

impl Default for ExportOpts {
    fn default() -> Self {
        ExportOpts { crease: true, glue: false, bleed: false, marks: false }
    }
}

/// Lo que se escribe: cada capa con sus trazados (puntos; el origen arriba a la izquierda).
#[derive(Clone, Debug)]
pub struct Art {
    pub title: String,
    pub w: f64,
    pub h: f64,
    pub cuts: Vec<BezPath>,
    pub creases: Vec<BezPath>,
    pub glue: Vec<BezPath>,
    pub bleed: Vec<BezPath>,
    pub marks: Vec<BezPath>,
    pub cut_color: Rgba,
    pub crease_color: Rgba,
    pub line_w: f64,
}

/// El lugar que ocupa un envase en un pliego: su dibujo con el sangrado (sin el texto de las
/// medidas).
pub fn item_rect(net: &Net) -> Rect {
    let mut r = net.area.bounding_box();
    if !net.bleed.elements().is_empty() {
        r = r.union(net.bleed.bounding_box());
    }
    for b in &net.bleed_line {
        r = r.union(b.bounding_box());
    }
    r
}

/// Cuatro marcas de registro (un círculo con una cruz) cerca de las esquinas de un papel de
/// `w` × `h` puntos.
pub fn corner_marks(w: f64, h: f64) -> Vec<BezPath> {
    let (inset, r, arm) = (6.0 * MM, 1.6 * MM, 4.2 * MM);
    [Point::new(inset, inset), Point::new(w - inset, inset), Point::new(inset, h - inset), Point::new(w - inset, h - inset)]
        .into_iter()
        .map(|c| {
            let mut p = kurbo::Circle::new(c, r).to_path(0.05);
            p.move_to((c.x - arm, c.y));
            p.line_to((c.x + arm, c.y));
            p.move_to((c.x, c.y - arm));
            p.line_to((c.x, c.y + arm));
            p
        })
        .collect()
}

fn art_from(p: &Package, w: f64, h: f64) -> Art {
    Art { title: p.kind.name().to_string(), w, h, cuts: vec![], creases: vec![], glue: vec![], bleed: vec![], marks: vec![], cut_color: p.cut, crease_color: p.crease, line_w: p.line_w.max(0.25) }
}

/// Un solo troquel: lo que se escribe, con marcas de registro alrededor si se piden.
pub fn art_single(net: &Net, p: &Package, opts: &ExportOpts) -> Art {
    let r = item_rect(net);
    let pad = if opts.marks { 12.0 * MM } else { 0.0 };
    let mut a = art_from(p, r.width() + 2.0 * pad, r.height() + 2.0 * pad);
    let mv = Affine::translate((pad - r.x0, pad - r.y0));
    let tr = |v: &[BezPath]| -> Vec<BezPath> { v.iter().map(|b| mv * b.clone()).collect() };
    a.cuts = tr(&net.cuts);
    a.creases = tr(&net.creases);
    a.bleed = tr(&net.bleed_line);
    a.glue = net.panels.iter().filter(|q| q.glue).map(|q| mv * q.outline.clone()).collect();
    if opts.marks {
        a.marks = corner_marks(a.w, a.h);
    }
    a
}

// ---------------------------------------------------------------------------------------------
// La hoja de producción

/// Los pliegos que se ofrecen (nombre, ancho y alto en mm); el último es el que se mide a mano.
pub const SHEETS: [(&str, f64, f64); 6] = [("A4 · 210 × 297", 210.0, 297.0), ("A3 · 297 × 420", 297.0, 420.0), ("SRA3 · 320 × 450", 320.0, 450.0), ("50 × 70 cm", 500.0, 700.0), ("70 × 100 cm", 700.0, 1000.0), ("Personalizado", 0.0, 0.0)];

/// Cómo se reparten los troqueles en el pliego.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetSpec {
    pub preset: usize,
    /// El tamaño cuando es personalizado (mm).
    pub w: f64,
    pub h: f64,
    pub margin: f64,
    pub gap: f64,
    /// Cuántas copias (0: todas las que quepan).
    pub copies: u32,
    /// Se pueden girar 90° para aprovechar mejor el pliego.
    pub turn: bool,
    /// Marcas de registro en las esquinas (piden un margen de al menos 9 mm).
    pub marks: bool,
    /// Todos los envases del documento juntos en el pliego (cada uno `copies` veces, una si es 0).
    pub many: bool,
}

impl Default for SheetSpec {
    fn default() -> Self {
        SheetSpec { preset: 1, w: 297.0, h: 420.0, margin: 12.0, gap: 4.0, copies: 0, turn: true, marks: true, many: false }
    }
}

impl SheetSpec {
    pub fn size_mm(&self) -> (f64, f64) {
        if self.preset + 1 < SHEETS.len() {
            (SHEETS[self.preset].1, SHEETS[self.preset].2)
        } else {
            (self.w.max(20.0), self.h.max(20.0))
        }
    }
    /// El margen que se usa (mm): con marcas de registro, al menos 9.
    pub fn margin_mm(&self) -> f64 {
        if self.marks {
            self.margin.max(9.0)
        } else {
            self.margin.max(0.0)
        }
    }
}

/// Dónde va una copia: la esquina de arriba a la izquierda de su caja (puntos) y si va girada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub turned: bool,
}

/// El reparto: dónde va cada copia, cuántas caben como mucho y cuánto del pliego aprovechan.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub places: Vec<Place>,
    pub fit: usize,
    /// El tamaño de la caja de un troquel (puntos), sin girar.
    pub item: (f64, f64),
    /// El pliego (puntos).
    pub sheet: (f64, f64),
    /// El área de trabajo: dentro de los márgenes.
    pub area: Rect,
    /// Qué parte del área ocupan las cajas (0..1).
    pub used: f64,
}

/// Cuántas cajas de `w` × `h` caben en filas y columnas en `big_w` × `big_h` con `gap` entre ellas.
fn grid(w: f64, h: f64, big_w: f64, big_h: f64, gap: f64) -> (usize, usize) {
    if w <= 0.0 || h <= 0.0 || big_w < w - 1e-6 || big_h < h - 1e-6 {
        return (0, 0);
    }
    let c = ((big_w + gap) / (w + gap) + 1e-9).floor().max(0.0) as usize;
    let r = ((big_h + gap) / (h + gap) + 1e-9).floor().max(0.0) as usize;
    (c, r)
}

struct Block {
    x: f64,
    y: f64,
    cols: usize,
    rows: usize,
    turned: bool,
}

/// Reparte cajas de `item_w` × `item_h` puntos en el pliego: la cuadrícula de siempre, la girada, o
/// un bloque de una clase y el resto del pliego con la otra (lo que más copias dé).
pub fn plan(item_w: f64, item_h: f64, spec: &SheetSpec) -> Plan {
    let (sw, sh) = spec.size_mm();
    let (sw, sh) = (sw * MM, sh * MM);
    let margin = spec.margin_mm() * MM;
    let gap = spec.gap.max(0.0) * MM;
    let area = Rect::new(margin, margin, (sw - margin).max(margin), (sh - margin).max(margin));
    let (aw, ah) = (area.width(), area.height());
    let dims = |turned: bool| if turned { (item_h, item_w) } else { (item_w, item_h) };
    let mut best: Vec<Block> = vec![];
    let mut best_n = 0usize;
    {
        let mut consider = |blocks: Vec<Block>| {
            let n: usize = blocks.iter().map(|b| b.cols * b.rows).sum();
            if n > best_n {
                best_n = n;
                best = blocks;
            }
        };
        for first_turned in [false, true] {
            if first_turned && !spec.turn {
                continue;
            }
            let (w1, h1) = dims(first_turned);
            let (c1, r1) = grid(w1, h1, aw, ah, gap);
            consider(vec![Block { x: 0.0, y: 0.0, cols: c1, rows: r1, turned: first_turned }]);
            if !spec.turn {
                continue;
            }
            let (w2, h2) = dims(!first_turned);
            // A block of one kind and the rest of the width (or of the height) with the other.
            for k in 1..=c1 {
                let used = k as f64 * (w1 + gap);
                let (c2, r2) = grid(w2, h2, aw - used, ah, gap);
                consider(vec![Block { x: 0.0, y: 0.0, cols: k, rows: r1, turned: first_turned }, Block { x: used, y: 0.0, cols: c2, rows: r2, turned: !first_turned }]);
            }
            for k in 1..=r1 {
                let used = k as f64 * (h1 + gap);
                let (c2, r2) = grid(w2, h2, aw, ah - used, gap);
                consider(vec![Block { x: 0.0, y: 0.0, cols: c1, rows: k, turned: first_turned }, Block { x: 0.0, y: used, cols: c2, rows: r2, turned: !first_turned }]);
            }
        }
    }
    let mut places = vec![];
    for b in &best {
        let (w, h) = dims(b.turned);
        for r in 0..b.rows {
            for c in 0..b.cols {
                places.push(Place { x: area.x0 + b.x + c as f64 * (w + gap), y: area.y0 + b.y + r as f64 * (h + gap), turned: b.turned });
            }
        }
    }
    let fit = places.len();
    if spec.copies > 0 {
        places.truncate(spec.copies as usize);
    }
    let used = if aw * ah > 0.0 { places.len() as f64 * item_w * item_h / (aw * ah) } else { 0.0 };
    Plan { places, fit, item: (item_w, item_h), sheet: (sw, sh), area, used }
}

/// De las coordenadas de un troquel (cuya caja es `r`) a su lugar en el pliego.
pub fn place_affine(r: Rect, p: &Place) -> Affine {
    if p.turned {
        // A quarter turn: its box becomes h wide and w tall, its corner at (x, y).
        Affine::new([0.0, 1.0, -1.0, 0.0, p.x + r.height() + r.y0, p.y - r.x0])
    } else {
        Affine::translate((p.x - r.x0, p.y - r.y0))
    }
}

/// Todas las copias del troquel en el pliego, listas para escribir.
pub fn art_sheet(net: &Net, p: &Package, plan: &Plan, spec: &SheetSpec) -> Art {
    let r = item_rect(net);
    let mut a = art_from(p, plan.sheet.0, plan.sheet.1);
    for pl in &plan.places {
        let m = place_affine(r, pl);
        a.cuts.extend(net.cuts.iter().map(|b| m * b.clone()));
        a.creases.extend(net.creases.iter().map(|b| m * b.clone()));
        a.bleed.extend(net.bleed_line.iter().map(|b| m * b.clone()));
        a.glue.extend(net.panels.iter().filter(|q| q.glue).map(|q| m * q.outline.clone()));
    }
    if spec.marks {
        a.marks = corner_marks(a.w, a.h);
    }
    a
}

// ---------------------------------------------------------------------------------------------
// Varios envases en una hoja

/// Cajas distintas por estantes: de la más alta a la más baja, cada una va al primer estante donde
/// cabe (girada si así es más baja y se permite); la que no cabe en ninguno queda sin sitio. Da los
/// sitios (en el orden de `boxes`), el área de trabajo y el pliego (puntos).
pub fn shelf_places(boxes: &[(f64, f64)], spec: &SheetSpec) -> (Vec<Option<Place>>, Rect, (f64, f64)) {
    let (sw, sh) = spec.size_mm();
    let (sw, sh) = (sw * MM, sh * MM);
    let margin = spec.margin_mm() * MM;
    let gap = spec.gap.max(0.0) * MM;
    let area = Rect::new(margin, margin, (sw - margin).max(margin), (sh - margin).max(margin));
    let (aw, ah) = (area.width(), area.height());
    struct Shelf {
        y: f64,
        h: f64,
        x: f64,
    }
    let mut shelves: Vec<Shelf> = vec![];
    let mut out: Vec<Option<Place>> = vec![None; boxes.len()];
    let height_of = |i: usize| if spec.turn { boxes[i].0.min(boxes[i].1) } else { boxes[i].1 };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| height_of(*b).total_cmp(&height_of(*a)));
    for i in order {
        let (w0, h0) = boxes[i];
        // The way it can lie, the shorter first.
        let mut opts: Vec<(f64, f64, bool)> = vec![(w0, h0, false)];
        if spec.turn {
            opts.push((h0, w0, true));
        }
        opts.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut placed = false;
        'shelves: for s in shelves.iter_mut() {
            for &(w, h, turned) in &opts {
                if s.x + w <= aw + 1e-6 && h <= s.h + 1e-6 {
                    out[i] = Some(Place { x: area.x0 + s.x, y: area.y0 + s.y, turned });
                    s.x += w + gap;
                    placed = true;
                    break 'shelves;
                }
            }
        }
        if !placed {
            let y = shelves.last().map(|s| s.y + s.h + gap).unwrap_or(0.0);
            for &(w, h, turned) in &opts {
                if w <= aw + 1e-6 && y + h <= ah + 1e-6 {
                    out[i] = Some(Place { x: area.x0, y: area.y0 + y, turned });
                    shelves.push(Shelf { y, h, x: w + gap });
                    break;
                }
            }
        }
    }
    (out, area, (sw, sh))
}

/// Una caja puesta en el pliego: su troquel, su envase, su caja y su sitio.
#[derive(Clone)]
pub struct Placed {
    pub net: std::sync::Arc<Net>,
    pub pkg: Package,
    pub rect: Rect,
    pub place: Place,
}

/// El pliego como se escribe y se dibuja: las cajas puestas, el pliego, el área de trabajo, cuántas
/// quedaron sin sitio y qué parte del área ocupan.
#[derive(Clone)]
pub struct Sheet {
    pub items: Vec<Placed>,
    pub size: (f64, f64),
    pub area: Rect,
    pub unplaced: usize,
    pub used: f64,
    /// Cuántas copias cabrían (en un solo envase) o las puestas (en varios).
    pub fit: usize,
    pub many: bool,
}

impl Sheet {
    /// Copias de un solo envase, como las reparte `plan`.
    pub fn single(net: &std::sync::Arc<Net>, pkg: &Package, plan: &Plan) -> Sheet {
        let rect = item_rect(net);
        let items = plan.places.iter().map(|pl| Placed { net: net.clone(), pkg: pkg.clone(), rect, place: *pl }).collect();
        Sheet { items, size: plan.sheet, area: plan.area, unplaced: 0, used: plan.used, fit: plan.fit, many: false }
    }

    /// Todos los envases de `list`, `copies` veces cada uno, por estantes.
    pub fn many(list: &[(std::sync::Arc<Net>, Package)], copies: u32, spec: &SheetSpec) -> Sheet {
        let mut boxes = vec![];
        let mut owners = vec![];
        for (i, (net, _)) in list.iter().enumerate() {
            let r = item_rect(net);
            for _ in 0..copies.max(1) {
                boxes.push((r.width(), r.height()));
                owners.push(i);
            }
        }
        let (places, area, size) = shelf_places(&boxes, spec);
        let mut items = vec![];
        let mut unplaced = 0;
        let mut used_area = 0.0;
        for (k, pl) in places.iter().enumerate() {
            match pl {
                Some(pl) => {
                    let (net, pkg) = &list[owners[k]];
                    items.push(Placed { net: net.clone(), pkg: pkg.clone(), rect: item_rect(net), place: *pl });
                    used_area += boxes[k].0 * boxes[k].1;
                }
                None => unplaced += 1,
            }
        }
        let used = if area.width() * area.height() > 0.0 { used_area / (area.width() * area.height()) } else { 0.0 };
        let fit = items.len();
        Sheet { items, size, area, unplaced, used, fit, many: true }
    }
}

/// Lo que se escribe del pliego: todas las cajas, cada una en su sitio, y las marcas de registro.
pub fn art_of(s: &Sheet, marks: bool) -> Art {
    let base = s.items.first().map(|i| i.pkg.clone()).unwrap_or_default();
    let mut a = art_from(&base, s.size.0, s.size.1);
    if s.many {
        a.title = "Hoja de producción".into();
    }
    for it in &s.items {
        let m = place_affine(it.rect, &it.place);
        a.cuts.extend(it.net.cuts.iter().map(|b| m * b.clone()));
        a.creases.extend(it.net.creases.iter().map(|b| m * b.clone()));
        a.bleed.extend(it.net.bleed_line.iter().map(|b| m * b.clone()));
        a.glue.extend(it.net.panels.iter().filter(|q| q.glue).map(|q| m * q.outline.clone()));
    }
    if marks {
        a.marks = corner_marks(a.w, a.h);
    }
    a
}

/// Añade a `t` una página del tamaño del pliego con cada caja como envase (sus medidas y rótulos
/// fuera, para que la hoja salga limpia) y las marcas de registro. Devuelve su lugar.
pub fn build_page_of(t: &mut DocTab, s: &Sheet, marks: bool) -> usize {
    let base = s.items.first().map(|i| i.pkg.clone()).unwrap_or_default();
    for (name, color) in [("Corte", base.cut), ("Hendido", base.crease)] {
        if !t.doc.swatches.iter().any(|x| x.name == name) {
            t.doc.swatches.push(Swatch { name: name.into(), color, cmyk: false, spot: true });
        }
    }
    let pid = t.doc.new_id();
    let mut pg = Page::new(pid, "Hoja de producción", s.size.0, s.size.1);
    pg.margins = [0.0; 4];
    pg.bg = Some(Rgba::WHITE);
    let lid = t.doc.new_id();
    let mut layer = Node::new(lid, "Capa 1", Kind::Group);
    for (k, it) in s.items.iter().enumerate() {
        let nid = t.doc.new_id();
        let mut pk = it.pkg.clone();
        pk.built = None;
        pk.dims_text = false;
        pk.labels = false;
        layer.children.push(Node::new(nid, &format!("{} {}", it.pkg.kind.name(), k + 1), Kind::Shape(ShapeData { geom: Geom::Pack(Box::new(pk)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::from(place_affine(it.rect, &it.place)), frame: false })));
    }
    if marks {
        for m in corner_marks(s.size.0, s.size.1) {
            let nid = t.doc.new_id();
            layer.children.push(Node::new(nid, "Marca de registro", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&m)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 0.5), xf: Xf::default(), frame: false })));
        }
    }
    pg.layers.push(layer);
    t.doc.pages.push(pg);
    t.page = t.doc.pages.len() - 1;
    t.need_fit = true;
    t.doc.pages.len() - 1
}

// ---------------------------------------------------------------------------------------------
// Los archivos

/// Un trazado como líneas rectas (varios trozos si tiene varios subtrazados).
fn polylines(p: &BezPath, tol: f64) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut cur: Vec<Point> = vec![];
    kurbo::flatten(p.iter(), tol, |el| match el {
        PathEl::MoveTo(q) => {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            cur.push(q);
        }
        PathEl::LineTo(q) => cur.push(q),
        PathEl::ClosePath => {
            if let Some(f) = cur.first().copied() {
                if cur.last().is_some_and(|l| l.distance(f) > 1e-9) {
                    cur.push(f);
                }
            }
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn hex(c: Rgba) -> String {
    let [r, g, b, _] = c.to_u8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Las capas que se escriben: nombre en DXF, nombre del grupo en SVG y tinta plana, número de
/// lápiz de HPGL, color de DXF, color, y los trazados.
struct Layer<'a> {
    dxf: &'static str,
    name: &'static str,
    pen: u8,
    dxf_color: u8,
    color: Rgba,
    dash: bool,
    paths: &'a [BezPath],
}

fn layers<'a>(a: &'a Art, o: &ExportOpts) -> Vec<Layer<'a>> {
    let mut v = vec![];
    if o.bleed && !a.bleed.is_empty() {
        v.push(Layer { dxf: "SANGRADO", name: "Sangrado", pen: 4, dxf_color: 6, color: Rgba::hex(0xE6007E), dash: true, paths: &a.bleed });
    }
    if o.glue && !a.glue.is_empty() {
        v.push(Layer { dxf: "PEGADO", name: "Pegado", pen: 3, dxf_color: 3, color: Rgba::hex(0x008FDC), dash: false, paths: &a.glue });
    }
    if o.crease && !a.creases.is_empty() {
        v.push(Layer { dxf: "HENDIDO", name: "Hendido", pen: 2, dxf_color: 5, color: a.crease_color, dash: true, paths: &a.creases });
    }
    v.push(Layer { dxf: "CORTE", name: "Corte", pen: 1, dxf_color: 1, color: a.cut_color, dash: false, paths: &a.cuts });
    if o.marks && !a.marks.is_empty() {
        v.push(Layer { dxf: "REGISTRO", name: "Registro", pen: 5, dxf_color: 7, color: Rgba::BLACK, dash: false, paths: &a.marks });
    }
    v
}

/// DXF (R12, milímetros): una capa por cada cosa (CORTE, HENDIDO, PEGADO, SANGRADO, REGISTRO).
pub fn art_dxf(a: &Art, o: &ExportOpts) -> String {
    let ls = layers(a, o);
    let mut out = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    out.push_str(&format!("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n{}\n", ls.len()));
    for l in &ls {
        out.push_str(&format!("0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\nCONTINUOUS\n", l.dxf, l.dxf_color));
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for l in &ls {
        for p in l.paths {
            for sub in polylines(p, 0.1) {
                for w in sub.windows(2) {
                    let (x1, y1) = (w[0].x / MM, (a.h - w[0].y) / MM);
                    let (x2, y2) = (w[1].x / MM, (a.h - w[1].y) / MM);
                    out.push_str(&format!("0\nLINE\n8\n{}\n10\n{x1:.4}\n20\n{y1:.4}\n30\n0.0\n11\n{x2:.4}\n21\n{y2:.4}\n31\n0.0\n", l.dxf));
                }
            }
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

/// SVG (milímetros): un grupo por capa.
pub fn art_svg(a: &Art, o: &ExportOpts) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.3}mm\" height=\"{:.3}mm\" viewBox=\"0 0 {:.3} {:.3}\">\n<title>{}</title>\n",
        a.w / MM,
        a.h / MM,
        a.w,
        a.h,
        a.title.replace('<', "&lt;")
    );
    for l in layers(a, o) {
        let dash = if l.dash { format!(" stroke-dasharray=\"{:.2} {:.2}\"", a.line_w.max(0.5) * 8.0, a.line_w.max(0.5) * 5.0) } else { String::new() };
        let fill = if l.name == "Pegado" { format!("fill=\"{}\" fill-opacity=\"0.12\" stroke=\"none\"", hex(l.color)) } else { format!("fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dash}", hex(l.color), a.line_w) };
        out.push_str(&format!("<g id=\"{}\" {fill}>", l.name));
        for p in l.paths {
            out.push_str(&format!("<path d=\"{}\"/>", p.to_svg()));
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// HPGL para plotters de corte: un lápiz por capa (1 corte, 2 hendido, 3 pegado, 4 sangrado, 5
/// registro), 40 unidades por milímetro, el origen abajo a la izquierda.
pub fn art_hpgl(a: &Art, o: &ExportOpts) -> String {
    let mut out = String::from("IN;\n");
    let at = |p: Point| format!("{},{}", (p.x / MM * 40.0).round() as i64, ((a.h - p.y) / MM * 40.0).round() as i64);
    for l in layers(a, o) {
        out.push_str(&format!("SP{};\n", l.pen));
        for p in l.paths {
            for sub in polylines(p, 0.1) {
                out.push_str(&format!("PU{};PD{};\n", at(sub[0]), sub[1..].iter().map(|q| at(*q)).collect::<Vec<_>>().join(",")));
            }
        }
    }
    out.push_str("PU;SP0;\n");
    out
}

/// PDF vectorial: cada capa en su tinta plana («Corte», «Hendido», «Pegado», «Sangrado»,
/// «Registro»), la página tan grande como lo escrito.
pub fn art_pdf(a: &Art, o: &ExportOpts) -> Vec<u8> {
    let ls = layers(a, o);
    let (w, h) = (a.w, a.h);
    let tr = |q: Point| (q.x, h - q.y);
    let mut content = format!("q\n{:.3} w 1 J 1 j\n", a.line_w);
    for (i, l) in ls.iter().enumerate() {
        content.push_str(&format!("/CS{i} CS 1 SCN\n"));
        if l.dash {
            content.push_str(&format!("[{:.2} {:.2}] 0 d\n", a.line_w.max(0.5) * 8.0, a.line_w.max(0.5) * 5.0));
        } else {
            content.push_str("[] 0 d\n");
        }
        let filled = l.name == "Pegado";
        for p in l.paths {
            let mut cur = Point::ZERO;
            for el in p.iter() {
                match el {
                    PathEl::MoveTo(q) => {
                        let (x, y) = tr(q);
                        content.push_str(&format!("{x:.3} {y:.3} m\n"));
                        cur = q;
                    }
                    PathEl::LineTo(q) => {
                        let (x, y) = tr(q);
                        content.push_str(&format!("{x:.3} {y:.3} l\n"));
                        cur = q;
                    }
                    PathEl::QuadTo(c, q) => {
                        let c1 = cur + (c - cur) * (2.0 / 3.0);
                        let c2 = q + (c - q) * (2.0 / 3.0);
                        let ((x1, y1), (x2, y2), (x, y)) = (tr(c1), tr(c2), tr(q));
                        content.push_str(&format!("{x1:.3} {y1:.3} {x2:.3} {y2:.3} {x:.3} {y:.3} c\n"));
                        cur = q;
                    }
                    PathEl::CurveTo(c1, c2, q) => {
                        let ((x1, y1), (x2, y2), (x, y)) = (tr(c1), tr(c2), tr(q));
                        content.push_str(&format!("{x1:.3} {y1:.3} {x2:.3} {y2:.3} {x:.3} {y:.3} c\n"));
                        cur = q;
                    }
                    PathEl::ClosePath => content.push_str("h\n"),
                }
            }
            content.push_str(if filled { "f\n" } else { "S\n" });
        }
    }
    content.push_str("Q\n");
    let cmyk = |c: Rgba| {
        let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
        let k = 1.0 - r.max(g).max(b);
        let d = (1.0 - k).max(1e-9);
        ((1.0 - r - k) / d, (1.0 - g - k) / d, (1.0 - b - k) / d, k)
    };
    let sep = |name: &str, c: Rgba| {
        let (cc, m, y, k) = cmyk(c);
        format!("[/Separation /{name} /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [{cc:.3} {m:.3} {y:.3} {k:.3}] /N 1 >>]")
    };
    // Objects: 1 catalog, 2 pages, 3 page, 4 contents, 5.. the inks, last the info.
    let spaces: Vec<String> = ls.iter().map(|l| sep(l.name, l.color)).collect();
    let space_refs: Vec<String> = (0..ls.len()).map(|i| format!("/CS{i} {} 0 R", 5 + i)).collect();
    let info_id = 5 + ls.len();
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.3} {h:.3}] /Resources << /ColorSpace << {} >> >> /Contents 4 0 R >>", space_refs.join(" ")),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ];
    objs.extend(spaces);
    objs.push(format!("<< /Title ({}) /Producer (YA! Design) >>", a.title.chars().filter(|c| c.is_ascii()).collect::<String>()));
    let mut out: Vec<u8> = b"%PDF-1.6\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

/// Los formatos de salida: nombre, extensión y para qué sirve.
pub const FORMATS: [(&str, &str, &str); 4] = [
    ("PDF", "pdf", "PDF vectorial: cada capa en su tinta plana (Corte, Hendido, Pegado, Sangrado y Registro)"),
    ("DXF", "dxf", "Para mesas de corte y CAD: una capa por cada cosa (CORTE, HENDIDO, PEGADO, SANGRADO y REGISTRO)"),
    ("SVG", "svg", "Para cortadoras y editores vectoriales: un grupo por capa"),
    ("HPGL", "plt", "Para plotters de corte: un lápiz por capa (1 corte, 2 hendido, 3 pegado, 4 sangrado, 5 registro)"),
];

/// Los bytes de lo escrito en el formato `ext`.
pub fn art_bytes(a: &Art, o: &ExportOpts, ext: &str) -> Vec<u8> {
    match ext {
        "dxf" => art_dxf(a, o).into_bytes(),
        "svg" => art_svg(a, o).into_bytes(),
        "plt" => art_hpgl(a, o).into_bytes(),
        _ => art_pdf(a, o),
    }
}

// ---------------------------------------------------------------------------------------------
// El arte por cara

/// Una cara del troquel: su nombre, las piezas que la forman (sus lugares en la red) y su tamaño.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub name: String,
    pub panels: Vec<usize>,
    pub w_mm: f64,
    pub h_mm: f64,
}

/// Las caras con nombre de una red (las pestañas de pegado no cuentan), cada nombre una vez.
pub fn faces_of(net: &Net) -> Vec<Face> {
    let mut out: Vec<Face> = vec![];
    for (i, p) in net.panels.iter().enumerate() {
        if p.glue || p.name.trim().is_empty() {
            continue;
        }
        match out.iter_mut().find(|f| f.name == p.name) {
            Some(f) => f.panels.push(i),
            None => {
                let b = p.outline.bounding_box();
                out.push(Face { name: p.name.clone(), panels: vec![i], w_mm: b.width() / MM, h_mm: b.height() / MM });
            }
        }
    }
    out
}

/// Pone `node` justo debajo del objeto `below` (en su misma capa). Falso si no está.
fn insert_below(t: &mut DocTab, below: u64, node: Node) -> bool {
    let Some(p) = t.doc.find(below) else { return false };
    match t.doc.siblings_mut(&p) {
        Some((list, i)) => {
            list.insert(i, node);
            true
        }
        None => false,
    }
}

/// Rellena de `color` cada pieza de la cara `face` del envase `id` con un trazado debajo de él (así
/// se ve en la vista 3D). Devuelve cuántos puso. (Un paso del historial lo da quien llama.)
pub fn fill_face(t: &mut DocTab, id: u64, net: &Net, xf: Affine, face: &str, color: Rgba) -> usize {
    let mut made = 0;
    for p in net.panels.iter().filter(|q| q.name == face && !q.glue) {
        let nid = t.doc.new_id();
        let path = xf * p.outline.clone();
        let node = Node::new(nid, &format!("Cara · {face}"), Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&path)), fill: Paint::Solid(color), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
        if insert_below(t, id, node) {
            made += 1;
        }
    }
    made
}

/// Pone la imagen `pm` cubriendo la primera pieza de la cara `face` (recortada a su caja), debajo
/// del envase `id`. Falso si no hay tal cara.
pub fn image_on_face(t: &mut DocTab, id: u64, net: &Net, xf: Affine, face: &str, pm: tiny_skia::Pixmap) -> bool {
    let Some(p) = net.panels.iter().find(|q| q.name == face && !q.glue) else { return false };
    let r = (xf * p.outline.clone()).bounding_box();
    let node = crate::sample::picture_frame(&mut t.doc, &format!("Imagen · {face}"), r.x0, r.y0, r.width(), r.height(), pm, false);
    insert_below(t, id, node)
}

// ---------------------------------------------------------------------------------------------
// Las tarjetas de las opciones

/// Si una captura pidió esta tarjeta abierta (YADESIGN_TEST=m2-pack-<nombre>); la comprobación de
/// que todo cabe (YADESIGN_TEST=overflow) las abre todas.
fn test_open(name: &str) -> bool {
    std::env::var("YADESIGN_TEST").is_ok_and(|t| t == "overflow" || t.starts_with(&format!("m2-pack-{name}")))
}

/// Lo que Pack recuerda de estas tarjetas mientras está abierto.
#[derive(Clone, Debug, PartialEq)]
pub struct PackMore {
    pub export: ExportOpts,
    pub sheet: SheetSpec,
    pub face_color: Rgba,
}

impl Default for PackMore {
    fn default() -> Self {
        PackMore { export: ExportOpts::default(), sheet: SheetSpec::default(), face_color: Rgba::hex(0xF2B33D) }
    }
}

impl App {
    /// Escribe `art` en el archivo que la persona elige.
    fn pack_write_art(&mut self, art: &Art, ext: &str) {
        let now = self.pack.now;
        let name = format!("{} (troquel)", art.title);
        let bytes = art_bytes(art, &self.pack.more.export, ext);
        let Some(path) = crate::fileio::pick_save(&name, ext) else { return };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.notify(format!("Troquel guardado: {}", path.display()), now),
            Err(e) => self.notify(format!("No se pudo guardar el troquel: {e}"), now),
        }
    }

    /// La tarjeta «Exportar troquel»: qué capas llevan y el formato.
    pub(crate) fn pack_export_card(&mut self, ui: &mut egui::Ui, id: u64) {
        let pal = self.pal;
        let mut o = self.pack.more.export.clone();
        let mut go: Option<&'static str> = None;
        let mut expand = false;
        crate::theme::section(ui, &pal, "Exportar troquel", None, |ui| {            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                crate::theme::checkbox(ui, &mut o.crease, "Hendido").on_hover_text("Las líneas de plegado");
                crate::theme::checkbox(ui, &mut o.glue, "Pegado").on_hover_text("Las zonas donde va el pegamento");
                crate::theme::checkbox(ui, &mut o.bleed, "Sangrado").on_hover_text("El borde del sangrado alrededor del troquel");
                crate::theme::checkbox(ui, &mut o.marks, "Marcas de registro").on_hover_text("Cuatro círculos con cruz en las esquinas, con los que una cortadora óptica se orienta");
            });
            ui.horizontal_wrapped(|ui| {
                for (label, ext, tip) in FORMATS {
                    if ui.button(label).tip(tip).clicked() {
                        go = Some(ext);
                    }
                }
            });
            if ui.button("Convertir en objetos").tip("El troquel como trazados editables en Draw y Form").clicked() {
                expand = true;
            }
        });
        self.pack.more.export = o;
        if let Some(ext) = go {
            if let Some((p, _, _)) = self.pack_of(id) {
                let p = p.clone();
                let net = p.net(&self.fonts);
                let art = art_single(&net, &p, &self.pack.more.export);
                self.pack_write_art(&art, ext);
            }
        }
        if expand {
            self.pack_expand(id);
        }
    }

    /// La tarjeta «Hoja de producción»: cuántos troqueles caben en un pliego y cómo, con su
    /// dibujo, el PDF, DXF, SVG o HPGL de la hoja y «Crear en un Lienzo nuevo».
    pub(crate) fn pack_sheet_card(&mut self, ui: &mut egui::Ui, id: u64) {
        let pal = self.pal;
        let Some((p, _, _)) = self.pack_of(id) else { return };
        let p = p.clone();
        let net = p.net(&self.fonts);
        let r = item_rect(&net);
        let mut spec = self.pack.more.sheet.clone();
        let mut go: Option<&'static str> = None;
        let mut create = false;
        // The document's boxes, for putting them all on one sheet.
        let all = self.packs_in_doc();
        let many_ok = all.len() >= 2;
        let mut sheet_out: Option<Sheet> = None;
        crate::theme::fold_section(ui, &pal, "pack-sheet", "Hoja de producción", test_open("sheet"), |ui| {
            ui.horizontal(|ui| {
                crate::theme::fit_label(ui, 44.0, "Pliego");
                crate::theme::combo("pack-sheet-size").width((ui.available_width() - 4.0).max(80.0)).selected_text(SHEETS[spec.preset.min(SHEETS.len() - 1)].0).show_ui(ui, |ui| {
                    for (i, (n, _, _)) in SHEETS.iter().enumerate() {
                        ui.selectable_value(&mut spec.preset, i, *n);
                    }
                });
            });
            let custom = spec.preset + 1 >= SHEETS.len();
            // The names take what their 12-point text measures (as share_w counts them), so the
            // row is exactly as wide as the card.
            let lw = |ui: &egui::Ui, s: &str| crate::theme::text_w(ui, s, 12.0);
            let w = crate::theme::share_w(ui, &["Ancho", "Alto"], 2, 6.0);
            if custom {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    crate::theme::fit_label(ui, lw(ui, "Ancho"), RichText::new("Ancho").size(12.0));
                    crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut spec.w, 20.0..=3000.0, ui.add(crate::units::Num::new(&mut spec.w).range(20.0..=3000.0).speed(1.0).max_decimals(0).suffix(" mm"))));
                    crate::theme::fit_label(ui, lw(ui, "Alto"), RichText::new("Alto").size(12.0));
                    crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut spec.h, 20.0..=3000.0, ui.add(crate::units::Num::new(&mut spec.h).range(20.0..=3000.0).speed(1.0).max_decimals(0).suffix(" mm"))));
                });
            }
            let w = crate::theme::share_w(ui, &["Margen", "Separación"], 2, 6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                crate::theme::fit_label(ui, lw(ui, "Margen"), RichText::new("Margen").size(12.0));
                crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut spec.margin, 0.0..=100.0, ui.add(crate::units::Num::new(&mut spec.margin).range(0.0..=100.0).speed(0.5).max_decimals(1).suffix(" mm"))));
                crate::theme::fit_label(ui, lw(ui, "Separación"), RichText::new("Separación").size(12.0));
                crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut spec.gap, 0.0..=50.0, ui.add(crate::units::Num::new(&mut spec.gap).range(0.0..=50.0).speed(0.2).max_decimals(1).suffix(" mm"))));
            });
            // One box or all the document's (each with its own dieline), on shelves.
            ui.add_enabled_ui(many_ok, |ui| {
                crate::theme::checkbox(ui, &mut spec.many, "Todos los envases del documento").on_hover_text("Pone en un mismo pliego el troquel de cada envase del documento, cada uno con el suyo");
            });
            if !many_ok {
                spec.many = false;
            }
            let mut every = spec.copies == 0;
            if !spec.many {
                ui.horizontal(|ui| {
                    if crate::theme::checkbox(ui, &mut every, "Todas las que quepan").changed() {
                        spec.copies = if every { 0 } else { spec.copies.max(1) };
                    }
                });
            }
            if !every || spec.many {
                ui.horizontal(|ui| {
                    crate::theme::fit_label(ui, if spec.many { 100.0 } else { 44.0 }, if spec.many { "Copias de cada uno" } else { "Copias" });
                    let mut c = spec.copies.max(1);
                    if crate::theme::num_field!(ui, &mut c, 1..=999, ui.add(crate::units::Num::new(&mut c).range(1..=999))).changed() {
                        spec.copies = c;
                    }
                });
            }
            crate::theme::checkbox(ui, &mut spec.turn, "Girar 90° para aprovechar el pliego");
            crate::theme::checkbox(ui, &mut spec.marks, "Marcas de registro en las esquinas");
            // The layout, drawn: one box as many times as it fits, or every box of the document.
            let sheet = if spec.many && many_ok {
                let list: Vec<(std::sync::Arc<Net>, Package)> = all.iter().map(|k| (k.net(&self.fonts), k.clone())).collect();
                Sheet::many(&list, spec.copies, &spec)
            } else {
                Sheet::single(&net, &p, &plan(r.width(), r.height(), &spec))
            };
            let aw = ui.available_width();
            let ph = (aw * (sheet.size.1 / sheet.size.0.max(1.0)) as f32).clamp(90.0, 240.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(aw, ph), egui::Sense::hover());
            let k = ((rect.width() - 2.0) as f64 / sheet.size.0).min((rect.height() - 2.0) as f64 / sheet.size.1).max(1e-6);
            let paper = egui::Rect::from_center_size(rect.center(), Vec2::new((sheet.size.0 * k) as f32, (sheet.size.1 * k) as f32));
            let pt = ui.painter();
            pt.rect_filled(rect, 6.0, if pal.dark { Color32::from_gray(30) } else { Color32::from_gray(228) });
            pt.rect_filled(paper, 1.0, Color32::WHITE);
            pt.rect_stroke(paper, 1.0, egui::Stroke::new(1.0, pal.line), egui::StrokeKind::Outside);
            let area = egui::Rect::from_min_max(paper.min + Vec2::new((sheet.area.x0 * k) as f32, (sheet.area.y0 * k) as f32), paper.min + Vec2::new((sheet.area.x1 * k) as f32, (sheet.area.y1 * k) as f32));
            pt.rect_stroke(area, 0.0, egui::Stroke::new(0.8, Color32::from_rgb(0xE6, 0x00, 0x7E).gamma_multiply(0.45)), egui::StrokeKind::Inside);
            for it in &sheet.items {
                let (bw, bh) = if it.place.turned { (it.rect.height(), it.rect.width()) } else { (it.rect.width(), it.rect.height()) };
                let b = egui::Rect::from_min_size(paper.min + Vec2::new((it.place.x * k) as f32, (it.place.y * k) as f32), Vec2::new((bw * k) as f32, (bh * k) as f32));
                pt.rect_filled(b, 1.0, if it.place.turned { pal.warn.gamma_multiply(0.18) } else { pal.accent.gamma_multiply(0.16) });
                // The real outline, small.
                let m = Affine::translate((it.place.x, it.place.y)) * place_affine(it.rect, &Place { x: 0.0, y: 0.0, turned: it.place.turned });
                let cutc = crate::theme::to_c32(it.pkg.cut);
                for c in &it.net.cuts {
                    for line in polylines(&(m * c.clone()), 0.4 / k.max(1e-3)) {
                        let pts: Vec<Pos2> = line.iter().map(|q| paper.min + Vec2::new((q.x * k) as f32, (q.y * k) as f32)).collect();
                        pt.add(egui::Shape::line(pts, egui::Stroke::new(0.7, cutc)));
                    }
                }
            }
            if spec.marks {
                for m in corner_marks(sheet.size.0, sheet.size.1) {
                    for line in polylines(&m, 0.2) {
                        let pts: Vec<Pos2> = line.iter().map(|q| paper.min + Vec2::new((q.x * k) as f32, (q.y * k) as f32)).collect();
                        pt.add(egui::Shape::line(pts, egui::Stroke::new(0.7, Color32::BLACK)));
                    }
                }
            }
            let turned = sheet.items.iter().filter(|q| q.place.turned).count();
            let turned_text = if turned > 0 { format!(" · {turned} girada{}", if turned == 1 { "" } else { "s" }) } else { String::new() };
            let n = sheet.items.len();
            let line = if sheet.many {
                if n == 0 { "Los envases no caben en este pliego".to_string() } else { format!("{n} envase{} · aprovecha el {:.0} % del área{}{}", if n == 1 { "" } else { "s" }, sheet.used * 100.0, if sheet.unplaced > 0 { format!(" · {} no caben", sheet.unplaced) } else { String::new() }, turned_text) }
            } else if sheet.fit == 0 {
                "El troquel no cabe en este pliego".to_string()
            } else {
                format!("{n} copia{} · aprovecha el {:.0} % del área · caben {}{}", if n == 1 { "" } else { "s" }, sheet.used * 100.0, sheet.fit, turned_text)
            };
            ui.label(RichText::new(line).size(11.0).color(pal.muted));
            let can = !sheet.items.is_empty();
            ui.horizontal_wrapped(|ui| {
                for (label, ext, tip) in FORMATS {
                    if ui.add_enabled(can, egui::Button::new(label)).tip(format!("La hoja entera. {tip}")).clicked() {
                        go = Some(ext);
                    }
                }
            });
            if ui.add_enabled(can, egui::Button::new("Crear en un Lienzo nuevo")).tip("Una página del tamaño del pliego con cada caja como envase (editable, para imprimir o exportar con el menú Archivo)").clicked() {
                create = true;
            }
            sheet_out = Some(sheet);
        });
        if test_open("sheet") {
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        }
        self.pack.more.sheet = spec.clone();
        if let Some(sheet) = sheet_out.filter(|_| go.is_some() || create) {
            if let Some(ext) = go {
                let art = art_of(&sheet, spec.marks);
                let mut o = self.pack.more.export.clone();
                o.marks = spec.marks;
                let saved = std::mem::replace(&mut self.pack.more.export, o);
                self.pack_write_art(&art, ext);
                self.pack.more.export = saved;
            }
            if create {
                self.pack_sheet_page(&sheet, spec.marks);
            }
        }
    }

    /// Todos los envases del documento (los de cada Lienzo, por orden).
    fn packs_in_doc(&self) -> Vec<Package> {
        let mut out = vec![];
        if let Some(t) = self.tab() {
            for pg in &t.doc.pages {
                for l in &pg.layers {
                    l.walk(&mut |n| {
                        if let Kind::Shape(ShapeData { geom: Geom::Pack(p), .. }) = &n.kind {
                            out.push((**p).clone());
                        }
                    });
                }
            }
        }
        out
    }

    /// Una página nueva del tamaño del pliego con cada caja como envase (y las marcas de registro).
    pub(crate) fn pack_sheet_page(&mut self, sheet: &Sheet, marks: bool) {
        let now = self.pack.now;
        let sheet = sheet.clone();
        self.edit("Hoja de producción", |t| {
            build_page_of(t, &sheet, marks);
        });
        self.notify("Hoja de producción creada en un Lienzo nuevo.", now);
    }

    /// La tarjeta «Caras»: cada cara del troquel con su tamaño, para rellenarla de un color o
    /// poner una imagen.
    pub(crate) fn pack_faces_card(&mut self, ui: &mut egui::Ui, id: u64) {
        let pal = self.pal;
        let Some((p, xf, _)) = self.pack_of(id) else { return };
        let net = p.net(&self.fonts);
        let faces = faces_of(&net);
        let mut color = self.pack.more.face_color;
        let mut fill: Option<String> = None;
        let mut image: Option<String> = None;
        crate::theme::fold_section(ui, &pal, "pack-faces", "Arte por cara", test_open("faces"), |ui| {            ui.horizontal(|ui| {
                crate::theme::fit_label(ui, 36.0, "Color");
                crate::colorui::edit(ui, &mut color);
            });
            if faces.is_empty() {
                crate::theme::empty_state(ui, &pal, "Este envase no tiene caras con nombre", "Los envases planos no tienen caras que rellenar.");
            }
            for f in &faces {
                let many = if f.panels.len() > 1 { format!(" ×{}", f.panels.len()) } else { String::new() };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let room = (ui.available_width() - 128.0).max(40.0);
                    crate::theme::fit_label(ui, room, RichText::new(format!("{} · {:.0} × {:.0} mm{many}", f.name, f.w_mm, f.h_mm)).size(11.5));
                    if ui.add(egui::Button::new(RichText::new("Rellenar").size(11.0)).small()).tip("Cubre la cara con el color de arriba").clicked() {
                        fill = Some(f.name.clone());
                    }
                    if ui.add(egui::Button::new(RichText::new("Imagen…").size(11.0)).small()).tip("Pone una imagen que cubre la cara (recortada a su caja)").clicked() {
                        image = Some(f.name.clone());
                    }
                });
            }
        });
        if test_open("faces") {
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        }
        self.pack.more.face_color = color;
        let now = self.pack.now;
        if let Some(face) = fill {
            let net2 = net.clone();
            let mut made = 0;
            self.edit("Rellenar cara", |t| {
                made = fill_face(t, id, &net2, xf, &face, color);
            });
            self.notify(format!("Cara «{face}» rellenada ({made} pieza{}).", if made == 1 { "" } else { "s" }), now);
        }
        if let Some(face) = image {
            if let Some(path) = crate::fileio::pick_place() {
                match crate::fileio::load_image(&path) {
                    Ok(pm) => {
                        let net2 = net.clone();
                        self.edit("Imagen en una cara", |t| {
                            image_on_face(t, id, &net2, xf, &face, pm);
                        });
                        self.notify(format!("Imagen puesta en la cara «{face}»."), now);
                    }
                    Err(e) => self.notify(format!("No se pudo poner la imagen: {e}"), now),
                }
            }
        }
    }
}

/// Añade a `t` una página del tamaño del pliego con cada copia de `p` según `plan` (sus
/// medidas y rótulos fuera, para que la hoja salga limpia), más las marcas de registro.
pub fn build_sheet_page(t: &mut DocTab, p: &Package, plan: &Plan, marks: bool, r: Rect) -> usize {
    for (name, color) in [("Corte", p.cut), ("Hendido", p.crease)] {
        if !t.doc.swatches.iter().any(|s| s.name == name) {
            t.doc.swatches.push(Swatch { name: name.into(), color, cmyk: false, spot: true });
        }
    }
    let pid = t.doc.new_id();
    let mut pg = Page::new(pid, "Hoja de producción", plan.sheet.0, plan.sheet.1);
    pg.margins = [0.0; 4];
    pg.bg = Some(Rgba::WHITE);
    let lid = t.doc.new_id();
    let mut layer = Node::new(lid, "Capa 1", Kind::Group);
    for (k, pl) in plan.places.iter().enumerate() {
        let nid = t.doc.new_id();
        let mut pk = p.clone();
        pk.built = None;
        pk.dims_text = false;
        pk.labels = false;
        layer.children.push(Node::new(nid, &format!("{} {}", p.kind.name(), k + 1), Kind::Shape(ShapeData { geom: Geom::Pack(Box::new(pk)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::from(place_affine(r, pl)), frame: false })));
    }
    if marks {
        for m in corner_marks(plan.sheet.0, plan.sheet.1) {
            let nid = t.doc.new_id();
            layer.children.push(Node::new(nid, "Marca de registro", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&m)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 0.5), xf: Xf::default(), frame: false })));
        }
    }
    pg.layers.push(layer);
    t.doc.pages.push(pg);
    t.page = t.doc.pages.len() - 1;
    t.need_fit = true;
    t.doc.pages.len() - 1
}

// ---------------------------------------------------------------------------------------------
// Las comprobaciones de --selftest

/// Un documento con un envase (para las comprobaciones): el documento y el id del envase.
fn pack_doc(kind: crate::pack::PackKind) -> (DocTab, u64) {
    let doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Prueba".into(),
        kind: DocKind::Layout,
        w: 1191.0,
        h: 842.0,
        pages: 1,
        facing: false,
        margins: 24.0,
        columns: 1,
        gutter: 12.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: Unit::Mm,
        color: ColorMode::Cmyk,
        profile: None,
        transparent: false,
    });
    let mut tab = DocTab::new(doc, None);
    let pkg = Package::new(kind);
    let id = tab.doc.new_id();
    tab.insert(0, Node::new(id, kind.name(), Kind::Shape(ShapeData { geom: Geom::Pack(Box::new(pkg)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::translate(40.0, 40.0), frame: false })));
    (tab, id)
}

pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::pack::PackKind;
    let mut out = vec![];
    // The sheet: copies inside the margins, never overlapping, more with turning.
    let a4 = SheetSpec { preset: 0, margin: 10.0, gap: 4.0, marks: false, turn: false, ..Default::default() };
    let (iw, ih) = (100.0 * MM, 50.0 * MM);
    let plain = plan(iw, ih, &a4);
    let turned = plan(iw, ih, &SheetSpec { turn: true, ..a4.clone() });
    let boxes = |pl: &Plan| -> Vec<Rect> {
        let (w, h) = pl.item;
        pl.places.iter().map(|q| if q.turned { Rect::new(q.x, q.y, q.x + h, q.y + w) } else { Rect::new(q.x, q.y, q.x + w, q.y + h) }).collect()
    };
    let sound = |pl: &Plan, gap: f64| {
        let b = boxes(pl);
        let e = gap / 2.0 - 1e-6;
        let overlap = |r: &Rect, s: &Rect| r.x0 - e < s.x1 + e && s.x0 - e < r.x1 + e && r.y0 - e < s.y1 + e && s.y0 - e < r.y1 + e;
        b.iter().all(|r| r.x0 >= pl.area.x0 - 1e-6 && r.y0 >= pl.area.y0 - 1e-6 && r.x1 <= pl.area.x1 + 1e-6 && r.y1 <= pl.area.y1 + 1e-6) && b.iter().enumerate().all(|(i, r)| b.iter().skip(i + 1).all(|s| !overlap(r, s)))
    };
    let gap = 4.0 * MM;
    out.push((format!("Pack: una hoja A4 de cajas de 100 × 50 mm da {} copias sin girar y {} girando, todas dentro de los márgenes y sin tocarse", plain.fit, turned.fit), plain.fit == 5 && turned.fit >= 6 && sound(&plain, gap) && sound(&turned, gap)));
    let limited = plan(iw, ih, &SheetSpec { copies: 3, ..a4.clone() });
    let big = plan(30.0 * MM, 30.0 * MM, &SheetSpec { copies: 0, ..a4.clone() });
    let none = plan(400.0 * MM, 400.0 * MM, &a4);
    out.push((format!("Pack: pedir tres copias da tres (caben {}), cajas pequeñas llenan el pliego ({}) y una que no cabe da cero", limited.fit, big.fit), limited.places.len() == 3 && limited.fit == plain.fit && big.fit >= 40 && sound(&big, gap) && none.fit == 0 && none.places.is_empty()));
    // A real package: its dieline on a sheet, written in every format with its layers.
    let fonts_ref = fonts;
    let pkg = Package::new(PackKind::TuckReverse);
    let net = pkg.build(fonts_ref);
    let r = item_rect(&net);
    let spec = SheetSpec { preset: 3, marks: true, ..Default::default() };
    let pl = plan(r.width(), r.height(), &spec);
    let art = art_sheet(&net, &pkg, &pl, &spec);
    let one = art_single(&net, &pkg, &ExportOpts { marks: true, glue: true, bleed: true, crease: true });
    let all = ExportOpts { crease: true, glue: true, bleed: true, marks: true };
    let cut_only = ExportOpts { crease: false, glue: false, bleed: false, marks: false };
    let dxf = art_dxf(&art, &all);
    let dxf_min = art_dxf(&art, &cut_only);
    let svg = art_svg(&art, &all);
    let hpgl = art_hpgl(&art, &all);
    let pdf = art_pdf(&art, &all);
    let pdf_text = String::from_utf8_lossy(&pdf).to_string();
    let copies = pl.places.len();
    let layers_ok = dxf.contains("\nCORTE\n") && dxf.contains("\nHENDIDO\n") && dxf.contains("\nPEGADO\n") && dxf.contains("\nSANGRADO\n") && dxf.contains("\nREGISTRO\n") && dxf_min.contains("\nCORTE\n") && !dxf_min.contains("HENDIDO") && !dxf_min.contains("REGISTRO") && !dxf_min.contains("PEGADO");
    let svg_ok = ["Corte", "Hendido", "Pegado", "Sangrado", "Registro"].iter().all(|g| svg.contains(&format!("<g id=\"{g}\""))) && !art_svg(&art, &cut_only).contains("id=\"Hendido\"");
    let hpgl_ok = hpgl.starts_with("IN;") && hpgl.contains("SP1;") && hpgl.contains("SP2;") && hpgl.contains("SP5;") && hpgl.contains("PD") && hpgl.ends_with("PU;SP0;\n");
    let startxref: usize = pdf_text.rsplit("startxref\n").next().and_then(|t| t.lines().next()).and_then(|l| l.parse().ok()).unwrap_or(0);
    let pdf_ok = pdf.starts_with(b"%PDF-") && pdf.get(startxref..startxref + 4) == Some(b"xref") && ["Corte", "Hendido", "Pegado", "Sangrado", "Registro"].iter().all(|n| pdf_text.contains(&format!("/Separation /{n}")));
    // Every plotted point lies on the sheet.
    let in_sheet = art.cuts.iter().chain(&art.creases).chain(&art.marks).all(|p| {
        let b = p.bounding_box();
        b.x0 >= -1e-6 && b.y0 >= -1e-6 && b.x1 <= art.w + 1e-6 && b.y1 <= art.h + 1e-6
    });
    out.push((format!("Pack: la hoja de {copies} troqueles se escribe con capas separadas en DXF, SVG, HPGL y PDF (solo corte si no se piden más) y todo cae dentro del pliego"), copies >= 2 && layers_ok && svg_ok && hpgl_ok && pdf_ok && in_sheet && one.marks.len() == 4 && one.w > r.width()));
    // The sheet as a page of the document: one package per copy, and its marks.
    let (mut tab, _) = pack_doc(PackKind::TuckReverse);
    let before = tab.doc.pages.len();
    let at = build_sheet_page(&mut tab, &pkg, &pl, true, r);
    let packs = tab.doc.pages[at].layers[0].children.iter().filter(|n| matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Pack(_), .. }))).count();
    let marks = tab.doc.pages[at].layers[0].children.iter().filter(|n| n.name == "Marca de registro").count();
    out.push((format!("Pack: «Crear en un Lienzo nuevo» añade una página del tamaño del pliego con un envase por copia ({packs}) y sus cuatro marcas ({marks})"), tab.doc.pages.len() == before + 1 && packs == copies && marks == 4 && (tab.doc.pages[at].w - pl.sheet.0).abs() < 1e-6));
    // Faces: named once, filled under the package, an image over a face.
    let faces = faces_of(&net);
    let (mut tab, id) = pack_doc(PackKind::TuckReverse);
    let xf = tab.doc.get(id).and_then(|n| if let Kind::Shape(s) = &n.kind { Some(s.xf.a()) } else { None }).unwrap_or(Affine::IDENTITY);
    let net2 = Package::new(PackKind::TuckReverse).build(fonts_ref);
    let made = fill_face(&mut tab, id, &net2, xf, "Lateral", Rgba::hex(0xF2B33D));
    let layer = &tab.doc.pages[0].layers[0];
    let pack_at = layer.children.iter().position(|n| n.id == id);
    let fills: Vec<usize> = layer.children.iter().enumerate().filter(|(_, n)| n.name == "Cara · Lateral").map(|(i, _)| i).collect();
    let below = pack_at.is_some_and(|pi| fills.iter().all(|i| *i < pi));
    let side = net2.panels.iter().find(|q| q.name == "Lateral").map(|q| (xf * q.outline.clone()).bounding_box());
    let exact = fills.first().and_then(|i| layer.children[*i].page_bounds()).zip(side).is_some_and(|(a, b)| (a.x0 - b.x0).abs() < 0.01 && (a.y1 - b.y1).abs() < 0.01 && (a.width() - b.width()).abs() < 0.01);
    let pm = tiny_skia::Pixmap::new(40, 30);
    let img = pm.is_some_and(|pm| image_on_face(&mut tab, id, &net2, xf, "Frente", pm));
    let framed = tab.doc.pages[0].layers[0].children.iter().any(|n| n.name == "Imagen · Frente" && !n.children.is_empty());
    out.push((format!("Pack: las caras se listan una vez cada nombre ({}) y rellenar o poner una imagen crea objetos debajo del envase, sobre la caja exacta de la cara", faces.len()), faces.iter().any(|f| f.name == "Lateral" && f.panels.len() == 2) && made == 2 && below && exact && img && framed));
    // Thick board: each straight crease is drawn twice, a thickness apart (and into every file).
    let mut thick = Package::new(PackKind::TuckReverse);
    let single = thick.build(fonts_ref);
    thick.double_crease = true;
    thick.thickness = 1.5 * MM;
    let double = thick.build(fonts_ref);
    let straight = |n: &Net| n.creases.iter().filter(|c| c.elements().len() == 2).count();
    let (sc, dc) = (straight(&single), straight(&double));
    let start = |c: &BezPath| match c.elements().first() {
        Some(PathEl::MoveTo(p)) => *p,
        _ => Point::ZERO,
    };
    let gap_ok = double.creases.len() >= 2 && (start(&double.creases[0]).distance(start(&double.creases[1])) - 1.5 * MM).abs() < 1e-6;
    let dxf_lines = |n: &Net| art_dxf(&art_single(n, &thick, &ExportOpts::default()), &ExportOpts::default()).matches("HENDIDO\n10").count();
    out.push((format!("Pack: el hendido doble dibuja cada hendido recto con dos líneas separadas por el grosor del material ({sc} hendidos, {dc} líneas) y las dos van a la capa de hendido de los archivos ({} y {} líneas)", dxf_lines(&single), dxf_lines(&double)), sc > 0 && dc == 2 * sc && gap_ok && dxf_lines(&double) > dxf_lines(&single)));
    // Several boxes of different kinds on one sheet: each with its own dieline, inside the area and
    // apart; what doesn't fit is told; the sheet is written and made as a page.
    let kinds = [PackKind::TuckReverse, PackKind::Mailer, PackKind::HangTag, PackKind::Sleeve];
    let list: Vec<(std::sync::Arc<Net>, Package)> = kinds
        .iter()
        .map(|k| {
            let p = Package::new(*k);
            (p.net(fonts_ref), p)
        })
        .collect();
    let big = SheetSpec { preset: 4, margin: 12.0, gap: 4.0, marks: true, turn: true, ..Default::default() };
    let sheet = Sheet::many(&list, 1, &big);
    let boxes: Vec<Rect> = sheet
        .items
        .iter()
        .map(|it| {
            let (w, h) = if it.place.turned { (it.rect.height(), it.rect.width()) } else { (it.rect.width(), it.rect.height()) };
            Rect::new(it.place.x, it.place.y, it.place.x + w, it.place.y + h)
        })
        .collect();
    let inside = boxes.iter().all(|b| b.x0 >= sheet.area.x0 - 1e-6 && b.x1 <= sheet.area.x1 + 1e-6 && b.y0 >= sheet.area.y0 - 1e-6 && b.y1 <= sheet.area.y1 + 1e-6);
    let apart = boxes.iter().enumerate().all(|(i, a)| boxes.iter().skip(i + 1).all(|b| a.x1 <= b.x0 + 1e-6 || b.x1 <= a.x0 + 1e-6 || a.y1 <= b.y0 + 1e-6 || b.y1 <= a.y0 + 1e-6));
    let distinct: std::collections::HashSet<PackKind> = sheet.items.iter().map(|i| i.pkg.kind).collect();
    let art_many = art_of(&sheet, true);
    let cut_paths: usize = sheet.items.iter().map(|i| i.net.cuts.len()).sum();
    let small = Sheet::many(&list, 1, &SheetSpec { preset: 5, w: 120.0, h: 120.0, ..big.clone() });
    let (mut tab, _) = pack_doc(PackKind::TuckReverse);
    let at = build_page_of(&mut tab, &sheet, true);
    let made: std::collections::HashSet<PackKind> = tab.doc.pages[at].layers[0].children.iter().filter_map(|n| if let Kind::Shape(ShapeData { geom: Geom::Pack(p), .. }) = &n.kind { Some(p.kind) } else { None }).collect();
    out.push((format!("Pack: varios envases distintos en un pliego ({} de {}): cada uno con su troquel, dentro del área y sin tocarse; en un pliego pequeño los que no caben se cuentan ({} sin sitio) y la hoja se crea con un envase de cada clase", sheet.items.len(), list.len(), small.unplaced), sheet.items.len() == 4 && distinct.len() == 4 && inside && apart && art_many.cuts.len() == cut_paths && small.unplaced > 0 && small.items.len() + small.unplaced == 4 && made.len() == 4 && art_many.title == "Hoja de producción"));
    out
}
