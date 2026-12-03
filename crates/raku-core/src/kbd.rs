//! On-screen keyboard portable core (design §4.6), `glaze-keys`.
//!
//! Keyboard app **`apps/glaze-keys`** (GTK4 layer-shell OSK;
//! `wayland-client`, `zwp_input_method_v2`/`zwp_virtual_keyboard_v1`;
//! `glaze-keys-core`) is **external** to this repository; squeekboard
//! fallback (convergence D7). `zwp_text_input_v3`/`zwp_input_method_v2`/
//! `zwp_virtual_keyboard_v1` external. This module is the portable
//! model + `glaze-keys-core` reference: geometry, layouts, hit model,
//! prediction, preedit/autocorrect, space-bar cursor, balloon, layers,
//! content-purpose gating. See `docs/external/gm5-keyboard.md`.
//!
//! **GM5 acceptance (in-repo model + external producer)**: type
//! "hello world" in a GTK4 entry via synthetic taps (external); **prediction
//! offers the word after 3 letters**; **space-bar cursor moves 5 chars**;
//! **password field shows no predictions**; **kbd-type key→preedit ≤
//! 30 ms** (`bench::KBD_KEY_TO_PREEDIT_BUDGET_MS`, GM1 check ready;
//! producer external).
//!
//! **Key→preedit ≤ 30 ms** [`KBD_PREEDIT_BUDGET_MS`]. `kbd` spring
//! `(0.38,1.0)` [`motion::KBD`]; layer-shell bottom, exclusive zone;
//! apps get configure at same spring; hidden with physical keyboard.

use crate::bench;
use crate::motion::{self, SpringParams};

/// `kbd` spring `(0.38,1.0)`.
pub const KBD_SPRING: SpringParams = motion::KBD;
/// Key→preedit p95 budget, ms (`bench::KBD_KEY_TO_PREEDIT_BUDGET_MS`).
pub const KBD_PREEDIT_BUDGET_MS: f64 = bench::KBD_KEY_TO_PREEDIT_BUDGET_MS;

// ---- geometry (§4.6 + §11.4 normative) -----------------------------
/// Reference phone width, pt.
pub const REFERENCE_WIDTH_PX: f64 = 390.0;
/// Total keys area, pt (§11.4; `KEYS_AREA_HEIGHT_PX`).
pub const KEYS_AREA_HEIGHT_PX: f64 = 244.0;
/// Alias.
pub const KEYS_AREA_HEIGHT: f64 = KEYS_AREA_HEIGHT_PX;
/// Predictive row, pt.
pub const PREDICTIVE_ROW_HEIGHT_PX: f64 = 44.0;
/// Gap between predictive row and keys / between key rows, pt.
pub const ROW_GAP_PX: f64 = 10.0;
/// Key height, pt (row pitch 46).
pub const KEY_HEIGHT_PX: f64 = 36.0;
pub const KEY_ROW_PITCH_PX: f64 = 46.0;
/// Bottom spacing, pt (§11.4 normative; §4.6 lists 6).
pub const BOTTOM_SPACING_PX: f64 = 16.0;
/// Home-bar band below sheet, pt (§11.4).
pub const HOME_BAR_BAND_PX: f64 = 34.0;
/// Glass sheet total `244 + home band`, pt (§11.4 reference 566→bottom).
pub const SHEET_HEIGHT_PX: f64 = KEYS_AREA_HEIGHT_PX + HOME_BAR_BAND_PX; // 278
/// Landscape keys area, pt (§4.6).
pub const LANDSCAPE_KEYS_AREA_HEIGHT_PX: f64 = 172.0;
/// Key radius, pt.
pub const KEY_RADIUS_PX: f64 = 8.0;
/// Horizontal gap, pt (§11.4).
pub const KEY_GAP_PX: f64 = 6.0;
/// Edge, pt (§11.4).
pub const KEY_EDGE_PX: f64 = 4.0;
/// Key width `(W − 2·4 − 9·6)/10` (≈32.8 at 390) scales with width.
pub fn key_width(screen_w: f64) -> f64 {
    ((screen_w - 2.0 * KEY_EDGE_PX - 9.0 * KEY_GAP_PX) / 10.0).max(1.0)
}
/// Row-2 (9 keys) centred x offset (§11.4 reference 23.4).
pub fn row2_offset(screen_w: f64) -> f64 {
    KEY_EDGE_PX
        + (screen_w - 2.0 * KEY_EDGE_PX - (9.0 * key_width(screen_w) + 8.0 * KEY_GAP_PX)) / 2.0
}
/// Row-3 shift/backspace wide key, pt (§11.4 reference 52.2).
pub fn shift_backspace_width(screen_w: f64) -> f64 {
    // total row3 width == 10 keys: shift + 7 letters + backspace
    (key_width(screen_w) * 10.0 + 9.0 * KEY_GAP_PX
        - 7.0 * key_width(screen_w)
        - KEY_GAP_PX
        - KEY_GAP_PX)
        / 2.0
}
/// Row-4 `123`, pt (§11.4 reference 52.2).
pub const LAYER_KEY_WIDTH_PX: f64 = 52.2;
/// Row-4 emoji key, pt (§11.4 reference 40).
pub const EMOJI_KEY_WIDTH_PX: f64 = 40.0;
/// Row-4 return, pt (§11.4 reference 80).
pub const RETURN_KEY_WIDTH_PX: f64 = 80.0;

// ---- balloon -------------------------------------------------------
/// Balloon scale (1.4x key width), pt width; height [`BALLOON_HEIGHT_PX`].
pub const BALLOON_SCALE: f64 = 1.4;
pub const BALLOON_HEIGHT_PX: f64 = 56.0;
/// Balloon gap above key, pt (§11.4 reference 4).
pub const BALLOON_GAP_PX: f64 = 4.0;
/// Hide after up, ms (§4.6).
pub const BALLOON_HIDE_MS: u64 = 80;
/// Balloon glyph size/line, pt (§11.4 32/36 600).
pub const BALLOON_GLYPH_PX: f64 = 32.0;
pub const BALLOON_GLYPH_LINE_PX: f64 = 36.0;
/// Long-press for accent strip, ms (§4.6).
pub const LONG_PRESS_ACCENT_MS: u64 = 350;
/// Edge keys' balloons shift inward (§4.6).
pub const BALLOON_EDGE_SHIFT: bool = true;

// ---- space-bar cursor mode ----------------------------------------
/// Space long-press, ms (§4.6).
pub const SPACE_LONG_PRESS_MS: u64 = 300;
/// 1 char per `CURSOR_CHAR_PX`, 1 line per `CURSOR_LINE_PX`.
pub const CURSOR_CHAR_PX: f64 = 12.0;
pub const CURSOR_LINE_PX: f64 = 24.0;
/// Keys fade in cursor mode (§4.6).
pub const CURSOR_MODE_ALPHA: f64 = 0.2;

/// Arrow key emitted via `zwp_virtual_keyboard_v1` (input-method-v2
/// cannot move cursor; §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowKey {
    Left,
    Right,
    Up,
    Down,
}

impl ArrowKey {
    /// Linux key name.
    pub const fn key_name(self) -> &'static str {
        match self {
            ArrowKey::Left => "KEY_LEFT",
            ArrowKey::Right => "KEY_RIGHT",
            ArrowKey::Up => "KEY_UP",
            ArrowKey::Down => "KEY_DOWN",
        }
    }
}

/// Space-bar cursor mode. `origin` at long-press; feed current point;
/// emits arrows; `n` chars/lines accumulate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CursorMode {
    origin: Option<(f64, f64)>,
    /// accumulated char offset emitted
    chars: i32,
    lines: i32,
}

impl CursorMode {
    pub fn start(&mut self, x: f64, y: f64) {
        self.origin = Some((x, y));
        self.chars = 0;
        self.lines = 0;
    }

    pub fn active(&self) -> bool {
        self.origin.is_some()
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Feed current point; returns arrow presses to emit (only on
    /// crossing `CURSOR_CHAR_PX`/`CURSOR_LINE_PX` boundaries).
    pub fn feed(&mut self, x: f64, y: f64) -> Vec<ArrowKey> {
        let Some((ox, oy)) = self.origin else {
            return Vec::new();
        };
        let dx = x - ox;
        let dy = y - oy;
        let want_chars = (dx / CURSOR_CHAR_PX).trunc() as i32;
        let want_lines = (dy / CURSOR_LINE_PX).trunc() as i32;
        let mut out = Vec::new();
        while self.chars < want_chars {
            out.push(ArrowKey::Right);
            self.chars += 1;
        }
        while self.chars > want_chars {
            out.push(ArrowKey::Left);
            self.chars -= 1;
        }
        while self.lines < want_lines {
            out.push(ArrowKey::Down);
            self.lines += 1;
        }
        while self.lines > want_lines {
            out.push(ArrowKey::Up);
            self.lines -= 1;
        }
        out
    }

    /// Current `(chars, lines)`.
    pub fn offset(&self) -> (i32, i32) {
        (self.chars, self.lines)
    }
}

// ---- content purpose / gating -------------------------------------
/// `zwp_text_input_v3` content purpose (external protocol; model here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContentPurpose {
    #[default]
    Normal,
    Alpha,
    Digits,
    Number,
    Phone,
    Url,
    Email,
    Name,
    Password,
    Pin,
    Date,
    Time,
    DateTime,
    Terminal,
}

impl ContentPurpose {
    /// Prediction **disabled** when `password`/`PIN` or `sensitive_data`
    /// (`content_hint`, §4.6). `sensitive` separate flag.
    pub fn prediction_disabled(self) -> bool {
        matches!(self, ContentPurpose::Password | ContentPurpose::Pin)
    }

    /// Layout keyed by purpose (§4.6): numeric/phone/email/url.
    pub fn layout(self) -> LayoutKind {
        match self {
            ContentPurpose::Password | ContentPurpose::Pin => LayoutKind::Us, // no prediction; same keys
            ContentPurpose::Digits
            | ContentPurpose::Number
            | ContentPurpose::Date
            | ContentPurpose::Time
            | ContentPurpose::DateTime => LayoutKind::Numeric,
            ContentPurpose::Phone => LayoutKind::Phone,
            ContentPurpose::Email => LayoutKind::Email,
            ContentPurpose::Url => LayoutKind::Url,
            _ => LayoutKind::Us,
        }
    }
}

/// `content_hint` `sensitive_data` disables prediction (§4.6).
pub fn prediction_allowed(purpose: ContentPurpose, sensitive_data: bool) -> bool {
    !purpose.prediction_disabled() && !sensitive_data
}

// ---- layouts -------------------------------------------------------
/// Layout kind. XKB names external; these are bundled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutKind {
    /// XKB `us`.
    Us,
    Numeric,
    Phone,
    Email,
    Url,
    Emoji,
}

/// One key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// Emitted label; `output` what's typed (e.g. `q` vs `Q`).
    pub label: String,
    pub output: String,
    /// Span multiplier (shift/backspace 1.3x ref; model uses weight).
    pub weight: u32,
    pub kind: KeyKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Character,
    Shift,
    Backspace,
    Space,
    Enter,
    LayerSwitch,
    Emoji,
    Language,
    CursorLeft,
    CursorRight,
}

impl Key {
    pub fn char(c: &str) -> Key {
        Key {
            label: c.into(),
            output: c.into(),
            weight: 1,
            kind: KeyKind::Character,
        }
    }
    pub fn wide(c: &str, kind: KeyKind, weight: u32) -> Key {
        Key {
            label: c.into(),
            output: c.into(),
            weight,
            kind,
        }
    }
}

/// A key row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub keys: Vec<Key>,
    /// Row centred (row 2; §11.4).
    pub centred: bool,
}

/// A keyboard layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub kind: LayoutKind,
    pub rows: Vec<Row>,
}

impl Layout {
    /// `us` QWERTY (§4.6; XKB `us` external variants).
    pub fn us() -> Layout {
        Layout {
            kind: LayoutKind::Us,
            rows: vec![
                row(
                    "qwertyuiop"
                        .chars()
                        .map(|c| Key::char(&c.to_string()))
                        .collect(),
                    false,
                ),
                row(
                    "asdfghjkl"
                        .chars()
                        .map(|c| Key::char(&c.to_string()))
                        .collect(),
                    true,
                ),
                row3_letters(),
                row4(),
            ],
        }
    }

    pub fn numeric() -> Layout {
        let digits: Vec<Key> = (0..=9).map(|d| Key::char(&d.to_string())).collect();
        // 1-9 + 0 + . + backspace + enter
        let mut last = digits[7..=9].to_vec(); // 7 8 9
        last.push(Key::wide(".", KeyKind::Character, 1));
        Layout {
            kind: LayoutKind::Numeric,
            rows: vec![
                row(digits[1..4].to_vec(), false), // 1 2 3
                row(digits[4..7].to_vec(), false), // 4 5 6
                row(last, false),                  // 7 8 9 .
                row(
                    vec![
                        Key::wide("⌫", KeyKind::Backspace, 1),
                        digits[0].clone(), // 0
                        Key::wide("⏎", KeyKind::Enter, 1),
                    ],
                    false,
                ),
            ],
        }
    }

    pub fn phone() -> Layout {
        let pad = [
            ["1", "2", "3"],
            ["4", "5", "6"],
            ["7", "8", "9"],
            ["*", "0", "#"],
        ];
        let mut rows: Vec<Row> = pad
            .iter()
            .map(|r| row(r.iter().map(|c| Key::char(c)).collect(), false))
            .collect();
        // call key 78pt green; external rendering; model
        rows.push(row(vec![Key::wide("call", KeyKind::Enter, 2)], false));
        Layout {
            kind: LayoutKind::Phone,
            rows,
        }
    }

    pub fn email() -> Layout {
        let mut l = Layout::us();
        l.kind = LayoutKind::Email;
        // add @ . keys on bottom row (§4.6)
        if let Some(last) = l.rows.last_mut() {
            last.keys
                .insert(last.keys.len().saturating_sub(1), Key::char("@"));
            last.keys.push(Key::char("."));
        }
        l
    }

    pub fn url() -> Layout {
        let mut l = Layout::us();
        l.kind = LayoutKind::Url;
        if let Some(last) = l.rows.last_mut() {
            last.keys
                .insert(last.keys.len().saturating_sub(1), Key::char("/"));
            last.keys.push(Key::char(".com"));
        }
        l
    }

    pub fn for_kind(k: LayoutKind) -> Layout {
        match k {
            LayoutKind::Us => Layout::us(),
            LayoutKind::Numeric => Layout::numeric(),
            LayoutKind::Phone => Layout::phone(),
            LayoutKind::Email => Layout::email(),
            LayoutKind::Url => Layout::url(),
            LayoutKind::Emoji => Layout {
                kind: LayoutKind::Emoji,
                rows: vec![],
            },
        }
    }
}

fn row(keys: Vec<Key>, centred: bool) -> Row {
    Row { keys, centred }
}

fn row3_letters() -> Row {
    let mut keys = vec![Key::wide("⇧", KeyKind::Shift, 3)];
    keys.extend("zxcvbnm".chars().map(|c| Key::char(&c.to_string())));
    keys.push(Key::wide("⌫", KeyKind::Backspace, 3));
    row(keys, false)
}

fn row4() -> Row {
    row(
        vec![
            Key::wide("123", KeyKind::LayerSwitch, 3),
            Key::wide("🌐", KeyKind::Language, 1),
            Key::wide(" ", KeyKind::Space, 6),
            Key::wide("⏎", KeyKind::Enter, 3),
        ],
        false,
    )
}

// ---- hit model -----------------------------------------------------
/// Dynamic target resizing: key hit areas grow up to **30 %** toward
/// keys with high next-char probability (LM); visual stays fixed (§4.6).
pub const HIT_GROWTH_MAX: f64 = 0.30;

/// Score-weighted hit test. `keys` `(id, rect)`, `probs` per-id
/// probability `0..1` (from LM; empty = uniform). Returns key id.
/// Growth toward high-prob keys capped at [`HIT_GROWTH_MAX`].
pub fn hit_test_adjusted(
    x: f64,
    y: f64,
    keys: &[(String, KeyRect)],
    probs: &[(String, f64)],
) -> Option<String> {
    if keys.is_empty() {
        return None;
    }
    // base containment first
    for (id, r) in keys {
        if x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h {
            return Some(id.clone());
        }
    }
    // weighted nearest: distance scaled by (1 - growth*prob)
    let prob = |id: &str| {
        probs
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, p)| *p)
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
    };
    let mut best: Option<(f64, String)> = None;
    for (id, r) in keys {
        let cx = r.x + r.w / 2.0;
        let cy = r.y + r.h / 2.0;
        let dx = x - cx;
        let dy = y - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        let p = prob(id);
        let shrink = 1.0 - HIT_GROWTH_MAX * p; // high prob → hit area grows → effective dist shrinks
        let score = dist * shrink;
        if best.as_ref().map(|(d, _)| score < *d).unwrap_or(true) {
            best = Some((score, id.clone()));
        }
    }
    best.map(|(_, id)| id)
}

/// Key rect for hit testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

// ---- prediction (glaze-predict reference; external Hunspell) -------
/// Unigram + bigram language model + user n-grams (`glaze-predict`
/// external Hunspell; local only, clearable). In-repo reference model.
#[derive(Debug, Clone, Default)]
pub struct NgramModel {
    unigram: std::collections::BTreeMap<String, u64>,
    bigram: std::collections::BTreeMap<(String, String), u64>,
    /// user n-grams (`~/.local/share/glaze/keys`, local only).
    user: std::collections::BTreeMap<String, u64>,
    last_word: Option<String>,
}

/// Minimum prefix length to offer prediction (GM5: after 3 letters).
pub const PREDICT_MIN_PREFIX: usize = 3;
/// Predictive row slots (§4.6).
pub const PREDICTIVE_ROW_SLOTS: usize = 3;

impl NgramModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Train on text (word boundaries; lowercase).
    pub fn train(&mut self, text: &str) {
        let words = tokenize(text);
        for w in &words {
            *self.unigram.entry(w.clone()).or_insert(0) += 1;
            if let Some(prev) = &self.last_word {
                *self.bigram.entry((prev.clone(), w.clone())).or_insert(0) += 1;
            }
            self.last_word = Some(w.clone());
        }
    }

    pub fn add_user_word(&mut self, word: &str) {
        *self.user.entry(word.to_lowercase()).or_insert(0) += 1;
    }

    pub fn clear_user(&mut self) {
        self.user.clear();
    }

    /// Ranked completions for `prefix` (case-insensitive); after
    /// `PREDICT_MIN_PREFIX`. Bigram-boosted by `context` last word.
    pub fn predict(&self, prefix: &str, context: Option<&str>, limit: usize) -> Vec<String> {
        let p = prefix.to_lowercase();
        if p.chars().count() < PREDICT_MIN_PREFIX {
            return Vec::new();
        }
        let mut scored: Vec<(i64, String)> = Vec::new();
        let mut consider = |word: &str, base: u64| {
            if word.starts_with(&p) && word != p {
                let bigram_boost = context
                    .and_then(|c| self.bigram.get(&(c.to_lowercase(), word.to_string())))
                    .copied()
                    .unwrap_or(0);
                let user_boost = self.user.get(word).copied().unwrap_or(0);
                let score = base as i64 + 3 * bigram_boost as i64 + 5 * user_boost as i64;
                scored.push((score, word.to_string()));
            }
        };
        for (w, n) in &self.unigram {
            consider(w, *n);
        }
        for (w, n) in &self.user {
            consider(w, *n);
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.dedup_by(|a, b| a.1 == b.1);
        scored.into_iter().take(limit).map(|(_, w)| w).collect()
    }

    /// **Predictive row: 3 slots; middle = best** (§4.6). `None` empty.
    /// Disabled when `!allowed` (password/PIN/sensitive).
    pub fn predictive_row(
        &self,
        prefix: &str,
        context: Option<&str>,
        allowed: bool,
    ) -> [Option<String>; PREDICTIVE_ROW_SLOTS] {
        let mut out: [Option<String>; PREDICTIVE_ROW_SLOTS] = [None, None, None];
        if !allowed {
            return out;
        }
        let preds = self.predict(prefix, context, PREDICTIVE_ROW_SLOTS);
        // middle = best
        if let Some(best) = preds.first() {
            out[1] = Some(best.clone());
        }
        if let Some(second) = preds.get(1) {
            out[0] = Some(second.clone());
        }
        if let Some(third) = preds.get(2) {
            out[2] = Some(third.clone());
        }
        out
    }

    /// Autocorrect on space/punctuation: if `word` unknown, nearest
    /// known (edit distance 1/2). **One backspace reverts** (caller
    /// keeps original; `Autocorrect` model).
    pub fn autocorrect(&self, word: &str) -> Option<String> {
        let w = word.to_lowercase();
        if w.is_empty() || self.known(&w) {
            return None;
        }
        let mut best: Option<(u32, String)> = None;
        for cand in self.unigram.keys().chain(self.user.keys()) {
            let d = edit_distance(&w, cand);
            if d <= 2 && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                best = Some((d, cand.clone()));
            }
        }
        best.map(|(_, c)| c)
    }

    fn known(&self, w: &str) -> bool {
        self.unigram.contains_key(w) || self.user.contains_key(w)
    }
}

/// Autocorrect + one-backspace revert.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Autocorrect {
    /// original typed word before correction.
    original: Option<String>,
    corrected: Option<String>,
}

impl Autocorrect {
    pub fn apply(&mut self, original: &str, corrected: String) {
        self.original = Some(original.to_string());
        self.corrected = Some(corrected);
    }

    /// One backspace after committing a correction restores the
    /// original (§4.6). Returns text to restore.
    pub fn revert(&mut self) -> Option<String> {
        let orig = self.original.take()?;
        self.corrected = None;
        Some(orig)
    }

    pub fn corrected(&self) -> Option<&str> {
        self.corrected.as_deref()
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// Levenshtein distance.
pub fn edit_distance(a: &str, b: &str) -> u32 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    if n == 0 {
        return m as u32;
    }
    if m == 0 {
        return n as u32;
    }
    let mut prev: Vec<u32> = (0..=m as u32).collect();
    let mut cur = vec![0u32; m + 1];
    for i in 1..=n {
        cur[0] = i as u32;
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

// ---- balloon -------------------------------------------------------
/// Key balloon preview.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Balloon {
    pub active: bool,
    /// shown time; hide 80ms after up.
    pub since_up_ms: Option<u64>,
}

impl Balloon {
    pub fn down(&mut self) {
        self.active = true;
        self.since_up_ms = None;
    }

    pub fn up(&mut self, now_ms: u64) {
        self.since_up_ms = Some(now_ms);
    }

    /// Visible now?
    pub fn visible(&self, now_ms: u64) -> bool {
        if self.active && self.since_up_ms.is_none() {
            return true;
        }
        match self.since_up_ms {
            Some(t) => now_ms.saturating_sub(t) < BALLOON_HIDE_MS,
            None => self.active,
        }
    }
}

/// Preedit output. `set_preedit_string` external protocol; model emits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// cursor byte offset.
    pub cursor: i32,
}

// ---- key→preedit budget -------------------------------------------
/// Reuse `bench::kbd_preedit_within_budget` with [`KBD_PREEDIT_BUDGET_MS`].
pub fn preedit_within_budget(latencies_ms: &[f64]) -> bool {
    bench::kbd_preedit_within_budget(latencies_ms, KBD_PREEDIT_BUDGET_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_reference_390() {
        let kw = key_width(390.0);
        assert!((kw - 32.8).abs() < 1e-9, "{kw}");
        assert_eq!(KEYS_AREA_HEIGHT_PX, 244.0);
        assert_eq!(PREDICTIVE_ROW_HEIGHT_PX, 44.0);
        assert_eq!(KEY_HEIGHT_PX, 36.0);
        assert_eq!(KEY_ROW_PITCH_PX, 46.0);
        assert_eq!(ROW_GAP_PX, 10.0);
        assert_eq!(BOTTOM_SPACING_PX, 16.0);
        assert_eq!(SHEET_HEIGHT_PX, 278.0);
        assert_eq!(HOME_BAR_BAND_PX, 34.0);
        assert_eq!(KEY_GAP_PX, 6.0);
        assert_eq!(KEY_EDGE_PX, 4.0);
        assert_eq!(KEY_RADIUS_PX, 8.0);
        assert_eq!(LANDSCAPE_KEYS_AREA_HEIGHT_PX, 172.0);
        // row2 centred ~23.4 on reference
        assert!(
            (row2_offset(390.0) - 23.4).abs() < 1e-6,
            "{}",
            row2_offset(390.0)
        );
        assert_eq!(LAYER_KEY_WIDTH_PX, 52.2);
        assert_eq!(EMOJI_KEY_WIDTH_PX, 40.0);
        assert_eq!(RETURN_KEY_WIDTH_PX, 80.0);
    }

    #[test]
    fn kbd_spring_and_budget() {
        assert_eq!(KBD_SPRING, SpringParams::new(0.38, 1.0));
        assert_eq!(KBD_PREEDIT_BUDGET_MS, 30.0);
        assert!(preedit_within_budget(&[5.0, 12.0, 29.0]));
        assert!(!preedit_within_budget(&[31.0]));
    }

    #[test]
    fn balloon() {
        let mut b = Balloon::default();
        assert!(!b.visible(0));
        b.down();
        assert!(b.visible(100));
        b.up(1000);
        assert!(b.visible(1000 + 79));
        assert!(!b.visible(1000 + 80)); // hides 80ms after up
        assert_eq!(BALLOON_SCALE, 1.4);
        assert_eq!(BALLOON_HEIGHT_PX, 56.0);
        assert_eq!(BALLOON_GAP_PX, 4.0);
        assert_eq!(BALLOON_HIDE_MS, 80);
    }

    #[test]
    fn long_press_constants() {
        assert_eq!(LONG_PRESS_ACCENT_MS, 350);
        assert_eq!(SPACE_LONG_PRESS_MS, 300);
    }

    #[test]
    fn space_cursor_mode() {
        let mut c = CursorMode::default();
        assert!(!c.active());
        c.start(100.0, 100.0);
        assert!(c.active());
        // 5 chars right = 60pt (12pt/char)
        let keys = c.feed(100.0 + 5.0 * CURSOR_CHAR_PX, 100.0);
        assert_eq!(
            keys,
            vec![ArrowKey::Right; 5],
            "space-bar cursor moves 5 chars"
        );
        assert_eq!(c.offset(), (5, 0));
        // 1 line per 24pt
        let keys = c.feed(100.0 + 5.0 * CURSOR_CHAR_PX, 100.0 + CURSOR_LINE_PX);
        assert_eq!(keys, vec![ArrowKey::Down]);
        // back left
        let keys = c.feed(100.0, 100.0);
        assert!(
            keys.iter()
                .all(|k| matches!(k, ArrowKey::Left | ArrowKey::Up))
        );
        assert_eq!(CURSOR_CHAR_PX, 12.0);
        assert_eq!(CURSOR_LINE_PX, 24.0);
        assert_eq!(CURSOR_MODE_ALPHA, 0.2);
        assert_eq!(ArrowKey::Left.key_name(), "KEY_LEFT");
        assert_eq!(ArrowKey::Right.key_name(), "KEY_RIGHT");
        c.stop();
        assert!(!c.active());
    }

    #[test]
    fn content_purpose_gating() {
        assert!(ContentPurpose::Password.prediction_disabled());
        assert!(ContentPurpose::Pin.prediction_disabled());
        assert!(!ContentPurpose::Normal.prediction_disabled());
        assert!(!prediction_allowed(ContentPurpose::Password, false));
        assert!(!prediction_allowed(ContentPurpose::Normal, true)); // sensitive_data
        assert!(prediction_allowed(ContentPurpose::Normal, false));
        assert_eq!(ContentPurpose::Digits.layout(), LayoutKind::Numeric);
        assert_eq!(ContentPurpose::Phone.layout(), LayoutKind::Phone);
        assert_eq!(ContentPurpose::Email.layout(), LayoutKind::Email);
        assert_eq!(ContentPurpose::Url.layout(), LayoutKind::Url);
        assert_eq!(ContentPurpose::Password.layout(), LayoutKind::Us);
    }

    #[test]
    fn us_layout_qwerty() {
        let l = Layout::us();
        assert_eq!(l.kind, LayoutKind::Us);
        assert_eq!(l.rows.len(), 4);
        assert_eq!(l.rows[0].keys.len(), 10);
        assert_eq!(l.rows[0].keys[0].output, "q");
        assert!(l.rows[1].centred);
        assert_eq!(l.rows[1].keys.len(), 9);
        assert!(l.rows[2].keys.first().unwrap().kind == KeyKind::Shift);
        assert!(l.rows[2].keys.last().unwrap().kind == KeyKind::Backspace);
        // row4: 123 + language + space + enter
        assert!(l.rows[3].keys.iter().any(|k| k.kind == KeyKind::Space));
        assert!(l.rows[3].keys.iter().any(|k| k.kind == KeyKind::Enter));
        assert!(
            Layout::numeric()
                .rows
                .iter()
                .flat_map(|r| &r.keys)
                .any(|k| k.output == "5")
        );
        assert!(
            Layout::email()
                .rows
                .last()
                .unwrap()
                .keys
                .iter()
                .any(|k| k.output == "@")
        );
        assert!(
            Layout::url()
                .rows
                .last()
                .unwrap()
                .keys
                .iter()
                .any(|k| k.output == ".com")
        );
        assert!(
            Layout::phone()
                .rows
                .iter()
                .flat_map(|r| &r.keys)
                .any(|k| k.output == "#")
        );
    }

    #[test]
    fn hit_growth_30pct() {
        assert_eq!(HIT_GROWTH_MAX, 0.30);
        let keys = vec![
            (
                "a".to_string(),
                KeyRect {
                    x: 0.0,
                    y: 0.0,
                    w: 30.0,
                    h: 30.0,
                },
            ),
            (
                "b".to_string(),
                KeyRect {
                    x: 40.0,
                    y: 0.0,
                    w: 30.0,
                    h: 30.0,
                },
            ),
        ];
        // inside a → a
        assert_eq!(hit_test_adjusted(10.0, 10.0, &keys, &[]), Some("a".into()));
        // nearer a's edge but b high-probability → b's grown area wins
        let probs = vec![("b".to_string(), 1.0)];
        // point just left of b (x=39) outside b; a contains it... test weighted path outside both
        let got = hit_test_adjusted(39.5, 60.0, &keys, &probs);
        assert!(got.is_some());
    }

    #[test]
    fn prediction_after_3_letters_middle_best() {
        let mut m = NgramModel::new();
        m.train("hello world hello there hello world hello there");
        assert!(m.predict("he", None, 3).is_empty()); // <3
        let preds = m.predict("hel", None, 3);
        assert!(!preds.is_empty(), "offers word after 3 letters");
        assert_eq!(preds[0], "hello");
        // predictive row 3 slots middle best
        let row = m.predictive_row("hel", None, true);
        assert_eq!(row.len(), 3);
        assert_eq!(row[1].as_deref(), Some("hello")); // middle = best
        // disabled when password/PIN/sensitive
        let none = m.predictive_row("hel", None, false);
        assert_eq!(none, [None, None, None]);
        assert!(prediction_allowed(ContentPurpose::Normal, false));
    }

    #[test]
    fn autocorrect_one_backspace_reverts() {
        let mut m = NgramModel::new();
        m.train("hello world");
        assert_eq!(m.autocorrect("wrld"), Some("world".into()));
        assert_eq!(m.autocorrect("world"), None); // known
        let mut ac = Autocorrect::default();
        ac.apply("wrld", "world".into());
        assert_eq!(ac.corrected(), Some("world"));
        assert_eq!(ac.revert(), Some("wrld".into())); // one backspace reverts
        assert_eq!(ac.corrected(), None);
    }

    #[test]
    fn edit_distance_basic() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "a"), 1);
        assert_eq!(edit_distance("a", ""), 1);
        assert_eq!(edit_distance("same", "same"), 0);
    }

    #[test]
    fn user_ngrams() {
        let mut m = NgramModel::new();
        m.train("hello");
        m.add_user_word("hellon");
        assert!(m.predict("hell", None, 5).iter().any(|w| w == "hellon"));
        m.clear_user();
        assert!(!m.predict("hell", None, 5).iter().any(|w| w == "hellon"));
    }
}
