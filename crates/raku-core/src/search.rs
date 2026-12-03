//! Pull-down Search (design §2.4; GM7).
//!
//! Trigger: **1-finger pull down ≥24 pt anywhere on a home page** (not
//! the top-edge strip; §4.1 home-bar band excluded). Field rubber-bands
//! in with finger; **commits at 64 pt or `v > 400 pt/s`**; keyboard
//! rises `kbd`; home blurs `glass.regular`. **Sources merged + ranked**
//! (`glaze-service::search`, external): **apps**, **Settings pages**
//! (static index `glaze-settings`), **files** (`localsearch`/tracker3
//! else `plocate`), **inline calculator + unit conversion**
//! (`raku-core::calc`), **recent documents** (`recently-used.xbel`).
//! **No web results unless opted in.** Latency **first results ≤50 ms
//! T1 / 100 ms VM**; fixed **56 pt rows**. Section label Caption.
//!
//! In-repo portable model + merge; app search `desktop::search`, Shelf
//! `shelf`; calc inline reuses `calc`. `glaze-service::search` external
//! (`docs/external/gm7-widgets-shelf-search.md`).

/// Pull trigger travel, pt (= home-bar band `EDGE_SWIPE_ZONE_PX`).
pub const TRIGGER_MIN_PT: f64 = 24.0;
/// Commit pull travel, pt.
pub const COMMIT_PT: f64 = 64.0;
/// Commit velocity, pt/s.
pub const COMMIT_VY_PT_S: f64 = 400.0;
/// Fixed result row height, pt (§11.2 reference 56).
pub const ROW_HEIGHT_PX: f64 = 56.0;
/// First-results latency budget, ms.
pub const FIRST_RESULTS_MS_T1: u64 = 50;
pub const FIRST_RESULTS_MS_VM: u64 = 100;
/// `kbd` spring; home blur `glass.regular`. `motion::KBD`.
/// Search field reference §11.2 (358x44 x16 r22 `glass.thick`).
pub const FIELD_W_PX: f64 = 358.0;
pub const FIELD_H_PX: f64 = 44.0;
pub const FIELD_X_PX: f64 = 16.0;
pub const FIELD_Y_PX: f64 = 59.0;
pub const FIELD_RADIUS_PX: f64 = 22.0;
/// Shelf-style field §11.2 (342x44 y64) vs pull-down search §11.2.
pub const FIELD_TOP_Y_PX: f64 = 64.0;
/// Shelf trailing page search field; §2.3 A-Z scrubber.
/// Section label Caption style (§1.4, §11.2 24 pt).
pub const SECTION_LABEL_PX: f64 = 12.0;

/// Pull-down search trigger state (1-finger; not top-edge strip).
/// `progress` = pull/`COMMIT_PT` clamped; commit at 64 or vy>400.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pull {
    /// pull travel downward pt.
    dy: f64,
    /// whether started in top-edge strip (excluded; home-bar).
    from_top_edge: bool,
    committed: bool,
}

impl Pull {
    pub fn start(&mut self, from_top_edge: bool) {
        self.dy = 0.0;
        self.from_top_edge = from_top_edge;
        self.committed = false;
    }

    /// 1-finger pull down; rubber-band field in. `dy` downward pt.
    /// Returns progress `0..1`; commits at [`COMMIT_PT`] or `vy>400`.
    pub fn update(&mut self, dy: f64, vy_down_pt_s: f64) -> PullState {
        if self.from_top_edge {
            return PullState::Ignored; // not top-edge strip; §2.4
        }
        self.dy = dy.max(0.0);
        if !self.committed
            && (self.dy >= COMMIT_PT || vy_down_pt_s > COMMIT_VY_PT_S)
            && self.dy >= TRIGGER_MIN_PT
        {
            self.committed = true;
            return PullState::Committed;
        }
        if self.dy >= TRIGGER_MIN_PT {
            PullState::Triggered {
                progress: (self.dy / COMMIT_PT).clamp(0.0, 1.0),
            }
        } else {
            PullState::Armed {
                progress: (self.dy / TRIGGER_MIN_PT).clamp(0.0, 1.0),
            }
        }
    }

    pub fn committed(&self) -> bool {
        self.committed
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PullState {
    /// below 24 pt; field not in yet.
    Armed { progress: f64 },
    /// past 24 pt; rubber in; progress to 64.
    Triggered { progress: f64 },
    /// committed (64 pt or vy>400) → open Search.
    Committed,
    /// top-edge strip excluded.
    Ignored,
}

/// Search source kind (§2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// Raku/freedesktop apps (`desktop::search`, `shelf`).
    App,
    /// `glaze-settings` static index.
    SettingsPage,
    /// `localsearch`/tracker3 / `plocate` (external).
    File,
    /// Inline calculator + unit conversion (`calc`).
    Calculator,
    /// `recently-used.xbel`.
    RecentDocument,
    /// Web — only if opted in (default off).
    Web,
}

/// One search hit.
#[derive(Debug, Clone, PartialEq)]
pub struct Result {
    pub source: Source,
    pub title: String,
    pub subtitle: Option<String>,
    /// relevance `0..1` from provider.
    pub score: f64,
    /// deep link / launch id.
    pub target: String,
}

/// Merge + rank across sources. `web_allowed` default false. No layout
/// jumps; fixed [`ROW_HEIGHT_PX`]. Ranking: score desc, source order.
pub fn merge(mut results: Vec<Result>, web_allowed: bool) -> Vec<Result> {
    if !web_allowed {
        results.retain(|r| r.source != Source::Web);
    }
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.source.cmp(&b.source))
            .then(a.title.cmp(&b.title))
    });
    results
}

/// Inline calculator result for query. `None` if not an expression.
/// (`raku-core::calc::Calculator` is keypad; this evaluates a string
/// expression `+ - * / % ( )`. Unit conversion external
/// `glaze-service::search`.)
pub fn inline_calc(query: &str) -> Option<String> {
    let q = query.trim();
    if q.is_empty() || !q.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // require at least one operator or paren to count as an expression
    let has_op = q
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '(' | ')'));
    if !has_op {
        return None;
    }
    let v = eval_expr(q)?;
    if !v.is_finite() {
        return None;
    }
    // integer display when whole
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Some(format!("{}", v as i64))
    } else {
        Some(format!("{v}"))
    }
}

/// Recursive-descent expression evaluator. `None` on parse error.
pub fn eval_expr(s: &str) -> Option<f64> {
    let mut p = Parser {
        b: s.as_bytes(),
        i: 0,
    };
    let v = p.expr()?;
    p.ws();
    if p.i != p.b.len() { None } else { Some(v) }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.b.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<f64> {
        // + -
        let mut v = self.term()?;
        loop {
            if self.eat(b'+') {
                v += self.term()?;
            } else if self.eat(b'-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
        }
    }
    fn term(&mut self) -> Option<f64> {
        // * / %
        let mut v = self.factor()?;
        loop {
            if self.eat(b'*') {
                v *= self.factor()?;
            } else if self.eat(b'/') {
                let d = self.factor()?;
                if d == 0.0 {
                    return None;
                }
                v /= d;
            } else if self.eat(b'%') {
                let d = self.factor()?;
                if d == 0.0 {
                    return None;
                }
                v %= d;
            } else {
                return Some(v);
            }
        }
    }
    fn factor(&mut self) -> Option<f64> {
        // unary + -
        if self.eat(b'+') {
            self.factor()
        } else if self.eat(b'-') {
            self.factor().map(|x| -x)
        } else {
            self.atom()
        }
    }
    fn atom(&mut self) -> Option<f64> {
        if self.eat(b'(') {
            let v = self.expr()?;
            if !self.eat(b')') {
                return None;
            }
            return Some(v);
        }
        self.ws();
        let start = self.i;
        while self.i < self.b.len() && (self.b[self.i].is_ascii_digit() || self.b[self.i] == b'.') {
            self.i += 1;
        }
        if start == self.i {
            return None;
        }
        std::str::from_utf8(&self.b[start..self.i])
            .ok()?
            .parse()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_constants() {
        assert_eq!(TRIGGER_MIN_PT, 24.0);
        assert_eq!(COMMIT_PT, 64.0);
        assert_eq!(COMMIT_VY_PT_S, 400.0);
        assert_eq!(ROW_HEIGHT_PX, 56.0);
        assert_eq!(FIRST_RESULTS_MS_T1, 50);
        assert_eq!(FIRST_RESULTS_MS_VM, 100);
    }

    #[test]
    fn pull_trigger_and_commit() {
        let mut p = Pull::default();
        p.start(false);
        assert!(matches!(p.update(10.0, 0.0), PullState::Armed { .. }));
        match p.update(30.0, 0.0) {
            PullState::Triggered { progress } => assert!(progress > 0.0),
            e => panic!("{e:?}"),
        }
        // commit at 64pt
        assert_eq!(p.update(64.0, 0.0), PullState::Committed);
        assert!(p.committed());
    }

    #[test]
    fn commit_by_velocity() {
        let mut p = Pull::default();
        p.start(false);
        // vy>400 with >=24pt travel
        assert_eq!(p.update(30.0, 500.0), PullState::Committed);
    }

    #[test]
    fn top_edge_excluded() {
        let mut p = Pull::default();
        p.start(true);
        assert_eq!(p.update(100.0, 1000.0), PullState::Ignored);
        assert!(!p.committed());
    }

    #[test]
    fn inline_calc_and_units() {
        assert_eq!(inline_calc("2+3*4"), Some("14".into()));
        assert_eq!(inline_calc("(2+3)*4"), Some("20".into()));
        assert_eq!(inline_calc("10 / 4"), Some("2.5".into()));
        assert_eq!(inline_calc("10 % 3"), Some("1".into()));
        assert_eq!(inline_calc("-5 + 2"), Some("-3".into()));
        assert_eq!(inline_calc("hello"), None);
        assert_eq!(inline_calc("42"), None); // no operator → not inline result
        assert_eq!(inline_calc("1/0"), None);
        assert_eq!(inline_calc(""), None);
        assert!(Source::Calculator < Source::RecentDocument);
    }

    #[test]
    fn sources_and_merge() {
        let r = |s: Source, score: f64, t: &str| Result {
            source: s,
            title: t.into(),
            subtitle: None,
            score,
            target: t.into(),
        };
        let merged = merge(
            vec![
                r(Source::File, 0.5, "a"),
                r(Source::App, 0.9, "b"),
                r(Source::Web, 1.0, "web"),
                r(Source::Calculator, 1.0, "42"),
                r(Source::SettingsPage, 0.7, "s"),
            ],
            false,
        );
        assert!(!merged.iter().any(|x| x.source == Source::Web)); // no web unless opted in
        assert_eq!(merged[0].title, "42"); // calc score 1.0 first (no web)
        // with web allowed
        let merged = merge(
            vec![r(Source::Web, 1.0, "w"), r(Source::App, 0.5, "a")],
            true,
        );
        assert_eq!(merged[0].source, Source::Web);
    }
}
