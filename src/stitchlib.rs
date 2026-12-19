//! Stitch's libraries (2026-12-16): the thread charts machines use (Brother's and Janome's
//! colour numbers), a name for any colour, and the hoops.

use crate::model::Rgba;

/// A thread chart: the colours a machine knows by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThreadChart {
    #[default]
    Brother,
    Janome,
    /// No chart: the colours as they are.
    None,
}

impl ThreadChart {
    pub const ALL: [ThreadChart; 3] = [ThreadChart::Brother, ThreadChart::Janome, ThreadChart::None];
    pub fn name(self) -> &'static str {
        match self {
            ThreadChart::Brother => "Brother (PES, PEC)",
            ThreadChart::Janome => "Janome (JEF)",
            ThreadChart::None => "Sin carta",
        }
    }
    /// The word before a thread's number.
    pub fn maker(self) -> &'static str {
        match self {
            ThreadChart::Brother => "Brother",
            ThreadChart::Janome => "Janome",
            ThreadChart::None => "",
        }
    }
    /// The chart's colours by number (the first of the list is not a thread), and the numbers
    /// that are real threads.
    fn table(self) -> (&'static [u32], std::ops::RangeInclusive<usize>) {
        match self {
            ThreadChart::Brother => (&crate::stitch::PEC_THREADS[..], 1..=crate::stitch::PEC_LAST),
            ThreadChart::Janome => (&crate::stitch::JEF_THREADS[..], 1..=crate::stitch::JEF_LAST),
            ThreadChart::None => (&[0u32; 0][..], 1..=0),
        }
    }
    /// The thread nearest to `c`: its number and its colour.
    pub fn nearest(self, c: Rgba) -> Option<(usize, Rgba)> {
        let (t, range) = self.table();
        let lab = to_lab(c);
        range.filter(|i| *i < t.len()).map(|i| (i, Rgba::hex(t[i]))).min_by(|a, b| delta(lab, to_lab(a.1)).partial_cmp(&delta(lab, to_lab(b.1))).unwrap_or(std::cmp::Ordering::Equal))
    }
    /// How different `c` is from that thread (CIE76, 0 the same; around 10 a difference you
    /// see side by side).
    pub fn distance(c: Rgba, thread: Rgba) -> f64 {
        delta(to_lab(c), to_lab(thread))
    }
}

/// A colour in CIE L*a*b* (D65).
fn to_lab(c: Rgba) -> [f64; 3] {
    let lin = |v: f32| {
        let v = v as f64;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn delta(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A colour's name in Spanish, from its hue, how much colour it has and how light it is.
pub fn color_name(c: Rgba) -> String {
    let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d < 1e-9 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-9) };
    let h = if d < 1e-9 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if l < 0.1 {
        return "Negro".into();
    }
    if l > 0.94 && s < 0.5 {
        return "Blanco".into();
    }
    if s < 0.1 {
        return if l < 0.3 {
            "Gris oscuro"
        } else if l < 0.62 {
            "Gris"
        } else if l < 0.86 {
            "Gris claro"
        } else {
            "Blanco roto"
        }
        .into();
    }
    // Browns and beiges are dark or pale oranges and yellows.
    if (15.0..65.0).contains(&h) && l < 0.42 {
        return if l < 0.22 { "Marrón oscuro" } else { "Marrón" }.into();
    }
    if (15.0..50.0).contains(&h) && s < 0.5 && l >= 0.5 {
        return if l > 0.8 { "Crema" } else { "Beige" }.into();
    }
    let base = match h {
        h if !(10.0..350.0).contains(&h) => "Rojo",
        h if h < 40.0 => "Naranja",
        h if h < 62.0 => "Amarillo",
        h if h < 85.0 => "Verde lima",
        h if h < 150.0 => "Verde",
        h if h < 180.0 => "Verde azulado",
        h if h < 200.0 => "Turquesa",
        // Sky blue only when it is light; a deep blue of that hue is just blue.
        h if h < 215.0 => {
            if l > 0.55 {
                "Azul cielo"
            } else {
                "Azul"
            }
        }
        h if h < 255.0 => "Azul",
        h if h < 285.0 => "Violeta",
        h if h < 322.0 => "Magenta",
        _ => "Rosa",
    };
    // A pale red or magenta is pink.
    if matches!(base, "Rojo" | "Magenta") && l > 0.7 {
        return if l > 0.85 { "Rosa claro" } else { "Rosa" }.into();
    }
    if l < 0.28 {
        format!("{base} oscuro")
    } else if l > 0.78 {
        format!("{base} claro")
    } else {
        base.into()
    }
}

/// The hoops in the list: group name, then (width, height) in millimetres.
pub const HOOPS: &[(&str, &[(f64, f64)])] = &[
    ("Cuadrados", &[(50.0, 50.0), (80.0, 80.0), (100.0, 100.0), (130.0, 130.0), (150.0, 150.0), (180.0, 180.0), (200.0, 200.0), (260.0, 260.0), (400.0, 400.0)]),
    ("Apaisados", &[(180.0, 130.0), (240.0, 150.0), (260.0, 160.0), (300.0, 200.0), (360.0, 200.0)]),
    ("Verticales", &[(130.0, 180.0), (160.0, 260.0), (200.0, 300.0)]),
];

/// A hoop's size as the list shows it: millimetres, and inches when it is a round number.
pub fn hoop_label(w: f64, h: f64) -> String {
    let inch = |mm: f64| mm / 25.4;
    let (iw, ih) = (inch(w), inch(h));
    let round = |v: f64| (v * 2.0).round() / 2.0;
    if (round(iw) - iw).abs() < 0.12 && (round(ih) - ih).abs() < 0.12 {
        format!("{} × {} mm ({} × {} in)", w.round(), h.round(), fmt_in(round(iw)), fmt_in(round(ih)))
    } else {
        format!("{} × {} mm", w.round(), h.round())
    }
}

fn fmt_in(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

/// The smallest hoop of the list the design (`w` × `h` mm) fits in with `margin` mm all round;
/// the hoop may be turned on its side.
pub fn hoop_for(w: f64, h: f64, margin: f64) -> Option<(f64, f64)> {
    let (nw, nh) = (w + 2.0 * margin, h + 2.0 * margin);
    let mut best: Option<(f64, f64)> = None;
    for (_, list) in HOOPS {
        for &(hw, hh) in *list {
            for (a, b) in [(hw, hh), (hh, hw)] {
                if a >= nw && b >= nh && best.is_none_or(|(bw, bh)| a * b < bw * bh) {
                    best = Some((a, b));
                }
            }
        }
    }
    best
}
