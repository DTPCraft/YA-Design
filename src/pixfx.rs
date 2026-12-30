//! Pixel: what a picture keeps besides its pixels.
//! - Live adjustments and filters: Imagen › Ajustes and the Filtro menu add them to the picture
//!   chosen (one opened, or one inside it) instead of changing its pixels; each one can be edited,
//!   turned off or taken away, from its row under the picture in Capas (and under its channels in
//!   Canales). Those added while some channels are checked in Canales change only those.
//! - Its own channels: new greyscale channels kept with it (made, mixed, painted, renamed).
//! - Its colour space (Imagen › Convertir espacio de color…): RGB, CMYK, L*a*b*, greys, XYZ or
//!   YCbCr, with a depth, a profile, an intent and black point compensation; Canales lists that
//!   model's channels.
//! The picture is drawn through `shown` wherever it is (the Lienzo, exports, printing), its
//! effects worked out once and kept until it or they change.

use crate::app::{App, Persona};
use crate::dialogs::Dialog;
use crate::filters::Filter;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, CornerRadius, Rect, RichText, Sense, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// The bit of a picture's alpha among the channels an effect changes (its colour channels are
/// bits 0–3, its own channels from bit 5 on).
pub const ALPHA: u32 = 1 << 4;
/// How many channels of its own a picture can have.
pub const MAX_EXTRA: usize = 24;
const EXTRA_BITS: u32 = !0u32 << 5;

/// The bit of a picture's own channel `i`.
pub fn extra_bit(i: usize) -> u32 {
    if i < MAX_EXTRA {
        1 << (5 + i)
    } else {
        0
    }
}

// ---------------------------------------------------------------------------------------------
// What a picture keeps

/// What a live effect does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FxKind {
    Adj(Adj),
    Filter(Filter),
}

/// One live adjustment or filter of a picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub kind: FxKind,
    #[serde(default = "yes")]
    pub on: bool,
    /// The channels it changes (ALPHA, `extra_bit`, colour channel k is bit k); 0: the whole
    /// picture.
    #[serde(default)]
    pub chans: u32,
    /// Where it shows (the pixel selection it was added with), on the picture's pixel grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Plane>,
    /// The colours a filter that paints uses (Nubes): those chosen when it was added.
    #[serde(default = "black")]
    pub fg: Rgba,
    #[serde(default = "white")]
    pub bg: Rgba,
}

fn yes() -> bool {
    true
}
fn black() -> Rgba {
    Rgba::BLACK
}
fn white() -> Rgba {
    Rgba::WHITE
}
fn red() -> Rgba {
    Rgba::hex(0xFF3B30)
}

impl Live {
    pub fn adj(a: Adj) -> Live {
        Live { kind: FxKind::Adj(a), on: true, chans: 0, mask: None, fg: Rgba::BLACK, bg: Rgba::WHITE }
    }
    pub fn filter(f: Filter, fg: Rgba, bg: Rgba) -> Live {
        Live { kind: FxKind::Filter(f), on: true, chans: 0, mask: None, fg, bg }
    }
    pub fn name(&self) -> &'static str {
        match &self.kind {
            FxKind::Adj(a) => a.name(),
            FxKind::Filter(f) => f.name(),
        }
    }
    pub fn icon(&self) -> &'static str {
        match self.kind {
            FxKind::Adj(_) => "sliders-horizontal",
            FxKind::Filter(_) => "wand-sparkles",
        }
    }
    fn is_filter(&self) -> bool {
        matches!(self.kind, FxKind::Filter(_))
    }
}

/// One channel's values (0..255), `w` × `h`, shared between undo steps until one changes them.
#[derive(Clone)]
pub struct Plane {
    pub w: u32,
    pub h: u32,
    pub data: Arc<Vec<u8>>,
}

impl Plane {
    pub fn from_vec(w: u32, h: u32, mut data: Vec<u8>) -> Plane {
        data.resize(w as usize * h as usize, 0);
        Plane { w, h, data: Arc::new(data) }
    }
    /// Its values on a `w` × `h` grid (stretched when its own size differs: the picture's size
    /// changed since).
    pub fn fit(&self, w: u32, h: u32) -> Arc<Vec<u8>> {
        if self.w == w && self.h == h {
            return self.data.clone();
        }
        let mut out = vec![0u8; w as usize * h as usize];
        if self.w > 0 && self.h > 0 {
            for y in 0..h {
                let sy = ((y as u64 * self.h as u64) / h.max(1) as u64).min(self.h as u64 - 1) as usize;
                for x in 0..w {
                    let sx = ((x as u64 * self.w as u64) / w.max(1) as u64).min(self.w as u64 - 1) as usize;
                    out[y as usize * w as usize + x as usize] = self.data.get(sy * self.w as usize + sx).copied().unwrap_or(0);
                }
            }
        }
        Arc::new(out)
    }
    /// Made `w` × `h` (stretched) when it isn't, to change it.
    fn fit_mut(&mut self, w: u32, h: u32) -> &mut Vec<u8> {
        if self.w != w || self.h != h {
            *self = Plane { w, h, data: self.fit(w, h) };
        }
        Arc::make_mut(&mut self.data)
    }
}

impl std::fmt::Debug for Plane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Plane({}x{})", self.w, self.h)
    }
}

impl PartialEq for Plane {
    fn eq(&self, o: &Self) -> bool {
        self.w == o.w && self.h == o.h && Arc::ptr_eq(&self.data, &o.data)
    }
}

#[derive(Serialize, Deserialize)]
struct PlaneFile {
    w: u32,
    h: u32,
    z: String,
}

impl Serialize for Plane {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use base64::Engine;
        let z = base64::engine::general_purpose::STANDARD.encode(miniz_oxide::deflate::compress_to_vec(&self.data, 6));
        PlaneFile { w: self.w, h: self.h, z }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Plane {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use base64::Engine;
        let f = PlaneFile::deserialize(d)?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(f.z).map_err(serde::de::Error::custom)?;
        let data = miniz_oxide::inflate::decompress_to_vec(&bytes).map_err(|e| serde::de::Error::custom(format!("{e:?}")))?;
        Ok(Plane::from_vec(f.w, f.h, data))
    }
}

/// A channel of a picture's own (a mask kept with it, or anything mixed into it).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtraChan {
    pub name: String,
    pub plane: Plane,
    /// Its colour over the picture when shown with its colour channels.
    #[serde(default = "red")]
    pub color: Rgba,
}

/// A picture's colour model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Model {
    #[default]
    Rgb,
    Cmyk,
    Lab,
    Gray,
    Xyz,
    YCbCr,
}

const XYZ_D50: &str = "CIE XYZ D50";

impl Model {
    pub const ALL: [Model; 6] = [Model::Rgb, Model::Cmyk, Model::Lab, Model::Gray, Model::Xyz, Model::YCbCr];
    pub fn name(self) -> &'static str {
        match self {
            Model::Rgb => "RGB/Alfa",
            Model::Cmyk => "CMYK/Alfa",
            Model::Lab => "L*a*b*/Alfa",
            Model::Gray => "Escala de grises/Alfa",
            Model::Xyz => "XYZ/Alfa",
            Model::YCbCr => "YCbCr/Alfa",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Model::Rgb => "RGB",
            Model::Cmyk => "CMYK",
            Model::Lab => "L*a*b*",
            Model::Gray => "Gris",
            Model::Xyz => "XYZ",
            Model::YCbCr => "YCbCr",
        }
    }
    /// Its colour channels' names, as Canales lists them.
    pub fn channels(self) -> &'static [&'static str] {
        match self {
            Model::Rgb => &["Rojo", "Verde", "Azul"],
            Model::Cmyk => &["Cian", "Magenta", "Amarillo", "Negro"],
            Model::Lab => &["Luminosidad", "a*", "b*"],
            Model::Gray => &["Gris"],
            Model::Xyz => &["X", "Y", "Z"],
            Model::YCbCr => &["Y", "Cb", "Cr"],
        }
    }
    pub fn count(self) -> usize {
        self.channels().len()
    }
    /// What a colour channel left out of a view of several stands at.
    pub fn neutral(self, k: usize) -> f32 {
        match self {
            Model::Lab | Model::YCbCr => 0.5,
            Model::Xyz if k == 1 => 0.5,
            _ => 0.0,
        }
    }
    /// Its profiles: those it can be converted with.
    pub fn profiles(self) -> Vec<String> {
        match self {
            Model::Rgb | Model::YCbCr => crate::icc::choices(ColorMode::Rgb),
            Model::Cmyk => crate::icc::choices(ColorMode::Cmyk),
            Model::Gray => crate::icc::choices(ColorMode::Gray),
            Model::Lab => vec![crate::icc::LAB_D50.to_string()],
            Model::Xyz => vec![XYZ_D50.to_string()],
        }
    }
}

/// How many bits each channel keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Depth {
    #[default]
    U8,
    U16,
    F16,
    F32,
}

impl Depth {
    pub const ALL: [Depth; 4] = [Depth::U8, Depth::U16, Depth::F16, Depth::F32];
    pub fn name(self) -> &'static str {
        match self {
            Depth::U8 => "8 bits entero",
            Depth::U16 => "16 bits entero",
            Depth::F16 => "16 bits coma flotante",
            Depth::F32 => "32 bits coma flotante",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Depth::U8 => "8 bits",
            Depth::U16 => "16 bits",
            Depth::F16 => "16 bits flotante",
            Depth::F32 => "32 bits flotante",
        }
    }
}

/// A picture's colour space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Space {
    pub model: Model,
    pub depth: Depth,
    /// None: sRGB (RGB), or the simple formulas (CMYK without a profile installed).
    pub profile: Option<String>,
    pub intent: RenderIntent,
    /// Black point compensation.
    pub bpc: bool,
}

impl Default for Space {
    fn default() -> Self {
        Space { model: Model::Rgb, depth: Depth::U8, profile: None, intent: RenderIntent::Perceptual, bpc: true }
    }
}

impl Space {
    /// RGB of 8 bits in sRGB: what every picture is until it's converted.
    pub fn is_plain(&self) -> bool {
        self.model == Model::Rgb && self.depth == Depth::U8 && self.srgb()
    }
    fn srgb(&self) -> bool {
        self.profile.as_deref().is_none_or(|p| p == crate::icc::SRGB)
    }
    /// The RGB profile its numbers are in, when it isn't sRGB (RGB and YCbCr).
    fn other_rgb(&self) -> Option<&str> {
        if !matches!(self.model, Model::Rgb | Model::YCbCr) {
            return None;
        }
        self.profile.as_deref().filter(|p| *p != crate::icc::SRGB)
    }
    /// As the picture's information shows it.
    pub fn label(&self) -> String {
        let profile = match &self.profile {
            Some(p) => p.clone(),
            None if matches!(self.model, Model::Rgb | Model::YCbCr) => crate::icc::SRGB.to_string(),
            None => String::new(),
        };
        let mut s = format!("{} · {}", self.model.short(), self.depth.short());
        if !profile.is_empty() {
            s.push_str(" · ");
            s.push_str(&profile);
        }
        s
    }
}

/// Everything a picture keeps besides its pixels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PixExtra {
    /// Its live adjustments and filters, the first one applied first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<Live>,
    /// Its own channels.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<ExtraChan>,
    /// Its colour space (none: RGB, 8 bits, sRGB).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<Space>,
    /// Its development in the Cuarto oscuro (src/darkroom.rs), applied before its live effects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub darkroom: Option<Box<crate::darkroom::Darkroom>>,
}

impl PixExtra {
    fn is_empty(&self) -> bool {
        self.fx.is_empty() && self.extra.is_empty() && self.space.is_none() && self.darkroom.is_none()
    }
}

/// A node's colour space (a picture's own, else plain RGB).
pub fn space_of(n: &Node) -> Space {
    n.pixfx.as_deref().and_then(|x| x.space.clone()).unwrap_or_default()
}

/// What a node keeps besides its pixels, made when it has nothing yet.
pub fn extra_mut(n: &mut Node) -> &mut PixExtra {
    n.pixfx.get_or_insert_with(Default::default)
}

/// Lets go of what a node keeps when nothing is left in it.
pub fn tidy(n: &mut Node) {
    if n.pixfx.as_deref().is_some_and(|x| x.is_empty()) {
        n.pixfx = None;
    }
}

/// Every channel of a picture of space `sp`: its colour channels and its alpha.
pub fn full_mask(sp: &Space) -> u32 {
    ((1u32 << sp.model.count()) - 1) | ALPHA
}

/// The names of the channels in `mask` (empty for the whole picture).
pub fn chans_label(mask: u32, sp: &Space, extras: &[String]) -> String {
    if mask == 0 || mask == full_mask(sp) {
        return String::new();
    }
    let mut v: Vec<String> = sp.model.channels().iter().enumerate().filter(|(k, _)| mask & (1 << k) != 0).map(|(_, n)| n.to_string()).collect();
    if mask & ALPHA != 0 {
        v.push("Alfa".into());
    }
    for (i, n) in extras.iter().enumerate() {
        if mask & extra_bit(i) != 0 {
            v.push(n.clone());
        }
    }
    v.join(", ")
}

// ---------------------------------------------------------------------------------------------
// Colour models: a picture's pixels (sRGB, as shown) and its model's channels

/// A picture's channels, unpremultiplied, 0..1 each: its model's colour channels and its alpha.
pub struct Chans {
    pub w: u32,
    pub h: u32,
    pub c: Vec<Vec<f32>>,
    pub a: Vec<f32>,
}

type X16 = Arc<moxcms::Transform16BitExecutor>;
type XKey = (String, String, usize, usize, RenderIntent);

thread_local! {
    /// Colour transforms between profiles, each made once per thread.
    static XFORMS: RefCell<HashMap<XKey, Option<X16>>> = RefCell::new(HashMap::new());
}

fn mox_intent(i: RenderIntent) -> moxcms::RenderingIntent {
    match i {
        RenderIntent::RelativeColorimetric => moxcms::RenderingIntent::RelativeColorimetric,
        RenderIntent::AbsoluteColorimetric => moxcms::RenderingIntent::AbsoluteColorimetric,
        RenderIntent::Perceptual => moxcms::RenderingIntent::Perceptual,
        RenderIntent::Saturation => moxcms::RenderingIntent::Saturation,
    }
}

fn layout_of(ch: usize) -> moxcms::Layout {
    match ch {
        1 => moxcms::Layout::Gray,
        3 => moxcms::Layout::Rgb,
        _ => moxcms::Layout::Rgba,
    }
}

/// The transform from profile `from` (`sc` channels) to `to` (`dc` channels) with `intent`
/// (perceptual when a profile has none for it).
fn xform(from: &str, to: &str, sc: usize, dc: usize, intent: RenderIntent) -> Option<X16> {
    let key = (from.to_string(), to.to_string(), sc, dc, intent);
    if let Some(x) = XFORMS.with(|m| m.borrow().get(&key).cloned()) {
        return x;
    }
    let made = (|| {
        let a = crate::icc::load(from)?;
        let b = crate::icc::load(to)?;
        let o = |i: RenderIntent| moxcms::TransformOptions { rendering_intent: mox_intent(i), ..Default::default() };
        a.create_transform_16bit(layout_of(sc), &b, layout_of(dc), o(intent)).or_else(|_| a.create_transform_16bit(layout_of(sc), &b, layout_of(dc), o(RenderIntent::Perceptual))).ok()
    })();
    XFORMS.with(|m| m.borrow_mut().insert(key, made.clone()));
    made
}

/// Runs a transform over `n` colours of `sc` channels (0..1, from `get`) into `dc` channels each
/// (to `put`), a block at a time.
fn run_x(x: &X16, sc: usize, dc: usize, n: usize, get: impl Fn(usize) -> [f32; 4], mut put: impl FnMut(usize, [f32; 4])) -> bool {
    const BLOCK: usize = 16384;
    let mut src = vec![0u16; BLOCK * sc];
    let mut dst = vec![0u16; BLOCK * dc];
    let mut i0 = 0;
    while i0 < n {
        let m = (n - i0).min(BLOCK);
        for k in 0..m {
            let v = get(i0 + k);
            for c in 0..sc {
                src[k * sc + c] = (v[c].clamp(0.0, 1.0) * 65535.0).round() as u16;
            }
        }
        if x.transform(&src[..m * sc], &mut dst[..m * dc]).is_err() {
            return false;
        }
        for k in 0..m {
            let mut o = [0.0f32; 4];
            for c in 0..dc {
                o[c] = dst[k * dc + c] as f32 / 65535.0;
            }
            put(i0 + k, o);
        }
        i0 += m;
    }
    true
}

fn lin(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn gam(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.max(0.0).powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB's primaries to CIE XYZ (D50, as profiles use it) and back.
const TO_XYZ: [[f32; 3]; 3] = [[0.436_074_7, 0.385_064_9, 0.143_080_4], [0.222_504_5, 0.716_878_6, 0.060_616_9], [0.013_932_2, 0.097_104_5, 0.714_173_3]];
const FROM_XYZ: [[f32; 3]; 3] = [[3.134_051_3, -1.617_385, -0.490_620_6], [-0.978_795_6, 1.916_254_2, 0.033_442_4], [0.071_976_6, -0.228_991_3, 1.405_386_1]];

/// Colours (sRGB, 0..1) as the channels of model `sp`.
fn to_model(rgb: &[[f32; 3]], sp: &Space) -> Vec<Vec<f32>> {
    let n = rgb.len();
    let cnt = sp.model.count();
    let mut out = vec![vec![0.0f32; n]; cnt];
    let get = |i: usize| {
        let c = rgb[i];
        [c[0], c[1], c[2], 0.0]
    };
    match sp.model {
        Model::Rgb | Model::YCbCr => {
            // The numbers in its own RGB profile first.
            let mut own: Option<Vec<[f32; 3]>> = None;
            if let Some(x) = sp.other_rgb().and_then(|p| xform(crate::icc::SRGB, p, 3, 3, sp.intent)) {
                let mut v = vec![[0.0f32; 3]; n];
                if run_x(&x, 3, 3, n, get, |i, o| v[i] = [o[0], o[1], o[2]]) {
                    own = Some(v);
                }
            }
            let src: &[[f32; 3]] = own.as_deref().unwrap_or(rgb);
            for (i, c) in src.iter().enumerate() {
                if sp.model == Model::Rgb {
                    out[0][i] = c[0];
                    out[1][i] = c[1];
                    out[2][i] = c[2];
                } else {
                    out[0][i] = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                    out[1][i] = (0.5 - 0.168_736 * c[0] - 0.331_264 * c[1] + 0.5 * c[2]).clamp(0.0, 1.0);
                    out[2][i] = (0.5 + 0.5 * c[0] - 0.418_688 * c[1] - 0.081_312 * c[2]).clamp(0.0, 1.0);
                }
            }
        }
        Model::Cmyk => {
            let ok = sp.profile.as_deref().and_then(|p| xform(crate::icc::SRGB, p, 3, 4, sp.intent)).is_some_and(|x| {
                run_x(&x, 3, 4, n, get, |i, o| {
                    for k in 0..4 {
                        out[k][i] = o[k];
                    }
                })
            });
            if !ok {
                for (i, c) in rgb.iter().enumerate() {
                    let v = Rgba { r: c[0], g: c[1], b: c[2], a: 1.0 }.to_cmyk();
                    for k in 0..4 {
                        out[k][i] = v[k].clamp(0.0, 1.0);
                    }
                }
            }
        }
        Model::Gray => {
            let ok = sp.profile.as_deref().and_then(|p| xform(crate::icc::SRGB, p, 3, 1, sp.intent)).is_some_and(|x| run_x(&x, 3, 1, n, get, |i, o| out[0][i] = o[0]));
            if !ok {
                for (i, c) in rgb.iter().enumerate() {
                    out[0][i] = crate::raster::luma(*c).clamp(0.0, 1.0);
                }
            }
        }
        Model::Lab => {
            for (i, c) in rgb.iter().enumerate() {
                let l = crate::colormgmt::rgb_to_lab(Rgba { r: c[0], g: c[1], b: c[2], a: 1.0 });
                out[0][i] = (l[0] / 100.0).clamp(0.0, 1.0);
                out[1][i] = ((l[1] + 128.0) / 255.0).clamp(0.0, 1.0);
                out[2][i] = ((l[2] + 128.0) / 255.0).clamp(0.0, 1.0);
            }
        }
        Model::Xyz => {
            for (i, c) in rgb.iter().enumerate() {
                let l = [lin(c[0]), lin(c[1]), lin(c[2])];
                for k in 0..3 {
                    out[k][i] = (TO_XYZ[k][0] * l[0] + TO_XYZ[k][1] * l[1] + TO_XYZ[k][2] * l[2]).clamp(0.0, 1.0);
                }
            }
        }
    }
    out
}

/// The colours (sRGB, 0..1) of channels `c` of model `sp` (`n` pixels).
fn from_model(c: &[Vec<f32>], sp: &Space, n: usize) -> Vec<[f32; 3]> {
    let at = |k: usize, i: usize| c.get(k).and_then(|v| v.get(i)).copied().unwrap_or(0.0);
    let mut out = vec![[0.0f32; 3]; n];
    // Back to the screen: relative colorimetric (absolute keeps the paper's tone).
    let back = if sp.intent == RenderIntent::AbsoluteColorimetric { RenderIntent::AbsoluteColorimetric } else { RenderIntent::RelativeColorimetric };
    match sp.model {
        Model::Rgb | Model::YCbCr => {
            for (i, o) in out.iter_mut().enumerate() {
                *o = if sp.model == Model::Rgb {
                    [at(0, i), at(1, i), at(2, i)]
                } else {
                    let (y, cb, cr) = (at(0, i), at(1, i) - 0.5, at(2, i) - 0.5);
                    [(y + 1.402 * cr).clamp(0.0, 1.0), (y - 0.344_136 * cb - 0.714_136 * cr).clamp(0.0, 1.0), (y + 1.772 * cb).clamp(0.0, 1.0)]
                };
            }
            if let Some(x) = sp.other_rgb().and_then(|p| xform(p, crate::icc::SRGB, 3, 3, back)) {
                let src = out.clone();
                run_x(&x, 3, 3, n, |i| [src[i][0], src[i][1], src[i][2], 0.0], |i, o| out[i] = [o[0], o[1], o[2]]);
            }
        }
        Model::Cmyk => {
            let ok = sp.profile.as_deref().and_then(|p| xform(p, crate::icc::SRGB, 4, 3, back)).is_some_and(|x| run_x(&x, 4, 3, n, |i| [at(0, i), at(1, i), at(2, i), at(3, i)], |i, o| out[i] = [o[0], o[1], o[2]]));
            if !ok {
                for (i, o) in out.iter_mut().enumerate() {
                    let c = Rgba::from_cmyk([at(0, i), at(1, i), at(2, i), at(3, i)]);
                    *o = [c.r, c.g, c.b];
                }
            }
        }
        Model::Gray => {
            let ok = sp.profile.as_deref().and_then(|p| xform(p, crate::icc::SRGB, 1, 3, back)).is_some_and(|x| run_x(&x, 1, 3, n, |i| [at(0, i), 0.0, 0.0, 0.0], |i, o| out[i] = [o[0], o[1], o[2]]));
            if !ok {
                for (i, o) in out.iter_mut().enumerate() {
                    let g = at(0, i);
                    *o = [g, g, g];
                }
            }
        }
        Model::Lab => {
            for (i, o) in out.iter_mut().enumerate() {
                let c = crate::colormgmt::lab_to_rgb([at(0, i) * 100.0, at(1, i) * 255.0 - 128.0, at(2, i) * 255.0 - 128.0]);
                *o = [c.r, c.g, c.b];
            }
        }
        Model::Xyz => {
            for (i, o) in out.iter_mut().enumerate() {
                let x = [at(0, i), at(1, i), at(2, i)];
                for k in 0..3 {
                    o[k] = gam((FROM_XYZ[k][0] * x[0] + FROM_XYZ[k][1] * x[1] + FROM_XYZ[k][2] * x[2]).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                }
            }
        }
    }
    out
}

/// A pixel premultiplied from straight values (0..1).
fn pm8(c: [f32; 4]) -> PremultipliedColorU8 {
    let a = c[3].clamp(0.0, 1.0);
    let q = |x: f32| (x.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    PremultipliedColorU8::from_rgba(q(c[0]), q(c[1]), q(c[2]), (a * 255.0 + 0.5) as u8).unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

/// A picture's channels in its colour model.
pub fn split(pm: &Pixmap, sp: &Space) -> Chans {
    let (w, h) = (pm.width(), pm.height());
    let mut rgb: Vec<[f32; 3]> = Vec::with_capacity(pm.pixels().len());
    let mut a: Vec<f32> = Vec::with_capacity(pm.pixels().len());
    for p in pm.pixels() {
        let u = crate::raster::unpremul(*p);
        rgb.push([u[0], u[1], u[2]]);
        a.push(u[3]);
    }
    Chans { w, h, c: to_model(&rgb, sp), a }
}

/// The picture channels `ch` of model `sp` make.
pub fn join(ch: &Chans, sp: &Space) -> Pixmap {
    let n = ch.a.len();
    let rgb = from_model(&ch.c, sp, n);
    let mut pm = Pixmap::new(ch.w.max(1), ch.h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
    for (i, px) in pm.pixels_mut().iter_mut().enumerate().take(n) {
        let c = rgb[i];
        *px = pm8([c[0], c[1], c[2], ch.a[i]]);
    }
    pm
}

/// Whether a picture of space `sp` shows only the colours its model can hold (CMYK through its
/// profile, greys).
fn projects(sp: &Space) -> bool {
    (sp.model == Model::Cmyk && sp.profile.is_some()) || sp.model == Model::Gray
}

/// Every pixel of `pm` taken to the colours space `sp` can hold, as they show on the screen
/// (CMYK through its profile and back: a soft proof; greys).
pub fn project(pm: &mut Pixmap, sp: &Space) {
    match sp.model {
        Model::Cmyk => {
            if let Some(l) = sp.profile.as_deref().and_then(|p| crate::colormgmt::lut_with(ColorMode::Cmyk, p, sp.intent, sp.bpc)) {
                l.map_pixmap(pm);
            }
        }
        Model::Gray => match sp.profile.as_deref().and_then(|p| crate::colormgmt::lut_with(ColorMode::Gray, p, sp.intent, sp.bpc)) {
            Some(l) => l.map_pixmap(pm),
            None => {
                for px in pm.pixels_mut() {
                    let u = crate::raster::unpremul(*px);
                    let g = crate::raster::luma([u[0], u[1], u[2]]);
                    *px = pm8([g, g, g, u[3]]);
                }
            }
        },
        _ => {}
    }
}

/// Picture `pm` converted to space `to`: what it shows, as `to` can hold it (with 8 bits, its
/// channels rounded to 8 bits).
pub fn convert_pixels(pm: &mut Pixmap, to: &Space) {
    if projects(to) {
        project(pm, to);
        return;
    }
    if to.depth == Depth::U8 && to.model != Model::Rgb {
        let mut ch = split(pm, to);
        for v in ch.c.iter_mut() {
            for x in v.iter_mut() {
                *x = (*x * 255.0).round() / 255.0;
            }
        }
        *pm = join(&ch, to);
    }
}

// ---------------------------------------------------------------------------------------------
// Live effects, worked out

/// The grey a premultiplied pixel shows over black (0..1).
fn grey_of(p: PremultipliedColorU8) -> f32 {
    (0.2126 * p.red() as f32 + 0.7152 * p.green() as f32 + 0.0722 * p.blue() as f32) / 255.0
}

/// An opaque grey picture of values `v` (0..1).
fn grey_pixmap_f(v: &[f32], w: u32, h: u32) -> Pixmap {
    let mut g = Pixmap::new(w.max(1), h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
    for (px, x) in g.pixels_mut().iter_mut().zip(v.iter()) {
        let q = (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        *px = PremultipliedColorU8::from_rgba(q, q, q, 255).unwrap_or(PremultipliedColorU8::TRANSPARENT);
    }
    g
}

/// An opaque grey picture of values `v` (0..255).
pub fn grey_pixmap(v: &[u8], w: u32, h: u32) -> Pixmap {
    let mut g = Pixmap::new(w.max(1), h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
    for (px, q) in g.pixels_mut().iter_mut().zip(v.iter()) {
        *px = PremultipliedColorU8::from_rgba(*q, *q, *q, 255).unwrap_or(PremultipliedColorU8::TRANSPARENT);
    }
    g
}

/// `f` on one channel's values (0..1), as a grey picture.
fn grey_apply(v: &mut [f32], w: u32, h: u32, f: &dyn Fn(&mut Pixmap)) {
    let mut g = grey_pixmap_f(v, w, h);
    f(&mut g);
    for (x, px) in v.iter_mut().zip(g.pixels()) {
        *x = grey_of(*px);
    }
}

/// `f` on one channel's values (0..255), as a grey picture.
fn grey_apply_u8(v: &mut [u8], w: u32, h: u32, f: &dyn Fn(&mut Pixmap)) {
    let mut g = grey_pixmap(v, w, h);
    f(&mut g);
    for (x, px) in v.iter_mut().zip(g.pixels()) {
        *x = (grey_of(*px) * 255.0 + 0.5) as u8;
    }
}

/// `pm`'s colours with `orig`'s alpha.
fn keep_alpha(pm: &mut Pixmap, orig: &Pixmap) {
    for (px, o) in pm.pixels_mut().iter_mut().zip(orig.pixels()) {
        // Where it went see-through its colour is the one it had.
        let c = if px.alpha() == 0 { crate::raster::unpremul(*o) } else { crate::raster::unpremul(*px) };
        *px = pm8([c[0], c[1], c[2], o.alpha() as f32 / 255.0]);
    }
}

/// `f` kept to channels `mask` of a picture of space `sp`: with all its colour channels, on the
/// whole picture (its alpha kept unless `mask` has it); else on each channel alone, as a grey
/// picture (its own channels are done apart).
pub fn limited(pm: &mut Pixmap, f: &dyn Fn(&mut Pixmap), mask: u32, sp: &Space) {
    let n = sp.model.count();
    let all = (1u32 << n) - 1;
    let colours = mask & all;
    let alpha = mask & ALPHA != 0;
    if colours == all {
        let orig = (!alpha).then(|| pm.clone());
        f(pm);
        if let Some(o) = orig {
            keep_alpha(pm, &o);
        }
    } else if colours != 0 || alpha {
        let (w, h) = (pm.width(), pm.height());
        let mut ch = split(pm, sp);
        // Each channel as Canales shows it (an ink, dark where it inks).
        let ink = sp.model == Model::Cmyk;
        let flip = |v: &mut Vec<f32>| v.iter_mut().for_each(|x| *x = 1.0 - *x);
        for k in 0..n {
            if colours & (1 << k) != 0 {
                if ink {
                    flip(&mut ch.c[k]);
                }
                grey_apply(&mut ch.c[k], w, h, f);
                if ink {
                    flip(&mut ch.c[k]);
                }
            }
        }
        if alpha {
            grey_apply(&mut ch.a, w, h, f);
        }
        *pm = join(&ch, sp);
    }
}

/// What live effect `e` does to a picture's pixels.
fn effect(pm: &mut Pixmap, e: &Live) {
    match &e.kind {
        FxKind::Adj(a) => crate::filters::apply_adj(pm, a, 1.0, None),
        FxKind::Filter(f) => crate::filters::apply_filter(pm, *f, e.fg, e.bg, None),
    }
}

/// Mixes `v` back towards `before` where `mask` is low (0 keeps `before`, 255 `v`).
fn mix_u8(v: &mut [u8], before: &[u8], mask: &[u8]) {
    for ((x, o), k) in v.iter_mut().zip(before).zip(mask) {
        *x = ((*x as u32 * *k as u32 + *o as u32 * (255 - *k as u32)) / 255) as u8;
    }
}

/// Live effect `e` on a picture (`pm`, its own channels `extras`) of space `sp`.
fn apply_live(pm: &mut Pixmap, extras: &mut [Vec<u8>], e: &Live, sp: &Space) {
    let (w, h) = (pm.width(), pm.height());
    let mask = e.mask.as_ref().map(|m| m.fit(w, h));
    let chans = if e.chans == 0 { full_mask(sp) } else { e.chans };
    let f = |p: &mut Pixmap| effect(p, e);
    if chans & full_mask(sp) != 0 {
        let orig = mask.is_some().then(|| pm.clone());
        limited(pm, &f, chans, sp);
        if let (Some(o), Some(m)) = (&orig, &mask) {
            crate::filters::mix_by_mask(pm, o, m);
        }
        if projects(sp) {
            project(pm, sp);
        }
    }
    for (i, v) in extras.iter_mut().enumerate() {
        if chans & extra_bit(i) != 0 {
            let before = mask.is_some().then(|| v.clone());
            grey_apply_u8(v, w, h, &f);
            if let (Some(b), Some(m)) = (before, &mask) {
                mix_u8(v, &b, m);
            }
        }
    }
}

/// A picture's pixels `src` with its live effects (and its own channels after them, when
/// `want_extras`).
pub fn run(src: &Pixmap, ex: &PixExtra, want_extras: bool) -> (Pixmap, Vec<Vec<u8>>) {
    let sp = ex.space.clone().unwrap_or_default();
    let (w, h) = (src.width(), src.height());
    let mut pm = src.clone();
    if projects(&sp) {
        project(&mut pm, &sp);
    }
    let on: Vec<&Live> = ex.fx.iter().filter(|e| e.on).collect();
    let need_extras = want_extras || on.iter().any(|e| e.chans & EXTRA_BITS != 0);
    let mut extras: Vec<Vec<u8>> = if need_extras { ex.extra.iter().map(|c| c.plane.fit(w, h).to_vec()).collect() } else { vec![] };
    for e in on {
        apply_live(&mut pm, &mut extras, e, &sp);
    }
    (pm, extras)
}

/// What the pictures' effects made, kept until the picture or its effects change: the picture's
/// pixels and the masks it was made from are held here, so they can't change in place (a change
/// makes them anew, and so another key).
struct Made {
    src: Arc<Pixmap>,
    _held: Vec<Arc<Vec<u8>>>,
    key: u64,
    out: Arc<Pixmap>,
    used: u64,
}

static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
static TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Those let go of, as weak references: their place in memory stays taken (their pixels are
/// freed), so no other picture made later has the same address (PDF export knows pictures by it).
static GONE: Mutex<std::collections::VecDeque<std::sync::Weak<Pixmap>>> = Mutex::new(std::collections::VecDeque::new());

/// What a picture's effects and colour space make, as a key.
fn key_of(ex: &PixExtra) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in ex.fx.iter().filter(|e| e.on) {
        format!("{:?}|{:?}|{:?}|{}", e.kind, e.fg, e.bg, e.chans).hash(&mut h);
        e.mask.as_ref().map(|m| Arc::as_ptr(&m.data) as usize).hash(&mut h);
    }
    format!("{:?}", ex.space).hash(&mut h);
    h.finish()
}

/// Picture `n`'s pixels as they show: its own, developed in the Cuarto oscuro (src/darkroom.rs),
/// with its live effects (in its colour space).
pub fn shown(n: &Node, p: &PixelData) -> Arc<Pixmap> {
    let Some(ex) = n.pixfx.as_deref() else { return p.raster.0.clone() };
    let base = crate::darkroom::developed(n, p);
    let sp = ex.space.clone().unwrap_or_default();
    if !ex.fx.iter().any(|e| e.on) && !projects(&sp) {
        return base;
    }
    let key = key_of(ex);
    let tick = TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut m) = MADE.lock() {
        if let Some(e) = m.iter_mut().find(|e| e.key == key && Arc::ptr_eq(&e.src, &base)) {
            e.used = tick;
            return e.out.clone();
        }
    }
    let (out, _) = run(&base, ex, false);
    let out = Arc::new(out);
    if let Ok(mut m) = MADE.lock() {
        let held = ex.fx.iter().filter_map(|e| e.mask.as_ref().map(|k| k.data.clone())).collect();
        m.push(Made { src: base.clone(), _held: held, key, out: out.clone(), used: tick });
        // The most recently used ones stay (about 600 MB at most; less on a modest computer).
        let size = |e: &Made| e.out.data().len() * 2;
        let room = crate::memoria::share(24, 64 << 20, 600 << 20);
        while m.len() > 24 || (m.len() > 2 && m.iter().map(size).sum::<usize>() > room) {
            let Some(old) = m.iter().enumerate().min_by_key(|(_, e)| e.used).map(|(i, _)| i) else { break };
            let gone = m.remove(old);
            if let Ok(mut g) = GONE.lock() {
                g.push_back(Arc::downgrade(&gone.out));
                if g.len() > 4096 {
                    g.pop_front();
                }
            }
        }
    }
    out
}

/// Lets go of every picture the effects made (they are made again when they are asked for).
pub fn forget_made() {
    let Ok(mut m) = MADE.lock() else { return };
    if let Ok(mut g) = GONE.lock() {
        for e in m.drain(..) {
            g.push_back(Arc::downgrade(&e.out));
        }
        while g.len() > 4096 {
            g.pop_front();
        }
    } else {
        m.clear();
    }
}

/// `shown` as a picture's pixels (exports).
pub fn shown_raster(n: &Node, p: &PixelData) -> Raster {
    Raster(shown(n, p))
}

/// Picture `n`'s own channels as they show (the live effects on them applied), 0..255 on its
/// pixel grid.
pub fn shown_extras(n: &Node, p: &PixelData) -> Vec<Vec<u8>> {
    let (w, h) = (p.raster.w(), p.raster.h());
    match n.pixfx.as_deref() {
        Some(ex) if ex.fx.iter().any(|e| e.on && e.chans & EXTRA_BITS != 0) => run(&p.raster.0, ex, true).1,
        Some(ex) => ex.extra.iter().map(|c| c.plane.fit(w, h).to_vec()).collect(),
        None => vec![],
    }
}

// ---------------------------------------------------------------------------------------------
// The windows: a live effect's settings, mixing channels, converting the colour space

/// A live effect's window, open on picture `pic`'s effect `at` (shown as it is set).
pub struct LiveDlg {
    pub pic: u64,
    pub at: usize,
    /// The one being edited as it was (None: a new one, taken away again on Cancelar).
    pub before: Option<Live>,
    pub live: Live,
    pub preview: bool,
}

/// «Mezclar canales»: picture `pic`'s channels, each by its weight, into one.
pub struct MixDlg {
    pub pic: u64,
    /// Where the mix goes: colour channel k, the alpha (the colour channels' count), its own
    /// channel i (that plus 1 + i), or a new channel (usize::MAX).
    pub dest: usize,
    /// Each source's weight (%): its colour channels, its alpha, its own channels.
    pub w: Vec<f32>,
    pub offset: f32,
    /// The new channel's name.
    pub name: String,
    /// What it makes, small, and a small copy of the picture to make it from.
    preview: Option<egui::TextureHandle>,
    small: Option<(Pixmap, Vec<Arc<Vec<u8>>>)>,
}

/// «Convertir espacio de color» of picture `pic`.
pub struct ConvDlg {
    pub pic: u64,
    pub space: Space,
}

pub enum PixDialog {
    Live(LiveDlg),
    Mix(MixDlg),
    Convert(ConvDlg),
}

impl PixDialog {
    pub fn title(&self) -> String {
        match self {
            PixDialog::Live(l) => l.live.name().to_string(),
            PixDialog::Mix(_) => "Mezclar canales".into(),
            PixDialog::Convert(_) => "Convertir espacio de color".into(),
        }
    }
}

/// What a click on a live effect's row asks for.
#[derive(Clone, Copy, PartialEq)]
pub enum RowCmd {
    Select,
    Edit,
    Toggle,
    Remove,
    Up,
    Down,
}

impl App {
    /// The picture Imagen › Ajustes and the Filtro menu work on: the pixel layer or picture chosen
    /// (the one opened, or one inside it).
    pub(crate) fn live_target(&self) -> Option<u64> {
        let tab = self.tab()?;
        let id = tab.active_pixel()?;
        matches!(tab.doc.get(id)?.kind, Kind::Pixel(_)).then_some(id)
    }

    /// The channels checked in Canales for picture `id`, while they aren't all of its colour
    /// channels and its alpha (and Canales shows, in Pixel).
    pub(crate) fn channel_limit(&self, id: u64) -> Option<u32> {
        if !self.channels.open || self.persona != Persona::Pixel {
            return None;
        }
        let (pic, m) = self.channels.checked?;
        if pic != id {
            return None;
        }
        let n = self.tab()?.doc.get(id)?;
        (m != full_mask(&space_of(n))).then_some(m)
    }

    /// The pixel selection over picture `id`, on its pixel grid (None: none, or all of it).
    fn sel_plane(&self, id: u64) -> Option<Plane> {
        let tab = self.tab()?;
        let s = tab.psel.as_ref()?;
        if tab.page_of(id) != Some(s.page) {
            return None;
        }
        let Kind::Pixel(p) = &tab.doc.get(id)?.kind else { return None };
        let xf = p.xf.a();
        let (w, h) = (p.raster.w(), p.raster.h());
        let mut data = vec![0u8; w as usize * h as usize];
        let mut all = true;
        for y in 0..h {
            for x in 0..w {
                let q = xf * kurbo::Point::new(x as f64 + 0.5, y as f64 + 0.5);
                let v = (s.at_pt(q.x, q.y) * 255.0).round().clamp(0.0, 255.0) as u8;
                all &= v == 255;
                data[y as usize * w as usize + x as usize] = v;
            }
        }
        (!all).then(|| Plane::from_vec(w, h, data))
    }

    /// A new live effect for picture `id`: the channels checked in Canales and the pixel
    /// selection.
    pub(crate) fn new_live(&self, id: u64, kind: FxKind) -> Live {
        Live { kind, on: true, chans: self.channel_limit(id).unwrap_or(0), mask: self.sel_plane(id), fg: self.fg, bg: self.bg }
    }

    /// Imagen › Ajustes with a picture chosen: its window, the adjustment added live (false with
    /// no picture to add it to).
    pub(crate) fn live_adjust_dialog(&mut self, i: usize) -> bool {
        let Some(id) = self.live_target() else { return false };
        let Some(adj) = Adj::all().get(i).cloned() else { return false };
        let live = self.new_live(id, FxKind::Adj(adj));
        self.open_live(id, live);
        true
    }

    /// The Filtro menu with a picture chosen: its window, the filter added live.
    pub(crate) fn live_filter_dialog(&mut self, f: Filter) -> bool {
        let Some(id) = self.live_target() else { return false };
        let live = self.new_live(id, FxKind::Filter(f));
        self.open_live(id, live);
        true
    }

    /// «Último filtro» with a picture chosen: added at once, live.
    pub(crate) fn live_last_filter(&mut self, f: Filter) -> bool {
        let Some(id) = self.live_target() else { return false };
        let live = self.new_live(id, FxKind::Filter(f));
        self.edit(f.name(), |t| {
            if let Some(n) = t.doc.get_mut(id) {
                extra_mut(n).fx.push(live);
            }
        });
        true
    }

    /// A new live effect shown on picture `id` while its window is open.
    fn open_live(&mut self, id: u64, live: Live) {
        let Some(t) = self.tab_mut() else { return };
        let Some(n) = t.doc.get_mut(id) else { return };
        let ex = extra_mut(n);
        ex.fx.push(live.clone());
        let at = ex.fx.len() - 1;
        t.touch();
        self.dialog = Some(Dialog::PixFx(Box::new(PixDialog::Live(LiveDlg { pic: id, at, before: None, live, preview: true }))));
    }

    /// Picture `id`'s live effect `k`, in its window again (shown while it's edited, and kept on
    /// with Aceptar when it was off).
    pub(crate) fn edit_live(&mut self, id: u64, k: usize) {
        let Some(e) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.pixfx.as_deref()).and_then(|x| x.fx.get(k)).cloned() else { return };
        let mut live = e.clone();
        live.on = true;
        let d = LiveDlg { pic: id, at: k, before: Some(e), live, preview: true };
        self.live_preview(&d);
        self.dialog = Some(Dialog::PixFx(Box::new(PixDialog::Live(d))));
    }

    /// The effect as its window has it, on the picture (no step to undo).
    fn live_preview(&mut self, d: &LiveDlg) {
        let Some(t) = self.tab_mut() else { return };
        if let Some(e) = t.doc.get_mut(d.pic).and_then(|n| n.pixfx.as_deref_mut()).and_then(|x| x.fx.get_mut(d.at)) {
            *e = d.live.clone();
            e.on = d.live.on && d.preview;
        }
        t.touch();
    }

    /// The picture as it was before the window opened.
    fn live_restore(&mut self, d: &LiveDlg) {
        let Some(t) = self.tab_mut() else { return };
        if let Some(n) = t.doc.get_mut(d.pic) {
            if let Some(x) = n.pixfx.as_deref_mut() {
                match &d.before {
                    Some(b) => {
                        if let Some(e) = x.fx.get_mut(d.at) {
                            *e = b.clone();
                        }
                    }
                    None => {
                        if d.at < x.fx.len() {
                            x.fx.remove(d.at);
                        }
                    }
                }
            }
            tidy(n);
        }
        t.touch();
    }

    /// The window's effect kept (one step to undo).
    fn live_apply(&mut self, d: &LiveDlg) {
        self.live_restore(d);
        let (pic, at, live, new) = (d.pic, d.at, d.live.clone(), d.before.is_none());
        let label = if new { live.name().to_string() } else { format!("Editar {}", live.name().to_lowercase()) };
        self.edit(&label, |t| {
            if let Some(n) = t.doc.get_mut(pic) {
                let ex = extra_mut(n);
                if new {
                    let at = at.min(ex.fx.len());
                    ex.fx.insert(at, live);
                } else if let Some(e) = ex.fx.get_mut(at) {
                    *e = live;
                }
            }
        });
    }

    /// What a live effect's row asked for, on picture `id`'s effect `k`.
    pub(crate) fn live_cmd(&mut self, id: u64, k: usize, cmd: RowCmd) {
        let Some(e) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.pixfx.as_deref()).and_then(|x| x.fx.get(k)).cloned() else { return };
        let what = if e.is_filter() { "filtro" } else { "ajuste" };
        match cmd {
            RowCmd::Select => {
                if let Some(t) = self.tab_mut() {
                    t.text = None;
                    t.sel = vec![id];
                }
            }
            RowCmd::Edit => self.edit_live(id, k),
            RowCmd::Toggle => self.edit(&format!("{} {what}", if e.on { "Desactivar" } else { "Activar" }), |t| {
                if let Some(x) = t.doc.get_mut(id).and_then(|n| n.pixfx.as_deref_mut()).and_then(|x| x.fx.get_mut(k)) {
                    x.on = !x.on;
                }
            }),
            RowCmd::Remove => self.edit(&format!("Eliminar {what}"), |t| {
                if let Some(n) = t.doc.get_mut(id) {
                    if let Some(x) = n.pixfx.as_deref_mut() {
                        if k < x.fx.len() {
                            x.fx.remove(k);
                        }
                    }
                    tidy(n);
                }
            }),
            RowCmd::Up | RowCmd::Down => {
                let len = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.pixfx.as_deref()).map(|x| x.fx.len()).unwrap_or(0);
                // Up the list is later in the stack (the list shows the last one first).
                let to = if cmd == RowCmd::Up { k + 1 } else { k.wrapping_sub(1) };
                if to < len {
                    self.edit(&format!("Mover {what}"), |t| {
                        if let Some(x) = t.doc.get_mut(id).and_then(|n| n.pixfx.as_deref_mut()) {
                            x.fx.swap(k, to);
                        }
                    });
                }
            }
        }
    }

    /// One live effect's row (Capas, Canales), `depth` steps in: its icon, its name (and `tag`,
    /// the channels it changes), its pencil, eye and trash; a double click opens its window too,
    /// the right button its menu (`top`, `bottom`: it can't go up, down). What was asked for.
    pub(crate) fn live_row(&mut self, ui: &mut egui::Ui, e: &Live, depth: usize, tag: &str, top: bool, bottom: bool) -> Option<RowCmd> {
        let pal = self.pal;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover);
        }
        let x0 = r.left() + 4.0 + depth as f32 * 14.0;
        let ink = if e.on { pal.ink } else { pal.faint };
        crate::icons::paint(ui, e.icon(), Rect::from_center_size(egui::pos2(x0 + 24.0, r.center().y), Vec2::splat(13.0)), ink);
        let name_x = x0 + 38.0;
        let right = r.right() - if e.mask.is_some() { 86.0 } else { 66.0 };
        let font = egui::FontId::proportional(12.0);
        let text = if tag.is_empty() { e.name().to_string() } else { format!("{} · {tag}", e.name()) };
        let shown = fit_text(ui, &text, &font, (right - name_x).max(12.0));
        ui.painter().text(egui::pos2(name_x, r.center().y), egui::Align2::LEFT_CENTER, shown, font, ink);
        if e.mask.is_some() {
            crate::icons::paint(ui, "square-dashed", Rect::from_center_size(egui::pos2(r.right() - 76.0, r.center().y), Vec2::splat(12.0)), pal.muted);
        }
        // Its three buttons: edit, turn on or off, take away.
        let pr = Rect::from_center_size(egui::pos2(r.right() - 54.0, r.center().y), Vec2::splat(13.0));
        let er = Rect::from_center_size(egui::pos2(r.right() - 34.0, r.center().y), Vec2::splat(14.0));
        let tr = Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), Vec2::splat(13.0));
        let pen = ui.interact(pr.expand(3.0), resp.id.with("edit"), Sense::click());
        let eye = ui.interact(er.expand(3.0), resp.id.with("eye"), Sense::click());
        let trash = ui.interact(tr.expand(3.0), resp.id.with("trash"), Sense::click());
        crate::icons::paint(ui, "pencil", pr, if pen.hovered() { pal.ink } else { pal.muted });
        crate::icons::paint(ui, if e.on { "eye" } else { "eye-off" }, er, if eye.hovered() { pal.ink } else { pal.muted });
        crate::icons::paint(ui, "trash-2", tr, if trash.hovered() { pal.ink } else { pal.faint });
        let mut cmd = None;
        if pen.tip("Editar").clicked() {
            cmd = Some(RowCmd::Edit);
        } else if eye.tip(if e.on { "Desactivar" } else { "Activar" }).clicked() {
            cmd = Some(RowCmd::Toggle);
        } else if trash.tip("Eliminar").clicked() {
            cmd = Some(RowCmd::Remove);
        } else if resp.double_clicked() {
            cmd = Some(RowCmd::Edit);
        } else if resp.clicked() {
            cmd = Some(RowCmd::Select);
        }
        let tip = if e.mask.is_some() { "Doble clic para editarlo. Solo cambia la zona que estaba seleccionada." } else { "Doble clic para editarlo" };
        let resp = resp.tip(tip);
        resp.context_menu(|ui| {
            if ui.button("Editar…").clicked() {
                cmd = Some(RowCmd::Edit);
                ui.close();
            }
            if ui.button(if e.on { "Desactivar" } else { "Activar" }).clicked() {
                cmd = Some(RowCmd::Toggle);
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(!top, egui::Button::new("Subir")).clicked() {
                cmd = Some(RowCmd::Up);
                ui.close();
            }
            if ui.add_enabled(!bottom, egui::Button::new("Bajar")).clicked() {
                cmd = Some(RowCmd::Down);
                ui.close();
            }
            ui.separator();
            if ui.button("Eliminar").clicked() {
                cmd = Some(RowCmd::Remove);
                ui.close();
            }
        });
        cmd
    }

    /// Capas: picture `id`'s live effects, under its row (`depth` its row's), the last one first.
    pub(crate) fn live_rows(&mut self, ui: &mut egui::Ui, id: u64, depth: usize) {
        let Some((list, sp, extras)) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| {
            let ex = n.pixfx.as_deref()?;
            Some((ex.fx.clone(), space_of(n), ex.extra.iter().map(|c| c.name.clone()).collect::<Vec<_>>()))
        }) else {
            return;
        };
        let mut cmd = None;
        let last = list.len().saturating_sub(1);
        for (k, e) in list.iter().enumerate().rev() {
            let tag = chans_label(e.chans, &sp, &extras);
            if let Some(c) = self.live_row(ui, e, depth + 1, &tag, k == last, k == 0) {
                cmd = Some((k, c));
            }
        }
        if let Some((k, c)) = cmd {
            self.live_cmd(id, k, c);
        }
    }

    /// The Información palette's line about the picture chosen: its size and colour space.
    pub(crate) fn picture_info(&self) -> Option<String> {
        let tab = self.tab()?;
        let id = tab.active_pixel().or_else(|| tab.chosen_picture())?;
        let n = tab.doc.get(id)?;
        let Kind::Pixel(p) = &n.kind else { return None };
        Some(format!("«{}» · {} × {} px · {}", n.name, p.raster.w(), p.raster.h(), space_of(n).label()))
    }

    /// The windows of this module; true when the window should close.
    pub(crate) fn pixfx_dialog(&mut self, ui: &mut egui::Ui, d: &mut PixDialog, escape: bool) -> bool {
        match d {
            PixDialog::Live(l) => self.live_dialog(ui, l, escape),
            PixDialog::Mix(m) => self.mix_dialog(ui, m, escape),
            PixDialog::Convert(c) => self.convert_dialog(ui, c, escape),
        }
    }

    /// The checkboxes of picture `pic`'s channels a live effect changes (`chans`, 0: all).
    fn chans_picker(&mut self, ui: &mut egui::Ui, pic: u64, chans: &mut u32) -> bool {
        let pal = self.pal;
        let Some((sp, extras)) = self.tab().and_then(|t| t.doc.get(pic)).map(|n| (space_of(n), n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.name.clone()).collect::<Vec<_>>()).unwrap_or_default())) else { return false };
        let full = full_mask(&sp);
        let mut m = if *chans == 0 { full } else { *chans };
        let before = m;
        let mut items: Vec<(u32, String)> = sp.model.channels().iter().enumerate().map(|(k, n)| (1u32 << k, n.to_string())).collect();
        items.push((ALPHA, "Alfa".into()));
        items.extend(extras.iter().enumerate().take(MAX_EXTRA).map(|(i, n)| (extra_bit(i), n.clone())));
        ui.label(RichText::new("Canales").size(11.0).color(pal.muted)).tip("Los canales que cambia");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (bit, name) in items {
                let mut on = m & bit != 0;
                if crate::theme::checkbox(ui, &mut on, name).changed() {
                    m = if on { m | bit } else { m & !bit };
                }
            }
        });
        if m == 0 {
            m = before;
        }
        let new = if m == full { 0 } else { m };
        let changed = new != *chans;
        *chans = new;
        changed
    }

    fn live_dialog(&mut self, ui: &mut egui::Ui, d: &mut LiveDlg, escape: bool) -> bool {
        let pal = self.pal;
        ui.set_width(340.0);
        let name = self.tab().and_then(|t| t.doc.get(d.pic)).map(|n| n.name.clone()).unwrap_or_default();
        ui.label(RichText::new(format!("«{name}»")).size(12.0).color(pal.muted)).tip("La imagen a la que se aplica sin cambiar sus píxeles: se edita, desactiva o elimina desde Capas");
        ui.add_space(6.0);
        let mut changed = match &mut d.live.kind {
            FxKind::Adj(a) => crate::dialogs::adj_editor(ui, a),
            FxKind::Filter(f) => crate::dialogs::filter_editor(ui, f),
        };
        ui.add_space(6.0);
        changed |= self.chans_picker(ui, d.pic, &mut d.live.chans);
        ui.add_space(4.0);
        changed |= crate::theme::checkbox(ui, &mut d.preview, "Previsualizar").changed();
        if changed {
            self.live_preview(d);
        }
        ui.add_space(12.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if crate::dialogs_ui::secondary(ui, "Cancelar") || escape {
                self.live_restore(d);
                close = true;
            }
            if crate::dialogs_ui::primary(ui, &pal, if d.before.is_some() { "Aceptar" } else { "Aplicar" }) {
                if let FxKind::Filter(f) = &d.live.kind {
                    self.last_filter = Some(*f);
                }
                self.live_apply(d);
                close = true;
            }
        });
        close
    }
}

// ---------------------------------------------------------------------------------------------
// Mixing channels, converting the colour space

/// A small copy of picture `n` (at most 200 px across) and of its own channels, for previews.
fn small_copy(n: &Node) -> Option<(Pixmap, Vec<Arc<Vec<u8>>>)> {
    let Kind::Pixel(p) = &n.kind else { return None };
    let s = (200.0 / p.raster.w().max(p.raster.h()) as f32).min(1.0);
    let (tw, th) = (((p.raster.w() as f32 * s).round() as u32).max(1), ((p.raster.h() as f32 * s).round() as u32).max(1));
    let pm = crate::raster::resample(&p.raster.0, tw, th);
    let planes = n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.plane.fit(tw, th)).collect()).unwrap_or_default();
    Some((pm, planes))
}

/// The values channels `ch` (and own channels `ex`) make mixed by weights `w` (%) and `offset`
/// (%): its colour channels, its alpha, its own channels, in that order; each one as Canales
/// shows it (`ink`: CMYK's, dark where they ink).
fn mix_values(ch: &Chans, ex: &[Arc<Vec<u8>>], w: &[f32], offset: f32, ink: bool) -> Vec<f32> {
    let n = ch.c.len();
    let wt = |k: usize| w.get(k).copied().unwrap_or(0.0) / 100.0;
    (0..ch.a.len())
        .map(|i| {
            let mut v = offset / 100.0;
            for (k, c) in ch.c.iter().enumerate() {
                v += wt(k) * if ink { 1.0 - c[i] } else { c[i] };
            }
            v += wt(n) * ch.a[i];
            for (e, p) in ex.iter().enumerate() {
                v += wt(n + 1 + e) * p.get(i).copied().unwrap_or(0) as f32 / 255.0;
            }
            v.clamp(0.0, 1.0)
        })
        .collect()
}

/// Picture `n`'s channels mixed into `dest` (a colour channel, its alpha, its own channel, or a
/// new one named `name`: see `MixDlg`).
pub fn mix_into(n: &mut Node, dest: usize, w: &[f32], offset: f32, name: &str) {
    let sp = space_of(n);
    let cnt = sp.model.count();
    let Kind::Pixel(p) = &n.kind else { return };
    let (pw, ph) = (p.raster.w(), p.raster.h());
    let mut ch = split(&p.raster.0, &sp);
    let ex: Vec<Arc<Vec<u8>>> = n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.plane.fit(pw, ph)).collect()).unwrap_or_default();
    let ink = sp.model == Model::Cmyk;
    let v = mix_values(&ch, &ex, w, offset, ink);
    if dest <= cnt {
        if dest < cnt {
            ch.c[dest] = if ink { v.iter().map(|x| 1.0 - x).collect() } else { v };
        } else {
            ch.a = v;
        }
        let pm = join(&ch, &sp);
        if let Kind::Pixel(p) = &mut n.kind {
            p.raster = Raster(Arc::new(pm));
        }
        return;
    }
    let bytes: Vec<u8> = v.iter().map(|x| (x * 255.0 + 0.5) as u8).collect();
    let x = extra_mut(n);
    if dest == usize::MAX {
        if x.extra.len() < MAX_EXTRA {
            x.extra.push(ExtraChan { name: name.to_string(), plane: Plane::from_vec(pw, ph, bytes), color: red() });
        }
    } else if let Some(c) = x.extra.get_mut(dest - cnt - 1) {
        c.plane = Plane::from_vec(pw, ph, bytes);
    }
}

/// Before picture `n` changes colour model: its live effects kept to some of its colour channels
/// (of space `old`) can't follow, so what they make goes into its pixels (and own channels), with
/// the effects before them; those turned off there and kept to some colour channels go away.
fn bake_limited(n: &mut Node, old: &Space) {
    let colours = full_mask(old) & !ALPHA;
    let some = |e: &Live| e.chans != 0 && e.chans & colours != 0 && e.chans & colours != colours;
    let Some(x) = n.pixfx.as_deref() else { return };
    let Some(last) = x.fx.iter().rposition(|e| e.on && some(e)) else { return };
    let Kind::Pixel(p) = &n.kind else { return };
    let head = PixExtra { fx: x.fx[..=last].iter().filter(|e| e.on).cloned().collect(), extra: x.extra.clone(), space: x.space.clone(), darkroom: None };
    let (pm, planes) = run(&p.raster.0, &head, true);
    let (w, h) = (pm.width(), pm.height());
    if let Kind::Pixel(p) = &mut n.kind {
        p.raster = Raster(Arc::new(pm));
    }
    if let Some(x) = n.pixfx.as_deref_mut() {
        for (c, v) in x.extra.iter_mut().zip(planes) {
            c.plane = Plane::from_vec(w, h, v);
        }
        let mut k = 0;
        x.fx.retain(|e| {
            k += 1;
            k - 1 > last || (!e.on && !some(e))
        });
    }
}

/// Picture `n` (and what it keeps) converted to colour space `sp`.
pub fn convert_node(n: &mut Node, sp: &Space) {
    let old = space_of(n);
    if old.model != sp.model {
        bake_limited(n, &old);
    }
    if let Kind::Pixel(p) = &mut n.kind {
        let mut pm = (*p.raster.0).clone();
        convert_pixels(&mut pm, sp);
        p.raster = Raster(Arc::new(pm));
    }
    let x = extra_mut(n);
    x.space = (!sp.is_plain()).then(|| sp.clone());
    // Effects kept to colour channels the new model hasn't keep to those it has.
    let all = full_mask(sp) | EXTRA_BITS;
    for e in x.fx.iter_mut() {
        if e.chans != 0 {
            e.chans &= all;
            if e.chans == 0 || e.chans == full_mask(sp) {
                e.chans = 0;
            }
        }
    }
    tidy(n);
}

/// Picture `n`'s canvas made `to` pixels from `from`, what it had moved by `by` (Tamaño del
/// lienzo): its own channels and its effects' zones go with its pixels (new parts empty).
pub fn regrid(n: &mut Node, from: (u32, u32), to: (u32, u32), by: (i32, i32)) {
    let Some(x) = n.pixfx.as_deref_mut() else { return };
    let place = |p: &Plane| {
        let old = p.fit(from.0, from.1);
        let mut out = vec![0u8; to.0 as usize * to.1 as usize];
        for y in 0..from.1 as i32 {
            let ty = y + by.1;
            if ty < 0 || ty >= to.1 as i32 {
                continue;
            }
            for xx in 0..from.0 as i32 {
                let tx = xx + by.0;
                if tx >= 0 && tx < to.0 as i32 {
                    out[ty as usize * to.0 as usize + tx as usize] = old[y as usize * from.0 as usize + xx as usize];
                }
            }
        }
        Plane::from_vec(to.0, to.1, out)
    };
    for c in x.extra.iter_mut() {
        c.plane = place(&c.plane);
    }
    for e in x.fx.iter_mut() {
        if let Some(m) = &e.mask {
            e.mask = Some(place(m));
        }
    }
}

/// Fits `text` in `room` points (ending in "…").
pub fn fit_text(ui: &egui::Ui, text: &str, font: &egui::FontId, room: f32) -> String {
    let ink = ui.visuals().text_color();
    if ui.painter().layout_no_wrap(text.to_string(), font.clone(), ink).size().x <= room {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let s = chars.iter().collect::<String>() + "…";
        if ui.painter().layout_no_wrap(s.clone(), font.clone(), ink).size().x <= room {
            return s;
        }
    }
    "…".into()
}

impl App {
    /// The picture Canales and its commands work on: the pixel layer chosen (one inside the
    /// picture being edited too), else the picture chosen or being edited.
    pub(crate) fn channel_pic(&self) -> Option<u64> {
        let tab = self.tab()?;
        tab.selected().into_iter().find(|n| matches!(n.kind, Kind::Pixel(_))).map(|n| n.id).or_else(|| tab.chosen_picture())
    }

    /// «Mezclar canales…» for the picture Canales shows: into its first channel checked, or into
    /// a new channel when they're all checked.
    pub(crate) fn open_mix(&mut self) {
        let Some(pic) = self.channel_pic() else { return };
        let Some(n) = self.tab().and_then(|t| t.doc.get(pic)) else { return };
        let sp = space_of(n);
        let cnt = sp.model.count();
        let extras = n.pixfx.as_deref().map(|x| x.extra.len()).unwrap_or(0);
        let small = small_copy(n);
        let mut w = vec![0.0f32; cnt + 1 + extras];
        let dest = match self.channel_limit(pic) {
            Some(m) => (0..cnt).find(|k| m & (1 << k) != 0).or_else(|| (m & ALPHA != 0).then_some(cnt)).or_else(|| (0..extras).find(|i| m & extra_bit(*i) != 0).map(|i| cnt + 1 + i)).unwrap_or(usize::MAX),
            None => usize::MAX,
        };
        let dest = if dest == usize::MAX && extras >= MAX_EXTRA { 0 } else { dest };
        if dest == usize::MAX {
            // A new channel: the colour channels evenly.
            for x in w.iter_mut().take(cnt) {
                *x = (100.0 / cnt as f32).round();
            }
        } else if let Some(x) = w.get_mut(dest) {
            *x = 100.0;
        }
        self.dialog = Some(Dialog::PixFx(Box::new(PixDialog::Mix(MixDlg { pic, dest, w, offset: 0.0, name: format!("Mezcla {}", extras + 1), preview: None, small }))));
    }

    fn mix_dialog(&mut self, ui: &mut egui::Ui, d: &mut MixDlg, escape: bool) -> bool {
        let pal = self.pal;
        ui.set_width(340.0);
        let Some((name, sp, extras)) = self.tab().and_then(|t| t.doc.get(d.pic)).map(|n| (n.name.clone(), space_of(n), n.pixfx.as_deref().map(|x| x.extra.iter().map(|c| c.name.clone()).collect::<Vec<_>>()).unwrap_or_default())) else {
            return true;
        };
        let mut names: Vec<String> = sp.model.channels().iter().map(|s| s.to_string()).collect();
        names.push("Alfa".into());
        names.extend(extras.iter().cloned());
        d.w.resize(names.len(), 0.0);
        ui.label(RichText::new(format!("«{name}» · {}", sp.model.short())).size(12.0).color(pal.muted));
        ui.add_space(6.0);
        let mut changed = false;
        egui::Grid::new("mix-dest").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Destino");
            let label = if d.dest == usize::MAX { "Canal nuevo".to_string() } else { names.get(d.dest).cloned().unwrap_or_default() };
            crate::theme::combo("mix-dest-list").width(220.0).selected_text(label).show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    if ui.selectable_label(d.dest == k, n).clicked() {
                        d.dest = k;
                        changed = true;
                    }
                }
                if extras.len() < MAX_EXTRA && ui.selectable_label(d.dest == usize::MAX, "Canal nuevo").clicked() {
                    d.dest = usize::MAX;
                    changed = true;
                }
            });
            ui.end_row();
            if d.dest == usize::MAX {
                ui.label("Nombre");
                ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(220.0));
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        crate::theme::section_title_tip(ui, &pal, "Origen", "Cuánto aporta cada canal al destino");
        for (k, n) in names.iter().enumerate() {
            changed |= crate::theme::slider(ui, n, &mut d.w[k], -200.0..=200.0, " %").changed();
        }
        changed |= crate::theme::slider(ui, "Desplazamiento", &mut d.offset, -100.0..=100.0, " %").changed();
        // The channel it makes, small.
        if changed || d.preview.is_none() {
            if let Some((pm, planes)) = &d.small {
                let (tw, th) = (pm.width(), pm.height());
                let v = mix_values(&split(pm, &sp), planes, &d.w, d.offset, sp.model == Model::Cmyk);
                let bytes: Vec<u8> = v
                    .iter()
                    .flat_map(|x| {
                        let q = (x * 255.0 + 0.5) as u8;
                        [q, q, q, 255]
                    })
                    .collect();
                let img = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &bytes);
                d.preview = Some(ui.ctx().load_texture("mezcla-vista", img, egui::TextureOptions::LINEAR));
            }
        }
        if let Some(tex) = &d.preview {
            ui.add_space(6.0);
            let sz = tex.size_vec2();
            let fit = (200.0 / sz.x).min(120.0 / sz.y);
            ui.vertical_centered(|ui| ui.image((tex.id(), sz * fit)).tip("Así queda el destino"));
        }
        ui.add_space(12.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if crate::dialogs_ui::secondary(ui, "Cancelar") || escape {
                close = true;
            }
            if crate::dialogs_ui::primary(ui, &pal, "Mezclar") {
                let (pic, dest, w, off, nm) = (d.pic, d.dest, d.w.clone(), d.offset, d.name.clone());
                self.mix_channels(pic, dest, &w, off, &nm);
                close = true;
            }
        });
        close
    }

    /// Picture `pic`'s channels mixed by weights `w` (%) and `offset` (%) into `dest` (see
    /// `MixDlg`), as one step to undo; a new channel shows checked alone.
    pub(crate) fn mix_channels(&mut self, pic: u64, dest: usize, w: &[f32], offset: f32, name: &str) {
        let name = if name.trim().is_empty() { "Mezcla".to_string() } else { name.trim().to_string() };
        self.edit("Mezclar canales", |t| {
            if let Some(n) = t.doc.get_mut(pic) {
                mix_into(n, dest, w, offset, &name);
            }
        });
        if dest == usize::MAX {
            let k = self.tab().and_then(|t| t.doc.get(pic)).and_then(|n| n.pixfx.as_deref()).map(|x| x.extra.len()).unwrap_or(0);
            if k > 0 && self.channels.open {
                self.channels.checked = Some((pic, extra_bit(k - 1)));
            }
        }
    }

    /// Imagen › Convertir espacio de color… for the picture chosen.
    pub(crate) fn open_convert(&mut self) {
        let Some(pic) = self.channel_pic() else { return };
        let Some(n) = self.tab().and_then(|t| t.doc.get(pic)) else { return };
        let mut space = space_of(n);
        if space.profile.is_none() {
            space.profile = space.model.profiles().into_iter().next();
        }
        self.dialog = Some(Dialog::PixFx(Box::new(PixDialog::Convert(ConvDlg { pic, space }))));
    }

    fn convert_dialog(&mut self, ui: &mut egui::Ui, d: &mut ConvDlg, escape: bool) -> bool {
        let pal = self.pal;
        ui.set_width(380.0);
        let Some((name, now)) = self.tab().and_then(|t| t.doc.get(d.pic)).map(|n| (n.name.clone(), space_of(n))) else { return true };
        ui.label(RichText::new(format!("«{name}» · {}", now.label())).size(12.0).color(pal.muted)).tip("Su espacio de color ahora");
        ui.add_space(8.0);
        let w = 250.0;
        egui::Grid::new("convert-space").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label("Modelo");
            let before = d.space.model;
            crate::theme::combo("convert-model").width(w).selected_text(d.space.model.name()).show_ui(ui, |ui| {
                for m in Model::ALL {
                    ui.selectable_value(&mut d.space.model, m, m.name());
                }
            });
            if d.space.model != before {
                d.space.profile = d.space.model.profiles().into_iter().next();
            }
            ui.end_row();
            ui.label("Profundidad");
            crate::theme::combo("convert-depth").width(w).selected_text(d.space.depth.name()).show_ui(ui, |ui| {
                for k in Depth::ALL {
                    ui.selectable_value(&mut d.space.depth, k, k.name());
                }
            });
            ui.end_row();
            ui.label("Perfil");
            let list = d.space.model.profiles();
            let shown = d.space.profile.clone().unwrap_or_else(|| "Sin perfil (fórmula simple)".into());
            crate::theme::combo("convert-profile")
                .width(w)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .selected_text(shown.clone())
                .show_ui(ui, |ui| {
                    if list.is_empty() {
                        ui.selectable_value(&mut d.space.profile, None, "Sin perfil (fórmula simple)");
                    }
                    for p in &list {
                        ui.selectable_value(&mut d.space.profile, Some(p.clone()), p.as_str());
                    }
                })
                .response
                .tip(shown);
            ui.end_row();
            ui.label("Intención");
            crate::theme::combo("convert-intent")
                .width(w)
                .selected_text(d.space.intent.name())
                .show_ui(ui, |ui| {
                    for i in [RenderIntent::Perceptual, RenderIntent::RelativeColorimetric, RenderIntent::Saturation, RenderIntent::AbsoluteColorimetric] {
                        ui.selectable_value(&mut d.space.intent, i, i.name()).tip(i.hint());
                    }
                })
                .response
                .tip(d.space.intent.hint());
            ui.end_row();
            ui.label("");
            crate::theme::checkbox(ui, &mut d.space.bpc, "Compensación del punto negro").tip("Las sombras más oscuras de la imagen van al negro más oscuro del destino, sin perder detalle");
            ui.end_row();
        });
        ui.add_space(12.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if crate::dialogs_ui::secondary(ui, "Cancelar") || escape {
                close = true;
            }
            if crate::dialogs_ui::primary(ui, &pal, "Convertir") {
                let (pic, sp) = (d.pic, d.space.clone());
                self.convert_picture(pic, sp);
                close = true;
            }
        });
        close
    }

    /// Picture `pic` converted to colour space `sp` (one step to undo), with the pixel layers and
    /// pictures inside it: their pixels as `sp` can hold them; Canales lists its model's channels.
    pub(crate) fn convert_picture(&mut self, pic: u64, sp: Space) {
        let mut inside = vec![];
        self.edit("Convertir espacio de color", |t| {
            if let Some(n) = t.doc.get_mut(pic) {
                n.walk_mut(&mut |c| {
                    if matches!(c.kind, Kind::Pixel(_)) {
                        convert_node(c, &sp);
                        inside.push(c.id);
                    }
                });
            }
        });
        if self.channels.checked.is_some_and(|(p, _)| inside.contains(&p)) {
            self.channels.checked = None;
        }
    }

    // -----------------------------------------------------------------------------------------
    // Editing channels: pixel commands and brushes keep to the channels checked

    /// `f` on the channels of picture `id` checked in Canales (each one alone when they aren't
    /// all its colours; its own channels too), inside the pixel selection, as one step to undo.
    /// False when Canales checks every channel (`f` then goes to the whole picture as always).
    pub(crate) fn channel_op(&mut self, id: u64, label: &str, f: &dyn Fn(&mut Pixmap)) -> bool {
        let Some(mask) = self.channel_limit(id) else { return false };
        self.edit(label, |t| {
            let psel = t.psel.clone();
            let Some(n) = t.doc.get_mut(id) else { return };
            let sp = space_of(n);
            let Kind::Pixel(p) = &mut n.kind else { return };
            let xf = p.xf.a();
            let (w, h) = (p.raster.w(), p.raster.h());
            let sel: Option<Vec<u8>> = psel.map(|s| {
                (0..w * h)
                    .map(|i| {
                        let q = xf * kurbo::Point::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                        (s.at_pt(q.x, q.y) * 255.0) as u8
                    })
                    .collect()
            });
            if mask & full_mask(&sp) != 0 {
                // The pixels as they were are the ones already in the picture (shared, not copied).
                let orig = Arc::clone(&p.raster.0);
                let mut pm = (*orig).clone();
                limited(&mut pm, f, mask, &sp);
                if let Some(m) = &sel {
                    crate::filters::mix_by_mask(&mut pm, &orig, m);
                }
                p.raster = Raster(Arc::new(pm));
            }
            if mask & EXTRA_BITS != 0 {
                if let Some(x) = n.pixfx.as_deref_mut() {
                    for (i, c) in x.extra.iter_mut().enumerate() {
                        if mask & extra_bit(i) == 0 {
                            continue;
                        }
                        let v = c.plane.fit_mut(w, h);
                        let before = v.clone();
                        grey_apply_u8(v, w, h, f);
                        if let Some(m) = &sel {
                            mix_u8(v, &before, m);
                        }
                    }
                }
            }
        });
        true
    }

    /// A brush stroke starting on picture `lid`: what it paints when Canales checks only some of
    /// its channels (its pixels kept to the colour channels and alpha checked; each own channel
    /// checked, as a grey picture).
    pub(crate) fn channel_stroke_begin(&mut self, lid: u64) {
        self.channels.stroke = None;
        let Some(mask) = self.channel_limit(lid) else { return };
        let Some(n) = self.tab().and_then(|t| t.doc.get(lid)) else { return };
        let sp = space_of(n);
        let Kind::Pixel(p) = &n.kind else { return };
        let (w, h) = (p.raster.w(), p.raster.h());
        let offset = self.stroke_buf.as_ref().map(|s| s.clone_offset).unwrap_or((0.0, 0.0));
        let planes: Vec<(usize, Pixmap, crate::raster::StrokeBuf)> = n
            .pixfx
            .as_deref()
            .map(|x| {
                (0..x.extra.len())
                    .filter(|i| mask & extra_bit(*i) != 0)
                    .map(|i| {
                        let grey = grey_pixmap(&x.extra[i].plane.fit(w, h), w, h);
                        let mut sb = crate::raster::StrokeBuf::new(grey.clone());
                        sb.clone_offset = offset;
                        (i, grey, sb)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.channels.stroke = Some(StrokeTo { pic: lid, mask, space: sp, planes });
    }
}

/// What a brush stroke paints while Canales checks only some channels of picture `pic`: its
/// pixels kept to channels `mask` (when it has colour channels or alpha), and its own channels
/// checked, each through a grey picture of it with its own stroke.
pub struct StrokeTo {
    pic: u64,
    mask: u32,
    space: Space,
    planes: Vec<(usize, Pixmap, crate::raster::StrokeBuf)>,
}

/// The pixels a dab from `from` to (`x`, `y`) of a brush `size` across can reach, on a picture
/// `w` × `h`: (x0, y0, x1, y1), the far ends left out.
fn dab_rect(from: Option<(f32, f32)>, x: f32, y: f32, size: f32, w: u32, h: u32) -> (u32, u32, u32, u32) {
    let r = size / 2.0 + 2.0;
    let (ax, ay) = from.unwrap_or((x, y));
    let x0 = (ax.min(x) - r).floor().clamp(0.0, w as f32) as u32;
    let y0 = (ay.min(y) - r).floor().clamp(0.0, h as f32) as u32;
    let x1 = (ax.max(x) + r).ceil().clamp(0.0, w as f32) as u32;
    let y1 = (ay.max(y) + r).ceil().clamp(0.0, h as f32) as u32;
    (x0, y0, x1, y1)
}

/// Part `r` of a picture.
fn cut(pm: &Pixmap, r: (u32, u32, u32, u32)) -> Option<Pixmap> {
    let (w, h) = (r.2.saturating_sub(r.0), r.3.saturating_sub(r.1));
    let mut out = Pixmap::new(w, h)?;
    for y in 0..h {
        let s = ((r.1 + y) * pm.width() + r.0) as usize;
        let d = (y * w) as usize;
        out.pixels_mut()[d..d + w as usize].copy_from_slice(&pm.pixels()[s..s + w as usize]);
    }
    Some(out)
}

/// In part `r` of picture `pm`, the channels not in `mask` (model `sp`) as `base` had them.
fn keep_rect(pm: &mut Pixmap, base: &Pixmap, r: (u32, u32, u32, u32), mask: u32, sp: &Space) {
    let (Some(new), Some(old)) = (cut(pm, r), cut(base, r)) else { return };
    let (a, b) = (split(&new, sp), split(&old, sp));
    let mut c = Chans { w: a.w, h: a.h, c: vec![], a: if mask & ALPHA != 0 { a.a } else { b.a } };
    for (k, (x, y)) in a.c.into_iter().zip(b.c).enumerate() {
        c.c.push(if mask & (1 << k) != 0 { x } else { y });
    }
    let out = join(&c, sp);
    let w = out.width();
    for y in 0..out.height() {
        let d = ((r.1 + y) * pm.width() + r.0) as usize;
        let s = (y * w) as usize;
        pm.pixels_mut()[d..d + w as usize].copy_from_slice(&out.pixels()[s..s + w as usize]);
    }
}

/// A brush dab to (`x`, `y`) on picture `n` (Pixel's brushes): kept to the channels checked in
/// Canales (`ch.stroke`, set when the stroke began), else on its pixels as always.
pub fn stroke_to(ch: &mut crate::channels::ChannelsUi, n: &mut Node, sb: &mut crate::raster::StrokeBuf, x: f32, y: f32, bp: &crate::raster::BrushParams, cover: &dyn Fn(i32, i32) -> f32) {
    let Some(st) = ch.stroke.as_mut().filter(|s| s.pic == n.id) else {
        let Kind::Pixel(p) = &mut n.kind else { return };
        crate::raster::stroke_to(p.raster.make_mut(), sb, x, y, bp, cover);
        return;
    };
    // Its colour channels and alpha checked.
    if st.mask & full_mask(&st.space) != 0 {
        let from = sb.last;
        if let Kind::Pixel(p) = &mut n.kind {
            let pm = p.raster.make_mut();
            crate::raster::stroke_to(pm, sb, x, y, bp, cover);
            let r = dab_rect(from, x, y, bp.size, pm.width(), pm.height());
            keep_rect(pm, &sb.base, r, st.mask, &st.space);
        }
    } else {
        // Nothing painted on its pixels: its stroke keeps in step.
        sb.last = Some((x, y));
    }
    // Its own channels checked.
    for (idx, grey, own) in st.planes.iter_mut() {
        let from = own.last;
        crate::raster::stroke_to(grey, own, x, y, bp, cover);
        let (w, h) = (grey.width(), grey.height());
        let r = dab_rect(from, x, y, bp.size, w, h);
        if let Some(c) = n.pixfx.as_deref_mut().and_then(|x| x.extra.get_mut(*idx)) {
            let v = c.plane.fit_mut(w, h);
            for yy in r.1..r.3 {
                for xx in r.0..r.2 {
                    let i = (yy * w + xx) as usize;
                    v[i] = (grey_of(grey.pixels()[i]) * 255.0 + 0.5) as u8;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Captures (YADESIGN_TEST=picfx…) and checks

/// A live effect added to picture `id`, as one step to undo (captures).
fn add_to(app: &mut App, id: u64, live: Live) {
    app.edit(live.name(), |t| {
        if let Some(n) = t.doc.get_mut(id) {
            extra_mut(n).fx.push(live);
        }
    });
}

impl App {
    /// The test picture «Retrato» on the Lienzo.
    fn pixfx_pic(&self) -> Option<u64> {
        let t = self.tab()?;
        t.doc.pages.iter().flat_map(|p| p.layers.iter()).flat_map(|l| l.children.iter()).find(|n| n.name == "Retrato").map(|n| n.id)
    }

    /// The test picture's point at (u, v) of its canvas (0..1 across and down), on screen.
    fn pixfx_screen(&self, id: u64, u: f64, v: f64) -> Option<egui::Pos2> {
        let tab = self.tab()?;
        let page = tab.page_of(id)?;
        let Kind::Pixel(p) = &tab.doc.get(id)?.kind else { return None };
        let r = p.local_bounds();
        let at = p.xf.a() * kurbo::Point::new(r.x0 + u * r.width(), r.y0 + v * r.height());
        Some(crate::canvas::page_to_screen(tab, self.canvas_rect, page, at))
    }

    /// YADESIGN_TEST=picfx…, for captures (`--studio pixel`; src/picture.rs places the picture
    /// «Retrato» at frame 20 for every pic… capture): =picfx three live effects (the blur turned
    /// off) listed under it in Capas; =picfxedit the blur's window opened again from there (it
    /// shows while edited); =picfxdialog the Curvas window of a new one; =picfxfilter
    /// a filter's window with red and green checked in Canales; =picfxcanal Canales with red and
    /// blue checked and two effects on them; =picfxnested the picture opened with another inside
    /// it, each with its own effects; =picfxconv the conversion window; =picfxcmyk the picture in
    /// CMYK, its channels in Canales (black checked, a curve on it); =picfxmix the window that
    /// mixes channels; =picfxextra two channels of its own mixed and painted with a brush.
    pub(crate) fn pixfx_test(&mut self, ctx: &egui::Context) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        if !test.starts_with("picfx") {
            return;
        }
        let f = self.frame_no;
        if f == 20 {
            // The sample's pixel selection would keep the effects to it.
            if let Some(t) = self.tab_mut() {
                t.psel = None;
            }
            return;
        }
        let Some(pic) = self.pixfx_pic() else { return };
        let press = |pos: egui::Pos2, down: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
        match (test.as_str(), f) {
            (_, 30) => {
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![pic];
                }
            }
            ("picfx" | "picfxedit", 40) => {
                add_to(self, pic, Live::adj(Adj::Levels { in_black: 0.12, in_white: 0.82, gamma: 1.25, out_black: 0.0, out_white: 1.0 }));
                add_to(self, pic, Live::adj(Adj::HueSaturation { hue: 0.0, saturation: 45.0, lightness: 0.0, colorize: false }));
                let mut blur = Live::filter(Filter::GaussianBlur(8.0), Rgba::BLACK, Rgba::WHITE);
                blur.on = false;
                add_to(self, pic, blur);
                self.left_tab = 0;
            }
            // The blur turned off, edited again: shown while its window is open.
            ("picfxedit", 50) => self.edit_live(pic, 2),
            ("picfxdialog", 40) => {
                self.live_adjust_dialog(2);
            }
            ("picfxcanal" | "picfxextra" | "picfxmix" | "picfxfilter", 40) => self.action(crate::menus::Action::ShowChannels, ctx),
            ("picfxfilter", 50) => {
                self.channels.checked = Some((pic, 1 | 2));
                self.live_filter_dialog(Filter::GaussianBlur(12.0));
            }
            ("picfxcanal", 50) => self.channels.checked = Some((pic, 1 | 4)),
            ("picfxcanal", 60) => {
                let live = self.new_live(pic, FxKind::Adj(Adj::Invert));
                add_to(self, pic, live);
                let live = self.new_live(pic, FxKind::Filter(Filter::Mosaic(14)));
                add_to(self, pic, live);
            }
            ("picfxmix", 50) => self.open_mix(),
            // Two channels of its own, both checked: the brush paints each of them.
            ("picfxextra", 50) => {
                self.mix_channels(pic, usize::MAX, &[60.0, 20.0, -40.0, 0.0], 10.0, "Cielo");
                self.mix_channels(pic, usize::MAX, &[0.0, 0.0, 100.0, 0.0], 0.0, "Bruma");
                self.channels.checked = Some((pic, extra_bit(0) | extra_bit(1)));
            }
            ("picfxextra", 60) => {
                self.set_tool(crate::tools::Tool::Brush);
                self.brush.size = 60.0;
                self.brush.hardness = 0.7;
                self.fg = Rgba::BLACK;
            }
            ("picfxextra", 70..=84) => {
                let k = (f - 70) as f64 / 14.0;
                if let Some(c) = self.pixfx_screen(pic, 0.15 + 0.7 * k, 0.45 - 0.25 * (k * std::f64::consts::PI).sin()) {
                    self.pending_events.push(egui::Event::PointerMoved(c));
                    if f == 71 {
                        self.pending_events.push(press(c, true));
                    } else if f == 84 {
                        self.pending_events.push(press(c, false));
                    }
                }
            }
            ("picfxextra", 100) => self.set_tool(crate::tools::Tool::Move),
            ("picfxconv", 40) => self.open_convert(),
            ("picfxcmyk", 40) => {
                let sp = Space { model: Model::Cmyk, depth: Depth::U8, profile: crate::icc::default_cmyk(), intent: RenderIntent::Perceptual, bpc: true };
                self.convert_picture(pic, sp);
                self.action(crate::menus::Action::ShowChannels, ctx);
            }
            ("picfxcmyk", 50) => {
                self.channels.checked = Some((pic, 8));
                let live = self.new_live(pic, FxKind::Adj(Adj::Curves { points: vec![[0.0, 0.0], [0.4, 0.75], [1.0, 1.0]] }));
                add_to(self, pic, live);
            }
            ("picfxnested", 40) => {
                // A smaller picture inside it, the picture opened.
                self.open_picture(pic);
                let grid = self.tab().and_then(|t| t.doc.get(pic)).and_then(|n| if let Kind::Pixel(p) = &n.kind { Some(p.xf.a()) } else { None });
                if let Some(a) = grid {
                    let pm = crate::raster::landscape(300, 200, false);
                    self.edit("Colocar", |t| {
                        let id = t.doc.new_id();
                        let node = Node::new(id, "Foto interior", Kind::Pixel(PixelData { raster: Raster(Arc::new(pm)), xf: Xf::from(a * kurbo::Affine::translate((420.0, 250.0))), source: None }));
                        t.insert_in_picture(pic, node);
                    });
                }
            }
            ("picfxnested", 50) => {
                let inner = self.tab().and_then(|t| t.doc.get(pic)).and_then(|n| n.children.iter().find(|c| c.name == "Foto interior").map(|c| c.id));
                add_to(self, pic, Live::adj(Adj::Vibrance { vibrance: 40.0, saturation: 10.0 }));
                if let Some(id) = inner {
                    add_to(self, id, Live::adj(Adj::BlackWhite { reds: 40.0, yellows: 60.0, greens: 40.0, cyans: 60.0, blues: 20.0, magentas: 80.0 }));
                    add_to(self, id, Live::filter(Filter::Vignette(80.0), Rgba::BLACK, Rgba::WHITE));
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
            }
            _ => {}
        }
    }
}

/// The checks of `--selftest`: live adjustments and filters drawn without changing the pixels,
/// turned off, kept to some channels and to a selection, drawn inside another picture and in
/// SVG, saved; channels mixed; commands kept to a channel; colour models and conversions.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut ck = |name: &str, ok: bool| out.push((name.to_string(), ok));
    // A picture of 40 × 20 px, orange on its left half and blue on its right, 2 pt a pixel.
    let mut raster = Raster::new(40, 20);
    for (i, px) in raster.make_mut().pixels_mut().iter_mut().enumerate() {
        *px = if i % 40 < 20 { PremultipliedColorU8::from_rgba(230, 120, 30, 255).unwrap() } else { PremultipliedColorU8::from_rgba(30, 60, 220, 255).unwrap() };
    }
    let pic = Node::new(7, "Foto", Kind::Pixel(PixelData { raster: raster.clone(), xf: Xf::from(kurbo::Affine::scale(2.0)), source: None }));
    let px = |pm: &Pixmap, x: u32, y: u32| pm.pixel(x, y).map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).unwrap_or([0; 4]);
    let shown_of = |n: &Node| match &n.kind {
        Kind::Pixel(p) => (shown(n, p), p.raster.0.clone()),
        _ => (Arc::new(Pixmap::new(1, 1).unwrap()), Arc::new(Pixmap::new(1, 1).unwrap())),
    };
    // Filters are kept in documents now.
    let f = Filter::UnsharpMask { amount: 80.0, radius: 2.0 };
    let back: Option<Filter> = serde_json::to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok());
    ck("los filtros se guardan y se leen igual", back == Some(f));
    // A live invert: shown inverted, its pixels as they were, worked out once.
    let mut n = pic.clone();
    extra_mut(&mut n).fx.push(Live::adj(Adj::Invert));
    let (s, raw) = shown_of(&n);
    let again = shown_of(&n).0;
    ck("un ajuste vivo se ve sin cambiar los píxeles de la imagen", px(&s, 5, 5) == [25, 135, 225, 255] && px(&raw, 5, 5) == [230, 120, 30, 255] && Arc::ptr_eq(&s, &again));
    if let Some(x) = n.pixfx.as_deref_mut() {
        x.fx[0].on = false;
    }
    let (s, raw) = shown_of(&n);
    ck("un ajuste vivo desactivado deja la imagen como era", Arc::ptr_eq(&s, &raw));
    // Kept to the red channel: red inverted, green and blue as they were.
    let mut r = pic.clone();
    let mut e = Live::adj(Adj::Invert);
    e.chans = 1;
    extra_mut(&mut r).fx.push(e);
    let (s, _) = shown_of(&r);
    ck("un ajuste limitado a un canal cambia solo ese canal", px(&s, 5, 5) == [25, 120, 30, 255] && px(&s, 30, 5) == [225, 60, 220, 255]);
    // A blur kept to a selection (the left half).
    let mut b = pic.clone();
    let mut e = Live::filter(Filter::BoxBlur(3.0), Rgba::BLACK, Rgba::WHITE);
    e.mask = Some(Plane::from_vec(40, 20, (0..800).map(|i| if i % 40 < 20 { 255 } else { 0 }).collect()));
    extra_mut(&mut b).fx.push(e);
    let (s, _) = shown_of(&b);
    ck("un filtro vivo con una selección cambia solo esa zona", px(&s, 19, 5) != [230, 120, 30, 255] && px(&s, 20, 5) == [30, 60, 220, 255] && px(&s, 2, 5) == [230, 120, 30, 255]);
    // Inside another picture, on the Lienzo and in SVG.
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Efectos".into(),
        kind: DocKind::Pixel,
        w: 100.0,
        h: 50.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Px,
        color: ColorMode::Rgb,
        profile: None,
        transparent: true,
    });
    let mut outer = Node::new(doc.new_id(), "Fuera", Kind::Pixel(PixelData { raster: Raster::new(50, 25), xf: Xf::from(kurbo::Affine::scale(2.0)), source: None }));
    if let Kind::Pixel(p) = &mut outer.kind {
        p.raster.make_mut().fill(tiny_skia::Color::WHITE);
    }
    let mut inner = pic.clone();
    inner.id = doc.new_id();
    extra_mut(&mut inner).fx.push(Live::adj(Adj::Invert));
    let inner_id = inner.id;
    outer.children.push(inner);
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(outer);
    }
    let tab = crate::app::DocTab::new(doc, None);
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    let page = crate::render::render_page_image(&ctx, &tab.doc.pages[0], 1.0, true);
    let at = page.as_ref().map(|pm| px(pm, 10, 10)).unwrap_or([0; 4]);
    ck("una imagen dentro de otra se dibuja con sus ajustes vivos", at[0] < 60 && at[2] > 200);
    let svg = crate::export::svg_page(&tab, 0);
    let png = tab.doc.get(inner_id).map(|n| shown_of(n).0).and_then(|s| s.encode_png().ok()).map(|b| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(b)
    });
    ck("el SVG exporta la imagen con sus ajustes vivos", png.is_some_and(|s| svg.contains(&s)));
    // Saved and opened again, with its effects, own channels and space; older documents open.
    let mut keep = tab.doc.clone();
    let plane: Vec<u8> = (0..800).map(|i| (i % 256) as u8).collect();
    if let Some(n) = keep.get_mut(inner_id) {
        let x = extra_mut(n);
        x.extra.push(ExtraChan { name: "Máscara".into(), plane: Plane::from_vec(40, 20, plane.clone()), color: red() });
        x.space = Some(Space { model: Model::Lab, ..Default::default() });
    }
    let bytes = crate::fileio::document_bytes(&keep).unwrap_or_default();
    let read = crate::fileio::document_from_bytes(&bytes).ok();
    let same = read.as_ref().and_then(|d| d.get(inner_id)).and_then(|n| n.pixfx.as_deref()).is_some_and(|x| x.fx.len() == 1 && x.fx[0].kind == FxKind::Adj(Adj::Invert) && x.extra.len() == 1 && *x.extra[0].plane.data == plane && x.space.as_ref().is_some_and(|s| s.model == Model::Lab));
    ck("los ajustes vivos, los canales propios y el espacio de color se guardan", same);
    let old = serde_json::to_value(Node::new(9, "Vieja", Kind::Group)).ok().map(|mut v| {
        if let Some(o) = v.as_object_mut() {
            o.remove("pixfx");
        }
        v
    });
    ck("los documentos anteriores se abren sin ajustes vivos", old.and_then(|v| serde_json::from_value::<Node>(v).ok()).is_some_and(|n| n.pixfx.is_none()));
    // Mixing: red alone into a new channel holds the red values; that channel into blue.
    let mut m = pic.clone();
    mix_into(&mut m, usize::MAX, &[100.0, 0.0, 0.0, 0.0], 0.0, "Rojo");
    let made = m.pixfx.as_deref().and_then(|x| x.extra.first()).is_some_and(|c| c.plane.data[5] == 230 && c.plane.data[30] == 30);
    mix_into(&mut m, 2, &[0.0, 0.0, 0.0, 0.0, 100.0], 0.0, "");
    let (_, raw) = shown_of(&m);
    ck("mezclar canales hace canales nuevos y cambia los que hay", made && px(&raw, 5, 5)[2] == 230 && px(&raw, 30, 5)[2] == 30);
    // A command kept to the green channel: green inverted alone.
    let mut pm = (*raster.0).clone();
    limited(&mut pm, &|p: &mut Pixmap| crate::filters::apply_adj(p, &Adj::Invert, 1.0, None), 2, &Space::default());
    ck("una orden limitada a un canal cambia solo ese canal", px(&pm, 5, 5) == [230, 135, 30, 255]);
    // Colour models both ways about the same; greys grey.
    let mut models = true;
    for model in [Model::Lab, Model::Xyz, Model::YCbCr, Model::Cmyk] {
        let sp = Space { model, ..Default::default() };
        let ch = split(&raster.0, &sp);
        let back = join(&ch, &sp);
        let d = |a: [u8; 4], b: [u8; 4]| (0..3).map(|k| (a[k] as i32 - b[k] as i32).abs()).max().unwrap_or(0);
        models &= ch.c.len() == model.count() && d(px(&back, 5, 5), px(&raster.0, 5, 5)) <= 2 && d(px(&back, 30, 5), px(&raster.0, 30, 5)) <= 2;
    }
    let mut grey = (*raster.0).clone();
    convert_pixels(&mut grey, &Space { model: Model::Gray, profile: Some(crate::icc::GRAY_22.into()), ..Default::default() });
    let g = px(&grey, 30, 5);
    ck("los modelos de color van y vuelven, y los grises quedan grises", models && g[0] == g[1] && g[1] == g[2]);
    // To CMYK: four channels, the blue as it would print.
    let cmyk = Space { model: Model::Cmyk, profile: crate::icc::default_cmyk(), ..Default::default() };
    let mut c = pic.clone();
    convert_node(&mut c, &cmyk);
    let four = c.pixfx.as_deref().and_then(|x| x.space.as_ref()).is_some_and(|s| s.model.count() == 4);
    let (_, raw) = shown_of(&c);
    let moved = cmyk.profile.is_none() || px(&raw, 30, 5) != [30, 60, 220, 255];
    ck("convertir a CMYK deja cuatro canales y la imagen como se imprimiría", four && moved);
    // An own channel follows the picture's size, and its canvas (10 px more on its left).
    let small = Plane::from_vec(2, 1, vec![10, 200]);
    let mut wide = pic.clone();
    let mut zone = Live::adj(Adj::Invert);
    zone.mask = Some(Plane::from_vec(40, 20, vec![255; 800]));
    let x = extra_mut(&mut wide);
    x.extra.push(ExtraChan { name: "Borde".into(), plane: Plane::from_vec(40, 20, (0..800).map(|i| if i % 40 == 0 { 200 } else { 0 }).collect()), color: red() });
    x.fx.push(zone);
    crate::picture::extend_canvas(&mut wide, 50, 20, (2, 1));
    let moved = wide.pixfx.as_deref().is_some_and(|x| {
        let (p, m) = (&x.extra[0].plane, x.fx[0].mask.as_ref());
        p.w == 50 && p.data[10] == 200 && p.data[0] == 0 && m.is_some_and(|m| m.data[9] == 0 && m.data[10] == 255)
    });
    ck("un canal propio sigue a la imagen cuando cambia de tamaño o de lienzo", *small.fit(4, 2) == [10, 10, 200, 200, 10, 10, 200, 200] && moved);
    // Canales: a colour channel left out of the whole picture leaves its alpha out too; all of
    // them checked again are the whole picture.
    use crate::channels::{toggled, Row};
    let full = full_mask(&Space::default());
    let no_green = toggled(full, Row::Colour(1), 2, false, full);
    let back = toggled(no_green, Row::Colour(1), 2, true, full);
    let alone = toggled(ALPHA, Row::Alpha, ALPHA, false, full);
    ck("en Canales, quitar un canal de color deja la transparencia como está", no_green == 1 | 4 && back == full && toggled(full, Row::All, full, false, full) == ALPHA && alone == 0);
    // Another colour model: an effect kept to the red channel goes into the pixels first (the
    // picture looks the same), the effects on the whole picture stay live.
    let mut m = pic.clone();
    let mut red_only = Live::adj(Adj::Invert);
    red_only.chans = 1;
    let mut off = Live::adj(Adj::Posterize { levels: 2 });
    off.on = false;
    extra_mut(&mut m).fx.extend([red_only, Live::adj(Adj::BrightnessContrast { brightness: 0.0, contrast: 0.0 }), off]);
    convert_node(&mut m, &Space { model: Model::Cmyk, profile: None, ..Default::default() });
    let (_, raw) = shown_of(&m);
    let d = |a: [u8; 4], b: [u8; 4]| (0..3).map(|k| (a[k] as i32 - b[k] as i32).abs()).max().unwrap_or(0);
    let kept = m.pixfx.as_deref().is_some_and(|x| x.fx.len() == 2 && x.fx.iter().all(|e| e.chans == 0));
    ck("otro modelo de color deja en los píxeles los ajustes de algunos canales", kept && d(px(&raw, 5, 5), [25, 120, 30, 255]) <= 3);
    out
}
