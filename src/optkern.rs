//! Optical kerning (Interletraje «Óptico», asked for on 2026-12-24): the room between two letters
//! worked out from their shapes instead of the font's own pairs — for fonts with few pairs or
//! none, and for letters whose pairs the font never thought of.
//!
//! Each letter's outline is measured in horizontal bands, from over the capitals' accents to under
//! the descenders: where its ink starts and ends in each (em units). Between two letters, the room
//! is the mean gap over the bands where both have ink (a gap counted no wider than a third of an
//! em, so an open shape — the top of a «T», the arms of a «V» — doesn't count as more room than the
//! eye sees there), and the pair moves to have the room «nn» and «oo» have in that font. It never
//! brings two letters closer than a hair where they come nearest.

use crate::text::FontData;
use std::cell::RefCell;
use std::collections::HashMap;

/// How many bands a letter is measured in.
const BANDS: usize = 24;
/// The widest a band's gap counts (em).
const CAP: f32 = 0.3;
/// How much of the difference with the font's own room a pair is moved by.
const STRENGTH: f32 = 0.9;
/// The nearest two letters come after moving (em).
const HAIR: f32 = 0.02;

/// Where a letter's ink starts and ends in each band (none: no ink there).
#[derive(Clone, Copy, Debug)]
struct Profile {
    left: [f32; BANDS],
    right: [f32; BANDS],
}

impl Profile {
    fn ink(&self, b: usize) -> bool {
        self.left[b].is_finite() && self.right[b].is_finite()
    }
}

thread_local! {
    /// Each letter's profile, by its font and glyph.
    static PROFILES: RefCell<HashMap<(usize, u16), Option<Profile>>> = RefCell::new(HashMap::new());
    /// Each font's own room between letters («nn», «oo»).
    static ROOMS: RefCell<HashMap<usize, f32>> = RefCell::new(HashMap::new());
}

/// The bands' top and bottom (em, y down from the baseline).
fn span(font: &FontData) -> (f32, f32) {
    let top = -(font.ascent.max(font.cap * 1.15) as f32).max(0.5);
    let bottom = (font.descent as f32).clamp(0.1, 0.6);
    (top, bottom)
}

fn put(p: &mut Profile, top: f32, h: f32, x: f32, y: f32) {
    let b = ((y - top) / h).floor();
    if b >= 0.0 && (b as usize) < BANDS {
        let b = b as usize;
        p.left[b] = p.left[b].min(x);
        p.right[b] = p.right[b].max(x);
    }
}

/// Points along a stretch from `a` to `b`, near enough together to touch every band they cross.
fn along(p: &mut Profile, top: f32, h: f32, a: (f32, f32), b: (f32, f32)) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / (h * 0.4)).ceil().clamp(1.0, 400.0) as usize;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        put(p, top, h, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    }
}

/// A letter's profile, measured from its outline.
fn measure(font: &FontData, gid: u16) -> Option<Profile> {
    let path = font.glyph_path(gid)?;
    let (top, bottom) = span(font);
    let h = (bottom - top) / BANDS as f32;
    let mut p = Profile { left: [f32::INFINITY; BANDS], right: [f32::NEG_INFINITY; BANDS] };
    let mut last = (0.0f32, 0.0f32);
    let mut start = last;
    for seg in path.segments() {
        match seg {
            tiny_skia::PathSegment::MoveTo(q) => {
                last = (q.x, q.y);
                start = last;
            }
            tiny_skia::PathSegment::LineTo(q) => {
                along(&mut p, top, h, last, (q.x, q.y));
                last = (q.x, q.y);
            }
            tiny_skia::PathSegment::QuadTo(c, q) => {
                let mut prev = last;
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let u = 1.0 - t;
                    let pt = (u * u * last.0 + 2.0 * u * t * c.x + t * t * q.x, u * u * last.1 + 2.0 * u * t * c.y + t * t * q.y);
                    along(&mut p, top, h, prev, pt);
                    prev = pt;
                }
                last = (q.x, q.y);
            }
            tiny_skia::PathSegment::CubicTo(c1, c2, q) => {
                let mut prev = last;
                for i in 1..=20 {
                    let t = i as f32 / 20.0;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    let pt = (a * last.0 + b * c1.x + c * c2.x + d * q.x, a * last.1 + b * c1.y + c * c2.y + d * q.y);
                    along(&mut p, top, h, prev, pt);
                    prev = pt;
                }
                last = (q.x, q.y);
            }
            tiny_skia::PathSegment::Close => {
                along(&mut p, top, h, last, start);
                last = start;
            }
        }
    }
    (0..BANDS).any(|b| p.ink(b)).then_some(p)
}

fn profile(font: &FontData, gid: u16) -> Option<Profile> {
    let key = (font.id, gid);
    if let Some(p) = PROFILES.with(|m| m.borrow().get(&key).copied()) {
        return p;
    }
    let p = measure(font, gid);
    PROFILES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 30000 {
            m.clear();
        }
        m.insert(key, p);
    });
    p
}

/// The room between letter `a` (its advance `adv`, em) and letter `b` after it: the mean gap over
/// the bands where both have ink (each counted up to `CAP`), and the nearest they come.
fn room(a: &Profile, adv: f32, b: &Profile) -> Option<(f32, f32)> {
    let (mut sum, mut n, mut near) = (0.0f32, 0usize, f32::INFINITY);
    for i in 0..BANDS {
        if a.ink(i) && b.ink(i) {
            let g = adv + b.left[i] - a.right[i];
            near = near.min(g);
            sum += g.min(CAP);
            n += 1;
        }
    }
    (n >= 2).then(|| (sum / n as f32, near))
}

/// The room between two letters of `text` (two of them) in `font`, as its own pairs-free setting
/// gives it.
fn room_of(font: &FontData, text: &str) -> Option<f32> {
    let g = font.shape_with(text, &[(*b"kern", 0)]);
    if g.len() != 2 || g[0].gid == 0 || g[1].gid == 0 {
        return None;
    }
    let (a, b) = (profile(font, g[0].gid)?, profile(font, g[1].gid)?);
    room(&a, g[0].adv as f32, &b).map(|r| r.0)
}

/// The font's own room between letters: that of «nn» and «oo» (a usual one when it has neither).
fn font_room(font: &FontData) -> f32 {
    if let Some(r) = ROOMS.with(|m| m.borrow().get(&font.id).copied()) {
        return r;
    }
    let found: Vec<f32> = ["nn", "oo"].iter().filter_map(|t| room_of(font, t)).collect();
    let r = if found.is_empty() { 0.09 } else { found.iter().sum::<f32>() / found.len() as f32 };
    ROOMS.with(|m| m.borrow_mut().insert(font.id, r));
    r
}

/// How much to add after a letter (glyph `a`, its advance `adv` in em) before the next one (glyph
/// `b`, of the same font) for them to look as far apart as the font's letters do: em units, to
/// scale by the type size. None when either has no ink (a space).
pub fn pair(font: &FontData, a: u16, adv: f32, b: u16) -> Option<f32> {
    let (pa, pb) = (profile(font, a)?, profile(font, b)?);
    let (gap, near) = room(&pa, adv, &pb)?;
    let k = ((font_room(font) - gap) * STRENGTH).max(HAIR - near);
    Some(k.clamp(-0.22, 0.12))
}

/// The `--selftest` checks: in the font given, optical kerning closes the room of «AV» and «To»,
/// leaves «nn» as it is, and never brings two letters together.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let Some(font) = fonts.face(crate::text::DEFAULT_FAMILY, "Regular") else {
        return vec![("interletraje óptico: hay una fuente con la que probarlo".into(), false)];
    };
    let adj = |t: &str| -> Option<f32> {
        let g = font.shape_with(t, &[(*b"kern", 0)]);
        (g.len() == 2).then(|| pair(&font, g[0].gid, g[0].adv as f32, g[1].gid)).flatten()
    };
    let (av, to, nn, oo) = (adj("AV"), adj("To"), adj("nn"), adj("oo"));
    // After the move, the nearest the two come in «AV» is still apart.
    let apart = {
        let g = font.shape_with("AV", &[(*b"kern", 0)]);
        match (profile(&font, g[0].gid), profile(&font, g[1].gid), av) {
            (Some(a), Some(b), Some(k)) => room(&a, g[0].adv as f32 + k, &b).is_some_and(|(_, near)| near >= HAIR - 1e-4),
            _ => false,
        }
    };
    let ok = av.is_some_and(|k| k < -0.02) && to.is_some_and(|k| k < -0.02) && nn.is_some_and(|k| k.abs() < 0.03) && oo.is_some_and(|k| k.abs() < 0.03) && apart && adj("A ").is_none();
    vec![(format!("interletraje óptico: «AV» {av:?} y «To» {to:?} se cierran, «nn» {nn:?} y «oo» {oo:?} quedan igual, las letras nunca se tocan ({apart}) y un espacio no cuenta"), ok)]
}
