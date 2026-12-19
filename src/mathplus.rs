//! Math's later additions: structures ready to fill in (matrices, systems, piecewise functions,
//! aligned equations) and a gallery of known formulas, equation numbers, the formula as MathML,
//! and a table of values for a graph (copied, or made a table in Board).

use crate::app::App;
use crate::mathedit::{El, Row};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText};

// ---------------------------------------------------------------------------------------------
// MathML

/// What a command stands for as MathML: its character and whether it is an operator («o») or an
/// identifier («i»); a name with no character is a function's name.
const SYMBOLS: &[(&str, &str, char)] = &[
    ("alpha", "α", 'i'), ("beta", "β", 'i'), ("gamma", "γ", 'i'), ("delta", "δ", 'i'), ("epsilon", "ϵ", 'i'), ("varepsilon", "ε", 'i'), ("zeta", "ζ", 'i'), ("eta", "η", 'i'),
    ("theta", "θ", 'i'), ("vartheta", "ϑ", 'i'), ("iota", "ι", 'i'), ("kappa", "κ", 'i'), ("lambda", "λ", 'i'), ("mu", "μ", 'i'), ("nu", "ν", 'i'), ("xi", "ξ", 'i'),
    ("pi", "π", 'i'), ("rho", "ρ", 'i'), ("sigma", "σ", 'i'), ("tau", "τ", 'i'), ("upsilon", "υ", 'i'), ("phi", "ϕ", 'i'), ("varphi", "φ", 'i'), ("chi", "χ", 'i'), ("psi", "ψ", 'i'), ("omega", "ω", 'i'),
    ("Gamma", "Γ", 'i'), ("Delta", "Δ", 'i'), ("Theta", "Θ", 'i'), ("Lambda", "Λ", 'i'), ("Xi", "Ξ", 'i'), ("Pi", "Π", 'i'), ("Sigma", "Σ", 'i'), ("Phi", "Φ", 'i'), ("Psi", "Ψ", 'i'), ("Omega", "Ω", 'i'),
    ("infty", "∞", 'i'), ("hbar", "ℏ", 'i'), ("ell", "ℓ", 'i'), ("emptyset", "∅", 'i'), ("nabla", "∇", 'i'), ("partial", "∂", 'i'), ("prime", "′", 'o'),
    ("pm", "±", 'o'), ("mp", "∓", 'o'), ("times", "×", 'o'), ("div", "÷", 'o'), ("cdot", "⋅", 'o'), ("circ", "∘", 'o'), ("ast", "∗", 'o'), ("oplus", "⊕", 'o'), ("otimes", "⊗", 'o'),
    ("le", "≤", 'o'), ("leq", "≤", 'o'), ("ge", "≥", 'o'), ("geq", "≥", 'o'), ("ne", "≠", 'o'), ("neq", "≠", 'o'), ("approx", "≈", 'o'), ("equiv", "≡", 'o'), ("sim", "∼", 'o'), ("propto", "∝", 'o'),
    ("ll", "≪", 'o'), ("gg", "≫", 'o'), ("in", "∈", 'o'), ("notin", "∉", 'o'), ("subset", "⊂", 'o'), ("subseteq", "⊆", 'o'), ("supset", "⊃", 'o'), ("cup", "∪", 'o'), ("cap", "∩", 'o'), ("setminus", "∖", 'o'),
    ("to", "→", 'o'), ("rightarrow", "→", 'o'), ("leftarrow", "←", 'o'), ("Rightarrow", "⇒", 'o'), ("Longrightarrow", "⟹", 'o'), ("Leftrightarrow", "⇔", 'o'), ("rightleftharpoons", "⇌", 'o'), ("uparrow", "↑", 'o'), ("downarrow", "↓", 'o'),
    ("forall", "∀", 'o'), ("exists", "∃", 'o'), ("neg", "¬", 'o'), ("land", "∧", 'o'), ("lor", "∨", 'o'), ("therefore", "∴", 'o'), ("mid", "∣", 'o'), ("ldots", "…", 'o'), ("cdots", "⋯", 'o'), ("vdots", "⋮", 'o'), ("ddots", "⋱", 'o'),
    ("langle", "⟨", 'o'), ("rangle", "⟩", 'o'), ("lfloor", "⌊", 'o'), ("rfloor", "⌋", 'o'), ("lceil", "⌈", 'o'), ("rceil", "⌉", 'o'),
    ("sum", "∑", 'o'), ("prod", "∏", 'o'), ("coprod", "∐", 'o'), ("int", "∫", 'o'), ("iint", "∬", 'o'), ("iiint", "∭", 'o'), ("oint", "∮", 'o'), ("bigcup", "⋃", 'o'), ("bigcap", "⋂", 'o'), ("bigoplus", "⨁", 'o'),
];

/// Names that are functions (upright, not letters multiplied).
const FUNCTIONS: &[&str] = &["sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "log", "ln", "exp", "det", "max", "min", "gcd", "deg", "lim", "limsup", "liminf", "sup", "inf", "arg", "dim", "ker", "Pr"];

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A delimiter written in LaTeX as the character MathML shows (None: no delimiter).
fn delim(d: &str) -> Option<String> {
    if d.trim() == "\\|" {
        return Some("‖".into());
    }
    let name = d.trim().trim_start_matches('\\');
    Some(match name {
        "." | "" => return None,
        "{" | "lbrace" => "{".into(),
        "}" | "rbrace" => "}".into(),
        "|" | "vert" => "|".into(),
        "Vert" => "‖".into(),
        "langle" => "⟨".into(),
        "rangle" => "⟩".into(),
        "lfloor" => "⌊".into(),
        "rfloor" => "⌋".into(),
        "lceil" => "⌈".into(),
        "rceil" => "⌉".into(),
        other => other.to_string(),
    })
}

fn ml_command(name: &str) -> String {
    let n = name.trim_start_matches('\\');
    match n {
        "," => return "<mspace width=\"0.17em\"/>".into(),
        ";" => return "<mspace width=\"0.28em\"/>".into(),
        ":" => return "<mspace width=\"0.22em\"/>".into(),
        "!" => return "<mspace width=\"-0.17em\"/>".into(),
        " " => return "<mspace width=\"0.33em\"/>".into(),
        "quad" => return "<mspace width=\"1em\"/>".into(),
        "qquad" => return "<mspace width=\"2em\"/>".into(),
        _ => {}
    }
    if let Some((_, ch, kind)) = SYMBOLS.iter().find(|(k, _, _)| *k == n) {
        return if *kind == 'o' { format!("<mo>{ch}</mo>") } else { format!("<mi>{ch}</mi>") };
    }
    if FUNCTIONS.contains(&n) {
        return format!("<mi>{n}</mi>");
    }
    format!("<mtext>{}</mtext>", xml(n))
}

/// One row as MathML: its pieces in a row, a power or an index joined to the piece before it.
fn ml_row(row: &Row) -> String {
    let mut atoms: Vec<String> = vec![];
    let mut i = 0;
    while i < row.len() {
        match &row[i] {
            El::Ch(c) if c.is_ascii_digit() || *c == '.' && row.get(i + 1).is_some_and(|n| matches!(n, El::Ch(d) if d.is_ascii_digit())) => {
                // A number: all its digits together.
                let mut s = String::new();
                while let Some(El::Ch(d)) = row.get(i) {
                    if d.is_ascii_digit() || *d == '.' && row.get(i + 1).is_some_and(|n| matches!(n, El::Ch(e) if e.is_ascii_digit())) {
                        s.push(*d);
                        i += 1;
                    } else {
                        break;
                    }
                }
                atoms.push(format!("<mn>{s}</mn>"));
                continue;
            }
            El::Sup(_) | El::Sub(_) => {
                let base = atoms.pop().unwrap_or_else(|| "<mi></mi>".to_string());
                let (mut sub, mut sup) = (None, None);
                // Both in either order: an index and a power of the same base.
                let mut used = 0;
                while used < 2 {
                    match row.get(i + used) {
                        Some(El::Sub(r)) if sub.is_none() => sub = Some(ml_group(r)),
                        Some(El::Sup(r)) if sup.is_none() => sup = Some(ml_group(r)),
                        _ => break,
                    }
                    used += 1;
                }
                i += used.max(1);
                atoms.push(match (sub, sup) {
                    (Some(b), Some(p)) => format!("<msubsup>{base}{b}{p}</msubsup>"),
                    (Some(b), None) => format!("<msub>{base}{b}</msub>"),
                    (None, Some(p)) => format!("<msup>{base}{p}</msup>"),
                    (None, None) => base,
                });
                continue;
            }
            el => atoms.push(ml_el(el)),
        }
        i += 1;
    }
    atoms.concat()
}

/// A slot's content as one MathML element (a row when it has several pieces).
fn ml_group(row: &Row) -> String {
    let inner = ml_row(row);
    if row.len() <= 1 && !inner.is_empty() {
        inner
    } else {
        format!("<mrow>{inner}</mrow>")
    }
}

fn ml_el(el: &El) -> String {
    match el {
        El::Ch(c) => match c {
            c if c.is_ascii_alphabetic() => format!("<mi>{c}</mi>"),
            '-' => "<mo>−</mo>".into(),
            '*' => "<mo>∗</mo>".into(),
            '<' | '>' | '&' => format!("<mo>{}</mo>", xml(&c.to_string())),
            c if c.is_alphabetic() => format!("<mi>{c}</mi>"),
            c if c.is_ascii_digit() => format!("<mn>{c}</mn>"),
            c => format!("<mo>{c}</mo>"),
        },
        El::Cmd(c) => ml_command(c),
        El::Frac(a, b) => format!("<mfrac>{}{}</mfrac>", ml_group(a), ml_group(b)),
        El::Binom(a, b) => format!("<mrow><mo>(</mo><mfrac linethickness=\"0\">{}{}</mfrac><mo>)</mo></mrow>", ml_group(a), ml_group(b)),
        El::Sup(r) => format!("<msup><mi></mi>{}</msup>", ml_group(r)),
        El::Sub(r) => format!("<msub><mi></mi>{}</msub>", ml_group(r)),
        El::Sqrt(None, r) => format!("<msqrt>{}</msqrt>", ml_row(r)),
        El::Sqrt(Some(i), r) => format!("<mroot>{}{}</mroot>", ml_group(r), ml_group(i)),
        El::Fence(l, r, body) => {
            let side = |d: &str, close: bool| delim(d).map(|c| format!("<mo fence=\"true\" form=\"{}\">{}</mo>", if close { "postfix" } else { "prefix" }, xml(&c))).unwrap_or_default();
            format!("<mrow>{}{}{}</mrow>", side(l, false), ml_row(body), side(r, true))
        }
        El::Big(cmd, lo, hi) => {
            let name = cmd.trim_start_matches('\\');
            let op = if let Some((_, ch, _)) = SYMBOLS.iter().find(|(k, _, _)| *k == name) { format!("<mo>{ch}</mo>") } else { format!("<mi>{name}</mi>") };
            let (lo_empty, hi_empty) = (lo.is_empty(), hi.as_ref().is_none_or(|h| h.is_empty()));
            let integral = name.contains("int");
            match (lo_empty, hi_empty) {
                (true, true) => op,
                (false, true) => format!("<{t}>{op}{}</{t}>", ml_group(lo), t = if integral { "msub" } else { "munder" }),
                (true, false) => format!("<{t}>{op}<mrow></mrow>{}</{t}>", ml_group(hi.as_ref().unwrap_or(lo)), t = if integral { "msup" } else { "mover" }),
                (false, false) => format!("<{t}>{op}{}{}</{t}>", ml_group(lo), ml_group(hi.as_ref().unwrap_or(lo)), t = if integral { "msubsup" } else { "munderover" }),
            }
        }
        El::Matrix(env, rows) => {
            let (open, close, align) = match env.as_str() {
                "pmatrix" => (Some("("), Some(")"), ""),
                "bmatrix" => (Some("["), Some("]"), ""),
                "Bmatrix" => (Some("{"), Some("}"), ""),
                "vmatrix" => (Some("|"), Some("|"), ""),
                "Vmatrix" => (Some("‖"), Some("‖"), ""),
                "cases" => (Some("{"), None, " columnalign=\"left\""),
                "rcases" => (None, Some("}"), " columnalign=\"right\""),
                "aligned" | "align" | "align*" | "split" => (None, None, " columnalign=\"right left\" columnspacing=\"0em\""),
                _ => (None, None, ""),
            };
            let mut s = String::from("<mrow>");
            if let Some(o) = open {
                s.push_str(&format!("<mo fence=\"true\" form=\"prefix\">{o}</mo>"));
            }
            s.push_str(&format!("<mtable{align}>"));
            for r in rows {
                s.push_str("<mtr>");
                for c in r {
                    s.push_str(&format!("<mtd>{}</mtd>", ml_row(c)));
                }
                s.push_str("</mtr>");
            }
            s.push_str("</mtable>");
            if let Some(c) = close {
                s.push_str(&format!("<mo fence=\"true\" form=\"postfix\">{c}</mo>"));
            }
            s.push_str("</mrow>");
            s
        }
        El::Text(cmd, r) => {
            let text: String = r.iter().map(|e| if let El::Ch(c) = e { *c } else { ' ' }).collect();
            match cmd.as_str() {
                "\\mathrm" | "\\operatorname" => format!("<mi mathvariant=\"normal\">{}</mi>", xml(&text)),
                "\\mathbf" | "\\textbf" => format!("<mi mathvariant=\"bold\">{}</mi>", xml(&text)),
                "\\mathit" => format!("<mi mathvariant=\"italic\">{}</mi>", xml(&text)),
                _ => format!("<mtext>{}</mtext>", xml(&text)),
            }
        }
        El::Accent(cmd, r) => {
            let (mark, under) = match cmd.as_str() {
                "\\vec" | "\\overrightarrow" => ("→", false),
                "\\hat" | "\\widehat" => ("^", false),
                "\\bar" | "\\overline" => ("‾", false),
                "\\dot" => ("˙", false),
                "\\ddot" => ("¨", false),
                "\\tilde" => ("~", false),
                "\\check" => ("ˇ", false),
                "\\underline" => ("_", true),
                _ => ("^", false),
            };
            let (tag, attr) = if under { ("munder", " accentunder=\"true\"") } else { ("mover", " accent=\"true\"") };
            format!("<{tag}{attr}>{}<mo>{mark}</mo></{tag}>", ml_group(r))
        }
        El::Raw(s) => format!("<mtext>{}</mtext>", xml(s)),
    }
}

/// A formula as MathML (presentation markup, for web pages and word processors).
pub fn mathml(root: &Row) -> String {
    format!("<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><mrow>{}</mrow></math>", ml_row(root))
}

// ---------------------------------------------------------------------------------------------
// Structures and known formulas

/// What a structure is made from.
#[derive(Clone, Debug, PartialEq)]
struct Template {
    kind: u8,
    rows: f64,
    cols: f64,
    delim: u8,
}

impl Default for Template {
    fn default() -> Self {
        Template { kind: 0, rows: 3.0, cols: 3.0, delim: 0 }
    }
}

const KINDS: [&str; 4] = ["Matriz", "Sistema de ecuaciones", "Función por partes", "Ecuaciones alineadas"];
const DELIMS: [(&str, &str); 6] = [("pmatrix", "Paréntesis ( )"), ("bmatrix", "Corchetes [ ]"), ("Bmatrix", "Llaves { }"), ("vmatrix", "Barras | | (determinante)"), ("Vmatrix", "Doble barra ‖ ‖"), ("matrix", "Sin delimitadores")];

/// A structure's LaTeX, its cells empty (the editor makes each an empty slot).
fn structure(t: &Template) -> String {
    let rows = t.rows.round().clamp(1.0, 12.0) as usize;
    let cols = t.cols.round().clamp(1.0, 12.0) as usize;
    let cells = |n: usize, cell: &str| vec![cell.to_string(); n].join("&");
    let body = |n: usize, row: String| vec![row; n].join("\\\\");
    match t.kind {
        0 => {
            let env = DELIMS[usize::from(t.delim).min(DELIMS.len() - 1)].0;
            format!("\\begin{{{env}}}{}\\end{{{env}}}", body(rows, cells(cols, "{}")))
        }
        1 => format!("\\begin{{cases}}{}\\end{{cases}}", body(rows, "{}".into())),
        2 => format!("\\begin{{cases}}{}\\end{{cases}}", body(rows, "{}&\\text{si }{}".into())),
        _ => format!("\\begin{{aligned}}{}\\end{{aligned}}", body(rows, "{}&={}".into())),
    }
}

/// Known formulas by subject: (name, LaTeX).
pub const GALLERY: [(&str, &[(&str, &str)]); 5] = [
    (
        "Álgebra",
        &[
            ("Fórmula cuadrática", "x = \\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}"),
            ("Binomio de Newton", "(a+b)^{n} = \\sum_{k=0}^{n} \\binom{n}{k} a^{n-k} b^{k}"),
            ("Diferencia de cuadrados", "a^{2} - b^{2} = (a-b)(a+b)"),
            ("Suma de Gauss", "\\sum_{k=1}^{n} k = \\frac{n(n+1)}{2}"),
            ("Logaritmo de un cociente", "\\log_{b}\\frac{x}{y} = \\log_{b}x - \\log_{b}y"),
        ],
    ),
    (
        "Cálculo",
        &[
            ("Derivada (definición)", "f'(x) = \\lim_{h \\to 0} \\frac{f(x+h) - f(x)}{h}"),
            ("Regla de la cadena", "\\frac{dy}{dx} = \\frac{dy}{du} \\cdot \\frac{du}{dx}"),
            ("Teorema fundamental", "\\int_{a}^{b} f(x) \\, dx = F(b) - F(a)"),
            ("Integración por partes", "\\int u \\, dv = uv - \\int v \\, du"),
            ("Serie de Taylor", "f(x) = \\sum_{n=0}^{\\infty} \\frac{f^{(n)}(a)}{n!}(x-a)^{n}"),
            ("Límite notable", "\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1"),
        ],
    ),
    (
        "Geometría y trigonometría",
        &[
            ("Teorema de Pitágoras", "a^{2} + b^{2} = c^{2}"),
            ("Identidad fundamental", "\\sin^{2}\\theta + \\cos^{2}\\theta = 1"),
            ("Ley de los cosenos", "c^{2} = a^{2} + b^{2} - 2ab\\cos C"),
            ("Área del círculo", "A = \\pi r^{2}"),
            ("Identidad de Euler", "e^{i\\pi} + 1 = 0"),
        ],
    ),
    (
        "Física",
        &[
            ("Segunda ley de Newton", "\\vec{F} = m\\vec{a}"),
            ("Masa y energía", "E = mc^{2}"),
            ("Gravitación universal", "F = G\\frac{m_{1}m_{2}}{r^{2}}"),
            ("Ecuación de Schrödinger", "i\\hbar\\frac{\\partial}{\\partial t}\\Psi = \\hat{H}\\Psi"),
            ("Ley de Ohm", "V = IR"),
        ],
    ),
    (
        "Estadística",
        &[
            ("Distribución normal", "f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} e^{-\\frac{(x-\\mu)^{2}}{2\\sigma^{2}}}"),
            ("Media", "\\bar{x} = \\frac{1}{n}\\sum_{i=1}^{n} x_{i}"),
            ("Teorema de Bayes", "P(A \\mid B) = \\frac{P(B \\mid A)\\,P(A)}{P(B)}"),
            ("Combinaciones", "\\binom{n}{k} = \\frac{n!}{k!(n-k)!}"),
        ],
    ),
];

// ---------------------------------------------------------------------------------------------
// The options' cards

/// A number as a table of values writes it: Spanish decimal comma, up to six decimals.
fn value_text(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let mut s = format!("{:.6}", v);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    s.replace('.', ",")
}

/// A graph's values: a header row, then one row per step of its variable (x, or θ, or t) with the
/// value of every function; surfaces have none.
pub fn plot_values(p: &crate::plot::Plot, from: f64, to: f64, step: f64) -> Vec<Vec<String>> {
    use crate::plot::{eval, parse, PlotKind};
    if p.kind == PlotKind::Surface || !(from.is_finite() && to.is_finite() && step.is_finite()) || step <= 0.0 {
        return vec![];
    }
    let funs: Vec<(String, Vec<crate::plot::Expr>)> = p
        .functions
        .iter()
        .filter(|f| f.visible)
        .filter_map(|f| {
            let parts: Result<Vec<_>, _> = if p.kind == PlotKind::Parametric { f.expr.split(';').map(parse).collect() } else { parse(&f.expr).map(|e| vec![e]) };
            parts.ok().filter(|v| !v.is_empty() && (p.kind != PlotKind::Parametric || v.len() == 2)).map(|v| (f.expr.clone(), v))
        })
        .collect();
    let var = match p.kind {
        PlotKind::Polar => "θ",
        PlotKind::Parametric => "t",
        _ => "x",
    };
    // What follows the «=» of «y = …», or all of it.
    let rhs = |s: &str| match s.split_once('=') {
        Some((l, r)) if l.trim().chars().count() <= 6 => r.trim().to_string(),
        _ => s.trim().to_string(),
    };
    let mut head = vec![var.to_string()];
    for (src, _) in &funs {
        match p.kind {
            PlotKind::Parametric => {
                let mut halves = src.split(';');
                head.push(format!("x({var}) = {}", rhs(halves.next().unwrap_or(""))));
                head.push(format!("y({var}) = {}", rhs(halves.next().unwrap_or(""))));
            }
            PlotKind::Polar => head.push(format!("r = {}", rhs(src))),
            _ => head.push(format!("y = {}", rhs(src))),
        }
    }
    let n = (((to - from) / step) + 1e-9).floor().max(0.0) as usize;
    let mut rows = vec![head];
    for k in 0..=n.min(999) {
        let v = from + step * k as f64;
        let mut row = vec![value_text(v)];
        for (_, parts) in &funs {
            for e in parts {
                row.push(value_text(match p.kind {
                    PlotKind::Polar | PlotKind::Parametric => eval(e, v, 0.0, v),
                    _ => eval(e, v, 0.0, 0.0),
                }));
            }
        }
        rows.push(row);
    }
    rows
}

impl App {
    /// «Plantillas»: structures to fill in, and known formulas to put in.
    pub(crate) fn math_templates_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let key = egui::Id::unique("math-template-draft");
        let mut t: Template = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let mut insert: Option<String> = None;
        crate::theme::section(ui, &pal, "Plantillas", None, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Estructura").size(12.0));
                crate::theme::combo("math-template-kind").width((ui.available_width() - 4.0).max(100.0)).selected_text(KINDS[usize::from(t.kind).min(3)]).show_ui(ui, |ui| {
                    for (i, k) in KINDS.iter().enumerate() {
                        ui.selectable_value(&mut t.kind, i as u8, *k);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (a, b) = match t.kind {
                    0 => ("Filas", "Columnas"),
                    1 => ("Ecuaciones", ""),
                    2 => ("Casos", ""),
                    _ => ("Líneas", ""),
                };
                let two = !b.is_empty();
                let fw = crate::theme::share_w(ui, &[a, b], if two { 2 } else { 1 }, 6.0).min(80.0);
                ui.label(RichText::new(a).size(12.0));
                crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut t.rows, 1.0..=12.0, ui.add(crate::units::Num::new(&mut t.rows).range(1.0..=12.0).speed(0.1).max_decimals(0))));
                if two {
                    ui.label(RichText::new(b).size(12.0));
                    crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut t.cols, 1.0..=12.0, ui.add(crate::units::Num::new(&mut t.cols).range(1.0..=12.0).speed(0.1).max_decimals(0))));
                }
            });
            if t.kind == 0 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Delimitadores").size(12.0));
                    crate::theme::combo("math-template-delim").width((ui.available_width() - 4.0).max(100.0)).selected_text(DELIMS[usize::from(t.delim).min(DELIMS.len() - 1)].1).show_ui(ui, |ui| {
                        for (i, (_, name)) in DELIMS.iter().enumerate() {
                            ui.selectable_value(&mut t.delim, i as u8, *name);
                        }
                    });
                });
            }
            if crate::dialogs_ui::primary(ui, &pal, "Insertar la estructura") {
                insert = Some(structure(&t));
            }        });
        // Known formulas, by subject.
        let gkey = egui::Id::unique("math-gallery-subject");
        let mut g: usize = ui.data(|d| d.get_temp(gkey)).unwrap_or(0);
        crate::theme::section(ui, &pal, "Fórmulas conocidas", None, |ui| {
            crate::theme::combo("math-gallery-subject").width((ui.available_width() - 4.0).max(100.0)).selected_text(GALLERY[g.min(GALLERY.len() - 1)].0).show_ui(ui, |ui| {
                for (i, (name, _)) in GALLERY.iter().enumerate() {
                    ui.selectable_value(&mut g, i, *name);
                }
            });
            for (name, latex) in GALLERY[g.min(GALLERY.len() - 1)].1 {
                if ui.add(egui::Button::new(RichText::new(*name).size(12.0)).min_size(egui::vec2(ui.available_width(), 22.0))).tip(*latex).clicked() {
                    insert = Some((*latex).to_string());
                }
            }
        });
        ui.data_mut(|d| {
            d.insert_temp(key, t);
            d.insert_temp(gkey, g);
        });
        if let Some(latex) = insert {
            self.math_key(&latex);
        }
    }

    /// «Numeración»: the equation's number (at its right) and numbering them all.
    pub(crate) fn math_number_card(&mut self, ui: &mut egui::Ui, target: Option<u64>, f: &crate::mathobj::Formula) {
        let pal = self.pal;
        let mut tag = f.tag.clone();
        let mut at = f.tag_at;
        let mut renumber = false;
        let mut next = false;
        crate::theme::section(ui, &pal, "Numeración", None, |ui| {
            ui.add_enabled_ui(target.is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Número").size(12.0));
                    let w = (ui.available_width() - 4.0).max(40.0);
                    if ui.add(egui::TextEdit::singleline(&mut tag).desired_width(w).hint_text("Sin número")).tip("Va entre paréntesis a la derecha de la fórmula: 1, 2.3, A…").changed() {
                        tag = tag.chars().filter(|c| !matches!(c, '\\' | '{' | '}' | '$' | '%' | '#' | '&' | '_' | '^' | '~')).take(12).collect();
                    }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = crate::theme::share_w(ui, &[], 2, 4.0);
                    if crate::theme::fit_button(ui, w, "Numerar").tip("El número que sigue al de las demás ecuaciones").clicked() {
                        next = true;
                    }
                    if crate::theme::fit_button(ui, w, "Renumerar todas").tip("Las ecuaciones con número, de arriba abajo en cada Lienzo: 1, 2, 3…").clicked() {
                        renumber = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Ancho de línea").size(12.0));
                    let fw = crate::theme::share_w(ui, &["Ancho de línea"], 1, 6.0).min(96.0);
                    crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut at, 0.0..=2000.0, ui.add(crate::units::Num::new(&mut at).range(0.0..=2000.0).speed(1.0).max_decimals(0).custom_formatter(|v, _| if v < 0.5 { "Libre".into() } else { format!("{v:.0} pt") })))).tip("El número queda a la derecha de este ancho, alineado con el de las otras ecuaciones; «Libre»: justo detrás de la fórmula");
                });
            });
            if target.is_none() {
                crate::theme::note(ui, "Elige una fórmula para ponerle número.");
            }
        });
        let Some(id) = target else { return };
        if next {
            tag = self.math_next_number(id);
        }
        if renumber {
            self.math_renumber();
        }
        if tag != f.tag || at != f.tag_at {
            self.live_edit("Número de la ecuación", |t| {
                if let Some(Node { kind: Kind::Shape(s), .. }) = t.doc.get_mut(id) {
                    if let Geom::Math(g) = &mut s.geom {
                        g.tag = tag.clone();
                        g.tag_at = at;
                        g.built = None;
                    }
                }
            });
        }
    }

    /// The formulas of the document in reading order: (id, page, number they have, if it is one).
    fn math_formulas(&self) -> Vec<(u64, Option<u64>)> {
        let Some(tab) = self.tab() else { return vec![] };
        let mut found: Vec<(usize, i64, i64, u64, Option<u64>)> = vec![];
        for (pi, page) in tab.doc.pages.iter().enumerate() {
            for layer in &page.layers {
                layer.walk(&mut |n| {
                    if let Kind::Shape(ShapeData { geom: Geom::Math(f), .. }) = &n.kind {
                        let b = n.page_bounds().unwrap_or_default();
                        found.push((pi, (b.y0 / 4.0).round() as i64, b.x0.round() as i64, n.id, f.tag.trim().parse::<u64>().ok().filter(|_| !f.tag.trim().is_empty())));
                    }
                });
            }
        }
        found.sort();
        found.into_iter().map(|(_, _, _, id, n)| (id, n)).collect()
    }

    /// The number after the highest the other equations have.
    fn math_next_number(&self, except: u64) -> String {
        let top = self.math_formulas().into_iter().filter(|(id, _)| *id != except).filter_map(|(_, n)| n).max().unwrap_or(0);
        (top + 1).to_string()
    }

    /// Every equation that has a number, numbered 1, 2, 3… in reading order.
    fn math_renumber(&mut self) {
        let tagged: Vec<u64> = {
            let Some(tab) = self.tab() else { return };
            let all = self.math_formulas();
            all.into_iter().filter(|(id, _)| matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Shape(ShapeData { geom: Geom::Math(f), .. })) if !f.tag.trim().is_empty())).map(|(id, _)| id).collect()
        };
        if tagged.is_empty() {
            return;
        }
        self.edit("Renumerar las ecuaciones", |t| {
            for (k, id) in tagged.iter().enumerate() {
                if let Some(Node { kind: Kind::Shape(s), .. }) = t.doc.get_mut(*id) {
                    if let Geom::Math(f) = &mut s.geom {
                        f.tag = (k + 1).to_string();
                        f.built = None;
                    }
                }
            }
        });
    }

    /// «Tabla de valores» of a graph: its variable from, to and by step, the values it gives,
    /// copied or made a table in Board.
    pub(crate) fn plot_values_card(&mut self, ui: &mut egui::Ui, id: u64, p: &crate::plot::Plot) {
        let pal = self.pal;
        let key = egui::Id::unique(("plot-values-draft", id));
        let surface = p.kind == crate::plot::PlotKind::Surface;
        let (lo, hi) = match p.kind {
            crate::plot::PlotKind::Polar | crate::plot::PlotKind::Parametric => (p.t[0], p.t[1]),
            _ => (p.x[0], p.x[1]),
        };
        // From, to and step: from the graph's view until they are changed.
        let mut s: [f64; 3] = ui.data(|d| d.get_temp(key)).unwrap_or([f64::NAN; 3]);
        if !s.iter().all(|v| v.is_finite()) {
            let step = crate::plot::nice_step(hi - lo, 8.0);
            s = [(lo / step).ceil() * step, (hi / step).floor() * step, step];
        }
        let mut copy = false;
        let mut make = false;
        crate::theme::section(ui, &pal, "Tabla de valores", None, |ui| {
            ui.add_enabled_ui(!surface, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let fw = crate::theme::share_w(ui, &["Desde", "Hasta", "Paso"], 3, 4.0).min(70.0);
                    for (i, name) in ["Desde", "Hasta", "Paso"].iter().enumerate() {
                        ui.label(RichText::new(*name).size(11.5));
                        let v = &mut s[i];
                        let range = if i == 2 { 0.0001..=1_000_000.0 } else { -1_000_000.0..=1_000_000.0 };
                        crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut *v, range.clone(), ui.add(crate::units::Num::new(&mut *v).range(range.clone()).speed(0.1).max_decimals(4))));
                    }
                });
                let rows = plot_values(p, s[0], s[1], s[2]);
                if rows.len() <= 1 {
                    ui.label(RichText::new("Sin valores: revisa las funciones y el paso.").size(11.0).color(pal.muted));
                } else {
                    egui::ScrollArea::vertical().id_salt("plot-values-scroll").max_height(150.0).show(ui, |ui| {
                        egui::Grid::new("plot-values-grid").num_columns(rows[0].len()).spacing([10.0, 2.0]).striped(true).show(ui, |ui| {
                            for (r, row) in rows.iter().enumerate().take(60) {
                                for cell in row {
                                    let text = RichText::new(cell).size(11.0).color(if r == 0 { pal.muted } else { pal.ink });
                                    ui.add(egui::Label::new(text).truncate());
                                }
                                ui.end_row();
                            }
                        });
                    });
                    ui.label(RichText::new(format!("{} valores", rows.len() - 1)).size(11.0).color(pal.muted));
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = crate::theme::share_w(ui, &[], 2, 4.0);
                    ui.add_enabled_ui(rows.len() > 1, |ui| {
                        if crate::theme::fit_button(ui, w, "Copiar").tip("Los valores como texto, para pegarlos en una hoja de cálculo").clicked() {
                            copy = true;
                        }
                        if crate::theme::fit_button(ui, w, "Crear tabla").tip("Una tabla de Board en el Lienzo con estos valores").clicked() {
                            make = true;
                        }
                    });
                });
            });
            if surface {
                crate::theme::note(ui, "Las superficies en 3D no tienen tabla de valores.");
            }
        });
        ui.data_mut(|d| d.insert_temp(key, s));
        if copy || make {
            let rows = plot_values(p, s[0], s[1], s[2]);
            let now = self.graph.now;
            if copy {
                let text: String = rows.iter().map(|r| r.join("\t")).collect::<Vec<_>>().join("\n");
                crate::fileio::set_clipboard_text(&text);
                self.notify("Valores copiados.", now);
            } else {
                self.board_table_from_rows(&rows, "Tabla de valores", "Tabla de valores", |n, c| format!("Tabla creada: {n} filas y {c} columnas."));
            }
        }
    }
}

/// The self test's checks of Math's later additions.
pub fn self_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::mathobj::Formula;
    let mut v = vec![];
    // Every known formula and every structure sets without a mistake.
    let mut bad = vec![];
    for (_, items) in GALLERY {
        for (name, latex) in items {
            if Formula::new(latex, 24.0, fonts).build(fonts).error.is_some() {
                bad.push(*name);
            }
        }
    }
    for kind in 0..4u8 {
        for delim in 0..6u8 {
            let src = structure(&Template { kind, rows: 3.0, cols: 2.0, delim });
            let tree = crate::mathedit::parse(&src);
            if Formula::new(&src, 24.0, fonts).build(fonts).error.is_some() || !matches!(tree.first(), Some(El::Matrix(..))) {
                bad.push("estructura");
            }
        }
    }
    v.push((format!("matemáticas: las fórmulas conocidas y las estructuras se componen sin error ({})", if bad.is_empty() { "todas".to_string() } else { bad.join(", ") }), bad.is_empty()));
    // MathML.
    let ml = mathml(&crate::mathedit::parse("x = \\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}"));
    let ml2 = mathml(&crate::mathedit::parse("\\sum_{k=1}^{n} k_{i}^{2} + \\begin{pmatrix}1&2\\\\3&4\\end{pmatrix}"));
    v.push((
        "matemáticas: la fórmula como MathML (fracción, raíz, potencia, sumatorio y matriz)".to_string(),
        ml.starts_with("<math") && ml.contains("<mfrac>") && ml.contains("<msqrt>") && ml.contains("<msup><mi>b</mi><mn>2</mn></msup>") && ml.contains("<mo>±</mo>") && ml2.contains("<munderover><mo>∑</mo>") && ml2.contains("<msubsup><mi>k</mi><mi>i</mi><mn>2</mn></msubsup>") && ml2.contains("<mtable>") && ml2.matches("<mtr>").count() == 2,
    ));
    // Equation numbers: set at the right, the width grown by what they take.
    let plain = Formula::new("E = mc^{2}", 24.0, fonts);
    let mut numbered = plain.clone();
    numbered.tag = "7".into();
    let (a, b) = (plain.build(fonts), numbered.build(fonts));
    let mut wide = numbered.clone();
    wide.tag_at = 400.0;
    let c = wide.build(fonts);
    v.push((format!("matemáticas: el número de la ecuación va a la derecha ({:.0} pt, {:.0} con él, {:.0} con ancho de línea)", a.w, b.w, c.w), b.w > a.w + 10.0 && (c.w - 400.0).abs() < 1.0 && b.error.is_none()));
    // A table of values.
    let mut p = crate::plot::Plot::default();
    p.functions = vec![crate::plot::PlotFn { expr: "x^2".into(), ..Default::default() }];
    let rows = plot_values(&p, -2.0, 2.0, 1.0);
    let mut q = crate::plot::Plot { kind: crate::plot::PlotKind::Parametric, ..Default::default() };
    q.functions = vec![crate::plot::PlotFn { expr: "cos(t); sin(t)".into(), ..Default::default() }];
    let par = plot_values(&q, 0.0, 3.0, 1.5);
    v.push((
        format!("matemáticas: la tabla de valores de una gráfica ({} filas de x² y {} columnas de la paramétrica)", rows.len(), par.first().map(|r| r.len()).unwrap_or(0)),
        rows.len() == 6 && rows[1] == ["-2", "4"] && rows[3] == ["0", "0"] && rows[5] == ["2", "4"] && par.len() == 4 && par[0].len() == 3 && plot_values(&crate::plot::Plot { kind: crate::plot::PlotKind::Surface, ..Default::default() }, 0.0, 1.0, 0.5).is_empty(),
    ));
    v
}
