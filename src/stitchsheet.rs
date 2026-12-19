//! Stitch's production sheet (2026-12-16): one or two A4 pages for whoever runs the machine —
//! the design as thread, its size and the hoop, how many stitches, the time it takes, and each
//! colour in the order it is sewn with its thread number in a chart and a picture of what that
//! colour sews. It is drawn from the machine design itself, so it shows what the file holds.

use crate::model::Rgba;
use crate::stitch::{Block, Cmd, Design, Stats, MM};
use crate::stitchlib::{color_name, ThreadChart};
use kurbo::{Affine, Point};

/// One colour stop of a design: where it comes in the order, what it sews.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub step: usize,
    pub color: Rgba,
    pub stitches: usize,
    /// Thread this colour uses (m), the bobbin's third included.
    pub meters: f64,
    /// The thread it is in the chart: its number and colour.
    pub thread: Option<(usize, Rgba)>,
}

/// The design's colour stops, in the order they are sewn, with their threads in `chart`.
pub fn color_stops(d: &Design, chart: ThreadChart) -> Vec<Stop> {
    let n = d.colors.len().max(1);
    let mut stops: Vec<Stop> = (0..n).map(|i| Stop { step: i + 1, color: d.colors.get(i).copied().unwrap_or(Rgba::BLACK), stitches: 0, meters: 0.0, thread: None }).collect();
    let mut at = 0usize;
    let mut prev = (0i32, 0i32);
    for &(x, y, c) in &d.stitches {
        match c {
            Cmd::Color => at = (at + 1).min(n - 1),
            Cmd::Stitch => {
                let len = (((x - prev.0) as f64).powi(2) + ((y - prev.1) as f64).powi(2)).sqrt();
                stops[at].stitches += 1;
                stops[at].meters += len / 10.0 / 1000.0 * 1.35;
            }
            _ => {}
        }
        prev = (x, y);
    }
    let colors: Vec<Rgba> = stops.iter().map(|s| s.color).collect();
    let threads = crate::stitch::thread_numbers(chart, &colors);
    for (s, t) in stops.iter_mut().zip(threads) {
        s.thread = Some(t);
    }
    stops
}

/// The design as blocks of thread in page units, one for each colour stop (centred on `at`):
/// what a machine file holds, drawn the way the Lienzo draws stitches.
pub fn design_blocks(d: &Design, at: Point) -> Vec<Block> {
    let k = 72.0 / 254.0;
    let mut blocks: Vec<Block> = vec![];
    let mut cur: Vec<(Point, bool)> = vec![];
    let mut idx = 0usize;
    let color_of = |i: usize| d.colors.get(i).copied().unwrap_or(Rgba::BLACK);
    for &(x, y, c) in &d.stitches {
        let p = Point::new(at.x + x as f64 * k, at.y + y as f64 * k);
        match c {
            Cmd::Stitch => cur.push((p, false)),
            Cmd::Jump => cur.push((p, true)),
            Cmd::Trim => {}
            Cmd::Color => {
                // One block for each colour stop (an empty one keeps the count right).
                blocks.push(Block { color: color_of(idx), pts: std::mem::take(&mut cur), stop: false });
                idx += 1;
            }
            Cmd::End => {}
        }
    }
    if !cur.is_empty() || blocks.len() < d.colors.len() {
        blocks.push(Block { color: color_of(idx), pts: cur, stop: false });
    }
    blocks
}

/// The moment now as machine files write it: year, month, day, hour, minute, second in 14
/// digits (UTC).
pub fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil(secs);
    let t = secs.rem_euclid(86_400);
    format!("{y:04}{m:02}{d:02}{:02}{:02}{:02}", t / 3600, t % 3600 / 60, t % 60)
}

/// Today's date (UTC): year, month, day.
fn today() -> (i64, u32, u32) {
    civil(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0))
}

/// The date of a moment (seconds since 1970, UTC).
fn civil(secs: i64) -> (i64, u32, u32) {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

/// What the sheet says about the design besides its stops.
pub struct SheetInfo<'a> {
    pub name: &'a str,
    /// The hoop (mm).
    pub hoop: (f64, f64),
    pub stats: Stats,
    pub spm: f64,
    pub chart: ThreadChart,
    pub format: &'a str,
}

// --- A small PDF writer: A4 pages, Helvetica, pictures ---

struct Pdf {
    objs: Vec<Vec<u8>>,
}

impl Pdf {
    fn add(&mut self, body: Vec<u8>) -> usize {
        self.objs.push(body);
        self.objs.len()
    }
    fn finish(self, root: usize) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = vec![];
        for (i, o) in self.objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", self.objs.len() + 1).as_bytes());
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.objs.len() + 1).as_bytes());
        out
    }
}

/// A string as a PDF literal in WinAnsi (Spanish letters come out right).
fn pdf_text(s: &str) -> String {
    let mut out = String::from("(");
    for ch in s.chars() {
        let code = match ch {
            '\u{2013}' | '\u{2014}' => b'-' as u32,
            '\u{2248}' => b'~' as u32,
            c if (c as u32) < 256 => c as u32,
            _ => b'?' as u32,
        };
        match code as u8 {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(code as u8 as char);
            }
            32..=126 => out.push(code as u8 as char),
            b => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out.push(')');
    out
}

/// One page's drawing, from the top left (points).
struct PdfPage {
    ops: String,
    images: Vec<(usize, String)>,
}

const PAGE_W: f64 = 595.0;
const PAGE_H: f64 = 842.0;

impl PdfPage {
    fn new() -> PdfPage {
        PdfPage { ops: String::new(), images: vec![] }
    }
    fn rgb(c: Rgba) -> String {
        format!("{:.3} {:.3} {:.3}", c.r, c.g, c.b)
    }
    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, color: Rgba, s: &str) {
        self.ops.push_str(&format!("BT /{} {size:.1} Tf {} rg {x:.2} {:.2} Td {} Tj ET\n", if bold { "F2" } else { "F1" }, PdfPage::rgb(color), PAGE_H - y, pdf_text(s)));
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: Option<Rgba>, line: Option<(Rgba, f64)>) {
        let mut op = String::new();
        if let Some(f) = fill {
            op.push_str(&format!("{} rg ", PdfPage::rgb(f)));
        }
        if let Some((l, lw)) = line {
            op.push_str(&format!("{} RG {lw:.2} w ", PdfPage::rgb(l)));
        }
        let paint = match (fill.is_some(), line.is_some()) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            _ => "n",
        };
        self.ops.push_str(&format!("{op}{x:.2} {:.2} {w:.2} {:.2} re {paint}\n", PAGE_H - y - h, h));
    }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, color: Rgba, lw: f64) {
        self.ops.push_str(&format!("{} RG {lw:.2} w {x0:.2} {:.2} m {x1:.2} {:.2} l S\n", PdfPage::rgb(color), PAGE_H - y0, PAGE_H - y1));
    }
    fn image(&mut self, obj: usize, x: f64, y: f64, w: f64, h: f64) {
        let name = format!("Im{}", self.images.len());
        self.ops.push_str(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /{name} Do Q\n", PAGE_H - y - h));
        self.images.push((obj, name));
    }
}

/// A picture as an image object (RGB, flate-compressed).
fn image_obj(pdf: &mut Pdf, pm: &tiny_skia::Pixmap) -> usize {
    let mut rgb = Vec::with_capacity(pm.width() as usize * pm.height() as usize * 3);
    for p in pm.pixels() {
        // Opaque pictures: premultiplied is the colour.
        rgb.extend_from_slice(&[p.red(), p.green(), p.blue()]);
    }
    let data = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
    let mut body = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", pm.width(), pm.height(), data.len()).into_bytes();
    body.extend_from_slice(&data);
    body.extend_from_slice(b"\nendstream");
    pdf.add(body)
}

/// The design drawn as thread on cloth: `blocks` in page units within `view` (page units), as
/// a picture `px` wide.
fn draw_picture(blocks: &[Block], view: kurbo::Rect, px: u32, hoop: bool) -> Option<tiny_skia::Pixmap> {
    let k = px as f64 / view.width().max(1.0);
    let h = (view.height() * k).ceil().max(1.0) as u32;
    let mut pm = tiny_skia::Pixmap::new(px, h)?;
    pm.fill(tiny_skia::Color::from_rgba8(0xEF, 0xEA, 0xE0, 255));
    let xf = Affine::scale(k) * Affine::translate(-view.origin().to_vec2());
    if hoop {
        // The hoop's edge.
        let mut pb = tiny_skia::PathBuilder::new();
        pb.push_rect(tiny_skia::Rect::from_xywh(2.0, 2.0, px as f32 - 4.0, h as f32 - 4.0)?);
        if let Some(path) = pb.finish() {
            let mut paint = tiny_skia::Paint::default();
            paint.set_color_rgba8(150, 140, 125, 255);
            pm.stroke_path(&path, &paint, &tiny_skia::Stroke { width: 4.0, ..Default::default() }, tiny_skia::Transform::identity(), None);
        }
    }
    // The whole design with its sheen; a colour's own small picture plain and bold.
    if hoop {
        crate::stitch::draw_blocks(blocks, &mut pm, xf, None, None);
    } else {
        crate::stitch::draw_blocks_fast(blocks, &mut pm, xf, None, None);
    }
    Some(pm)
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

fn dec(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// The production sheet as a PDF.
pub fn production_sheet(d: &Design, info: &SheetInfo) -> Vec<u8> {
    let ink = Rgba::hex(0x1D1D1F);
    let muted = Rgba::hex(0x6E6E73);
    let rule = Rgba::hex(0xD2D2D7);
    let accent = Rgba::hex(0x0A64D6);
    let (hw, hh) = (info.hoop.0.max(10.0) * MM, info.hoop.1.max(10.0) * MM);
    // The design centred in the hoop (page units, the hoop's own).
    let centre = Point::new(hw / 2.0, hh / 2.0);
    let blocks = design_blocks(d, centre);
    let stops = color_stops(d, info.chart);
    let mut pdf = Pdf { objs: vec![] };
    pdf.add(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    pdf.add(vec![]); // The pages, filled in below.
    pdf.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    pdf.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    // The pictures: the whole design, and each stop's own.
    let hoop_rect = kurbo::Rect::new(0.0, 0.0, hw, hh);
    let main_px = ((hw.max(hh) / MM) * 6.0).clamp(500.0, 1500.0) as u32;
    let main = draw_picture(&blocks, hoop_rect, if hw >= hh { main_px } else { (main_px as f64 * hw / hh).max(300.0) as u32 }, true).map(|pm| (image_obj(&mut pdf, &pm), pm.width(), pm.height()));
    // What each colour sews, within the design's own box.
    let mut bounds: Option<kurbo::Rect> = None;
    for b in &blocks {
        for (p, _) in &b.pts {
            let r = kurbo::Rect::from_points(*p, *p);
            bounds = Some(bounds.map(|x| x.union(r)).unwrap_or(r));
        }
    }
    let design_box = bounds.map(|b| {
        let side = b.width().max(b.height()).max(4.0 * MM) * 1.1;
        let c = b.center();
        kurbo::Rect::new(c.x - side / 2.0, c.y - side / 2.0, c.x + side / 2.0, c.y + side / 2.0)
    });
    let mut thumbs: Vec<Option<usize>> = vec![];
    for (i, _) in stops.iter().enumerate() {
        // Colour stop i sews block i.
        let mine: Vec<Block> = blocks.get(i).cloned().into_iter().collect();
        let obj = design_box.and_then(|v| draw_picture(&mine, v, 120, false)).map(|pm| image_obj(&mut pdf, &pm));
        thumbs.push(obj);
    }
    // --- the pages ---
    let (y, m, day) = today();
    let mut pages: Vec<PdfPage> = vec![];
    let mut c = PdfPage::new();
    c.text(40.0, 62.0, 22.0, true, ink, "Hoja de producción");
    c.text(40.0, 82.0, 11.0, false, muted, &format!("{} · {} de {} de {}", info.name, day, MONTHS[(m as usize).clamp(1, 12) - 1], y));
    c.line(40.0, 94.0, PAGE_W - 40.0, 94.0, rule, 0.8);
    // The picture on the left.
    let (px, py, pw) = (40.0, 112.0, 300.0);
    let mut ph = pw;
    if let Some((obj, w, h)) = main {
        ph = pw * h as f64 / w as f64;
        c.image(obj, px, py, pw, ph);
    }
    // What it is, on the right.
    let rows: Vec<(&str, String)> = vec![
        ("Tamaño del diseño", format!("{} × {} mm", dec(info.stats.w), dec(info.stats.h))),
        ("Bastidor", format!("{} × {} mm", info.hoop.0.round(), info.hoop.1.round())),
        ("Puntadas", thousands(info.stats.stitches)),
        ("Cambios de color", info.stats.colors.saturating_sub(1).to_string()),
        ("Saltos", info.stats.jumps.to_string()),
        ("Cortes de hilo", info.stats.trims.to_string()),
        ("Hilo de arriba y de bobina", format!("{} m", dec(info.stats.thread_m))),
        ("Velocidad", format!("{} puntadas por minuto", info.spm.round())),
        ("Tiempo estimado", format!("{} min", dec(info.stats.minutes))),
        ("Archivo", info.format.to_string()),
        ("Cartas de hilos", info.chart.name().to_string()),
    ];
    let mut ry = py + 8.0;
    for (name, value) in &rows {
        c.text(360.0, ry + 9.0, 8.5, false, muted, name);
        c.text(360.0, ry + 22.0, 11.5, true, ink, value);
        ry += 31.0;
    }
    // The colours.
    let mut ty = (py + ph.max(rows.len() as f64 * 31.0) + 26.0).min(PAGE_H - 140.0);
    let head = |c: &mut PdfPage, ty: f64| {
        c.text(40.0, ty, 12.0, true, ink, "Colores, en el orden en que se bordan");
        let hy = ty + 18.0;
        for (x, t) in [(40.0, "Paso"), (80.0, "Color"), (125.0, "Hilo"), (330.0, "Puntadas"), (400.0, "Hilo (m)"), (462.0, "Qué borda")] {
            c.text(x, hy, 8.5, true, muted, t);
        }
        c.line(40.0, hy + 6.0, PAGE_W - 40.0, hy + 6.0, rule, 0.8);
        hy + 10.0
    };
    let mut ry = head(&mut c, ty);
    let row_h = 44.0;
    for (i, s) in stops.iter().enumerate() {
        if ry + row_h > PAGE_H - 50.0 {
            pages.push(std::mem::replace(&mut c, PdfPage::new()));
            ty = 60.0;
            ry = head(&mut c, ty);
        }
        c.text(46.0, ry + 26.0, 13.0, true, ink, &s.step.to_string());
        c.rect(80.0, ry + 8.0, 32.0, 28.0, Some(s.color), Some((rule, 0.8)));
        let hex = format!("#{}", s.color.to_hex());
        let thread = match (info.chart, s.thread) {
            (ThreadChart::None, _) | (_, None) => color_name(s.color),
            (chart, Some((n, _))) => format!("{} {n}", chart.maker()),
        };
        c.text(125.0, ry + 20.0, 11.0, true, ink, &thread);
        c.text(125.0, ry + 33.0, 8.5, false, muted, &format!("{} · {hex}", color_name(s.color)));
        c.text(330.0, ry + 26.0, 11.0, false, ink, &thousands(s.stitches));
        c.text(400.0, ry + 26.0, 11.0, false, ink, &dec(s.meters));
        if let Some(Some(obj)) = thumbs.get(i) {
            c.image(*obj, 462.0, ry + 4.0, 36.0, 36.0);
        }
        c.line(40.0, ry + row_h, PAGE_W - 40.0, ry + row_h, Rgba::hex(0xEDEDF0), 0.5);
        ry += row_h;
    }
    pages.push(c);
    // The notes' lines at the end of the last page.
    if let Some(last) = pages.last_mut() {
        let ny = (ry + 22.0).min(PAGE_H - 70.0);
        last.text(40.0, ny, 9.0, true, muted, "Notas");
        for k in 0..2 {
            last.line(40.0, ny + 22.0 + 20.0 * k as f64, PAGE_W - 40.0, ny + 22.0 + 20.0 * k as f64, rule, 0.5);
        }
    }
    let total = pages.len();
    let mut kids = vec![];
    for (i, mut page) in pages.into_iter().enumerate() {
        page.text(40.0, PAGE_H - 24.0, 8.0, false, muted, &format!("YA! Design · {} · página {} de {}", info.name, i + 1, total));
        page.rect(PAGE_W - 40.0 - 6.0, PAGE_H - 30.0, 6.0, 6.0, Some(accent), None);
        let content = page.ops.into_bytes();
        let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        body.extend_from_slice(&content);
        body.extend_from_slice(b"\nendstream");
        let cobj = pdf.add(body);
        let xobjs: String = page.images.iter().map(|(o, n)| format!("/{n} {o} 0 R ")).collect();
        let pobj = pdf.add(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> /XObject << {xobjs}>> >> /Contents {cobj} 0 R >>").into_bytes());
        kids.push(pobj);
    }
    pdf.objs[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.iter().map(|k| format!("{k} 0 R")).collect::<Vec<_>>().join(" "), kids.len()).into_bytes();
    pdf.finish(1)
}
