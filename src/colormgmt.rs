//! How a document's colours look, through its colour mode and profile (icc.rs), with moxcms (a
//! colour-management engine in pure Rust):
//! - on screen and in the pictures it exports, a CMYK document shows its colours as they will
//!   print with its printing condition (RGB → CMYK → RGB: a soft proof), a grey document as its
//!   grey profile gives them, and an RGB document in another space (Display P3, Adobe RGB...) as
//!   that space's colours look on an sRGB screen;
//! - a colour defined in inks (typed in CMYK or grey, a swatch's, the registration colour) keeps
//!   those inks exactly: it is drawn as the profile prints them and every export writes them as
//!   they were typed; in a CMYK document plain black is black ink alone and white is no ink;
//! - the colour editor turns CMYK values into colours (and back) through the document's CMYK
//!   profile, and works out CIE L*a*b* exactly;
//! - an HDR document's colours may be brighter than white: the view's exposure brings them in;
//! - exports in CMYK draw each picture twice, as the plates' inks (`Pass`), so flat colours keep
//!   their exact percentages.
//!
//! The app sets the active document's view every frame (`set_active`); the canvas, the exports,
//! the colour chips and the editor read it from here.

use crate::model::{ColorDef, ColorMode, Document, Rgba};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// A 3-D table from sRGB to the colours a document shows (33 steps a side, linear between).
pub struct Lut3 {
    n: usize,
    data: Vec<[f32; 3]>,
    /// Black point compensation: the darkest colour the table gave, taken to black (0: none).
    black: f32,
}

impl Lut3 {
    /// The table of `f`, which turns a run of sRGB colours (16 bits, 3 channels each) into the
    /// colours to show (the same).
    fn build(f: impl Fn(&[u16], &mut [u16]) -> bool) -> Option<Lut3> {
        let n = 33usize;
        let mut src = Vec::with_capacity(n * n * n * 3);
        for r in 0..n {
            for g in 0..n {
                for b in 0..n {
                    let q = |i: usize| ((i as f64 / (n - 1) as f64) * 65535.0).round() as u16;
                    src.extend([q(r), q(g), q(b)]);
                }
            }
        }
        let mut dst = vec![0u16; src.len()];
        if !f(&src, &mut dst) {
            return None;
        }
        let data = dst.chunks_exact(3).map(|c| [c[0] as f32 / 65535.0, c[1] as f32 / 65535.0, c[2] as f32 / 65535.0]).collect();
        Some(Lut3 { n, data, black: 0.0 })
    }

    /// Black point compensation: the darkest colour the table gives is taken back to black (and
    /// everything above it in proportion), so shadows keep their detail instead of greying.
    fn compensate_black(&mut self) {
        let k = self.data[0];
        let b = k[0].min(k[1]).min(k[2]);
        if !(0.0..0.6).contains(&b) || b < 1e-4 {
            return;
        }
        for c in &mut self.data {
            for v in c.iter_mut() {
                *v = ((*v - b) / (1.0 - b)).clamp(0.0, 1.0);
            }
        }
        self.black = b;
    }

    /// A colour as the table's black point compensation leaves it.
    pub fn compensate(&self, c: [f32; 3]) -> [f32; 3] {
        if self.black <= 0.0 {
            return c;
        }
        c.map(|v| ((v - self.black) / (1.0 - self.black)).clamp(0.0, 1.0))
    }

    /// The colour shown for an sRGB colour (0..1 each).
    pub fn map(&self, rgb: [f32; 3]) -> [f32; 3] {
        let m = (self.n - 1) as f32;
        let idx = |v: f32| {
            let x = v.clamp(0.0, 1.0) * m;
            let i = (x.floor() as usize).min(self.n - 2);
            (i, x - i as f32)
        };
        let ((r0, fr), (g0, fg), (b0, fb)) = (idx(rgb[0]), idx(rgb[1]), idx(rgb[2]));
        let at = |r: usize, g: usize, b: usize| self.data[(r * self.n + g) * self.n + b];
        let mut out = [0.0f32; 3];
        for (dr, wr) in [(0, 1.0 - fr), (1, fr)] {
            for (dg, wg) in [(0, 1.0 - fg), (1, fg)] {
                for (db, wb) in [(0, 1.0 - fb), (1, fb)] {
                    let w = wr * wg * wb;
                    if w == 0.0 {
                        continue;
                    }
                    let c = at(r0 + dr, g0 + dg, b0 + db);
                    out[0] += c[0] * w;
                    out[1] += c[1] * w;
                    out[2] += c[2] * w;
                }
            }
        }
        out
    }

    /// Every pixel of a picture shown through the table.
    pub fn map_pixmap(&self, pm: &mut tiny_skia::Pixmap) {
        self.map_pixmap_exact(pm, &Exact::default());
    }

    /// The same, but the pixels wholly covered by one of the colours of `exact` (the colours drawn
    /// for inks) take the colour it gives for them.
    pub fn map_pixmap_exact(&self, pm: &mut tiny_skia::Pixmap, exact: &Exact) {
        // Each 8-bit value's place in the table, worked out once.
        let m = (self.n - 1) as f32;
        let steps: Vec<(usize, f32)> = (0..256)
            .map(|v| {
                let x = v as f32 / 255.0 * m;
                let i = (x.floor() as usize).min(self.n - 2);
                (i, x - i as f32)
            })
            .collect();
        let n = self.n;
        let data = &self.data;
        // A quick sieve for the colours of `exact` (most pixels aren't one of them).
        let mut sieve = [0u64; 16];
        for k in exact.keys() {
            let i = sieve_bit(*k);
            sieve[i >> 6] |= 1 << (i & 63);
        }
        // A run of pixels of one colour is worked out once.
        let mut last: Option<(tiny_skia::PremultipliedColorU8, tiny_skia::PremultipliedColorU8)> = None;
        for px in pm.pixels_mut() {
            let a = px.alpha();
            if a == 0 {
                continue;
            }
            let was = *px;
            if let Some((i, o)) = last {
                if i == was {
                    *px = o;
                    continue;
                }
            }
            if a == 255 && !exact.is_empty() {
                let k = rgb24(px.red(), px.green(), px.blue());
                let i = sieve_bit(k);
                if (sieve[i >> 6] >> (i & 63)) & 1 == 1 {
                    if let Some(t) = exact.get(&k) {
                        if let Some(c) = tiny_skia::PremultipliedColorU8::from_rgba(t[0], t[1], t[2], 255) {
                            *px = c;
                        }
                        last = Some((was, *px));
                        continue;
                    }
                }
            }
            let (r, g, b) = if a == 255 {
                (px.red(), px.green(), px.blue())
            } else {
                let un = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                (un(px.red()), un(px.green()), un(px.blue()))
            };
            let ((r0, fr), (g0, fg), (b0, fb)) = (steps[r as usize], steps[g as usize], steps[b as usize]);
            let mut o = [0.0f32; 3];
            for (dr, wr) in [(0, 1.0 - fr), (1, fr)] {
                for (dg, wg) in [(0, 1.0 - fg), (1, fg)] {
                    let base = ((r0 + dr) * n + g0 + dg) * n + b0;
                    let (c0, c1) = (data[base], data[base + 1]);
                    let (w0, w1) = (wr * wg * (1.0 - fb), wr * wg * fb);
                    o[0] += c0[0] * w0 + c1[0] * w1;
                    o[1] += c0[1] * w0 + c1[1] * w1;
                    o[2] += c0[2] * w0 + c1[2] * w1;
                }
            }
            let af = a as f32 / 255.0;
            let q = |v: f32| (v.clamp(0.0, 1.0) * af * 255.0 + 0.5) as u8;
            if let Some(c) = tiny_skia::PremultipliedColorU8::from_rgba(q(o[0]), q(o[1]), q(o[2]), a) {
                *px = c;
            }
            last = Some((was, *px));
        }
    }
}

/// Colours drawn for inks (8-bit red, green and blue as one number: `rgb24`) and the colour the
/// screen shows for each (`proof_pixmap`).
pub type Exact = HashMap<u32, [u8; 3], std::hash::BuildHasherDefault<KeyHasher>>;

/// 8-bit red, green and blue as one number.
fn rgb24(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// A colour (0..1 each) in 8 bits, rounded as pictures are drawn.
fn to8(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// Its place (0..1024) in `map_pixmap_exact`'s sieve.
fn sieve_bit(k: u32) -> usize {
    (k.wrapping_mul(0x9E37_79B1) >> 22) as usize
}

/// How the active document's colours reach the screen.
#[derive(Clone, Default)]
pub struct View {
    /// The soft proof or the conversion to the screen, when the document needs one.
    pub lut: Option<Arc<Lut3>>,
    /// HDR: stops of exposure (colours above white come in below 0).
    pub exposure: f32,
    pub hdr: bool,
    /// The CMYK profile CMYK values go through (a CMYK document's own, else its CMYK working
    /// space, else the usual printing condition).
    pub cmyk: Option<String>,
    /// How colours are converted (the document's colour settings).
    pub intent: crate::model::RenderIntent,
    /// A CMYK document: everything prints in CMYK (plain black is black ink alone).
    pub print: bool,
    /// A grey document.
    pub gray: bool,
}

type LutKey = (ColorMode, String, crate::model::RenderIntent, bool);
type CmykX = (Arc<moxcms::Transform16BitExecutor>, Arc<moxcms::Transform16BitExecutor>);

/// Every table made so far, each made once, by whichever thread asks first (a sample opened at
/// start has its table made ahead, while the window opens); the others wait for it.
type LutCell = Arc<std::sync::OnceLock<Option<Arc<Lut3>>>>;
static LUTS: std::sync::LazyLock<std::sync::Mutex<HashMap<LutKey, LutCell>>> = std::sync::LazyLock::new(Default::default);

/// A quick hash for colour keys (the bits of a colour's red, green and blue).
#[derive(Default)]
pub struct KeyHasher(u64);

impl std::hash::Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0.rotate_left(5) ^ *b as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
    fn write_u32(&mut self, i: u32) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, i: usize) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// A table by colour key.
pub type ByKey<V> = HashMap<[u32; 3], V, std::hash::BuildHasherDefault<KeyHasher>>;

thread_local! {
    static ACTIVE: RefCell<View> = RefCell::new(View::default());
    static EXPOSE: Cell<Option<f32>> = const { Cell::new(None) };
    static CMYK_X: RefCell<HashMap<(String, crate::model::RenderIntent), Option<CmykX>>> = RefCell::new(HashMap::new());
    static CMYK_8: RefCell<HashMap<(String, crate::model::RenderIntent), Option<Arc<moxcms::Transform8BitExecutor>>>> = RefCell::new(HashMap::new());
    /// What each colour defined in inks is drawn as in the active view, and the colour the screen
    /// shows for it (worked out once).
    static SHOWN: RefCell<ByKey<([f32; 3], [f32; 3])>> = RefCell::new(ByKey::default());
    /// The view `SHOWN` was worked out for.
    static SHOWN_FOR: Cell<u64> = const { Cell::new(0) };
}

fn opts(intent: moxcms::RenderingIntent) -> moxcms::TransformOptions {
    moxcms::TransformOptions { rendering_intent: intent, ..Default::default() }
}

/// The document's rendering intent as moxcms names it.
fn mox(i: crate::model::RenderIntent) -> moxcms::RenderingIntent {
    use crate::model::RenderIntent as R;
    match i {
        R::RelativeColorimetric => moxcms::RenderingIntent::RelativeColorimetric,
        R::AbsoluteColorimetric => moxcms::RenderingIntent::AbsoluteColorimetric,
        R::Perceptual => moxcms::RenderingIntent::Perceptual,
        R::Saturation => moxcms::RenderingIntent::Saturation,
    }
}

/// The table a document of `mode` with `profile` shows its colours through (none when its
/// colours show as they are: sRGB, CIE L*a*b*, HDR), with the default colour settings.
pub fn lut_for(mode: ColorMode, profile: &str) -> Option<Arc<Lut3>> {
    lut_with(mode, profile, crate::model::RenderIntent::RelativeColorimetric, true)
}

/// The same with a rendering intent and black point compensation.
pub fn lut_with(mode: ColorMode, profile: &str, intent: crate::model::RenderIntent, bpc: bool) -> Option<Arc<Lut3>> {
    if matches!(mode, ColorMode::Lab | ColorMode::Hdr) || profile == crate::icc::SRGB {
        return None;
    }
    let key = (mode, profile.to_string(), intent, bpc);
    let cell = LUTS.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone();
    cell.get_or_init(|| build_lut(mode, profile, intent, bpc)).clone()
}

/// The table itself (`lut_with` keeps it).
fn build_lut(mode: ColorMode, profile: &str, intent: crate::model::RenderIntent, bpc: bool) -> Option<Arc<Lut3>> {
    (|| {
        use moxcms::{ColorProfile, Layout, RenderingIntent};
        let doc = crate::icc::load(profile)?;
        let srgb = ColorProfile::new_srgb();
        // Absolute colorimetric also shows the paper's tone on the screen; the others show it
        // white.
        let back_intent = if intent == crate::model::RenderIntent::AbsoluteColorimetric { RenderingIntent::AbsoluteColorimetric } else { RenderingIntent::RelativeColorimetric };
        match mode {
            // RGB in another space: its numbers are that space's colours, shown on an sRGB screen.
            ColorMode::Rgb => {
                let to = doc.create_transform_16bit(Layout::Rgb, &srgb, Layout::Rgb, opts(back_intent)).ok()?;
                Lut3::build(|s, d| to.transform(s, d).is_ok())
            }
            // CMYK and grey: what printing (or grey) makes of each colour, back on the screen.
            ColorMode::Cmyk | ColorMode::Gray => {
                let lay = if mode == ColorMode::Cmyk { Layout::Rgba } else { Layout::Gray };
                let ch = if mode == ColorMode::Cmyk { 4 } else { 1 };
                // Both ways are made at once, on two threads: each takes a while.
                let (there, back) = std::thread::scope(|s| {
                    let back = s.spawn(|| doc.create_transform_16bit(lay, &ColorProfile::new_srgb(), Layout::Rgb, opts(back_intent)).ok());
                    let there = srgb.create_transform_16bit(Layout::Rgb, &doc, lay, opts(mox(intent))).or_else(|_| srgb.create_transform_16bit(Layout::Rgb, &doc, lay, opts(RenderingIntent::Perceptual))).ok();
                    (there, back.join().ok().flatten())
                });
                let (there, back) = (there?, back?);
                let mut lut = Lut3::build(|s, d| {
                    let mut mid = vec![0u16; s.len() / 3 * ch];
                    there.transform(s, &mut mid).is_ok() && back.transform(&mid, d).is_ok()
                })?;
                if bpc {
                    lut.compensate_black();
                }
                Some(lut)
            }
            _ => None,
        }
    })()
    .map(Arc::new)
}

/// How `doc` shows its colours, with the view's HDR exposure.
pub fn view_for(doc: &Document, exposure: f32) -> View {
    let profile = doc.profile.clone().or_else(|| crate::icc::default_for(doc.color_mode));
    let cm = &doc.color_mgmt;
    let print = doc.color_mode == ColorMode::Cmyk;
    View {
        lut: profile.as_deref().and_then(|p| lut_with(doc.color_mode, p, cm.intent, cm.black_point)),
        exposure,
        hdr: doc.color_mode == ColorMode::Hdr,
        // CMYK values go through the document's own CMYK profile, or its CMYK working space (the
        // usual printing condition when it has none).
        cmyk: if print { profile } else { cm.cmyk.clone().or_else(crate::icc::default_cmyk) },
        intent: cm.intent,
        print,
        gray: doc.color_mode == ColorMode::Gray,
    }
}

/// What tells views apart (a colour defined in inks is drawn differently in each).
fn view_id(v: &View) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.cmyk.hash(&mut h);
    v.intent.hash(&mut h);
    v.print.hash(&mut h);
    v.gray.hash(&mut h);
    v.lut.as_ref().map(|l| Arc::as_ptr(l) as usize).hash(&mut h);
    h.finish()
}

/// Makes `v` the active document's view (the app does it every frame).
pub fn set_active(v: View) {
    let id = view_id(&v);
    if SHOWN_FOR.get() != id {
        SHOWN.with(|s| s.borrow_mut().clear());
        SHOWN_FOR.set(id);
    }
    ACTIVE.with(|a| *a.borrow_mut() = v);
}

/// The active document's view.
pub fn active() -> View {
    ACTIVE.with(|a| a.borrow().clone())
}

/// Runs `f` with `doc`'s view and its colour definitions (an export, a check), then puts the
/// view there was back.
pub fn with_doc<R>(doc: &Document, f: impl FnOnce() -> R) -> R {
    let was = active();
    set_active(view_for(doc, 0.0));
    load_defs(&doc.color_defs);
    let r = f();
    set_active(was);
    r
}

/// Sets the HDR exposure colours are drawn with from now on; returns the one there was.
pub fn swap_exposure(exposure: Option<f32>) -> Option<f32> {
    EXPOSE.with(|e| e.replace(exposure))
}

/// A colour as it is drawn: a colour defined in inks as the profile prints them (see `shown`),
/// brightened or darkened by the HDR exposure being drawn with; while a CMYK export draws its
/// plates, the inks of the plates being drawn.
#[inline]
pub fn exposed(c: Rgba) -> Rgba {
    if let Some(p) = INK.with(|i| i.get()) {
        return ink_color(c, p);
    }
    // A spot ink's plate being printed draws the ink's coverage, not colours.
    let c = if crate::spot::spot_plate() { c } else { shown(c) };
    match EXPOSE.with(|e| e.get()) {
        Some(ev) if ev != 0.0 => {
            let k = 2f32.powf(ev);
            Rgba { r: c.r * k, g: c.g * k, b: c.b * k, a: c.a }
        }
        _ => c,
    }
}

/// A colour as the active document shows it on screen (the colour chips and the editor's tracks):
/// a colour defined in inks exactly as the profile prints them, any other through the view.
pub fn screen(c: Rgba) -> Rgba {
    let inked = inks_shown(c);
    ACTIVE.with(|a| {
        let v = a.borrow();
        let mut c = match inked {
            Some((_, t)) => Rgba { r: t[0], g: t[1], b: t[2], a: c.a },
            None => c,
        };
        if v.hdr && v.exposure != 0.0 {
            let k = 2f32.powf(v.exposure);
            c = Rgba { r: c.r * k, g: c.g * k, b: c.b * k, a: c.a };
        }
        if let (Some(l), None) = (&v.lut, inked) {
            let m = l.map([c.r, c.g, c.b]);
            c = Rgba { r: m[0], g: m[1], b: m[2], a: c.a };
        }
        c
    })
}

/// How the active view shows inks `v` (0..1): as its CMYK profile prints them (the CMYK sliders'
/// tracks).
pub fn screen_inks(v: [f32; 4]) -> Rgba {
    let base = cmyk_to_rgb(v);
    ACTIVE.with(|a| {
        let view = a.borrow();
        let t = inks_target(&view, [base.r, base.g, base.b]);
        let k = if view.hdr && view.exposure != 0.0 { 2f32.powf(view.exposure) } else { 1.0 };
        Rgba { r: t[0] * k, g: t[1] * k, b: t[2] * k, a: 1.0 }
    })
}

/// A picture of the active document (the canvas, an export) shown through its view: where a
/// colour drawn for inks covers a pixel whole, exactly the colour the profile prints them as
/// (the view's table can't always give it back: a profile's gamut mapping); anything else through
/// the table.
pub fn proof_pixmap(v: &View, pm: &mut tiny_skia::Pixmap) {
    let Some(l) = &v.lut else { return };
    let mut exact = Exact::default();
    if SHOWN_FOR.get() == view_id(v) {
        SHOWN.with(|m| {
            for (s, t) in m.borrow().values() {
                let s = to8(*s);
                exact.insert(rgb24(s[0], s[1], s[2]), to8(*t));
            }
        });
    }
    l.map_pixmap_exact(pm, &exact);
}

/// The picture an RGB file (SVG) gets of a fill: as the screen shows it (unless the colours'
/// keys are kept, `keeping_keys`).
pub fn file_pixmap(pm: &mut tiny_skia::Pixmap) {
    if !KEYS.with(|k| k.get()) {
        proof_pixmap(&active(), pm);
    }
}

/// Converting CMYK to sRGB and back through a CMYK profile, with a rendering intent (Perceptual
/// when the profile has none for it).
fn cmyk_transforms_with(profile: &str, intent: crate::model::RenderIntent) -> Option<CmykX> {
    let key = (profile.to_string(), intent);
    if let Some(t) = CMYK_X.with(|m| m.borrow().get(&key).cloned()) {
        return t;
    }
    let t = (|| {
        use moxcms::{ColorProfile, Layout, RenderingIntent};
        let doc = crate::icc::load(profile)?;
        let srgb = ColorProfile::new_srgb();
        let to_rgb = doc.create_transform_16bit(Layout::Rgba, &srgb, Layout::Rgb, opts(RenderingIntent::RelativeColorimetric)).ok()?;
        let to_cmyk = srgb.create_transform_16bit(Layout::Rgb, &doc, Layout::Rgba, opts(mox(intent))).or_else(|_| srgb.create_transform_16bit(Layout::Rgb, &doc, Layout::Rgba, opts(RenderingIntent::Perceptual))).ok()?;
        Some((to_rgb, to_cmyk))
    })();
    CMYK_X.with(|m| m.borrow_mut().insert(key, t.clone()));
    t
}

fn cmyk_transforms(profile: &str) -> Option<CmykX> {
    cmyk_transforms_with(profile, ACTIVE.with(|a| a.borrow().intent))
}

/// The colour CMYK values (0..1) make with the active document's CMYK profile (or the simple
/// formula without one).
pub fn cmyk_to_rgb(v: [f32; 4]) -> Rgba {
    let profile = ACTIVE.with(|a| a.borrow().cmyk.clone());
    cmyk_to_rgb_in(profile.as_deref(), v)
}

/// The colour CMYK values (0..1) make with a CMYK profile (or the simple formula without one).
pub fn cmyk_to_rgb_in(profile: Option<&str>, v: [f32; 4]) -> Rgba {
    if let Some((to_rgb, _)) = profile.and_then(|p| cmyk_transforms_with(p, crate::model::RenderIntent::RelativeColorimetric)) {
        let src: Vec<u16> = v.iter().map(|x| (x.clamp(0.0, 1.0) * 65535.0).round() as u16).collect();
        let mut dst = [0u16; 3];
        if to_rgb.transform(&src, &mut dst).is_ok() {
            return Rgba { r: dst[0] as f32 / 65535.0, g: dst[1] as f32 / 65535.0, b: dst[2] as f32 / 65535.0, a: 1.0 };
        }
    }
    Rgba::from_cmyk(v)
}

// ---------------------------------------------------------------------------------------------
// Colours defined in inks

/// How a colour defined in inks prints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inks {
    /// Process inks, exactly as typed (cyan, magenta, yellow, black; 0..1).
    Process([f32; 4]),
    /// The registration colour: every plate.
    Registration,
}

impl Inks {
    /// Its CMYK values (the registration colour: all four inks).
    pub fn cmyk(self) -> [f32; 4] {
        match self {
            Inks::Process(v) => v,
            Inks::Registration => [1.0; 4],
        }
    }
}

thread_local! {
    /// Colours with the values they were defined with (the document in front's, and those typed
    /// since), by their RGB.
    static DEFS: RefCell<ByKey<ColorDef>> = RefCell::new(ByKey::default());
    /// Colours defined since the app last took them into the document.
    static NEW_DEFS: RefCell<Vec<ColorDef>> = const { RefCell::new(vec![]) };
}

/// A colour's key: the exact bits of its red, green and blue.
pub fn def_key(c: Rgba) -> [u32; 3] {
    [c.r.to_bits(), c.g.to_bits(), c.b.to_bits()]
}

/// Plain black (no colour at all in any channel).
pub fn is_black(c: Rgba) -> bool {
    c.r < 0.5 / 255.0 && c.g < 0.5 / 255.0 && c.b < 0.5 / 255.0
}

/// Plain white.
pub fn is_white(c: Rgba) -> bool {
    c.r > 1.0 - 0.5 / 255.0 && c.g > 1.0 - 0.5 / 255.0 && c.b > 1.0 - 0.5 / 255.0
}

/// The values a colour was defined with, when it was (CMYK typed stays exactly what was typed).
pub fn defined(c: Rgba) -> Option<ColorDef> {
    DEFS.with(|d| d.borrow().get(&def_key(c)).copied())
}

/// Two definitions that print alike.
fn same_inks(a: &ColorDef, b: &ColorDef) -> bool {
    a.registration == b.registration && a.typed == b.typed && a.cmyk.iter().zip(b.cmyk.iter()).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// Whether a definition is in inks (typed in CMYK or grey, or the registration colour).
pub fn in_inks(d: &ColorDef) -> bool {
    d.registration || matches!(d.typed, Some(crate::colorui::ColorModel::Cmyk | crate::colorui::ColorModel::Gray))
}

/// A colour for definition `d`: its own RGB, or one a float step away when that one already
/// stands for other inks (each colour key means one thing; plain black and white keep their own
/// meaning in a CMYK document).
pub fn free_color(d: &ColorDef) -> Rgba {
    let mut c = d.rgba;
    if in_inks(d) {
        // Plain black and white keep their own meaning (in a CMYK document black ink alone and no
        // ink): a colour defined in inks stands one step away from them.
        if is_black(c) {
            c.b = 1.0 / 255.0;
        }
        if is_white(c) {
            c.b = 254.0 / 255.0;
        }
    }
    for _ in 0..64 {
        let taken = DEFS.with(|m| m.borrow().get(&def_key(c)).is_some_and(|o| !same_inks(o, d)));
        if !taken {
            return c;
        }
        // One float step on blue (down near white, up elsewhere): invisible.
        let bits = c.b.to_bits();
        c.b = if c.b >= 0.5 { f32::from_bits(bits - 1) } else { f32::from_bits(bits + 1) };
    }
    c
}

/// Remembers how a colour was defined (and hands it to the document in front). Returns the
/// colour that stands for it (`d.rgba`, or a float step away from a colour that means other
/// inks).
pub fn define(d: ColorDef) -> Rgba {
    let rgba = free_color(&d);
    let d = ColorDef { rgba, ..d };
    DEFS.with(|m| m.borrow_mut().insert(def_key(rgba), d));
    SHOWN.with(|s| s.borrow_mut().remove(&def_key(rgba)));
    NEW_DEFS.with(|n| n.borrow_mut().push(d));
    rgba
}

/// The colours defined since the last call (the app keeps them in the document).
pub fn take_new_defs() -> Vec<ColorDef> {
    NEW_DEFS.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// Makes a document's defined colours known (each one as the document has it).
pub fn load_defs(defs: &[ColorDef]) {
    DEFS.with(|m| {
        let mut m = m.borrow_mut();
        for d in defs {
            let k = def_key(d.rgba);
            if m.get(&k) != Some(d) {
                m.insert(k, *d);
                SHOWN.with(|s| s.borrow_mut().remove(&k));
            }
        }
    });
}

/// Every colour defined so far (this session's and the documents').
pub fn all_defs() -> Vec<ColorDef> {
    DEFS.with(|m| m.borrow().values().copied().collect())
}

/// The inks a colour was defined with: typed in CMYK (exactly), the registration colour, or in a
/// CMYK document typed in grey (black ink alone).
pub fn defined_inks(c: Rgba) -> Option<Inks> {
    let d = defined(c)?;
    if d.registration {
        return Some(Inks::Registration);
    }
    match d.typed {
        Some(crate::colorui::ColorModel::Cmyk) => Some(Inks::Process(d.cmyk)),
        Some(crate::colorui::ColorModel::Gray) if ACTIVE.with(|a| a.borrow().print) => Some(Inks::Process(d.cmyk)),
        _ => None,
    }
}

/// The inks a colour prints with in a CMYK document: as defined, else plain black as black ink
/// alone and white as none (None: worked out from its RGB).
pub fn print_inks(c: Rgba) -> Option<Inks> {
    defined_inks(c).or_else(|| {
        if is_black(c) {
            Some(Inks::Process([0.0, 0.0, 0.0, 1.0]))
        } else if is_white(c) {
            Some(Inks::Process([0.0; 4]))
        } else {
            None
        }
    })
}

/// The CMYK values (0..1) of a colour: those it was defined with (the registration colour: all
/// four), plain black as black ink alone and white as no ink, else worked out with the active
/// document's CMYK profile (or the simple formula without one).
pub fn rgb_to_cmyk(c: Rgba) -> [f32; 4] {
    if let Some(d) = defined(c) {
        return if d.registration { [1.0; 4] } else { d.cmyk };
    }
    if let Some(i) = print_inks(c) {
        return i.cmyk();
    }
    profile_cmyk(c)
}

/// A colour's CMYK through the active CMYK profile (or the simple formula), whatever it was
/// defined with.
pub fn profile_cmyk(c: Rgba) -> [f32; 4] {
    let profile = ACTIVE.with(|a| a.borrow().cmyk.clone());
    if let Some((_, to_cmyk)) = profile.as_deref().and_then(cmyk_transforms) {
        let src = [c.r, c.g, c.b].map(|x| (x.clamp(0.0, 1.0) * 65535.0).round() as u16);
        let mut dst = [0u16; 4];
        if to_cmyk.transform(&src, &mut dst).is_ok() {
            return dst.map(|x| x as f32 / 65535.0);
        }
    }
    c.to_cmyk()
}

/// What a colour is drawn as in the active view: a colour defined in inks (and plain black in a
/// CMYK document) so that the screen shows it as its profile prints them (`proof_pixmap`); any
/// other colour as it is.
pub fn shown(c: Rgba) -> Rgba {
    match inks_shown(c) {
        Some((s, _)) => Rgba { r: s[0], g: s[1], b: s[2], a: c.a },
        None => c,
    }
}

/// For a colour defined in inks (and plain black in a CMYK document): the colour it is drawn as
/// in the active view and the colour the screen shows for it. None for any other colour.
fn inks_shown(c: Rgba) -> Option<([f32; 3], [f32; 3])> {
    let key = def_key(c);
    if let Some(s) = SHOWN.with(|m| m.borrow().get(&key).copied()) {
        return Some(s);
    }
    let inks = match defined_inks(c) {
        Some(i) => i,
        None if is_black(c) && ACTIVE.with(|a| a.borrow().print) => Inks::Process([0.0, 0.0, 0.0, 1.0]),
        None => return None,
    };
    let s = drawn_for(inks.cmyk());
    SHOWN.with(|m| m.borrow_mut().insert(key, s));
    Some(s)
}

/// The colour a view shows for inks whose colour through the profile is `base`: that colour, with
/// a CMYK document's black point compensation (as the view's table gives its black); in a grey
/// document its grey.
fn inks_target(view: &View, base: [f32; 3]) -> [f32; 3] {
    match view.lut.as_ref() {
        Some(l) if view.gray => l.map(base),
        Some(l) if view.print => l.compensate(base),
        _ => base,
    }
}

/// The colour to draw for inks `v` in the active view, and the colour the screen shows for them
/// (`inks_target`). The one drawn is the one the view's table brings nearest to that, so that
/// edges and see-through parts come close too; where it covers a pixel whole the proof puts the
/// exact colour (`proof_pixmap`).
fn drawn_for(v: [f32; 4]) -> ([f32; 3], [f32; 3]) {
    let base = cmyk_to_rgb(v);
    let base = [base.r, base.g, base.b];
    ACTIVE.with(|a| {
        let view = a.borrow();
        let target = inks_target(&view, base);
        let Some(lut) = view.lut.as_ref().filter(|_| !view.gray) else { return (base, target) };
        let mut s = base;
        for _ in 0..6 {
            let got = lut.map(s);
            let mut err = 0.0f32;
            for i in 0..3 {
                let d = target[i] - got[i];
                err = err.max(d.abs());
                s[i] = (s[i] + d).clamp(0.0, 1.0);
            }
            if err < 0.2 / 255.0 {
                break;
            }
        }
        (s, target)
    })
}

thread_local! {
    static KEYS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` with RGB files given each colour as it is kept (the vector formats written from the
/// SVG look its inks up by it: inks.rs `cmyk_fn`).
pub fn keeping_keys<R>(f: impl FnOnce() -> R) -> R {
    let was = KEYS.with(|k| k.replace(true));
    let r = f();
    KEYS.with(|k| k.set(was));
    r
}

/// The colour an RGB file (SVG) gets for `c`: as the screen shows it (a colour defined in inks as
/// the profile prints them).
pub fn file_rgb(c: Rgba) -> Rgba {
    if KEYS.with(|k| k.get()) {
        return c;
    }
    let s = screen(c.with_a(1.0));
    Rgba { r: s.r.clamp(0.0, 1.0), g: s.g.clamp(0.0, 1.0), b: s.b.clamp(0.0, 1.0), a: c.a }
}

// ---------------------------------------------------------------------------------------------
// Pictures of the plates (exports in CMYK)

/// A plate drawing: cyan, magenta and yellow as red, green and blue, or black as grey; each as
/// the light the ink leaves (white paper: no ink), so drawing over the paper adds ink the way
/// printing does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Cmy,
    K,
}

thread_local! {
    static INK: Cell<Option<Pass>> = const { Cell::new(None) };
    /// Each colour's inks while the plates are drawn.
    static INK_COLORS: RefCell<ByKey<[f32; 4]>> = RefCell::new(ByKey::default());
    /// Pictures as plates (by the picture they come from, kept alive meanwhile).
    #[allow(clippy::type_complexity)]
    static INK_PICTURES: RefCell<HashMap<usize, (Arc<tiny_skia::Pixmap>, Arc<tiny_skia::Pixmap>, Arc<tiny_skia::Pixmap>)>> = RefCell::new(HashMap::new());
}

/// Runs `f` drawing the plates of `pass` (none: as usual).
pub fn with_pass<R>(pass: Option<Pass>, f: impl FnOnce() -> R) -> R {
    let was = INK.with(|i| i.replace(pass));
    let r = f();
    INK.with(|i| i.set(was));
    r
}

/// Draws something twice: as its cyan, magenta and yellow plates, then as its black plate.
pub fn plates<R>(mut f: impl FnMut() -> R) -> (R, R) {
    let cmy = with_pass(Some(Pass::Cmy), &mut f);
    let k = with_pass(Some(Pass::K), &mut f);
    INK_PICTURES.with(|p| p.borrow_mut().clear());
    INK_COLORS.with(|p| p.borrow_mut().clear());
    (cmy, k)
}

/// Two plate drawings (`plates`) over white paper as CMYK pixels (4 a pixel, 255 full ink).
pub fn cmyk_of_plates(cmy: &tiny_skia::Pixmap, k: &tiny_skia::Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(cmy.pixels().len() * 4);
    for (a, b) in cmy.pixels().iter().zip(k.pixels().iter()) {
        // Over white: what isn't covered is paper (no ink).
        let over = |v: u8, al: u8| 255 - (v as u32 + 255 - al as u32).min(255) as u8;
        out.extend_from_slice(&[over(a.red(), a.alpha()), over(a.green(), a.alpha()), over(a.blue(), a.alpha()), over(b.red(), b.alpha())]);
    }
    out
}

/// The plate being drawn, if any.
pub fn pass() -> Option<Pass> {
    INK.with(|i| i.get())
}

/// A colour's inks while drawing plates (as it prints in CMYK).
fn ink_values(c: Rgba) -> [f32; 4] {
    let key = def_key(c);
    if let Some(v) = INK_COLORS.with(|m| m.borrow().get(&key).copied()) {
        return v;
    }
    let v = rgb_to_cmyk(Rgba { r: c.r.clamp(0.0, 1.0), g: c.g.clamp(0.0, 1.0), b: c.b.clamp(0.0, 1.0), a: 1.0 }).map(|x| x.clamp(0.0, 1.0));
    INK_COLORS.with(|m| m.borrow_mut().insert(key, v));
    v
}

fn ink_color(c: Rgba, p: Pass) -> Rgba {
    let v = ink_values(c);
    match p {
        Pass::Cmy => Rgba { r: 1.0 - v[0], g: 1.0 - v[1], b: 1.0 - v[2], a: c.a },
        Pass::K => Rgba { r: 1.0 - v[3], g: 1.0 - v[3], b: 1.0 - v[3], a: c.a },
    }
}

/// A picture as drawn: unchanged, or while plates are drawn its colours as those plates (through
/// the CMYK profile).
pub fn inked_picture(pm: Arc<tiny_skia::Pixmap>) -> Arc<tiny_skia::Pixmap> {
    let Some(pass) = pass() else { return pm };
    let key = Arc::as_ptr(&pm) as usize;
    if let Some((_, cmy, k)) = INK_PICTURES.with(|m| m.borrow().get(&key).cloned()) {
        return if pass == Pass::Cmy { cmy } else { k };
    }
    let (w, h) = (pm.width(), pm.height());
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in pm.pixels() {
        let a = p.alpha();
        let un = |v: u8| match a {
            255 => v,
            0 => 255,
            _ => ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8,
        };
        rgb.extend_from_slice(&[un(p.red()), un(p.green()), un(p.blue())]);
    }
    let cmyk = rgb8_to_cmyk8(&rgb);
    let (Some(mut cmy), Some(mut kk)) = (tiny_skia::Pixmap::new(w, h), tiny_skia::Pixmap::new(w, h)) else { return pm };
    for (i, p) in pm.pixels().iter().enumerate() {
        let a = p.alpha();
        let v = &cmyk[i * 4..i * 4 + 4];
        let pre = |ink: u8| (((255 - ink) as u32 * a as u32 + 127) / 255) as u8;
        cmy.pixels_mut()[i] = tiny_skia::PremultipliedColorU8::from_rgba(pre(v[0]), pre(v[1]), pre(v[2]), a).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
        kk.pixels_mut()[i] = tiny_skia::PremultipliedColorU8::from_rgba(pre(v[3]), pre(v[3]), pre(v[3]), a).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
    }
    let (cmy, kk) = (Arc::new(cmy), Arc::new(kk));
    INK_PICTURES.with(|m| m.borrow_mut().insert(key, (pm.clone(), cmy.clone(), kk.clone())));
    if pass == Pass::Cmy {
        cmy
    } else {
        kk
    }
}

/// RGB pixels (8 bits, 3 a pixel) as CMYK (8 bits, 4 a pixel; 255 is full ink) through the active
/// CMYK profile and rendering intent (the simple formula without a profile).
pub fn rgb8_to_cmyk8(rgb: &[u8]) -> Vec<u8> {
    let (profile, intent) = ACTIVE.with(|a| {
        let v = a.borrow();
        (v.cmyk.clone(), v.intent)
    });
    let x = profile.and_then(|p| {
        let key = (p.clone(), intent);
        if let Some(t) = CMYK_8.with(|m| m.borrow().get(&key).cloned()) {
            return t;
        }
        let t = (|| {
            use moxcms::{ColorProfile, Layout, RenderingIntent};
            let doc = crate::icc::load(&p)?;
            let srgb = ColorProfile::new_srgb();
            srgb.create_transform_8bit(Layout::Rgb, &doc, Layout::Rgba, opts(mox(intent))).or_else(|_| srgb.create_transform_8bit(Layout::Rgb, &doc, Layout::Rgba, opts(RenderingIntent::Perceptual))).ok()
        })();
        CMYK_8.with(|m| m.borrow_mut().insert(key, t.clone()));
        t
    });
    let mut out = vec![0u8; rgb.len() / 3 * 4];
    if let Some(t) = x {
        if t.transform(rgb, &mut out).is_ok() {
            return out;
        }
    }
    for (i, p) in rgb.chunks_exact(3).enumerate() {
        let v = Rgba::rgb(p[0], p[1], p[2]).to_cmyk();
        for k in 0..4 {
            out[i * 4 + k] = (v[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// CIE L*a*b* (D50, as ICC profiles use it)

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_gamma(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB's primaries to XYZ, adapted to D50 (Bradford).
const RGB_TO_XYZ50: [[f32; 3]; 3] = [[0.436_074_7, 0.385_064_9, 0.143_080_4], [0.222_504_5, 0.716_878_6, 0.060_616_9], [0.013_932_2, 0.097_104_5, 0.714_173_3]];
const XYZ50_TO_RGB: [[f32; 3]; 3] = [[3.134_051_3, -1.617_385, -0.490_620_6], [-0.978_795_6, 1.916_254_2, 0.033_442_4], [0.071_976_6, -0.228_991_3, 1.405_386_1]];
const WHITE50: [f32; 3] = [0.964_22, 1.0, 0.825_21];

/// L* (0..100), a* and b* (about -128..127) of a colour.
pub fn rgb_to_lab(c: Rgba) -> [f32; 3] {
    let l = [to_linear(c.r.clamp(0.0, 1.0)), to_linear(c.g.clamp(0.0, 1.0)), to_linear(c.b.clamp(0.0, 1.0))];
    let xyz: Vec<f32> = (0..3).map(|i| RGB_TO_XYZ50[i][0] * l[0] + RGB_TO_XYZ50[i][1] * l[1] + RGB_TO_XYZ50[i][2] * l[2]).collect();
    let f = |t: f32| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let (fx, fy, fz) = (f(xyz[0] / WHITE50[0]), f(xyz[1] / WHITE50[1]), f(xyz[2] / WHITE50[2]));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// The colour of L*, a*, b* (out-of-gamut colours come back clipped to sRGB).
pub fn lab_to_rgb(lab: [f32; 3]) -> Rgba {
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = fy + lab[1] / 500.0;
    let fz = fy - lab[2] / 200.0;
    let inv = |f: f32| if f.powi(3) > 216.0 / 24389.0 { f.powi(3) } else { (116.0 * f - 16.0) / (24389.0 / 27.0) };
    let xyz = [inv(fx) * WHITE50[0], if lab[0] > 8.0 { fy.powi(3) } else { lab[0] / (24389.0 / 27.0) } * WHITE50[1], inv(fz) * WHITE50[2]];
    let lin: Vec<f32> = (0..3).map(|i| XYZ50_TO_RGB[i][0] * xyz[0] + XYZ50_TO_RGB[i][1] * xyz[1] + XYZ50_TO_RGB[i][2] * xyz[2]).collect();
    Rgba { r: to_gamma(lin[0].clamp(0.0, 1.0)), g: to_gamma(lin[1].clamp(0.0, 1.0)), b: to_gamma(lin[2].clamp(0.0, 1.0)), a: 1.0 }
}
