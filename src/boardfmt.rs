//! Board (Tabla): the cells' number formats (number, currency, percentage, scientific, date and
//! time), conditional formatting (rules that tint or mark cells, colour scales and data bars),
//! what the chosen cells add up to, and CSV read and written. A cell's format lives in its own
//! look (`CellLook::num`), the rules in the table (`TableData::cond`); the cell's text stays what
//! was typed, so everything can be changed or taken away again.

use crate::formulas::Val;
use crate::model::{Rgba, TableData};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------
// Dates: spreadsheet serial numbers (1 is 1 January 1900; 25569 is 1 January 1970)

/// Days since 1970-01-01 of a civil date.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// The civil date (year, month, day) of a day since 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const EPOCH: i64 = 25569;

/// The serial number of a date (months and days past their range roll over, as in spreadsheets).
pub fn serial_of(y: i64, m: i64, d: i64) -> f64 {
    let m0 = m - 1;
    let y2 = y + m0.div_euclid(12);
    let m2 = m0.rem_euclid(12) + 1;
    (days_from_civil(y2, m2, 1) + (d - 1) + EPOCH) as f64
}

/// The date of a serial number (None outside the years 1900 to 9999).
pub fn civil_of(serial: f64) -> Option<(i64, i64, i64)> {
    let s = serial.floor();
    if !(1.0..=2_958_465.0).contains(&s) {
        return None;
    }
    Some(civil_from_days(s as i64 - EPOCH))
}

/// Day of the week of a serial number: 0 Sunday … 6 Saturday.
pub fn weekday_of(serial: f64) -> usize {
    (serial.floor() as i64 - 1).rem_euclid(7) as usize
}

/// Today's serial number (the computer's clock, UTC).
pub fn today_serial() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (secs / 86_400) as f64 + EPOCH as f64
}

/// Now: today's serial number with the time of day as its fraction.
pub fn now_serial() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    secs / 86_400.0 + EPOCH as f64
}

/// A date typed in a cell (31/12/2026, 31-12-2026 or 2026-12-31) as its serial number.
pub fn parse_date(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.len() < 6 || t.len() > 10 || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '/' | '-' | '.')) {
        return None;
    }
    if t.matches(['/', '-', '.']).count() != 2 {
        return None;
    }
    let days = crate::graph::parse_day(t)?;
    // A date that doesn't exist (31 February) isn't one.
    let (y, m, d) = civil_from_days(days);
    let back = t.split(['-', '/', '.']).filter_map(|p| p.trim().parse::<i64>().ok()).collect::<Vec<_>>();
    if !back.contains(&d) || !back.contains(&m) || !(1900..=9999).contains(&y) {
        return None;
    }
    Some((days + EPOCH) as f64)
}

pub const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const MONTHS_SHORT: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
pub const WEEKDAYS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];

// ---------------------------------------------------------------------------------------------
// Number formats

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum NumKind {
    #[default]
    General,
    Number,
    Currency,
    Percent,
    Scientific,
    Date,
    Time,
}

impl NumKind {
    pub const ALL: [NumKind; 7] = [NumKind::General, NumKind::Number, NumKind::Currency, NumKind::Percent, NumKind::Scientific, NumKind::Date, NumKind::Time];
    pub fn name(self) -> &'static str {
        match self {
            NumKind::General => "General",
            NumKind::Number => "Número",
            NumKind::Currency => "Moneda",
            NumKind::Percent => "Porcentaje",
            NumKind::Scientific => "Científico",
            NumKind::Date => "Fecha",
            NumKind::Time => "Hora",
        }
    }
    /// Whether the number of decimals matters to it.
    pub fn has_decimals(self) -> bool {
        matches!(self, NumKind::Number | NumKind::Currency | NumKind::Percent | NumKind::Scientific)
    }
}

/// How a negative number is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Negative {
    #[default]
    Minus,
    Red,
    Parens,
    RedParens,
}

impl Negative {
    pub const ALL: [Negative; 4] = [Negative::Minus, Negative::Red, Negative::Parens, Negative::RedParens];
    pub fn name(self) -> &'static str {
        match self {
            Negative::Minus => "-1.234",
            Negative::Red => "-1.234 en rojo",
            Negative::Parens => "(1.234)",
            Negative::RedParens => "(1.234) en rojo",
        }
    }
    pub fn red(self) -> bool {
        matches!(self, Negative::Red | Negative::RedParens)
    }
    pub fn parens(self) -> bool {
        matches!(self, Negative::Parens | Negative::RedParens)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DateStyle {
    #[default]
    Short,
    Dash,
    Iso,
    Abbrev,
    Long,
    Weekday,
    MonthYear,
    WithTime,
}

impl DateStyle {
    pub const ALL: [DateStyle; 8] = [DateStyle::Short, DateStyle::Dash, DateStyle::Iso, DateStyle::Abbrev, DateStyle::Long, DateStyle::Weekday, DateStyle::MonthYear, DateStyle::WithTime];
    /// The style shown on a sample date (31 December 2026, 14:30).
    pub fn sample(self) -> String {
        date_text(serial_of(2026, 12, 31) + 14.5 / 24.0, self)
    }
}

/// A cell's number format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NumFmt {
    pub kind: NumKind,
    pub decimals: u8,
    pub thousands: bool,
    /// Moneda: the symbol, and whether it goes before the number (else after, with a space).
    pub symbol: String,
    pub before: bool,
    pub negative: Negative,
    pub date: DateStyle,
}

impl Default for NumFmt {
    fn default() -> Self {
        NumFmt { kind: NumKind::General, decimals: 2, thousands: false, symbol: "€".into(), before: false, negative: Negative::Minus, date: DateStyle::Short }
    }
}

impl NumFmt {
    /// A kind with its usual settings.
    pub fn of(kind: NumKind) -> NumFmt {
        let mut f = NumFmt { kind, ..NumFmt::default() };
        match kind {
            NumKind::Number => f.thousands = true,
            NumKind::Currency => f.thousands = true,
            NumKind::Percent => f.decimals = 0,
            NumKind::Time => f.decimals = 0,
            _ => {}
        }
        f
    }
}

/// The currency symbols the format offers.
pub const SYMBOLS: [&str; 6] = ["€", "$", "£", "¥", "S/", "COP"];

fn sci(v: f64, dec: usize) -> String {
    let s = format!("{:.*e}", dec, v);
    let (m, e) = s.split_once('e').unwrap_or((s.as_str(), "0"));
    let e: i32 = e.parse().unwrap_or(0);
    format!("{}E{}{:02}", m.replace('.', ","), if e < 0 { '-' } else { '+' }, e.abs())
}

/// A date (and time, when it has one and the style shows it) as text.
pub fn date_text(serial: f64, style: DateStyle) -> String {
    let Some((y, m, d)) = civil_of(serial) else { return "#NUM!".into() };
    let (mi, di) = ((m - 1) as usize, d);
    match style {
        DateStyle::Short => format!("{di:02}/{m:02}/{y:04}"),
        DateStyle::Dash => format!("{di:02}-{m:02}-{y:04}"),
        DateStyle::Iso => format!("{y:04}-{m:02}-{di:02}"),
        DateStyle::Abbrev => format!("{di} {} {y}", MONTHS_SHORT[mi]),
        DateStyle::Long => format!("{di} de {} de {y}", MONTHS[mi]),
        DateStyle::Weekday => format!("{}, {di} de {} de {y}", WEEKDAYS[weekday_of(serial)], MONTHS[mi]),
        DateStyle::MonthYear => format!("{} de {y}", MONTHS[mi]),
        DateStyle::WithTime => format!("{di:02}/{m:02}/{y:04} {}", time_text(serial, 0)),
    }
}

/// The time of day of a serial number: hh:mm, or hh:mm:ss with `decimals` above 0.
pub fn time_text(serial: f64, decimals: u8) -> String {
    let frac = serial - serial.floor();
    let secs = (frac * 86_400.0).round() as i64 % 86_400;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if decimals > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}")
    }
}

/// A number as its format shows it.
pub fn format_value(v: f64, f: &NumFmt) -> String {
    if !v.is_finite() {
        return "#NUM!".into();
    }
    let dec = f.decimals.min(10) as usize;
    // The body from the number's size, then its sign: a minus or brackets.
    let signed = |v: f64, body: &dyn Fn(f64) -> String| -> String {
        let text = body(v.abs());
        let negative = v < 0.0 && text.chars().any(|c| c.is_ascii_digit() && c != '0');
        match (negative, f.negative.parens()) {
            (false, _) => text,
            (true, true) => format!("({text})"),
            (true, false) => format!("-{text}"),
        }
    };
    match f.kind {
        NumKind::General => crate::formulas::fmt_num(v),
        NumKind::Number => signed(v, &|a| crate::chart::plain(a, dec, f.thousands, false)),
        NumKind::Currency => signed(v, &|a| {
            let n = crate::chart::plain(a, dec, f.thousands, false);
            if f.before {
                format!("{}{n}", f.symbol)
            } else {
                format!("{n}\u{a0}{}", f.symbol)
            }
        }),
        NumKind::Percent => signed(v * 100.0, &|a| format!("{}\u{a0}%", crate::chart::plain(a, dec, f.thousands, false))),
        NumKind::Scientific => sci(v, dec),
        NumKind::Date => date_text(v, f.date),
        NumKind::Time => time_text(v, f.decimals),
    }
}

/// A format from a spreadsheet pattern (as TEXTO takes it): «0,00», «#.##0», «0%», «0,0%»,
/// «0,00E+00», «dd/mm/aaaa», «dd-mm-aaaa», «aaaa-mm-dd», «d de mmmm de aaaa», «hh:mm», «hh:mm:ss».
pub fn format_from_pattern(p: &str) -> NumFmt {
    let low = p.to_lowercase();
    let has = |s: &str| low.contains(s);
    let date = has("d") && (has("m") || has("a") || has("y")) && !has("e+");
    if date && (has("h") || has(":")) {
        return NumFmt { kind: NumKind::Date, date: DateStyle::WithTime, ..NumFmt::default() };
    }
    if date {
        let style = if has("dddd") {
            DateStyle::Weekday
        } else if has("mmmm") && has("d") && !has("dd") && has(" de ") {
            DateStyle::Long
        } else if has("mmmm") && !has("d") {
            DateStyle::MonthYear
        } else if has("mmm") {
            DateStyle::Abbrev
        } else if low.starts_with('a') || low.starts_with('y') {
            DateStyle::Iso
        } else if has("-") {
            DateStyle::Dash
        } else {
            DateStyle::Short
        };
        return NumFmt { kind: NumKind::Date, date: style, ..NumFmt::default() };
    }
    if has("h") || (has("mm") && has(":")) {
        return NumFmt { kind: NumKind::Time, decimals: if has("ss") { 1 } else { 0 }, ..NumFmt::default() };
    }
    let frac: usize = p.rsplit_once([',', '.']).map(|(_, f)| f.chars().take_while(|c| matches!(c, '0' | '#')).count()).unwrap_or(0);
    let thousands = p.contains("#.#") || p.contains("#,#");
    let kind = if has("e+") || has("e-") {
        NumKind::Scientific
    } else if p.trim_end().ends_with('%') {
        NumKind::Percent
    } else if has("€") || has("$") {
        NumKind::Currency
    } else {
        NumKind::Number
    };
    let symbol = if has("$") { "$" } else { "€" };
    NumFmt { kind, decimals: frac.min(10) as u8, thousands, symbol: symbol.into(), before: has("$") && !p.trim_end().ends_with('$'), ..NumFmt::default() }
}

/// A cell's number format (a merged cell's first one's), when it has one.
pub fn format_of(t: &TableData, r: usize, c: usize) -> Option<&NumFmt> {
    if t.cell_looks.is_empty() {
        return None;
    }
    let (ar, ac) = t.anchor(r, c);
    t.cell_look(ar, ac)?.num.as_ref().filter(|f| f.kind != NumKind::General)
}

/// What a cell with a number format shows: its number so formatted. None when it holds no number
/// (text, nothing, an error shows as it is).
pub fn formatted(t: &TableData, r: usize, c: usize, f: &NumFmt) -> Option<String> {
    let raw = t.cell(r, c);
    if raw.trim().is_empty() {
        return None;
    }
    match crate::formulas::value(t, r, c) {
        Ok(Val::Num(v)) => {
            // «50%» typed in a percentage cell is fifty percent, not fifty times that.
            let typed_percent = !raw.starts_with('=') && raw.trim_end().ends_with('%');
            let v = if f.kind == NumKind::Percent && typed_percent { v / 100.0 } else { v };
            Some(format_value(v, f))
        }
        Ok(Val::Text(s)) if matches!(f.kind, NumKind::Date) => parse_date(&s).map(|v| format_value(v, f)),
        _ => None,
    }
}

/// The number a cell holds (typed, a date, or what its formula computes); None for text and
/// empty cells.
pub fn cell_number(t: &TableData, r: usize, c: usize) -> Option<f64> {
    if r >= t.rows || c >= t.cols || t.cell(r, c).trim().is_empty() {
        return None;
    }
    match crate::formulas::value(t, r, c) {
        Ok(Val::Num(v)) if v.is_finite() => Some(v),
        Ok(Val::Text(s)) => parse_date(&s),
        _ => None,
    }
}

/// Dates and times from a formula that makes them (HOY, AHORA, FECHA…) show as such when the
/// cell has no format of its own.
pub fn auto_format(raw: &str) -> Option<NumFmt> {
    let f = raw.strip_prefix('=')?.trim_start().to_uppercase();
    let starts = |names: &[&str]| names.iter().any(|n| f.starts_with(n));
    if starts(&["AHORA(", "NOW("]) {
        Some(NumFmt { kind: NumKind::Date, date: DateStyle::WithTime, ..NumFmt::default() })
    } else if starts(&["HOY(", "TODAY(", "FECHA(", "DATE(", "FECHA.MES(", "EDATE(", "FIN.MES(", "EOMONTH("]) {
        Some(NumFmt { kind: NumKind::Date, ..NumFmt::default() })
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Conditional formatting

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CondKind {
    Greater(f64),
    GreaterEq(f64),
    Less(f64),
    LessEq(f64),
    Equal(f64),
    NotEqual(f64),
    Between(f64, f64),
    Contains(String),
    NotContains(String),
    BeginsWith(String),
    EndsWith(String),
    TextIs(String),
    Duplicates,
    Unique,
    Top(u32),
    Bottom(u32),
    AboveAverage,
    BelowAverage,
    Blank,
    NotBlank,
    Error,
    /// A colour scale: the lowest value's colour, the middle's (when there is one) and the highest's.
    Scale(Rgba, Option<Rgba>, Rgba),
    /// A bar in each cell as long as its value is large.
    Bars(Rgba),
}

impl CondKind {
    /// The kinds the list offers, with their names.
    pub fn menu() -> Vec<(&'static str, CondKind)> {
        vec![
            ("Mayor que", CondKind::Greater(0.0)),
            ("Mayor o igual que", CondKind::GreaterEq(0.0)),
            ("Menor que", CondKind::Less(0.0)),
            ("Menor o igual que", CondKind::LessEq(0.0)),
            ("Igual a", CondKind::Equal(0.0)),
            ("Distinto de", CondKind::NotEqual(0.0)),
            ("Entre", CondKind::Between(0.0, 100.0)),
            ("El texto contiene", CondKind::Contains(String::new())),
            ("El texto no contiene", CondKind::NotContains(String::new())),
            ("Empieza por", CondKind::BeginsWith(String::new())),
            ("Termina en", CondKind::EndsWith(String::new())),
            ("Texto igual a", CondKind::TextIs(String::new())),
            ("Valores repetidos", CondKind::Duplicates),
            ("Valores únicos", CondKind::Unique),
            ("Los mayores", CondKind::Top(3)),
            ("Los menores", CondKind::Bottom(3)),
            ("Por encima del promedio", CondKind::AboveAverage),
            ("Por debajo del promedio", CondKind::BelowAverage),
            ("Celdas vacías", CondKind::Blank),
            ("Celdas con algo", CondKind::NotBlank),
            ("Con error", CondKind::Error),
            ("Escala de dos colores", CondKind::Scale(Rgba::hex(0xFFFFFF), None, Rgba::hex(0x34C759))),
            ("Escala de tres colores", CondKind::Scale(Rgba::hex(0xFF453A), Some(Rgba::hex(0xFFD60A)), Rgba::hex(0x30D158))),
            ("Barras de datos", CondKind::Bars(Rgba::hex(0x64A8FF))),
        ]
    }
    /// The kind's name (without its values).
    pub fn name(&self) -> &'static str {
        let same = |a: &CondKind| std::mem::discriminant(a) == std::mem::discriminant(self);
        CondKind::menu().into_iter().find(|(_, k)| same(k)).map(|(n, _)| n).unwrap_or("Regla")
    }
    /// Whether it colours cells by value (scales and bars) rather than by a yes or no.
    pub fn by_value(&self) -> bool {
        matches!(self, CondKind::Scale(..) | CondKind::Bars(_))
    }
}

/// A rule: the cells it looks at (first row and column, last row and column), what it asks, and
/// what the cells that answer yes get: a fill, a text colour and bold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CondRule {
    pub range: [usize; 4],
    pub kind: CondKind,
    pub fill: Option<Rgba>,
    pub ink: Option<Rgba>,
    pub bold: bool,
}

impl Default for CondRule {
    fn default() -> Self {
        CondRule { range: [0, 0, 0, 0], kind: CondKind::Greater(0.0), fill: Some(Rgba::hex(0xFFD0CC)), ink: Some(Rgba::hex(0x9C1C12)), bold: false }
    }
}

impl CondRule {
    /// «B2:B20 · Mayor que 100»
    pub fn summary(&self) -> String {
        let [r0, c0, r1, c1] = self.range;
        let cells = if (r0, c0) == (r1, c1) { format!("{}{}", crate::formulas::col_name(c0), r0 + 1) } else { format!("{}{}:{}{}", crate::formulas::col_name(c0), r0 + 1, crate::formulas::col_name(c1), r1 + 1) };
        let n = |v: f64| crate::formulas::fmt_num(v);
        let what = match &self.kind {
            CondKind::Greater(v) => format!("mayor que {}", n(*v)),
            CondKind::GreaterEq(v) => format!("mayor o igual que {}", n(*v)),
            CondKind::Less(v) => format!("menor que {}", n(*v)),
            CondKind::LessEq(v) => format!("menor o igual que {}", n(*v)),
            CondKind::Equal(v) => format!("igual a {}", n(*v)),
            CondKind::NotEqual(v) => format!("distinto de {}", n(*v)),
            CondKind::Between(a, b) => format!("entre {} y {}", n(*a), n(*b)),
            CondKind::Contains(s) => format!("contiene «{s}»"),
            CondKind::NotContains(s) => format!("no contiene «{s}»"),
            CondKind::BeginsWith(s) => format!("empieza por «{s}»"),
            CondKind::EndsWith(s) => format!("termina en «{s}»"),
            CondKind::TextIs(s) => format!("es «{s}»"),
            CondKind::Top(k) => format!("los {k} mayores"),
            CondKind::Bottom(k) => format!("los {k} menores"),
            other => other.name().to_lowercase(),
        };
        format!("{cells} · {what}")
    }
}

/// What the rules do to one cell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effect {
    pub fill: Option<Rgba>,
    pub ink: Option<Rgba>,
    pub bold: bool,
    /// A data bar: how much of the cell it fills (0 to 1) and its colour.
    pub bar: Option<(f64, Rgba)>,
}

struct State {
    rule: CondRule,
    /// The numbers and the texts of the range, row by row.
    nums: Vec<Option<f64>>,
    texts: Vec<String>,
    cols: usize,
    min: f64,
    max: f64,
    avg: f64,
    sorted: Vec<f64>,
    seen: HashMap<String, usize>,
}

/// The rules ready to ask about cells (their ranges read once).
pub struct Fx {
    states: Vec<State>,
}

/// Reads the ranges of a table's rules.
pub fn prepare(t: &TableData) -> Fx {
    let mut states = vec![];
    for rule in &t.cond {
        let [r0, c0, r1, c1] = rule.range;
        if r0 > r1 || c0 > c1 || r0 >= t.rows || c0 >= t.cols {
            continue;
        }
        let (r1, c1) = (r1.min(t.rows - 1), c1.min(t.cols - 1));
        let cols = c1 - c0 + 1;
        let mut nums = vec![];
        let mut texts = vec![];
        for r in r0..=r1 {
            for c in c0..=c1 {
                nums.push(if t.covered(r, c) { None } else { cell_number(t, r, c) });
                texts.push(if t.covered(r, c) { String::new() } else { t.display(r, c) });
            }
        }
        let vals: Vec<f64> = nums.iter().flatten().copied().collect();
        let (min, max) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(*v), a.1.max(*v)));
        let avg = if vals.is_empty() { 0.0 } else { vals.iter().sum::<f64>() / vals.len() as f64 };
        let mut sorted = vals.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mut seen: HashMap<String, usize> = HashMap::new();
        for s in &texts {
            if !s.trim().is_empty() {
                *seen.entry(s.trim().to_lowercase()).or_default() += 1;
            }
        }
        states.push(State { rule: CondRule { range: [r0, c0, r1, c1], ..rule.clone() }, nums, texts, cols, min, max, avg, sorted, seen });
    }
    Fx { states }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

impl Fx {
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
    /// What the rules do to the cell at (r, c): the first rule that sets a thing wins it.
    pub fn effect(&self, r: usize, c: usize) -> Effect {
        let mut e = Effect::default();
        for s in &self.states {
            let [r0, c0, r1, c1] = s.rule.range;
            if r < r0 || r > r1 || c < c0 || c > c1 {
                continue;
            }
            let i = (r - r0) * s.cols + (c - c0);
            let (num, text) = (s.nums[i], s.texts[i].as_str());
            let low = text.trim().to_lowercase();
            let yes = match &s.rule.kind {
                CondKind::Greater(v) => num.is_some_and(|n| n > *v),
                CondKind::GreaterEq(v) => num.is_some_and(|n| n >= *v),
                CondKind::Less(v) => num.is_some_and(|n| n < *v),
                CondKind::LessEq(v) => num.is_some_and(|n| n <= *v),
                CondKind::Equal(v) => num.is_some_and(|n| (n - *v).abs() < 1e-9),
                CondKind::NotEqual(v) => num.is_some_and(|n| (n - *v).abs() >= 1e-9),
                CondKind::Between(a, b) => num.is_some_and(|n| n >= a.min(*b) && n <= a.max(*b)),
                CondKind::Contains(x) => !x.is_empty() && low.contains(&x.to_lowercase()),
                CondKind::NotContains(x) => !x.is_empty() && !low.is_empty() && !low.contains(&x.to_lowercase()),
                CondKind::BeginsWith(x) => !x.is_empty() && low.starts_with(&x.to_lowercase()),
                CondKind::EndsWith(x) => !x.is_empty() && low.ends_with(&x.to_lowercase()),
                CondKind::TextIs(x) => !x.is_empty() && low == x.trim().to_lowercase(),
                CondKind::Duplicates => !low.is_empty() && s.seen.get(&low).copied().unwrap_or(0) > 1,
                CondKind::Unique => !low.is_empty() && s.seen.get(&low).copied().unwrap_or(0) == 1,
                CondKind::Top(k) => num.is_some_and(|n| {
                    let k = (*k as usize).clamp(1, s.sorted.len().max(1));
                    s.sorted.len() >= k && n >= s.sorted[s.sorted.len() - k]
                }),
                CondKind::Bottom(k) => num.is_some_and(|n| {
                    let k = (*k as usize).clamp(1, s.sorted.len().max(1));
                    s.sorted.len() >= k && n <= s.sorted[k - 1]
                }),
                CondKind::AboveAverage => num.is_some_and(|n| n > s.avg),
                CondKind::BelowAverage => num.is_some_and(|n| n < s.avg),
                CondKind::Blank => text.trim().is_empty(),
                CondKind::NotBlank => !text.trim().is_empty(),
                CondKind::Error => text.starts_with('#') && text.ends_with(['!', '?']),
                CondKind::Scale(lo, mid, hi) => {
                    if let Some(n) = num {
                        let u = if s.max > s.min { ((n - s.min) / (s.max - s.min)) as f32 } else { 0.0 };
                        let col = match mid {
                            Some(m) if u < 0.5 => mix(*lo, *m, u * 2.0),
                            Some(m) => mix(*m, *hi, (u - 0.5) * 2.0),
                            None => mix(*lo, *hi, u),
                        };
                        if e.fill.is_none() {
                            e.fill = Some(col);
                        }
                    }
                    false
                }
                CondKind::Bars(col) => {
                    if let (Some(n), None) = (num, e.bar) {
                        let u = if s.max > s.min { (n - s.min) / (s.max - s.min) } else { 1.0 };
                        e.bar = Some((0.1 + 0.9 * u, *col));
                    }
                    false
                }
            };
            if yes {
                if e.fill.is_none() {
                    e.fill = s.rule.fill;
                }
                if e.ink.is_none() {
                    e.ink = s.rule.ink;
                }
                e.bold |= s.rule.bold;
            }
        }
        e
    }
}

/// A cell's text style after its number format and the rules: (style, colour).
pub fn text_look(t: &TableData, fx: &Fx, r: usize, c: usize, text: &str, style: String, color: Rgba) -> (String, Rgba) {
    let (mut style, mut color) = (style, color);
    if let Some(f) = format_of(t, r, c) {
        if f.negative.red() && (text.starts_with('-') || text.starts_with('(')) && matches!(f.kind, NumKind::Number | NumKind::Currency | NumKind::Percent | NumKind::Scientific) {
            color = Rgba::hex(0xD93B30);
        }
    }
    if !fx.is_empty() {
        let e = fx.effect(r, c);
        if let Some(i) = e.ink {
            color = i;
        }
        if e.bold && !style.contains("Bold") {
            style = "Bold".into();
        }
    }
    (style, color)
}

/// The rules after rows or columns were added (`delta` 1) or taken away (−1) at `at`.
pub fn shift_cond(rules: &mut Vec<CondRule>, rows: bool, at: usize, delta: i32) {
    for r in rules.iter_mut() {
        let (a, b) = if rows { (r.range[0], r.range[2]) } else { (r.range[1], r.range[3]) };
        let (mut na, mut nb) = (a, b);
        if delta > 0 {
            if a >= at {
                na += 1;
                nb += 1;
            } else if b >= at {
                nb += 1;
            }
        } else if b >= at {
            if a > at {
                na -= 1;
                nb -= 1;
            } else if a == b {
                // Its only row or column is gone: the rule is.
                na = usize::MAX;
            } else {
                nb -= 1;
            }
        }
        if rows {
            r.range[0] = na;
            r.range[2] = nb;
        } else {
            r.range[1] = na;
            r.range[3] = nb;
        }
    }
    rules.retain(|r| r.range[0] != usize::MAX && r.range[1] != usize::MAX);
}

/// The rules of a table cut into a part (`map` gives each new row its row in the whole): each
/// rule's rows that went into the part, in runs.
pub fn rules_for_part(rules: &[CondRule], map: &[usize]) -> Vec<CondRule> {
    let mut out = vec![];
    for rule in rules {
        let [r0, c0, r1, c1] = rule.range;
        let mut run: Option<(usize, usize)> = None;
        for (i, old) in map.iter().enumerate() {
            if *old >= r0 && *old <= r1 {
                run = Some(match run {
                    Some((a, _)) => (a, i),
                    None => (i, i),
                });
            } else if let Some((a, b)) = run.take() {
                out.push(CondRule { range: [a, c0, b, c1], ..rule.clone() });
            }
        }
        if let Some((a, b)) = run {
            out.push(CondRule { range: [a, c0, b, c1], ..rule.clone() });
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// What the chosen cells add up to

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Cells with something in them.
    pub filled: usize,
    /// Of those, the ones with a number.
    pub numbers: usize,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

impl Stats {
    pub fn average(&self) -> Option<f64> {
        (self.numbers > 0).then(|| self.sum / self.numbers as f64)
    }
}

/// The cells of a range, counted and added up.
pub fn stats(t: &TableData, r0: usize, c0: usize, r1: usize, c1: usize) -> Stats {
    let mut s = Stats { min: f64::INFINITY, max: f64::NEG_INFINITY, ..Default::default() };
    for r in r0..=r1.min(t.rows.saturating_sub(1)) {
        for c in c0..=c1.min(t.cols.saturating_sub(1)) {
            if t.covered(r, c) || t.cell(r, c).trim().is_empty() {
                continue;
            }
            s.filled += 1;
            if let Some(v) = cell_number(t, r, c) {
                s.numbers += 1;
                s.sum += v;
                s.min = s.min.min(v);
                s.max = s.max.max(v);
            }
        }
    }
    if s.numbers == 0 {
        s.min = 0.0;
        s.max = 0.0;
    }
    s
}

/// «=SUMA(B2:B9)» for the cell under a range of numbers, or beside it when it is one row: the
/// cell it goes in, and the formula (None when there is no room).
pub fn autosum(t: &TableData, r0: usize, c0: usize, r1: usize, c1: usize) -> Option<(usize, usize, String)> {
    let rng = |a: usize, b: usize, c: usize, d: usize| format!("{}{}:{}{}", crate::formulas::col_name(b), a + 1, crate::formulas::col_name(d), c + 1);
    if r1 > r0 || c1 == c0 {
        // A column (or several): the sum under its last cell.
        if r1 + 1 < t.rows {
            return Some((r1 + 1, c0, format!("=SUMA({})", rng(r0, c0, r1, c0))));
        }
        None
    } else if c1 + 1 < t.cols {
        Some((r0, c1 + 1, format!("=SUMA({})", rng(r0, c0, r0, c1))))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// CSV

/// A CSV or TSV text as rows of fields: its separator (; , or a tab) found from its first line,
/// quotes with doubled quotes inside, line breaks inside quotes.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let count = |ch: char| {
        let mut quoted = false;
        let mut n = 0;
        for c in first.chars() {
            if c == '"' {
                quoted = !quoted;
            } else if c == ch && !quoted {
                n += 1;
            }
        }
        n
    };
    let sep = [';', '\t', ','].into_iter().max_by_key(|c| (count(*c), *c == ';')).filter(|c| count(*c) > 0).unwrap_or(',');
    let mut rows: Vec<Vec<String>> = vec![];
    let (mut row, mut field) = (vec![], String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut any = false;
    while let Some(ch) = chars.next() {
        any = true;
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => quoted = true,
            c if c == sep => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if any && (!field.is_empty() || !row.is_empty()) {
        row.push(field);
        rows.push(row);
    }
    // Rows with nothing in them at the end go; short rows are filled out.
    while rows.last().is_some_and(|r| r.iter().all(|f| f.trim().is_empty())) {
        rows.pop();
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    for r in &mut rows {
        r.resize(cols, String::new());
    }
    rows
}

/// A table as CSV text: what its cells show (formulas as their results), fields with the
/// separator, quotes or line breaks quoted.
pub fn to_csv(t: &TableData, sep: char) -> String {
    let field = |s: String| {
        if s.contains(sep) || s.contains('"') || s.contains('\n') || s.contains('\r') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s
        }
    };
    (0..t.rows).map(|r| (0..t.cols).map(|c| field(t.display(r, c))).collect::<Vec<_>>().join(&sep.to_string())).collect::<Vec<_>>().join("\n") + "\n"
}

/// A new table from rows of text (the first row a header), as wide as its columns want.
pub fn table_from_rows(rows: &[Vec<String>]) -> Option<TableData> {
    let cols = rows.iter().map(|r| r.len()).max().filter(|c| *c > 0)?;
    let n = rows.len().clamp(1, 1000);
    let cols = cols.min(50);
    let longest = |c: usize| rows.iter().take(200).filter_map(|r| r.get(c)).map(|s| s.chars().count()).max().unwrap_or(4);
    let widths: Vec<f64> = (0..cols).map(|c| (longest(c) as f64 * 6.2 + 14.0).clamp(46.0, 220.0)).collect();
    let mut t = TableData::new(widths.iter().sum(), n as f64 * 22.0, n, cols);
    t.set_col_widths(&widths);
    for (r, row) in rows.iter().take(n).enumerate() {
        for c in 0..cols {
            t.set_cell(r, c, row.get(c).map(|s| s.as_str()).unwrap_or(""));
        }
    }
    t.header = true;
    t.heads = 1;
    crate::tablemode::TABLE_STYLES[0].apply(&mut t);
    Some(t)
}

/// Pastes rows of text into a table from a cell, growing it when they don't fit; the cells
/// changed (rows, columns).
pub fn paste_rows(t: &mut TableData, at: (usize, usize), rows: &[Vec<String>]) -> (usize, usize) {
    let need_rows = at.0 + rows.len();
    let need_cols = at.1 + rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let (w0, h0) = (t.w, t.h);
    while t.rows < need_rows.min(1000) {
        t.insert_row(t.rows);
    }
    while t.cols < need_cols.min(50) {
        t.insert_col(t.cols);
    }
    t.keep_box(w0, h0);
    for (i, row) in rows.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            t.set_cell(at.0 + i, at.1 + j, v);
        }
    }
    (rows.len(), rows.iter().map(|r| r.len()).max().unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Self-test

fn demo_table() -> TableData {
    let mut t = TableData::new(300.0, 120.0, 5, 3);
    for (r, row) in [["Producto", "Precio", "Fecha"], ["Café", "1234,5", "15/03/2026"], ["Té", "-20", "01/12/2026"], ["Mate", "0,5", "28/02/2024"], ["Total", "=SUMA(B2:B4)", ""]].iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            t.set_cell(r, c, v);
        }
    }
    t
}

pub fn self_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut check = |name: &str, ok: bool| out.push((name.to_string(), ok));
    // Dates both ways.
    let s = serial_of(2026, 12, 31);
    check("Tabla: fechas, serie de 31/12/2026 y de vuelta", civil_of(s) == Some((2026, 12, 31)) && (serial_of(1970, 1, 1) - 25569.0).abs() < 1e-9 && weekday_of(serial_of(2026, 12, 31)) == 4 && parse_date("31/12/2026") == Some(s) && parse_date("2026-12-31") == Some(s) && parse_date("31/02/2026").is_none() && parse_date("12,5").is_none());
    // Formats.
    let money = NumFmt::of(NumKind::Currency);
    let pct = NumFmt::of(NumKind::Percent);
    let sci_f = NumFmt::of(NumKind::Scientific);
    let neg = NumFmt { negative: Negative::RedParens, ..NumFmt::of(NumKind::Number) };
    check(
        "Tabla: formatos de número (moneda, porcentaje, científico, negativos)",
        format_value(1234.5, &money) == "1.234,50\u{a0}€" && format_value(0.256, &pct) == "26\u{a0}%" && format_value(12345.678, &sci_f) == "1,23E+04" && format_value(-1234.5, &neg) == "(1.234,50)" && format_value(-0.001, &NumFmt::of(NumKind::Number)) == "0,00" && format_value(1234.5, &NumFmt { before: true, symbol: "$".into(), ..money.clone() }) == "$1.234,50",
    );
    check("Tabla: formatos de fecha y hora", date_text(s, DateStyle::Short) == "31/12/2026" && date_text(s, DateStyle::Long) == "31 de diciembre de 2026" && date_text(s, DateStyle::Abbrev) == "31 dic 2026" && date_text(s, DateStyle::Weekday) == "jueves, 31 de diciembre de 2026" && time_text(0.75, 0) == "18:00" && time_text(0.5 + 1.0 / 86400.0, 1) == "12:00:01");
    check("Tabla: patrones de TEXTO", format_from_pattern("0,00").decimals == 2 && format_from_pattern("0%").kind == NumKind::Percent && format_from_pattern("dd/mm/aaaa").date == DateStyle::Short && format_from_pattern("aaaa-mm-dd").date == DateStyle::Iso && format_from_pattern("#.##0,00").thousands);
    // A format in a cell shows through `display`; sorting and formulas still see the number.
    let mut t = demo_table();
    t.look_mut(1, 1).num = Some(money.clone());
    t.look_mut(1, 2).num = Some(NumFmt::of(NumKind::Date));
    t.look_mut(2, 2).num = Some(NumFmt { date: DateStyle::Long, ..NumFmt::of(NumKind::Date) });
    t.look_mut(2, 1).num = Some(NumFmt { negative: Negative::Red, ..NumFmt::of(NumKind::Number) });
    check(
        "Tabla: la celda muestra su formato y conserva su número",
        t.display(1, 1) == "1.234,50\u{a0}€" && t.display(1, 2) == "15/03/2026" && t.display(2, 2) == "1 de diciembre de 2026" && t.display(2, 1) == "-20,00" && t.cell(1, 1) == "1234,5" && cell_number(&t, 1, 1) == Some(1234.5) && t.display(4, 1) == "1215" && cell_number(&t, 1, 2) == Some(serial_of(2026, 3, 15)),
    );
    // Rules.
    let mut r = demo_table();
    r.cond.push(CondRule { range: [1, 1, 3, 1], kind: CondKind::Greater(1.0), fill: Some(Rgba::hex(0xFF0000)), ink: None, bold: true });
    r.cond.push(CondRule { range: [1, 1, 3, 1], kind: CondKind::Scale(Rgba::hex(0x000000), None, Rgba::hex(0xFFFFFF)), fill: None, ink: None, bold: false });
    r.cond.push(CondRule { range: [1, 0, 3, 0], kind: CondKind::Contains("é".into()), fill: Some(Rgba::hex(0x00FF00)), ink: None, bold: false });
    let fx = prepare(&r);
    let (e1, e2, e3) = (fx.effect(1, 1), fx.effect(2, 1), fx.effect(2, 0));
    check(
        "Tabla: formato condicional (regla, escala y texto)",
        e1.fill == Some(Rgba::hex(0xFF0000)) && e1.bold && e2.fill.is_some() && e2.fill != Some(Rgba::hex(0xFF0000)) && !e2.bold && e3.fill == Some(Rgba::hex(0x00FF00)) && fx.effect(4, 1) == Effect::default(),
    );
    let mut bars = demo_table();
    bars.cond.push(CondRule { range: [1, 1, 3, 1], kind: CondKind::Bars(Rgba::hex(0x0000FF)), ..Default::default() });
    let fb = prepare(&bars);
    let (b1, b2) = (fb.effect(1, 1).bar, fb.effect(2, 1).bar);
    check("Tabla: barras de datos más largas cuanto mayor el valor", matches!((b1, b2), (Some((a, _)), Some((b, _))) if a > b && a <= 1.0 && b >= 0.1));
    let plan = crate::tables::plan(&r, &crate::text::FontDb::quick());
    check("Tabla: lo condicional llega al dibujo de la tabla", plan.fills.iter().any(|(_, c)| *c == Rgba::hex(0xFF0000)) && plan.fills.iter().any(|(_, c)| *c == Rgba::hex(0x00FF00)));
    // Rules follow rows and columns.
    let mut rules = vec![CondRule { range: [2, 1, 4, 1], ..Default::default() }, CondRule { range: [3, 0, 3, 0], ..Default::default() }];
    shift_cond(&mut rules, true, 1, 1);
    let grown = rules[0].range == [3, 1, 5, 1] && rules[1].range == [4, 0, 4, 0];
    shift_cond(&mut rules, true, 4, -1);
    check("Tabla: las reglas siguen a las filas al insertar y borrar", grown && rules.len() == 1 && rules[0].range == [3, 1, 4, 1]);
    let part = rules_for_part(&[CondRule { range: [1, 0, 6, 1], ..Default::default() }], &[0, 4, 5]);
    check("Tabla: las reglas pasan a las partes de una tabla que sigue", part.len() == 1 && part[0].range == [1, 0, 2, 1]);
    // Statistics and the sum.
    let st = stats(&demo_table(), 1, 1, 3, 1);
    let sum = autosum(&demo_table(), 1, 1, 3, 1);
    check("Tabla: resumen de las celdas elegidas y autosuma", st.numbers == 3 && (st.sum - 1215.0).abs() < 1e-9 && st.min == -20.0 && st.max == 1234.5 && sum == Some((4, 1, "=SUMA(B2:B4)".to_string())));
    // CSV.
    let rows = parse_csv("\u{feff}Nombre;Nota\n\"Ana; la \"\"mejor\"\"\";9,5\nLuis;7\n\n");
    let csv = to_csv(&demo_table(), ';');
    let back = parse_csv(&csv);
    check(
        "Tabla: CSV leído (separador, comillas) y escrito",
        rows.len() == 3 && rows[1][0] == "Ana; la \"mejor\"" && rows[1][1] == "9,5" && rows[2][1] == "7" && back.len() == 5 && back[4][1] == "1215" && parse_csv("a,b\n1,2")[1][1] == "2" && parse_csv("a\tb\n1\t2")[0][1] == "b",
    );
    let made = table_from_rows(&rows);
    check("Tabla: una tabla nueva desde CSV", made.as_ref().is_some_and(|t| t.rows == 3 && t.cols == 2 && t.cell(2, 0) == "Luis" && t.header));
    out
}
