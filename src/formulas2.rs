//! The later functions of Tabla's formulas, in Spanish or English as spreadsheets have them:
//! statistics (MEDIANA, MODA, DESVEST, K.ESIMO.MAYOR), those that look at a criterion
//! (CONTAR.SI, SUMAR.SI, PROMEDIO.SI and their CONJUNTO forms), lookups (BUSCARV, BUSCARH,
//! INDICE, COINCIDIR, ELEGIR), text (IZQUIERDA, DERECHA, EXTRAE, MAYUSC, TEXTO, SUSTITUIR…),
//! dates (HOY, AHORA, FECHA, AÑO, MES, DIA, DIAS, DIASEM, FECHA.MES, SIFECHA…), logic (NO,
//! SI.ERROR, ESNUMERO…), rounding and maths (REDONDEAR.MAS, TECHO, LOG, SENO, FACT…) and loans
//! (PAGO, VA, VF). The first functions (SUMA, SI, REDONDEAR…) are in formulas.rs.

use crate::boardfmt::{civil_of, format_from_pattern, format_value, now_serial, parse_date, serial_of, today_serial, weekday_of};
use crate::formulas::{nums, one, Arg, Val};

const ERR_VALUE: &str = "#VALOR!";
const ERR_NUM: &str = "#NUM!";
const ERR_NA: &str = "#N/D";

fn bad<T>() -> Result<T, String> {
    Err(ERR_VALUE.to_string())
}

/// Whether a value is an error's text.
fn is_error(v: &Val) -> bool {
    matches!(v, Val::Text(s) if s.starts_with('#') && s.ends_with(['!', '?']) || s == ERR_NA)
}

/// The values of an argument and how many columns they have.
fn range(args: &[Arg], i: usize) -> Result<(Vec<Val>, usize), String> {
    match args.get(i) {
        Some(Arg::Many(v, c)) => Ok((v.clone(), (*c).max(1))),
        Some(Arg::One(v)) => Ok((vec![v.clone()], 1)),
        None => bad(),
    }
}

fn number(args: &[Arg], i: usize) -> Result<f64, String> {
    one(args, i)?.num()
}

fn number_or(args: &[Arg], i: usize, default: f64) -> Result<f64, String> {
    if i < args.len() {
        number(args, i)
    } else {
        Ok(default)
    }
}

fn text_of(args: &[Arg], i: usize) -> Result<String, String> {
    Ok(one(args, i)?.text())
}

/// A number from a value in a range (a number, or a number typed or a date).
fn as_num(v: &Val) -> Option<f64> {
    match v {
        Val::Num(x) => Some(*x),
        Val::Text(s) => crate::chart::parse_number(s).or_else(|| parse_date(s)),
        Val::Bool(_) => None,
    }
}

/// Whether `pattern` (with * for any text and ? for one letter) is all of `text`, whatever the case.
fn glob(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => (0..=t.len()).any(|k| go(&p[1..], &t[k..])),
            Some('?') => !t.is_empty() && go(&p[1..], &t[1..]),
            Some(c) => t.first() == Some(c) && go(&p[1..], &t[1..]),
        }
    }
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    go(&p, &t)
}

/// What a criterion asks of a value: «>5», «<=10», «<>x», «Ana», «A*», a number or a date.
fn criterion(c: &Val) -> Box<dyn Fn(&Val) -> bool> {
    let (op, operand): (String, Val) = match c {
        Val::Text(t) => {
            let t = t.trim();
            let (op, rest) = ["<=", ">=", "<>", "<", ">", "="].iter().find_map(|o| t.strip_prefix(o).map(|r| (*o, r.trim()))).unwrap_or(("=", t));
            let operand = match crate::chart::parse_number(rest).or_else(|| parse_date(rest)) {
                Some(n) if !rest.is_empty() => Val::Num(n),
                _ => Val::Text(rest.to_string()),
            };
            (op.to_string(), operand)
        }
        other => ("=".to_string(), other.clone()),
    };
    Box::new(move |v: &Val| match &operand {
        Val::Num(n) => match as_num(v) {
            Some(x) if !matches!(v, Val::Text(s) if s.trim().is_empty()) => match op.as_str() {
                "=" => (x - n).abs() < 1e-9,
                "<>" => (x - n).abs() >= 1e-9,
                ">" => x > *n,
                ">=" => x >= *n,
                "<" => x < *n,
                _ => x <= *n,
            },
            _ => op == "<>",
        },
        Val::Text(s) => {
            let x = v.text();
            match op.as_str() {
                "=" => glob(s, &x),
                "<>" => !glob(s, &x),
                ">" => x.to_lowercase() > s.to_lowercase(),
                ">=" => x.to_lowercase() >= s.to_lowercase(),
                "<" => x.to_lowercase() < s.to_lowercase(),
                _ => x.to_lowercase() <= s.to_lowercase(),
            }
        }
        Val::Bool(b) => matches!(v, Val::Bool(x) if x == b),
    })
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

fn variance(v: &[f64], sample: bool) -> Option<f64> {
    let n = v.len();
    if n < if sample { 2 } else { 1 } {
        return None;
    }
    let mean = v.iter().sum::<f64>() / n as f64;
    let ss: f64 = v.iter().map(|x| (x - mean).powi(2)).sum();
    Some(ss / if sample { n - 1 } else { n } as f64)
}

fn round_to(v: f64, digits: f64, how: u8) -> f64 {
    let m = 10f64.powi(digits.clamp(-15.0, 15.0) as i32);
    // A product like 2,13 × 100 = 213,00000000000003 is 213.
    let x = (v * m * 1e9).round() / 1e9;
    let y = match how {
        // Away from zero.
        0 => x.signum() * x.abs().ceil(),
        // Towards zero.
        _ => x.trunc(),
    };
    y / m
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// A date's months added to it (the day kept, or the month's last).
fn add_months(serial: f64, months: i64) -> Option<f64> {
    let (y, m, d) = civil_of(serial)?;
    let total = y * 12 + (m - 1) + months;
    let (ny, nm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let last = month_days(ny, nm);
    Some(serial_of(ny, nm, d.min(last)))
}

fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn proper(s: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for ch in s.chars() {
        if ch.is_alphabetic() {
            if start {
                out.extend(ch.to_uppercase());
            } else {
                out.extend(ch.to_lowercase());
            }
            start = false;
        } else {
            out.push(ch);
            start = true;
        }
    }
    out
}

/// A function of the later set, or #NOMBRE? when it isn't one.
pub(crate) fn call(name: &str, args: Vec<Arg>) -> Result<Val, String> {
    let n = |v: f64| -> Result<Val, String> {
        if v.is_finite() {
            Ok(Val::Num(v))
        } else {
            Err(ERR_NUM.to_string())
        }
    };
    let text = |s: String| -> Result<Val, String> { Ok(Val::Text(s)) };
    let truth = |v: bool| -> Result<Val, String> { Ok(Val::Bool(v)) };
    match name {
        // ---- Statistics
        "MEDIANA" | "MEDIAN" => median(nums(&args)).map_or(Err(ERR_NUM.into()), n),
        "MODA" | "MODE" => {
            let v = nums(&args);
            let mut best: Option<(usize, f64)> = None;
            for x in &v {
                let k = v.iter().filter(|y| (**y - *x).abs() < 1e-12).count();
                if k > 1 && best.is_none_or(|b| k > b.0) {
                    best = Some((k, *x));
                }
            }
            best.map_or(Err(ERR_NA.into()), |b| n(b.1))
        }
        "DESVEST" | "STDEV" | "DESVEST.M" | "STDEV.S" => variance(&nums(&args), true).map_or(Err("#DIV/0!".into()), |v| n(v.sqrt())),
        "DESVESTP" | "STDEVP" | "DESVEST.P" | "STDEV.P" => variance(&nums(&args), false).map_or(Err("#DIV/0!".into()), |v| n(v.sqrt())),
        "VAR" | "VAR.S" => variance(&nums(&args), true).map_or(Err("#DIV/0!".into()), n),
        "VARP" | "VAR.P" => variance(&nums(&args), false).map_or(Err("#DIV/0!".into()), n),
        "K.ESIMO.MAYOR" | "LARGE" | "K.ESIMO.MENOR" | "SMALL" => {
            let mut v: Vec<f64> = range(&args, 0)?.0.iter().filter_map(|x| if let Val::Num(v) = x { Some(*v) } else { None }).collect();
            let k = number(&args, 1)?.floor();
            if k < 1.0 || k as usize > v.len() {
                return Err(ERR_NUM.into());
            }
            v.sort_by(|a, b| a.total_cmp(b));
            if name.contains("MAYOR") || name == "LARGE" {
                n(v[v.len() - k as usize])
            } else {
                n(v[k as usize - 1])
            }
        }
        "SUMA.CUADRADOS" | "SUMSQ" => n(nums(&args).iter().map(|x| x * x).sum()),
        "CONTAR.BLANCO" | "COUNTBLANK" => n(range(&args, 0)?.0.iter().filter(|v| matches!(v, Val::Text(s) if s.is_empty())).count() as f64),
        "SUMAPRODUCTO" | "SUMPRODUCT" => {
            let first = range(&args, 0)?.0;
            let mut total: Vec<f64> = first.iter().map(|v| if let Val::Num(x) = v { *x } else { 0.0 }).collect();
            for i in 1..args.len() {
                let other = range(&args, i)?.0;
                if other.len() != total.len() {
                    return bad();
                }
                for (t, v) in total.iter_mut().zip(&other) {
                    *t *= if let Val::Num(x) = v { *x } else { 0.0 };
                }
            }
            n(total.iter().sum())
        }
        // ---- Criteria
        "CONTAR.SI" | "COUNTIF" => {
            let (v, _) = range(&args, 0)?;
            let ok = criterion(one(&args, 1)?);
            n(v.iter().filter(|x| ok(x)).count() as f64)
        }
        "SUMAR.SI" | "SUMIF" | "PROMEDIO.SI" | "AVERAGEIF" => {
            let (v, _) = range(&args, 0)?;
            let ok = criterion(one(&args, 1)?);
            let sums = if args.len() > 2 { range(&args, 2)?.0 } else { v.clone() };
            let picked: Vec<f64> = v.iter().enumerate().filter(|(_, x)| ok(x)).filter_map(|(i, _)| sums.get(i).and_then(|s| if let Val::Num(x) = s { Some(*x) } else { None })).collect();
            if name == "SUMAR.SI" || name == "SUMIF" {
                n(picked.iter().sum())
            } else if picked.is_empty() {
                Err("#DIV/0!".into())
            } else {
                n(picked.iter().sum::<f64>() / picked.len() as f64)
            }
        }
        "SUMAR.SI.CONJUNTO" | "SUMIFS" | "CONTAR.SI.CONJUNTO" | "COUNTIFS" => {
            let counting = name.starts_with("CONTAR") || name == "COUNTIFS";
            let (sums, first) = if counting { (vec![], 0) } else { (range(&args, 0)?.0, 1) };
            let mut tests: Vec<(Vec<Val>, Box<dyn Fn(&Val) -> bool>)> = vec![];
            let mut i = first;
            while i + 1 < args.len() {
                tests.push((range(&args, i)?.0, criterion(one(&args, i + 1)?)));
                i += 2;
            }
            let len = tests.first().map(|t| t.0.len()).ok_or_else(|| ERR_VALUE.to_string())?;
            if tests.iter().any(|t| t.0.len() != len) || (!counting && sums.len() != len) {
                return bad();
            }
            let mut total = 0.0;
            for k in 0..len {
                if tests.iter().all(|(v, ok)| ok(&v[k])) {
                    total += if counting {
                        1.0
                    } else if let Val::Num(x) = &sums[k] {
                        *x
                    } else {
                        0.0
                    };
                }
            }
            n(total)
        }
        // ---- Lookups
        "BUSCARV" | "VLOOKUP" | "BUSCARH" | "HLOOKUP" => {
            let vertical = name == "BUSCARV" || name == "VLOOKUP";
            let key = one(&args, 0)?.clone();
            let (cells, cols) = range(&args, 1)?;
            let index = number(&args, 2)?.floor();
            let exact = args.get(3).map(|_| one(&args, 3).and_then(|v| v.truth())).transpose()?.map(|a| !a).unwrap_or(false);
            let rows = cells.len() / cols;
            let at = |r: usize, c: usize| cells[r * cols + c].clone();
            let (lines, width) = if vertical { (rows, cols) } else { (cols, rows) };
            if index < 1.0 || index as usize > width {
                return Err("#REF!".into());
            }
            let cell = |line: usize, k: usize| if vertical { at(line, k) } else { at(k, line) };
            let found = if exact {
                let ok = criterion(&key);
                (0..lines).find(|l| ok(&cell(*l, 0)))
            } else {
                // Sorted ascending: the last line whose first cell isn't past the key.
                let kn = as_num(&key);
                let mut best = None;
                for l in 0..lines {
                    let c = cell(l, 0);
                    let le = match (kn, as_num(&c)) {
                        (Some(a), Some(b)) => b <= a,
                        _ => c.text().to_lowercase() <= key.text().to_lowercase(),
                    };
                    if le {
                        best = Some(l);
                    } else {
                        break;
                    }
                }
                best
            };
            found.map(|l| cell(l, index as usize - 1)).ok_or_else(|| ERR_NA.to_string())
        }
        "INDICE" | "INDEX" => {
            let (cells, cols) = range(&args, 0)?;
            let rows = cells.len() / cols;
            let (r, c) = if args.len() > 2 { (number(&args, 1)?.floor(), number(&args, 2)?.floor()) } else if rows == 1 { (1.0, number(&args, 1)?.floor()) } else { (number(&args, 1)?.floor(), 1.0) };
            if r < 1.0 || c < 1.0 || r as usize > rows || c as usize > cols {
                return Err("#REF!".into());
            }
            Ok(cells[(r as usize - 1) * cols + c as usize - 1].clone())
        }
        "COINCIDIR" | "MATCH" => {
            let key = one(&args, 0)?.clone();
            let (cells, _) = range(&args, 1)?;
            let kind = number_or(&args, 2, 1.0)?;
            let kn = as_num(&key);
            let cmp = |v: &Val| -> Option<std::cmp::Ordering> {
                match (kn, as_num(v)) {
                    (Some(a), Some(b)) => b.partial_cmp(&a),
                    _ => Some(v.text().to_lowercase().cmp(&key.text().to_lowercase())),
                }
            };
            let pos = if kind == 0.0 {
                let ok = criterion(&key);
                cells.iter().position(|v| ok(v))
            } else if kind > 0.0 {
                let mut best = None;
                for (i, v) in cells.iter().enumerate() {
                    if matches!(cmp(v), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)) {
                        best = Some(i);
                    } else {
                        break;
                    }
                }
                best
            } else {
                let mut best = None;
                for (i, v) in cells.iter().enumerate() {
                    if matches!(cmp(v), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) {
                        best = Some(i);
                    } else {
                        break;
                    }
                }
                best
            };
            pos.map(|p| Val::Num(p as f64 + 1.0)).ok_or_else(|| ERR_NA.to_string())
        }
        "ELEGIR" | "CHOOSE" => {
            let k = number(&args, 0)?.floor();
            if k < 1.0 || k as usize >= args.len() {
                return bad();
            }
            one(&args, k as usize).cloned()
        }
        // ---- Logic
        "NO" | "NOT" => truth(!one(&args, 0)?.truth()?),
        "VERDADERO" | "TRUE" => truth(true),
        "FALSO" | "FALSE" => truth(false),
        "SI.ERROR" | "IFERROR" => {
            let v = one(&args, 0)?;
            if is_error(v) {
                one(&args, 1).cloned()
            } else {
                Ok(v.clone())
            }
        }
        "ESERROR" | "ISERROR" => truth(is_error(one(&args, 0)?)),
        "ESNUMERO" | "ISNUMBER" => truth(matches!(one(&args, 0)?, Val::Num(_))),
        "ESTEXTO" | "ISTEXT" => truth(matches!(one(&args, 0)?, v @ Val::Text(_) if !is_error(v))),
        // ---- Maths
        "REDONDEAR.MAS" | "ROUNDUP" => n(round_to(number(&args, 0)?, number_or(&args, 1, 0.0)?, 0)),
        "REDONDEAR.MENOS" | "ROUNDDOWN" | "TRUNCAR" | "TRUNC" => n(round_to(number(&args, 0)?, number_or(&args, 1, 0.0)?, 1)),
        "TECHO" | "CEILING" | "PISO" | "FLOOR" => {
            let (v, m) = (number(&args, 0)?, number_or(&args, 1, 1.0)?);
            if m == 0.0 {
                return n(0.0);
            }
            n(if name == "TECHO" || name == "CEILING" { (v / m).ceil() * m } else { (v / m).floor() * m })
        }
        "SIGNO" | "SIGN" => {
            let v = number(&args, 0)?;
            n(if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            })
        }
        "EXP" => n(number(&args, 0)?.exp()),
        "LN" => {
            let v = number(&args, 0)?;
            if v <= 0.0 {
                Err(ERR_NUM.into())
            } else {
                n(v.ln())
            }
        }
        "LOG" | "LOG10" => {
            let v = number(&args, 0)?;
            let base = if name == "LOG10" { 10.0 } else { number_or(&args, 1, 10.0)? };
            if v <= 0.0 || base <= 0.0 || base == 1.0 {
                Err(ERR_NUM.into())
            } else {
                n(v.ln() / base.ln())
            }
        }
        "SENO" | "SIN" => n(number(&args, 0)?.sin()),
        "COS" => n(number(&args, 0)?.cos()),
        "TAN" => n(number(&args, 0)?.tan()),
        "ASENO" | "ASIN" => n(number(&args, 0)?.asin()),
        "ACOS" => n(number(&args, 0)?.acos()),
        "ATAN" => n(number(&args, 0)?.atan()),
        "GRADOS" | "DEGREES" => n(number(&args, 0)?.to_degrees()),
        "RADIANES" | "RADIANS" => n(number(&args, 0)?.to_radians()),
        "FACT" => {
            let v = number(&args, 0)?.floor();
            if !(0.0..=170.0).contains(&v) {
                return Err(ERR_NUM.into());
            }
            n((1..=v as u64).fold(1.0, |a, k| a * k as f64))
        }
        "COMBINAT" | "COMBIN" => {
            let (a, k) = (number(&args, 0)?.floor(), number(&args, 1)?.floor());
            if k < 0.0 || a < k || a > 1000.0 {
                return Err(ERR_NUM.into());
            }
            let k = k.min(a - k);
            n((0..k as u64).fold(1.0, |acc, i| acc * (a - i as f64) / (i as f64 + 1.0)).round())
        }
        "MCD" | "GCD" => n(nums(&args).iter().fold(0u64, |g, v| gcd(g, v.abs() as u64)) as f64),
        "MCM" | "LCM" => {
            let mut l = 1u64;
            for v in nums(&args) {
                let v = v.abs() as u64;
                if v == 0 {
                    return n(0.0);
                }
                l = l / gcd(l, v) * v;
            }
            n(l as f64)
        }
        // ---- Text
        "LARGO" | "LEN" => n(text_of(&args, 0)?.chars().count() as f64),
        "MAYUSC" | "UPPER" => text(text_of(&args, 0)?.to_uppercase()),
        "MINUSC" | "LOWER" => text(text_of(&args, 0)?.to_lowercase()),
        "NOMPROPIO" | "PROPER" => text(proper(&text_of(&args, 0)?)),
        "ESPACIOS" | "TRIM" => text(text_of(&args, 0)?.split_whitespace().collect::<Vec<_>>().join(" ")),
        "IZQUIERDA" | "LEFT" => {
            let k = number_or(&args, 1, 1.0)?.max(0.0) as usize;
            text(text_of(&args, 0)?.chars().take(k).collect())
        }
        "DERECHA" | "RIGHT" => {
            let s: Vec<char> = text_of(&args, 0)?.chars().collect();
            let k = (number_or(&args, 1, 1.0)?.max(0.0) as usize).min(s.len());
            text(s[s.len() - k..].iter().collect())
        }
        "EXTRAE" | "MID" => {
            let (start, k) = (number(&args, 1)?.floor(), number(&args, 2)?.floor());
            if start < 1.0 || k < 0.0 {
                return bad();
            }
            text(text_of(&args, 0)?.chars().skip(start as usize - 1).take(k as usize).collect())
        }
        "REPETIR" | "REPT" => text(text_of(&args, 0)?.repeat(number(&args, 1)?.clamp(0.0, 200.0) as usize)),
        "SUSTITUIR" | "SUBSTITUTE" => {
            let (s, old, new) = (text_of(&args, 0)?, text_of(&args, 1)?, text_of(&args, 2)?);
            if old.is_empty() {
                return text(s);
            }
            if args.len() > 3 {
                let which = number(&args, 3)?.floor() as usize;
                let mut seen = 0;
                let mut out = String::new();
                let mut rest = s.as_str();
                while let Some(i) = rest.find(&old) {
                    seen += 1;
                    out.push_str(&rest[..i]);
                    out.push_str(if seen == which { &new } else { &old });
                    rest = &rest[i + old.len()..];
                }
                out.push_str(rest);
                text(out)
            } else {
                text(s.replace(&old, &new))
            }
        }
        "ENCONTRAR" | "FIND" | "HALLAR" | "SEARCH" => {
            let (needle, hay) = (text_of(&args, 0)?, text_of(&args, 1)?);
            let from = number_or(&args, 2, 1.0)?.max(1.0) as usize - 1;
            let fold = name == "HALLAR" || name == "SEARCH";
            let (needle, hay): (Vec<char>, Vec<char>) = if fold { (needle.to_lowercase().chars().collect(), hay.to_lowercase().chars().collect()) } else { (needle.chars().collect(), hay.chars().collect()) };
            if needle.is_empty() {
                return n(from as f64 + 1.0);
            }
            let found = (from..hay.len()).find(|i| hay[*i..].starts_with(&needle));
            found.map(|i| Val::Num(i as f64 + 1.0)).ok_or_else(|| ERR_VALUE.to_string())
        }
        "IGUAL" | "EXACT" => truth(text_of(&args, 0)? == text_of(&args, 1)?),
        "TEXTO" | "TEXT" => {
            let v = one(&args, 0)?;
            let pattern = text_of(&args, 1)?;
            match as_num(v) {
                Some(x) => text(format_value(x, &format_from_pattern(&pattern))),
                None => text(v.text()),
            }
        }
        "VALOR" | "VALUE" => {
            let v = one(&args, 0)?;
            as_num(v).map_or_else(|| bad(), n)
        }
        "UNIRCADENAS" | "TEXTJOIN" => {
            let sep = text_of(&args, 0)?;
            let skip_empty = one(&args, 1)?.truth()?;
            let mut parts: Vec<String> = vec![];
            for i in 2..args.len() {
                for v in range(&args, i)?.0 {
                    let s = v.text();
                    if !(skip_empty && s.is_empty()) {
                        parts.push(s);
                    }
                }
            }
            text(parts.join(&sep))
        }
        // ---- Dates
        "HOY" | "TODAY" => n(today_serial()),
        "AHORA" | "NOW" => n(now_serial()),
        "FECHA" | "DATE" => n(serial_of(number(&args, 0)?.floor() as i64, number(&args, 1)?.floor() as i64, number(&args, 2)?.floor() as i64)),
        "AÑO" | "ANO" | "YEAR" => civil_of(number(&args, 0)?).map_or(Err(ERR_NUM.into()), |d| n(d.0 as f64)),
        "MES" | "MONTH" => civil_of(number(&args, 0)?).map_or(Err(ERR_NUM.into()), |d| n(d.1 as f64)),
        "DIA" | "DAY" => civil_of(number(&args, 0)?).map_or(Err(ERR_NUM.into()), |d| n(d.2 as f64)),
        "HORA" | "HOUR" => {
            let v = number(&args, 0)?;
            n(((v - v.floor()) * 24.0 + 1e-9).floor())
        }
        "MINUTO" | "MINUTE" => {
            let v = number(&args, 0)?;
            n((((v - v.floor()) * 1440.0 + 1e-6).floor()) % 60.0)
        }
        "DIAS" | "DAYS" => n((number(&args, 0)?.floor() - number(&args, 1)?.floor()).trunc()),
        "DIASEM" | "WEEKDAY" => {
            let v = number(&args, 0)?;
            let w = weekday_of(v);
            match number_or(&args, 1, 1.0)? as i64 {
                2 => n(((w + 6) % 7 + 1) as f64),
                3 => n(((w + 6) % 7) as f64),
                _ => n(w as f64 + 1.0),
            }
        }
        "FECHA.MES" | "EDATE" => add_months(number(&args, 0)?, number(&args, 1)?.floor() as i64).map_or(Err(ERR_NUM.into()), n),
        "FIN.MES" | "EOMONTH" => {
            let moved = add_months(number(&args, 0)?, number(&args, 1)?.floor() as i64).ok_or_else(|| ERR_NUM.to_string())?;
            let (y, m, _) = civil_of(moved).ok_or_else(|| ERR_NUM.to_string())?;
            n(serial_of(y, m, month_days(y, m)))
        }
        "FECHANUMERO" | "DATEVALUE" => parse_date(&text_of(&args, 0)?).map_or_else(|| bad(), n),
        "DIAS.LAB" | "NETWORKDAYS" => {
            let (a, b) = (number(&args, 0)?.floor(), number(&args, 1)?.floor());
            let (lo, hi) = (a.min(b), a.max(b));
            if hi - lo > 200_000.0 {
                return Err(ERR_NUM.into());
            }
            let k = (lo as i64..=hi as i64).filter(|d| !matches!(weekday_of(*d as f64), 0 | 6)).count() as f64;
            n(if a <= b { k } else { -k })
        }
        "SIFECHA" | "DATEDIF" => {
            let (a, b) = (number(&args, 0)?.floor(), number(&args, 1)?.floor());
            if a > b {
                return Err(ERR_NUM.into());
            }
            let unit = text_of(&args, 2)?.to_uppercase();
            let ((y0, m0, d0), (y1, m1, d1)) = (civil_of(a).ok_or_else(|| ERR_NUM.to_string())?, civil_of(b).ok_or_else(|| ERR_NUM.to_string())?);
            let months = (y1 - y0) * 12 + (m1 - m0) - if d1 < d0 { 1 } else { 0 };
            match unit.as_str() {
                "D" => n(b - a),
                "M" => n(months as f64),
                "Y" => n((months / 12) as f64),
                _ => Err(ERR_NUM.into()),
            }
        }
        // ---- Loans: payment, present and future value (rate per period, periods, amounts)
        "PAGO" | "PMT" | "VA" | "PV" | "VF" | "FV" => {
            let rate = number(&args, 0)?;
            let periods = number(&args, 1)?;
            if periods <= 0.0 {
                return Err(ERR_NUM.into());
            }
            let (a, b) = (number_or(&args, 2, 0.0)?, number_or(&args, 3, 0.0)?);
            let when = number_or(&args, 4, 0.0)?;
            let growth = (1.0 + rate).powf(periods);
            match name {
                "PAGO" | "PMT" => {
                    if rate == 0.0 {
                        n(-(a + b) / periods)
                    } else {
                        n(-(a * growth + b) * rate / ((1.0 + rate * when) * (growth - 1.0)))
                    }
                }
                "VF" | "FV" => {
                    // (rate, periods, payment, present value)
                    if rate == 0.0 {
                        n(-(b + a * periods))
                    } else {
                        n(-(b * growth + a * (1.0 + rate * when) * (growth - 1.0) / rate))
                    }
                }
                _ => {
                    // (rate, periods, payment, future value)
                    if rate == 0.0 {
                        n(-(b + a * periods))
                    } else {
                        n(-(b + a * (1.0 + rate * when) * (growth - 1.0) / rate) / growth)
                    }
                }
            }
        }
        _ => Err("#NOMBRE?".into()),
    }
}

pub fn self_checks() -> Vec<(String, bool)> {
    use crate::model::TableData;
    let mut out = vec![];
    // A table: names and amounts, a lookup key, dates.
    let rows: [[&str; 4]; 6] = [["Ana", "10", "2026-01-31", "a"], ["Luis", "25", "15/03/2026", "b"], ["Eva", "7", "01/12/2026", "a"], ["Ánder", "-3", "", "c"], ["", "", "", ""], ["", "", "", ""]];
    let mut t = TableData::new(400.0, 140.0, 6, 4);
    for (r, row) in rows.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            t.set_cell(r, c, v);
        }
    }
    let mut calc = |f: &str| {
        t.set_cell(5, 3, f);
        t.display(5, 3)
    };
    let mut check = |name: &str, ok: bool| out.push((name.to_string(), ok));
    check(
        "Tabla: funciones de criterio (CONTAR.SI, SUMAR.SI, PROMEDIO.SI)",
        calc("=CONTAR.SI(D1:D4;\"a\")") == "2" && calc("=SUMAR.SI(B1:B4;\">8\")") == "35" && calc("=SUMAR.SI(D1:D4;\"a\";B1:B4)") == "17" && calc("=PROMEDIO.SI(B1:B4;\"<>-3\")") == "14" && calc("=CONTAR.SI(A1:A4;\"A*\")") == "1" && calc("=CONTAR.BLANCO(C1:C4)") == "1" && calc("=CONTAR(B1:C4)") == "4" && calc("=PROMEDIO(B1:B6)") == "9,75" && calc("=SUMAR.SI.CONJUNTO(B1:B4;D1:D4;\"a\";B1:B4;\">8\")") == "10" && calc("=CONTAR.SI.CONJUNTO(D1:D4;\"a\";B1:B4;\">8\")") == "1",
    );
    check(
        "Tabla: BUSCARV, BUSCARH, INDICE y COINCIDIR",
        calc("=BUSCARV(\"Luis\";A1:B4;2;FALSO)") == "25" && calc("=BUSCARV(\"Zoe\";A1:B4;2;FALSO)") == "#N/D" && calc("=INDICE(A1:B4;3;2)") == "7" && calc("=COINCIDIR(\"Eva\";A1:A4;0)") == "3" && calc("=ELEGIR(2;\"x\";\"y\";\"z\")") == "y" && calc("=SI.ERROR(BUSCARV(\"Zoe\";A1:B4;2;FALSO);\"no está\")") == "no está" && calc("=BUSCARV(20;B1:B2;1;VERDADERO)") == "10",
    );
    check(
        "Tabla: estadística (MEDIANA, MODA, DESVEST, K.ESIMO)",
        calc("=MEDIANA(B1:B4)") == "8,5" && calc("=MODA(1;2;2;3)") == "2" && calc("=REDONDEAR(DESVEST(2;4;4;4;5;5;7;9);2)") == "2,14" && calc("=K.ESIMO.MAYOR(B1:B4;2)") == "10" && calc("=K.ESIMO.MENOR(B1:B4;1)") == "-3" && calc("=SUMAPRODUCTO(B1:B2;B1:B2)") == "725",
    );
    check(
        "Tabla: texto (IZQUIERDA, EXTRAE, MAYUSC, SUSTITUIR, TEXTO, UNIRCADENAS)",
        calc("=IZQUIERDA(A2;2)&DERECHA(A2;2)") == "Luis" && calc("=EXTRAE(A1;2;2)") == "na" && calc("=MAYUSC(A3)") == "EVA" && calc("=NOMPROPIO(\"hola mundo\")") == "Hola Mundo" && calc("=SUSTITUIR(\"a-b-c\";\"-\";\"+\")") == "a+b+c" && calc("=LARGO(A4)") == "5" && calc("=TEXTO(1234,5;\"#.##0,00\")") == "1.234,50" && calc("=TEXTO(0,256;\"0%\")") == "26\u{a0}%" && calc("=UNIRCADENAS(\"-\";VERDADERO;A1:A3)") == "Ana-Luis-Eva" && calc("=ENCONTRAR(\"u\";A2)") == "2" && calc("=REPETIR(\"ab\";3)") == "ababab",
    );
    check(
        "Tabla: fechas (FECHA, AÑO, MES, DIA, DIAS, DIASEM, FECHA.MES, SIFECHA)",
        calc("=FECHA(2026;12;31)") == "31/12/2026" && calc("=AÑO(FECHA(2026;12;31))") == "2026" && calc("=MES(C2)") == "3" && calc("=DIA(C2)") == "15" && calc("=DIAS(C3;C2)") == "261" && calc("=C3-C2") == "261" && calc("=DIASEM(FECHA(2026;12;31);2)") == "4" && calc("=FECHA.MES(C1;1)") == "28/02/2026" && calc("=FIN.MES(C2;0)") == "31/03/2026" && calc("=SIFECHA(C1;C3;\"M\")") == "10" && calc("=DIAS.LAB(FECHA(2026;12;28);FECHA(2026;12;31))") == "4" && calc("=HOY()").contains('/'),
    );
    check(
        "Tabla: matemáticas y préstamos (REDONDEAR.MAS, TECHO, LOG, FACT, PAGO)",
        calc("=REDONDEAR.MAS(2,121;2)") == "2,13" && calc("=REDONDEAR.MENOS(-2,129;2)") == "-2,12" && calc("=TECHO(7;5)") == "10" && calc("=PISO(7;5)") == "5" && calc("=LOG10(1000)") == "3" && calc("=LOG(8;2)") == "3" && calc("=FACT(5)") == "120" && calc("=MCD(12;18)") == "6" && calc("=MCM(4;6)") == "12" && calc("=COMBINAT(5;2)") == "10" && calc("=REDONDEAR(PAGO(0,01;12;-1000);2)") == "88,85" && calc("=NO(FALSO)") == "VERDADERO" && calc("=SIGNO(-4)") == "-1" && calc("=ESNUMERO(B1)") == "VERDADERO" && calc("=ESTEXTO(A1)") == "VERDADERO" && calc("=ESERROR(1/0)") == "VERDADERO" && calc("=NOMBREFALSO(1)") == "#NOMBRE?",
    );
    out
}
