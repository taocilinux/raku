//! Calculator keypad state machine (immediate-execution, like a pocket
//! calculator): digits, `.`, `+ - x /`, `=`, `+/-`, `%`, `C`/`AC`, and
//! repeated `=`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub const fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "\u{2212}",
            Op::Mul => "\u{00d7}",
            Op::Div => "\u{00f7}",
        }
    }
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => a / b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Dot,
    Op(Op),
    Equals,
    Negate,
    Percent,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calculator {
    /// Text being typed; `None` = showing `value`.
    entry: Option<String>,
    value: f64,
    acc: Option<f64>,
    pending: Option<Op>,
    last: Option<(Op, f64)>,
    error: bool,
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

const MAX_DIGITS: usize = 9;

impl Calculator {
    pub fn new() -> Self {
        Calculator {
            entry: None,
            value: 0.0,
            acc: None,
            pending: None,
            last: None,
            error: false,
        }
    }

    /// Label for the clear key: `C` while typing, else `AC`.
    pub fn clear_label(&self) -> &'static str {
        if self.entry.is_some() { "C" } else { "AC" }
    }

    pub fn pending_op(&self) -> Option<Op> {
        self.pending
    }

    pub fn display(&self) -> String {
        if self.error {
            return "Error".into();
        }
        match &self.entry {
            Some(e) => group(e),
            None => format_number(self.value),
        }
    }

    fn current(&self) -> f64 {
        match &self.entry {
            Some(e) => e.parse().unwrap_or(0.0),
            None => self.value,
        }
    }

    pub fn press(&mut self, key: Key) {
        if self.error && key != Key::Clear {
            return;
        }
        match key {
            Key::Digit(d) => {
                let d = (b'0' + d.min(9)) as char;
                let e = self.entry.get_or_insert_with(String::new);
                if e == "0" || e == "-0" {
                    e.pop();
                }
                let digits = e.chars().filter(|c| c.is_ascii_digit()).count();
                if digits < MAX_DIGITS {
                    e.push(d);
                }
                if e.is_empty() || e == "-" {
                    e.push('0');
                }
            }
            Key::Dot => {
                let e = self.entry.get_or_insert_with(|| "0".into());
                if !e.contains('.') {
                    e.push('.');
                }
            }
            Key::Op(op) => {
                if self.entry.is_some() {
                    self.resolve();
                }
                self.acc = Some(self.value);
                self.pending = Some(op);
                self.last = None;
            }
            Key::Equals => {
                if self.pending.is_some() {
                    let b = self.current();
                    let op = self.pending.unwrap();
                    self.last = Some((op, b));
                    self.resolve();
                } else if let Some((op, b)) = self.last {
                    self.value = self.check(op.apply(self.value, b));
                    self.entry = None;
                }
                self.acc = None;
                self.pending = None;
            }
            Key::Negate => match &mut self.entry {
                Some(e) => {
                    if let Some(rest) = e.strip_prefix('-') {
                        *e = rest.to_string();
                    } else {
                        e.insert(0, '-');
                    }
                }
                None => self.value = -self.value,
            },
            Key::Percent => {
                let cur = self.current();
                let v = match (self.pending, self.acc) {
                    (Some(Op::Add | Op::Sub), Some(a)) => a * cur / 100.0,
                    _ => cur / 100.0,
                };
                let v = self.check(v);
                if self.error {
                    return;
                }
                self.value = v;
                // Keep the percentage as the typed operand.
                self.entry = Some(plain(v));
            }
            Key::Clear => {
                if self.entry.is_some() && !self.error {
                    self.entry = None;
                    self.value = 0.0;
                } else {
                    *self = Calculator::new();
                }
            }
        }
    }

    /// Fold the typed number into the running calculation.
    fn resolve(&mut self) {
        let cur = self.current();
        self.value = match (self.pending, self.acc) {
            (Some(op), Some(a)) => self.check(op.apply(a, cur)),
            _ => cur,
        };
        self.entry = None;
    }

    fn check(&mut self, v: f64) -> f64 {
        if !v.is_finite() {
            self.error = true;
            0.0
        } else {
            v
        }
    }
}

fn plain(v: f64) -> String {
    let s = format!("{v:.9}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() || s == "-" {
        "0".into()
    } else {
        s
    }
}

/// Insert thousands separators in a plain numeric string.
fn group(s: &str) -> String {
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    if neg { format!("-{out}") } else { out }
}

/// Format a result: up to 9 significant digits, scientific beyond range.
pub fn format_number(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-6..1e9).contains(&a) {
        let s = format!("{v:.5e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        return format!("{m}e{e}");
    }
    let int_digits = if a >= 1.0 {
        a.log10().floor() as usize + 1
    } else {
        0
    };
    let decimals = MAX_DIGITS.saturating_sub(int_digits);
    group(&plain_prec(v, decimals))
}

fn plain_prec(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        let t = s.trim_end_matches('0').trim_end_matches('.');
        if t.is_empty() || t == "-" {
            "0".into()
        } else {
            t.to_string()
        }
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(keys: &[Key]) -> String {
        let mut c = Calculator::new();
        for k in keys {
            c.press(*k);
        }
        c.display()
    }
    use Key::{Digit as D, Dot, Equals, Negate, Op as O, Percent};

    #[test]
    fn arithmetic() {
        assert_eq!(run(&[D(1), D(2), O(Op::Add), D(3), Equals]), "15");
        assert_eq!(
            run(&[D(9), O(Op::Sub), D(4), O(Op::Mul), D(3), Equals]),
            "15"
        );
        assert_eq!(run(&[D(1), O(Op::Div), D(3), Equals]), "0.333333333");
    }

    #[test]
    fn repeat_equals_and_chain() {
        assert_eq!(run(&[D(2), O(Op::Add), D(3), Equals, Equals, Equals]), "11");
        assert_eq!(run(&[D(5), O(Op::Mul), Equals]), "25");
    }

    #[test]
    fn divide_by_zero_errors_until_clear() {
        let mut c = Calculator::new();
        for k in [D(1), O(Op::Div), D(0), Equals] {
            c.press(k);
        }
        assert_eq!(c.display(), "Error");
        c.press(D(5));
        assert_eq!(c.display(), "Error");
        c.press(Key::Clear);
        assert_eq!(c.display(), "0");
    }

    #[test]
    fn entry_rules() {
        assert_eq!(run(&[D(0), D(0), D(7)]), "7");
        assert_eq!(run(&[Dot, D(5)]), "0.5");
        assert_eq!(run(&[D(1), Dot, Dot, D(2)]), "1.2");
        assert_eq!(
            run(&[D(1), D(2), D(3), D(4), D(5), D(6), D(7)]),
            "1,234,567"
        );
        assert_eq!(run(&[D(5), Negate]), "-5");
        assert_eq!(run(&[D(5), Negate, Negate]), "5");
        let big: Vec<Key> = (0..12).map(|_| D(9)).collect();
        assert_eq!(run(&big), "999,999,999");
    }

    #[test]
    fn percent() {
        assert_eq!(run(&[D(5), D(0), Percent]), "0.5");
        // 200 + 10% = 220
        assert_eq!(
            run(&[D(2), D(0), D(0), O(Op::Add), D(1), D(0), Percent, Equals]),
            "220"
        );
    }

    #[test]
    fn clear_labels() {
        let mut c = Calculator::new();
        assert_eq!(c.clear_label(), "AC");
        c.press(D(3));
        assert_eq!(c.clear_label(), "C");
        c.press(Key::Clear);
        assert_eq!(c.clear_label(), "AC");
    }

    #[test]
    fn formatting() {
        assert_eq!(format_number(1e10), "1e10");
        assert_eq!(format_number(-0.5), "-0.5");
        assert_eq!(format_number(1234.5), "1,234.5");
    }
}
