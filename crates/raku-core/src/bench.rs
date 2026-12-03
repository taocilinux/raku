//! Benchmark harness data model and frame-time gate (design §6.10, GM1).
//!
//! Portable, deterministic counterpart to the compositor's `bench.rs`
//! (`glaze-compositor --bench`, `docs/external/bench.md`). The compositor
//! emits one [`FrameRecord`] per rendered frame as JSONL; everything here —
//! percentiles, jank, stalls, idle checks, 3-run median-of-p95, baseline
//! comparison, gate verdicts — is pure and unit-tested. Callers inject time
//! (`generated_unix_ns`) and host load; nothing reads the environment.
//!
//! Definitions (fixed so `summarize` and `gate` agree):
//!
//! - **frame time** per frame: `cpu_ms + gpu_ms`.
//! - **percentile**: nearest-rank on the sorted sample (`ceil(p/100·N)`,
//!   clamped); empty sample → 0. Every frame in the scenario counts,
//!   including `missed` frames and minute ticks.
//! - **jank**: fraction of frames with `missed == true` (`missed / frames`).
//! - **longest stall**: largest gap between consecutive `presented_ns`
//!   (records sorted by `seq`; `presented_ns` sorted within), ms; 0 if < 2.
//! - **scanout %**: `scanout / frames`.
//! - **idle-60s** ([`Scenario::Idle60s`]): `after_settle_frames` counts
//!   frames with `render_start_ns - scene_start_ns >= IDLE_SETTLE_NS`
//!   (1 s), excluding minute ticks (scene `<scenario>:minute-tick`);
//!   every non-tick render inside the scenario counts;
//!   `idle_zero_frames` = `after_settle_frames == 0`.
//!   **GM1 acceptance: `idle-60s` renders 0 frames after the first 1 s
//!   (± minute tick).**
//! - **minute tick**: scene `<scenario>:minute-tick` (see [`is_minute_tick`]);
//!   the compositor must label its §6.8 clock-only render that way.
//!   [`CLOCK_DAMAGE_PX_MAX`] (60x20 pt) documents the expected damage.
//! - **3 runs, median of p95**: [`median_of_p95`] / [`Baseline::from_runs`]
//!   reduce N ≥ 1 runs per scenario to the median.
//! - **noisy host**: host load avg > [`NOISY_HOST_LOAD_AVG`] (2) →
//!   [`GateExit::NoisyHost`], exit 2, checked before any metric.
//! - **regression**: current median p95 ≤ baseline p95 · (1 + tolerance),
//!   default tolerance [`DEFAULT_TOLERANCE`] (0.10). Missing scenario in
//!   current runs → [`GateFailure::ScenarioMissing`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Interactive-frame budget at 60 Hz (design §6.10 "p95 ≤ 16.6 ms").
pub const FRAME_P95_BUDGET_MS: f64 = 16.6;
/// Jank budget (design §6.10 "jank ≤ 5 %").
pub const JANK_MAX_FRACTION: f64 = 0.05;
/// Baseline regression tolerance (design §6.10 `gate.py --tolerance 0.10`).
pub const DEFAULT_TOLERANCE: f64 = 0.10;
/// Noisy-host abort (design §6.10 "host load avg > 2", exit 2).
pub const NOISY_HOST_LOAD_AVG: f64 = 2.0;
/// Key-press → preedit latency budget, ms (design §6.10, GM5).
pub const KBD_KEY_TO_PREEDIT_BUDGET_MS: f64 = 30.0;
/// Idle settle before extra frames count against `idle-60s`, ns (1 s).
pub const IDLE_SETTLE_NS: u64 = 1_000_000_000;
/// One minute, ns (idle "± minute tick", §6.8 clock-only 1 render/min).
pub const MINUTE_TICK_NS: u64 = 60_000_000_000;
/// Clock-tick damage budget, px (§6.8 "~60x20 pt damage"; pt ≈ px at 1x).
pub const CLOCK_DAMAGE_PX_MAX: u64 = 60 * 20;
/// Scene suffix marking a minute-tick frame inside an idle scenario.
pub const MINUTE_TICK_SCENE_SUFFIX: &str = ":minute-tick";
/// Number of runs feeding a gate (design §6.10 "3 runs, median of p95").
pub const GATE_RUNS: usize = 3;
/// Baseline file name for the mobile VM (design GM1, §6.10).
pub const VM_LLVMPIPE_BASELINE: &str = "bench/baselines/vm-llvmpipe.json";
/// Mobile VM head, physical px (design §6.10 VM gate "828x1792 @2").
pub const VM_HEAD_WIDTH_PX: u32 = 828;
/// Mobile VM head, physical px.
pub const VM_HEAD_HEIGHT_PX: u32 = 1792;
/// Mobile VM head scale (→ 414x896 pt logical).
pub const VM_HEAD_SCALE: u32 = 2;

// ---------------------------------------------------------------------------
// Scenarios (design §6.10 `bench/scenarios/*.toml`)
// ---------------------------------------------------------------------------

/// Bench scenarios (design §6.10 table; kebab-case names match TOML + scene).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Scenario {
    /// 20 page flicks.
    HomeFlick,
    /// 20 open/close cycles over 3 apps.
    OpenClose,
    /// Continuous app-switcher scrub.
    SwitcherScrub,
    /// Quick deck pull.
    DeckPull,
    /// 40 keys typed into search.
    SearchType,
    /// 100 keys with key balloon on.
    KbdType,
    /// 10 rotations.
    Rotate,
    /// 60 s idle; renders 0 frames after the first 1 s (± minute tick).
    Idle60s,
}

impl Scenario {
    /// Stable kebab-case name; also the `scene` value in [`FrameRecord`]
    /// and the TOML `name`, file stem `bench/scenarios/<name>.toml`.
    pub const fn name(self) -> &'static str {
        match self {
            Scenario::HomeFlick => "home-flick",
            Scenario::OpenClose => "open-close",
            Scenario::SwitcherScrub => "switcher-scrub",
            Scenario::DeckPull => "deck-pull",
            Scenario::SearchType => "search-type",
            Scenario::KbdType => "kbd-type",
            Scenario::Rotate => "rotate",
            Scenario::Idle60s => "idle-60s",
        }
    }

    /// Parse a kebab-case scenario name.
    pub fn from_name(name: &str) -> Option<Scenario> {
        Scenario::ALL.iter().copied().find(|s| s.name() == name)
    }

    /// Every scenario, stable order.
    pub const ALL: [Scenario; 8] = [
        Scenario::HomeFlick,
        Scenario::OpenClose,
        Scenario::SwitcherScrub,
        Scenario::DeckPull,
        Scenario::SearchType,
        Scenario::KbdType,
        Scenario::Rotate,
        Scenario::Idle60s,
    ];

    /// Frame-time/jank-gated scenario (everything except `idle-60s`, which
    /// has its own 0-frame rule and no frames to p95).
    pub const fn is_interactive(self) -> bool {
        !matches!(self, Scenario::Idle60s)
    }

    /// Default action count from the design table.
    pub const fn default_actions(self) -> u64 {
        match self {
            Scenario::HomeFlick => 20,
            Scenario::OpenClose => 20,
            Scenario::SwitcherScrub => 1,
            Scenario::DeckPull => 1,
            Scenario::SearchType => 40,
            Scenario::KbdType => 100,
            Scenario::Rotate => 10,
            Scenario::Idle60s => 0,
        }
    }

    /// Default app count (`open-close`: 3 apps).
    pub const fn default_apps(self) -> u64 {
        match self {
            Scenario::OpenClose => 3,
            _ => 0,
        }
    }

    /// Default scenario length, seconds (`idle-60s`: 60).
    pub const fn default_duration_s(self) -> u64 {
        match self {
            Scenario::Idle60s => 60,
            _ => 0,
        }
    }

    /// Scene name of the allowed minute tick inside this scenario.
    pub fn minute_tick_scene(self) -> String {
        format!("{}{MINUTE_TICK_SCENE_SUFFIX}", self.name())
    }
}

/// Canonical scenario file (`bench/scenarios/<name>.toml`, design §6.10).
///
/// ```toml
/// name = "idle-60s"
/// description = "..."
/// duration_s = 60
/// # optional glaze-touch::synth track (docs/external/glaze-touch.md)
/// track = "idle"
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioFile {
    /// Kebab-case name; must equal the known scenario it configures.
    pub name: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: String,
    /// Action count override (flicks / cycles / keys / rotations).
    #[serde(default)]
    pub actions: Option<u64>,
    /// App count override (`open-close`).
    #[serde(default)]
    pub apps: Option<u64>,
    /// Duration override, seconds.
    #[serde(default)]
    pub duration_s: Option<u64>,
    /// `glaze-touch::synth` track name for synthetic touch injection.
    #[serde(default)]
    pub track: Option<String>,
    /// Key balloon on (`kbd-type`).
    #[serde(default)]
    pub balloon: Option<bool>,
}

impl ScenarioFile {
    /// Parse and validate a scenario TOML document.
    pub fn parse(text: &str) -> Result<ScenarioFile, BenchError> {
        let file: ScenarioFile = toml::from_str(text).map_err(|e| BenchError::Toml {
            message: e.to_string(),
        })?;
        file.validate()?;
        Ok(file)
    }

    /// Known scenario this file configures.
    pub fn scenario(&self) -> Option<Scenario> {
        Scenario::from_name(&self.name)
    }

    /// Validate: name is a known scenario; numeric sanity.
    pub fn validate(&self) -> Result<(), BenchError> {
        if self.scenario().is_none() {
            return Err(BenchError::UnknownScenario {
                name: self.name.clone(),
            });
        }
        Ok(())
    }

    /// Resolved action count (override or design default).
    pub fn resolved_actions(&self) -> u64 {
        self.actions
            .or_else(|| self.scenario().map(Scenario::default_actions))
            .unwrap_or(0)
    }

    /// Resolved app count.
    pub fn resolved_apps(&self) -> u64 {
        self.apps
            .or_else(|| self.scenario().map(Scenario::default_apps))
            .unwrap_or(0)
    }

    /// Resolved duration, seconds.
    pub fn resolved_duration_s(&self) -> u64 {
        self.duration_s
            .or_else(|| self.scenario().map(Scenario::default_duration_s))
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Per-frame records + JSONL
// ---------------------------------------------------------------------------

/// Per-frame record (design §6.10 exact schema).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameRecord {
    /// Monotonic frame sequence number.
    pub seq: u64,
    /// Scenario name; minute ticks use `<scenario>:minute-tick`.
    pub scene: String,
    /// Target presentation time, ns (CLOCK_MONOTONIC).
    pub target_vblank_ns: u64,
    /// Render start time, ns.
    pub render_start_ns: u64,
    /// CPU render time, ms.
    pub cpu_ms: f64,
    /// GPU render time, ms (0 when not measurable; see `docs/external/frame-sched.md`).
    pub gpu_ms: f64,
    /// Presentation time, ns (vblank feedback; `wp_presentation`).
    pub presented_ns: u64,
    /// Deadline missed.
    pub missed: bool,
    /// Damage area, px.
    pub damage_px: u64,
    /// Direct scanout used.
    pub scanout: bool,
    /// Material tier in force (`T0`/`T1`/`T2`/`paper`, see design §1.2).
    pub tier: String,
}

impl FrameRecord {
    /// Frame time, ms (`cpu_ms + gpu_ms`).
    pub fn render_ms(&self) -> f64 {
        self.cpu_ms + self.gpu_ms
    }

    /// Whether this frame is an allowed idle minute tick.
    pub fn is_minute_tick(&self, scenario: &str) -> bool {
        is_minute_tick(scenario, &self.scene)
    }
}

/// Whether a frame inside `scenario` counts as an allowed minute tick:
/// explicit `<scenario>:minute-tick` scene label (§6.8 clock-only render,
/// `damage_px <= CLOCK_DAMAGE_PX_MAX`; labelled by the compositor).
pub fn is_minute_tick(scenario: &str, scene: &str) -> bool {
    scene == format!("{scenario}{MINUTE_TICK_SCENE_SUFFIX}")
}

/// Benchmark input/parse error.
#[derive(Debug, Clone, PartialEq)]
pub enum BenchError {
    /// JSONL line failed to parse (1-based line number).
    Json { line: usize, message: String },
    /// Scenario TOML failed to parse.
    Toml { message: String },
    /// Unknown scenario name.
    UnknownScenario { name: String },
    /// Underlying I/O failure (`raku-bench` CLI).
    Io { message: String },
}

impl fmt::Display for BenchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BenchError::Json { line, message } => write!(f, "jsonl line {line}: {message}"),
            BenchError::Toml { message } => write!(f, "scenario toml: {message}"),
            BenchError::UnknownScenario { name } => write!(f, "unknown scenario: {name}"),
            BenchError::Io { message } => write!(f, "io: {message}"),
        }
    }
}

impl std::error::Error for BenchError {}

impl From<std::io::Error> for BenchError {
    fn from(e: std::io::Error) -> Self {
        BenchError::Io {
            message: e.to_string(),
        }
    }
}

/// Parse a `frames.jsonl` log: one [`FrameRecord`] per line, blank lines
/// skipped; any other malformed line is an error with its 1-based number.
pub fn parse_frames_jsonl(text: &str) -> Result<Vec<FrameRecord>, BenchError> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let rec: FrameRecord = serde_json::from_str(line).map_err(|e| BenchError::Json {
            line: i + 1,
            message: e.to_string(),
        })?;
        out.push(rec);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

/// Nearest-rank percentile (`p` in 0..=100) on finite values; empty → 0.
pub fn percentile(values: &[f64], p: f64) -> f64 {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let p = p.clamp(0.0, 100.0);
    let rank = ((p / 100.0) * v.len() as f64).ceil() as usize;
    let idx = rank.saturating_sub(1).min(v.len() - 1);
    v[idx]
}

/// Median (average of two middles on even N); empty → 0.
pub fn median(values: &[f64]) -> f64 {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Per-scenario percentiles, jank, stall, … (see module docs for definitions).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Summary {
    /// Scenario name (`scene`).
    pub scenario: String,
    /// Frames rendered in the scenario (incl. missed + minute ticks).
    pub frames: u64,
    /// Frames with `missed == true`.
    pub missed: u64,
    /// p50 frame time, ms.
    pub p50_ms: f64,
    /// p95 frame time, ms.
    pub p95_ms: f64,
    /// p99 frame time, ms.
    pub p99_ms: f64,
    /// Max frame time, ms.
    pub max_ms: f64,
    /// `missed / frames` (0 when no frames).
    pub jank: f64,
    /// Longest gap between consecutive presentations, ms.
    pub longest_stall_ms: f64,
    /// `scanout / frames`.
    pub scanout_fraction: f64,
    /// Total damage, px.
    pub damage_px_total: u64,
    /// Frames after settle not counting minute ticks (idle-60s rule).
    pub after_settle_frames: u64,
    /// Allowed minute ticks seen.
    pub minute_ticks: u64,
    /// `Some(idle)` for `idle-60s`: `after_settle_frames == 0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_zero_frames: Option<bool>,
    /// Total scheduler wakeups in the window when measured externally
    /// (§6.8; not part of `frames.jsonl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wakeups: Option<u64>,
}

/// Summarise records for `scenario`. Records are filtered to `scene ==
/// scenario` or `scene == scenario:minute-tick`, sorted by `seq`.
pub fn summarize(scenario: &str, records: &[FrameRecord]) -> Summary {
    let tick_scene = format!("{scenario}{MINUTE_TICK_SCENE_SUFFIX}");
    let mut filtered: Vec<&FrameRecord> = records
        .iter()
        .filter(|r| r.scene == scenario || r.scene == tick_scene)
        .collect();
    filtered.sort_by_key(|r| r.seq);

    let frames = filtered.len() as u64;
    let missed = filtered.iter().filter(|r| r.missed).count() as u64;
    let render_ms: Vec<f64> = filtered.iter().map(|r| r.render_ms()).collect();
    let scanout = filtered.iter().filter(|r| r.scanout).count() as u64;
    let damage_px_total = filtered.iter().map(|r| r.damage_px).sum();

    // longest stall over consecutive presentation times.
    let mut presented: Vec<u64> = filtered.iter().map(|r| r.presented_ns).collect();
    presented.sort_unstable();
    let longest_stall_ms = presented
        .windows(2)
        .map(|w| w[1].saturating_sub(w[0]) as f64 / 1_000_000.0)
        .fold(0.0_f64, f64::max);

    // idle-60s: scene start = earliest render start in scenario.
    let scene_start = filtered
        .iter()
        .map(|r| r.render_start_ns)
        .min()
        .unwrap_or(0);
    let mut after_settle_frames = 0u64;
    let mut minute_ticks = 0u64;
    for r in &filtered {
        let tick = r.is_minute_tick(scenario);
        if tick {
            minute_ticks += 1;
        }
        if r.render_start_ns.saturating_sub(scene_start) >= IDLE_SETTLE_NS && !tick {
            after_settle_frames += 1;
        }
    }

    let is_idle = scenario == Scenario::Idle60s.name();
    Summary {
        scenario: scenario.to_string(),
        frames,
        missed,
        p50_ms: percentile(&render_ms, 50.0),
        p95_ms: percentile(&render_ms, 95.0),
        p99_ms: percentile(&render_ms, 99.0),
        max_ms: render_ms.iter().copied().fold(0.0_f64, f64::max),
        jank: if frames == 0 {
            0.0
        } else {
            missed as f64 / frames as f64
        },
        longest_stall_ms,
        scanout_fraction: if frames == 0 {
            0.0
        } else {
            scanout as f64 / frames as f64
        },
        damage_px_total,
        after_settle_frames,
        minute_ticks,
        idle_zero_frames: if is_idle {
            Some(after_settle_frames == 0)
        } else {
            None
        },
        wakeups: None,
    }
}

/// Discover scenario names present in a log (minute-tick suffix stripped,
/// empty scene dropped, sorted).
pub fn scenarios_in(records: &[FrameRecord]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for r in records {
        let name = r
            .scene
            .strip_suffix(MINUTE_TICK_SCENE_SUFFIX)
            .unwrap_or(&r.scene);
        if !name.is_empty() {
            set.insert(name.to_string());
        }
    }
    set.into_iter().collect()
}

/// Median of per-run p95 values (design §6.10 "3 runs, median of p95").
pub fn median_of_p95(runs: &[Summary]) -> f64 {
    let p95s: Vec<f64> = runs.iter().map(|s| s.p95_ms).collect();
    median(&p95s)
}

/// Key-press → preedit p95 within `budget_ms` (empty → true).
pub fn kbd_preedit_within_budget(latencies_ms: &[f64], budget_ms: f64) -> bool {
    percentile(latencies_ms, 95.0) <= budget_ms
}

// ---------------------------------------------------------------------------
// Baseline
// ---------------------------------------------------------------------------

fn default_tolerance() -> f64 {
    DEFAULT_TOLERANCE
}

/// Saved baseline (`bench/baselines/<device>.json`, e.g. `vm-llvmpipe.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    /// Device name, e.g. `vm-llvmpipe`, `h2a`.
    pub device: String,
    /// Creation time, ns since Unix epoch (caller-injected; 0 if unknown).
    pub generated_unix_ns: u64,
    /// Per-scenario median-of-N summaries keyed by scenario name.
    pub scenarios: BTreeMap<String, Summary>,
    /// Default regression tolerance.
    #[serde(default = "default_tolerance")]
    pub tolerance: f64,
}

impl Baseline {
    /// Build a baseline from N runs (3-run median of p95 per scenario;
    /// other numeric fields are medians; frames/missed are rounded medians).
    pub fn from_runs(
        device: &str,
        generated_unix_ns: u64,
        runs: &[Vec<FrameRecord>],
        tolerance: f64,
    ) -> Baseline {
        let mut names = BTreeSet::new();
        for run in runs {
            names.extend(scenarios_in(run));
        }
        let mut scenarios = BTreeMap::new();
        for name in names {
            let per_run: Vec<Summary> = runs.iter().map(|r| summarize(&name, r)).collect();
            scenarios.insert(name.clone(), reduce_runs(&name, &per_run));
        }
        Baseline {
            device: device.to_string(),
            generated_unix_ns,
            scenarios,
            tolerance,
        }
    }

    /// Parse a baseline JSON document.
    pub fn parse(text: &str) -> Result<Baseline, BenchError> {
        serde_json::from_str(text).map_err(|e| BenchError::Json {
            line: 0,
            message: e.to_string(),
        })
    }

    /// Serialize pretty JSON.
    pub fn to_json(&self) -> Result<String, BenchError> {
        serde_json::to_string_pretty(self).map_err(|e| BenchError::Json {
            line: 0,
            message: e.to_string(),
        })
    }
}

/// Reduce per-run summaries to one (median per field; `p95_ms` =
/// [`median_of_p95`]; frames/missed rounded).
pub fn reduce_runs(scenario: &str, runs: &[Summary]) -> Summary {
    let med = |f: &dyn Fn(&Summary) -> f64| -> f64 {
        let vals: Vec<f64> = runs.iter().map(f).collect();
        median(&vals)
    };
    let frames = med(&|s| s.frames as f64).round() as u64;
    let missed = med(&|s| s.missed as f64).round() as u64;
    let p95_ms = median_of_p95(runs);
    let idle_zero = if scenario == Scenario::Idle60s.name() {
        let votes: Vec<f64> = runs
            .iter()
            .map(|s| {
                if s.idle_zero_frames == Some(true) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        Some(median(&votes) >= 0.5)
    } else {
        None
    };
    Summary {
        scenario: scenario.to_string(),
        frames,
        missed,
        p50_ms: med(&|s| s.p50_ms),
        p95_ms,
        p99_ms: med(&|s| s.p99_ms),
        max_ms: med(&|s| s.max_ms),
        jank: med(&|s| s.jank),
        longest_stall_ms: med(&|s| s.longest_stall_ms),
        scanout_fraction: med(&|s| s.scanout_fraction),
        damage_px_total: med(&|s| s.damage_px_total as f64).round() as u64,
        after_settle_frames: med(&|s| s.after_settle_frames as f64).round() as u64,
        minute_ticks: med(&|s| s.minute_ticks as f64).round() as u64,
        idle_zero_frames: idle_zero,
        wakeups: None,
    }
}

// ---------------------------------------------------------------------------
// Gate
// ---------------------------------------------------------------------------

/// Gate outcome class (design §6.10 CLI semantics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GateExit {
    /// All checks pass. Exit 0.
    Pass,
    /// One or more checks failed. Exit 1.
    Fail,
    /// Host load avg > [`NOISY_HOST_LOAD_AVG`]; results discarded. Exit 2.
    NoisyHost,
}

impl GateExit {
    /// Process exit code.
    pub const fn code(self) -> u8 {
        match self {
            GateExit::Pass => 0,
            GateExit::Fail => 1,
            GateExit::NoisyHost => 2,
        }
    }
}

/// One failed check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum GateFailure {
    /// Interactive scenario median p95 over [`FRAME_P95_BUDGET_MS`].
    P95OverBudget {
        scenario: String,
        p95_ms: f64,
        budget_ms: f64,
    },
    /// Jank over [`JANK_MAX_FRACTION`].
    JankOverBudget {
        scenario: String,
        jank: f64,
        budget: f64,
    },
    /// `idle-60s` rendered frames after settle (not counting minute ticks).
    IdleRendersFrames {
        scenario: String,
        after_settle_frames: u64,
    },
    /// p95 regression vs baseline beyond tolerance.
    P95Regression {
        scenario: String,
        current_ms: f64,
        baseline_ms: f64,
        tolerance: f64,
    },
    /// Scenario in baseline (or filter) missing from current runs.
    ScenarioMissing { scenario: String },
    /// Key-press → preedit p95 over [`KBD_KEY_TO_PREEDIT_BUDGET_MS`].
    KbdPreeditOverBudget { p95_ms: f64, budget_ms: f64 },
}

/// Full gate verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateVerdict {
    /// Exit class.
    pub exit: GateExit,
    /// `exit == Pass`.
    pub pass: bool,
    /// Host load average at gate time, if measured.
    pub host_load: Option<f64>,
    /// Tolerance used for baseline regression.
    pub tolerance: f64,
    /// Every failed check (empty on pass; empty when noisy host).
    pub failures: Vec<GateFailure>,
    /// Per-scenario current summaries (median reduction across runs).
    pub scenarios: BTreeMap<String, Summary>,
}

/// Inputs to [`check_gate`].
#[derive(Debug, Clone, Default)]
pub struct GateInput<'a> {
    /// Per-scenario current summaries **already reduced** across runs
    /// (see [`median_of_p95`]/[`reduce_runs`]; CLI reduces N runs for you).
    pub current: &'a [Summary],
    /// Saved baseline; `None` → no regression checks.
    pub baseline: Option<&'a Baseline>,
    /// Regression tolerance; `None` → baseline's or [`DEFAULT_TOLERANCE`].
    pub tolerance: Option<f64>,
    /// Host 1-min load average; `None` → skip noisy-host check.
    pub host_load: Option<f64>,
    /// Key-press→preedit p95, ms; `None` → skip.
    pub kbd_preedit_p95_ms: Option<f64>,
    /// Restrict checks to these scenarios; empty → all in `current`.
    pub scenarios: &'a [String],
}

/// Apply the design §6.10 VM gate to already-reduced summaries.
///
/// 1. noisy host (load > 2) → [`GateExit::NoisyHost`], no other checks;
/// 2. interactive scenario p95 ≤ [`FRAME_P95_BUDGET_MS`];
/// 3. jank ≤ [`JANK_MAX_FRACTION`];
/// 4. `idle-60s` renders 0 frames after first 1 s (± minute tick);
/// 5. p95 regression ≤ tolerance vs `baseline` (missing scenario fails);
/// 6. key-press→preedit p95 ≤ [`KBD_KEY_TO_PREEDIT_BUDGET_MS`].
pub fn check_gate(input: &GateInput<'_>) -> GateVerdict {
    let tolerance = input
        .tolerance
        .or_else(|| input.baseline.map(|b| b.tolerance))
        .unwrap_or(DEFAULT_TOLERANCE);
    let host_load = input.host_load;

    if let Some(load) = host_load
        && load > NOISY_HOST_LOAD_AVG
    {
        return GateVerdict {
            exit: GateExit::NoisyHost,
            pass: false,
            host_load,
            tolerance,
            failures: Vec::new(),
            scenarios: BTreeMap::new(),
        };
    }

    let wanted =
        |name: &str| input.scenarios.is_empty() || input.scenarios.iter().any(|s| s == name);

    let mut failures = Vec::new();
    let mut scenarios: BTreeMap<String, Summary> = BTreeMap::new();
    for s in input.current {
        if !wanted(&s.scenario) {
            continue;
        }
        scenarios.insert(s.scenario.clone(), s.clone());

        let is_idle = s.scenario == Scenario::Idle60s.name();
        if !is_idle {
            if s.p95_ms > FRAME_P95_BUDGET_MS {
                failures.push(GateFailure::P95OverBudget {
                    scenario: s.scenario.clone(),
                    p95_ms: s.p95_ms,
                    budget_ms: FRAME_P95_BUDGET_MS,
                });
            }
            if s.jank > JANK_MAX_FRACTION {
                failures.push(GateFailure::JankOverBudget {
                    scenario: s.scenario.clone(),
                    jank: s.jank,
                    budget: JANK_MAX_FRACTION,
                });
            }
        } else if s.idle_zero_frames == Some(false) || s.after_settle_frames > 0 {
            failures.push(GateFailure::IdleRendersFrames {
                scenario: s.scenario.clone(),
                after_settle_frames: s.after_settle_frames,
            });
        }
    }

    if let Some(base) = input.baseline {
        // explicit filter wins; otherwise every baseline scenario must appear.
        let names: Vec<String> = if input.scenarios.is_empty() {
            base.scenarios.keys().cloned().collect()
        } else {
            input.scenarios.to_vec()
        };
        for name in names {
            let Some(reference) = base.scenarios.get(&name) else {
                continue;
            };
            match scenarios.get(&name) {
                None => failures.push(GateFailure::ScenarioMissing {
                    scenario: name.clone(),
                }),
                Some(cur) => {
                    let limit = reference.p95_ms * (1.0 + tolerance);
                    if cur.p95_ms > limit {
                        failures.push(GateFailure::P95Regression {
                            scenario: name.clone(),
                            current_ms: cur.p95_ms,
                            baseline_ms: reference.p95_ms,
                            tolerance,
                        });
                    }
                }
            }
        }
    }

    // explicitly requested scenarios must exist in current runs
    for name in input.scenarios {
        if wanted(name)
            && !scenarios.contains_key(name)
            && !failures
                .iter()
                .any(|f| matches!(f, GateFailure::ScenarioMissing { scenario } if scenario == name))
        {
            failures.push(GateFailure::ScenarioMissing {
                scenario: name.clone(),
            });
        }
    }

    if let Some(p95) = input.kbd_preedit_p95_ms
        && !kbd_preedit_within_budget(&[p95], KBD_KEY_TO_PREEDIT_BUDGET_MS)
    {
        failures.push(GateFailure::KbdPreeditOverBudget {
            p95_ms: p95,
            budget_ms: KBD_KEY_TO_PREEDIT_BUDGET_MS,
        });
    }

    let pass = failures.is_empty();
    GateVerdict {
        exit: if pass { GateExit::Pass } else { GateExit::Fail },
        pass,
        host_load,
        tolerance,
        failures,
        scenarios,
    }
}

/// Convenience: reduce N runs per scenario, then gate (design §6.10
/// "3 runs, median of p95"). `runs` = per-run record lists (JSONL logs).
pub fn check_gate_runs(
    runs: &[Vec<FrameRecord>],
    baseline: Option<&Baseline>,
    tolerance: Option<f64>,
    host_load: Option<f64>,
    kbd_preedit_p95_ms: Option<f64>,
    scenario_filter: &[String],
) -> GateVerdict {
    let mut names = BTreeSet::new();
    for run in runs {
        names.extend(scenarios_in(run));
    }
    let current: Vec<Summary> = names
        .into_iter()
        .filter(|n| scenario_filter.is_empty() || scenario_filter.contains(n))
        .map(|name| {
            reduce_runs(
                &name,
                &runs.iter().map(|r| summarize(&name, r)).collect::<Vec<_>>(),
            )
        })
        .collect();
    check_gate(&GateInput {
        current: &current,
        baseline,
        tolerance,
        host_load,
        kbd_preedit_p95_ms,
        scenarios: scenario_filter,
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(
        scene: &str,
        seq: u64,
        render_start_ns: u64,
        cpu_ms: f64,
        presented_ns: u64,
    ) -> FrameRecord {
        FrameRecord {
            seq,
            scene: scene.to_string(),
            target_vblank_ns: presented_ns.saturating_sub(8_000_000),
            render_start_ns,
            cpu_ms,
            gpu_ms: 0.0,
            presented_ns,
            missed: false,
            damage_px: 100,
            scanout: false,
            tier: "T0".to_string(),
        }
    }

    fn scenario_frames(scenario: &str, n: u64, cpu_ms: f64) -> Vec<FrameRecord> {
        (0..n)
            .map(|i| {
                let t = i * 16_666_667;
                rec(scenario, i, t, cpu_ms, t + 8_000_000)
            })
            .collect()
    }

    // -- scenario table -----------------------------------------------------

    #[test]
    fn scenario_names_stable_and_roundtrip() {
        let names: Vec<&str> = Scenario::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(
            names,
            vec![
                "home-flick",
                "open-close",
                "switcher-scrub",
                "deck-pull",
                "search-type",
                "kbd-type",
                "rotate",
                "idle-60s"
            ]
        );
        for s in Scenario::ALL {
            assert_eq!(Scenario::from_name(s.name()), Some(s));
        }
        assert_eq!(Scenario::from_name("nope"), None);
    }

    #[test]
    fn scenario_defaults_match_design_table() {
        assert_eq!(Scenario::HomeFlick.default_actions(), 20);
        assert_eq!(Scenario::OpenClose.default_actions(), 20);
        assert_eq!(Scenario::OpenClose.default_apps(), 3);
        assert_eq!(Scenario::SearchType.default_actions(), 40);
        assert_eq!(Scenario::KbdType.default_actions(), 100);
        assert_eq!(Scenario::Rotate.default_actions(), 10);
        assert_eq!(Scenario::Idle60s.default_duration_s(), 60);
        assert!(
            Scenario::ALL
                .iter()
                .all(|s| s.is_interactive() == (*s != Scenario::Idle60s))
        );
    }

    #[test]
    fn scenario_file_parse_validate() {
        let f = ScenarioFile::parse(
            r#"
name = "kbd-type"
description = "100 keys, balloon on"
balloon = true
"#,
        )
        .unwrap();
        assert_eq!(f.scenario(), Some(Scenario::KbdType));
        assert_eq!(f.resolved_actions(), 100);
        assert_eq!(f.balloon, Some(true));

        // overrides
        let f = ScenarioFile::parse("name = \"home-flick\"\nactions = 5\n").unwrap();
        assert_eq!(f.resolved_actions(), 5);

        // unknown name rejected
        let err = ScenarioFile::parse("name = \"nope\"").unwrap_err();
        assert!(matches!(err, BenchError::UnknownScenario { .. }));
        // malformed toml rejected
        assert!(ScenarioFile::parse("name = ").is_err());
    }

    #[test]
    fn vm_head_constants_match_design() {
        assert_eq!(
            (VM_HEAD_WIDTH_PX, VM_HEAD_HEIGHT_PX, VM_HEAD_SCALE),
            (828, 1792, 2)
        );
        // → 414x896 pt logical
        assert_eq!(VM_HEAD_WIDTH_PX / VM_HEAD_SCALE, 414);
        assert_eq!(VM_HEAD_HEIGHT_PX / VM_HEAD_SCALE, 896);
        assert_eq!(GATE_RUNS, 3);
    }

    // -- JSONL --------------------------------------------------------------

    #[test]
    fn parse_frames_jsonl_roundtrip_skips_blank_lines() {
        let r = rec("home-flick", 0, 100, 4.5, 108_000_000);
        let line = serde_json::to_string(&r).unwrap();
        let text = format!("\n{line}\n\n   \n{line}\n");
        let parsed = parse_frames_jsonl(&text).unwrap();
        assert_eq!(parsed, vec![r.clone(), r]);
    }

    #[test]
    fn parse_frames_jsonl_reports_line_number() {
        let good = serde_json::to_string(&rec("x", 0, 0, 1.0, 1)).unwrap();
        let text = format!("{good}\nnot json\n");
        match parse_frames_jsonl(&text) {
            Err(BenchError::Json { line, .. }) => assert_eq!(line, 2),
            other => panic!("expected json error, got {other:?}"),
        }
    }

    #[test]
    fn frame_record_schema_matches_design() {
        // exact field names from design §6.10
        let json = r#"{"seq":1,"scene":"rotate","target_vblank_ns":2,"render_start_ns":3,"cpu_ms":4.0,"gpu_ms":5.0,"presented_ns":6,"missed":true,"damage_px":7,"scanout":true,"tier":"T2"}"#;
        let r: FrameRecord = serde_json::from_str(json).unwrap();
        assert_eq!(r.seq, 1);
        assert_eq!(r.scene, "rotate");
        assert!(r.missed && r.scanout);
        assert_eq!(r.render_ms(), 9.0);
        assert_eq!(r.tier, "T2");
    }

    // -- statistics ---------------------------------------------------------

    #[test]
    fn percentile_nearest_rank() {
        let v: Vec<f64> = (1..=100).map(|x| x as f64).collect();
        assert_eq!(percentile(&v, 50.0), 50.0);
        assert_eq!(percentile(&v, 95.0), 95.0);
        assert_eq!(percentile(&v, 99.0), 99.0);
        assert_eq!(percentile(&v, 0.0), 1.0);
        assert_eq!(percentile(&v, 100.0), 100.0);
        assert_eq!(percentile(&[], 95.0), 0.0);
        assert_eq!(percentile(&[7.0], 95.0), 7.0);
        // unsorted input + non-finite filtered
        assert_eq!(percentile(&[3.0, 1.0, 2.0, f64::NAN], 50.0), 2.0);
        assert_eq!(percentile(&[1.0, 100.0], 95.0), 100.0);
    }

    #[test]
    fn median_even_odd_empty() {
        assert_eq!(median(&[]), 0.0);
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), 2.5);
    }

    #[test]
    fn summary_counts_and_percentiles() {
        let mut frames = scenario_frames("home-flick", 20, 4.0);
        frames[3].missed = true;
        frames[7].scanout = true;
        let s = summarize("home-flick", &frames);
        assert_eq!(s.frames, 20);
        assert_eq!(s.missed, 1);
        assert!((s.jank - 0.05).abs() < 1e-9);
        assert_eq!(s.p50_ms, 4.0);
        assert_eq!(s.p95_ms, 4.0);
        assert_eq!(s.scanout_fraction, 0.05);
        assert!(s.idle_zero_frames.is_none());
        // ~one frame pitch stalls; nothing over two pitches
        assert!(
            s.longest_stall_ms >= 16.0 && s.longest_stall_ms < 17.0,
            "stall {}",
            s.longest_stall_ms
        );
    }

    #[test]
    fn summary_p95_picks_tail() {
        let mut frames = scenario_frames("kbd-type", 100, 4.0);
        frames[99].cpu_ms = 40.0; // slow tail frame
        let s = summarize("kbd-type", &frames);
        assert_eq!(s.max_ms, 40.0);
        assert!(s.p95_ms <= 4.0, "p95 {}", s.p95_ms); // nearest-rank p95 excludes single tail
        assert_eq!(s.p99_ms, 4.0); // single-frame tail in N=100 doesn't reach p99
        // nearest-rank p99 reaches the tail on a smaller sample
        let mut small = scenario_frames("kbd-type", 20, 4.0);
        small[19].cpu_ms = 40.0;
        assert_eq!(summarize("kbd-type", &small).p99_ms, 40.0);
    }

    #[test]
    fn summary_empty_scenario() {
        let s = summarize("rotate", &[]);
        assert_eq!(s.frames, 0);
        assert_eq!(s.jank, 0.0);
        assert_eq!(s.p95_ms, 0.0);
        assert_eq!(s.longest_stall_ms, 0.0);
    }

    #[test]
    fn scenarios_in_discovers_and_strips_ticks() {
        let mut v = scenario_frames("rotate", 2, 4.0);
        v.push(rec("rotate:minute-tick", 2, 0, 1.0, 0));
        v.push(rec("home-flick", 0, 0, 1.0, 0));
        assert_eq!(
            scenarios_in(&v),
            vec!["home-flick".to_string(), "rotate".to_string()]
        );
    }

    // -- idle-60s -----------------------------------------------------------

    #[test]
    fn idle_60s_zero_frames_passes() {
        // 0 rendered frames at all
        let s = summarize("idle-60s", &[]);
        assert_eq!(s.idle_zero_frames, Some(true));
        assert_eq!(s.after_settle_frames, 0);
    }

    #[test]
    fn idle_60s_allows_first_second_and_minute_tick() {
        let mut frames = Vec::new();
        // initial render at t=0
        frames.push(rec("idle-60s", 0, 0, 4.0, 8_000_000));
        // minute tick at t=60s (scene suffix form)
        let tick_scene = Scenario::Idle60s.minute_tick_scene();
        frames.push(FrameRecord {
            damage_px: 1200,
            ..rec(
                &tick_scene,
                1,
                MINUTE_TICK_NS,
                1.0,
                MINUTE_TICK_NS + 8_000_000,
            )
        });
        let s = summarize("idle-60s", &frames);
        assert_eq!(s.frames, 2);
        assert_eq!(s.after_settle_frames, 0, "first 1 s + minute tick allowed");
        assert_eq!(s.minute_ticks, 1);
        assert_eq!(s.idle_zero_frames, Some(true));
    }

    #[test]
    fn idle_60s_unlabelled_small_damage_render_still_fails() {
        // a render at t=60s is allowed ONLY if labelled :minute-tick;
        // otherwise "idle-60s renders 0 frames" is violated
        let frames = vec![
            rec("idle-60s", 0, 0, 4.0, 8_000_000),
            FrameRecord {
                damage_px: CLOCK_DAMAGE_PX_MAX,
                ..rec("idle-60s", 1, MINUTE_TICK_NS, 1.0, MINUTE_TICK_NS)
            },
        ];
        let s = summarize("idle-60s", &frames);
        assert_eq!(s.after_settle_frames, 1);
        assert_eq!(s.idle_zero_frames, Some(false));
    }

    #[test]
    fn idle_60s_extra_render_fails() {
        let frames = vec![
            rec("idle-60s", 0, 0, 4.0, 8_000_000),
            rec("idle-60s", 1, 5_000_000_000, 4.0, 5_008_000_000), // t=5s, full damage
        ];
        let s = summarize("idle-60s", &frames);
        assert_eq!(s.after_settle_frames, 1);
        assert_eq!(s.idle_zero_frames, Some(false));
    }

    // -- reduce / baseline --------------------------------------------------

    #[test]
    fn median_of_p95_three_runs() {
        let mk = |p95: f64| Summary {
            p95_ms: p95,
            ..Default::default()
        };
        assert_eq!(median_of_p95(&[mk(10.0), mk(30.0), mk(20.0)]), 20.0);
        assert_eq!(median_of_p95(&[mk(10.0), mk(30.0)]), 20.0);
        assert_eq!(median_of_p95(&[]), 0.0);
    }

    #[test]
    fn baseline_from_runs_median_p95() {
        let run = |cpu: f64| scenario_frames("rotate", 10, cpu);
        let runs = vec![run(4.0), run(9.0), run(6.0)];
        let b = Baseline::from_runs("vm-llvmpipe", 1234, &runs, DEFAULT_TOLERANCE);
        assert_eq!(b.device, "vm-llvmpipe");
        assert_eq!(b.generated_unix_ns, 1234);
        let rot = &b.scenarios["rotate"];
        assert_eq!(rot.p95_ms, 6.0); // median of 4,9,6
        assert_eq!(rot.frames, 10);

        // JSON roundtrip
        let json = b.to_json().unwrap();
        let back = Baseline::parse(&json).unwrap();
        assert_eq!(back, b);
    }

    #[test]
    fn reduce_runs_idle_vote() {
        let idle_ok = Summary {
            scenario: "idle-60s".into(),
            idle_zero_frames: Some(true),
            ..Default::default()
        };
        let idle_bad = Summary {
            scenario: "idle-60s".into(),
            idle_zero_frames: Some(false),
            after_settle_frames: 1,
            ..Default::default()
        };
        let r = reduce_runs("idle-60s", &[idle_ok.clone(), idle_ok.clone(), idle_bad]);
        assert_eq!(r.idle_zero_frames, Some(true)); // 2/3 vote
    }

    // -- gate ---------------------------------------------------------------

    fn gate_input(current: &[Summary]) -> GateInput<'_> {
        GateInput {
            current,
            ..Default::default()
        }
    }

    #[test]
    fn gate_passes_clean_run() {
        let runs = vec![scenario_frames("home-flick", 20, 4.0)];
        let v = check_gate_runs(&runs, None, None, None, None, &[]);
        assert!(v.pass, "{v:?}");
        assert_eq!(v.exit, GateExit::Pass);
        assert_eq!(v.exit.code(), 0);
    }

    #[test]
    fn gate_p95_over_budget() {
        let v = check_gate(&gate_input(&[Summary {
            scenario: "rotate".into(),
            p95_ms: 20.0,
            frames: 10,
            ..Default::default()
        }]));
        assert!(!v.pass);
        assert_eq!(v.exit.code(), 1);
        assert!(
            matches!(&v.failures[0], GateFailure::P95OverBudget { scenario, .. } if scenario == "rotate")
        );
    }

    #[test]
    fn gate_budget_boundary_inclusive() {
        let v = check_gate(&gate_input(&[Summary {
            scenario: "rotate".into(),
            p95_ms: FRAME_P95_BUDGET_MS,
            jank: JANK_MAX_FRACTION,
            frames: 10,
            ..Default::default()
        }]));
        assert!(v.pass, "{v:?}");
    }

    #[test]
    fn gate_jank_over_budget() {
        let v = check_gate(&gate_input(&[Summary {
            scenario: "rotate".into(),
            p95_ms: 4.0,
            jank: 0.06,
            frames: 10,
            missed: 1,
            ..Default::default()
        }]));
        assert!(matches!(&v.failures[0], GateFailure::JankOverBudget { .. }));
    }

    #[test]
    fn gate_idle_60s_frames_fail() {
        let v = check_gate(&gate_input(&[Summary {
            scenario: "idle-60s".into(),
            p95_ms: 4.0,
            after_settle_frames: 1,
            idle_zero_frames: Some(false),
            ..Default::default()
        }]));
        assert!(matches!(
            &v.failures[0],
            GateFailure::IdleRendersFrames { .. }
        ));
        // idle scenario is not p95/jank gated
        assert!(
            !v.failures
                .iter()
                .any(|f| matches!(f, GateFailure::P95OverBudget { .. }))
        );
    }

    #[test]
    fn gate_noisy_host_short_circuits() {
        let v = check_gate(&GateInput {
            current: &[Summary {
                scenario: "rotate".into(),
                p95_ms: 999.0,
                ..Default::default()
            }],
            host_load: Some(2.5),
            ..Default::default()
        });
        assert_eq!(v.exit, GateExit::NoisyHost);
        assert_eq!(v.exit.code(), 2);
        assert!(v.failures.is_empty());
        // boundary: exactly 2 is not noisy
        let v = check_gate(&GateInput {
            current: &[],
            host_load: Some(NOISY_HOST_LOAD_AVG),
            ..Default::default()
        });
        assert!(v.pass);
    }

    #[test]
    fn gate_regression_vs_baseline() {
        let baseline = Baseline::from_runs(
            "vm-llvmpipe",
            0,
            &[scenario_frames("rotate", 10, 10.0)],
            DEFAULT_TOLERANCE,
        );
        // current p95 11.5 ≤ 10*1.1 → pass
        let ok = check_gate(&GateInput {
            current: &[Summary {
                scenario: "rotate".into(),
                p95_ms: 11.0,
                frames: 10,
                ..Default::default()
            }],
            baseline: Some(&baseline),
            ..Default::default()
        });
        assert!(ok.pass, "{ok:?}");
        // current p95 12 > 11 → regression (also under 16.6 budget!)
        let bad = check_gate(&GateInput {
            current: &[Summary {
                scenario: "rotate".into(),
                p95_ms: 12.0,
                frames: 10,
                ..Default::default()
            }],
            baseline: Some(&baseline),
            ..Default::default()
        });
        assert!(
            matches!(&bad.failures[0], GateFailure::P95Regression { scenario, .. } if scenario == "rotate")
        );
        // custom tolerance
        let lenient = check_gate(&GateInput {
            current: &[Summary {
                scenario: "rotate".into(),
                p95_ms: 12.0,
                frames: 10,
                ..Default::default()
            }],
            baseline: Some(&baseline),
            tolerance: Some(0.25),
            ..Default::default()
        });
        assert!(lenient.pass);
    }

    #[test]
    fn gate_scenario_missing() {
        let baseline = Baseline::from_runs(
            "vm-llvmpipe",
            0,
            &[scenario_frames("rotate", 10, 4.0)],
            DEFAULT_TOLERANCE,
        );
        let v = check_gate(&GateInput {
            current: &[],
            baseline: Some(&baseline),
            ..Default::default()
        });
        assert!(
            matches!(&v.failures[0], GateFailure::ScenarioMissing { scenario } if scenario == "rotate")
        );
    }

    #[test]
    fn gate_scenario_filter() {
        let current = vec![
            Summary {
                scenario: "rotate".into(),
                p95_ms: 99.0,
                ..Default::default()
            },
            Summary {
                scenario: "home-flick".into(),
                p95_ms: 4.0,
                ..Default::default()
            },
        ];
        let filter = vec!["home-flick".to_string()];
        let v = check_gate(&GateInput {
            current: &current,
            scenarios: &filter,
            ..Default::default()
        });
        assert!(v.pass, "{v:?}");
        assert!(v.scenarios.contains_key("home-flick") && !v.scenarios.contains_key("rotate"));
        // requested but absent → missing
        let filter = vec!["nope".to_string()];
        let v = check_gate(&GateInput {
            current: &current,
            scenarios: &filter,
            ..Default::default()
        });
        assert!(matches!(
            &v.failures[0],
            GateFailure::ScenarioMissing { .. }
        ));
    }

    #[test]
    fn gate_kbd_preedit_budget() {
        assert!(kbd_preedit_within_budget(
            &[10.0, 20.0, 29.0],
            KBD_KEY_TO_PREEDIT_BUDGET_MS
        ));
        assert!(!kbd_preedit_within_budget(
            &[10.0, 20.0, 31.0],
            KBD_KEY_TO_PREEDIT_BUDGET_MS
        ));
        let v = check_gate(&GateInput {
            current: &[],
            kbd_preedit_p95_ms: Some(45.0),
            ..Default::default()
        });
        assert!(matches!(
            &v.failures[0],
            GateFailure::KbdPreeditOverBudget { .. }
        ));
    }

    #[test]
    fn gate_runs_three_run_median() {
        // three runs p95 = 4, 40, 4 → median 4 passes; order-independent
        let runs = vec![
            scenario_frames("rotate", 10, 4.0),
            scenario_frames("rotate", 10, 40.0),
            scenario_frames("rotate", 10, 4.0),
        ];
        let v = check_gate_runs(&runs, None, None, None, None, &[]);
        assert!(v.pass, "{v:?}");
        assert_eq!(v.scenarios["rotate"].p95_ms, 4.0);
    }
}
