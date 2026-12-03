//! Glaze Glass materials (design §1.2) + GPU tiers (§6.1) + vibrancy
//! (§1.2) + cached blur (§1.2/§6.4).
//!
//! Materials are drawn by the compositor behind a declared region
//! (`glaze_shell_v1.set_material`, §7.3; **external**); GTK surfaces
//! transparent there. **`ext_background_effect_v1`** later; `glaze-design`
//! Glass external. **Every Glass surface has an opaque `paper` fallback
//! that is the default on software rendering** (§0 G3, §6.1 T0, O1).
//! Own tokens (`raku-core::theme`), no `glaze-design` dependency.
//!
//! **O1** open: blur in Handheld only? Default **paper tier** until
//! answered (`docs/design.md` §10, `docs/external/adr-00xx-raku-glass.md`).
//!
//! In-repo portable + tested; compositor blur pipeline, microbench,
//! cached wallpaper blur rendering, GPU timer query, runtime demotion
//! external (`docs/external/gm6-materials.md`).

// ----------------------------------------------------------- tiers
/// Material tier token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialTier {
    Ultrathin,
    Thin,
    Regular,
    Thick,
    /// Opaque fallback (`paper`); **default on T0 / `reduced_effects`**.
    Paper,
}

impl MaterialTier {
    pub const fn token(self) -> &'static str {
        match self {
            MaterialTier::Ultrathin => "glass.ultrathin",
            MaterialTier::Thin => "glass.thin",
            MaterialTier::Regular => "glass.regular",
            MaterialTier::Thick => "glass.thick",
            MaterialTier::Paper => "paper",
        }
    }

    pub fn from_token(s: &str) -> Option<MaterialTier> {
        Some(match s {
            "glass.ultrathin" | "ultrathin" => MaterialTier::Ultrathin,
            "glass.thin" | "thin" => MaterialTier::Thin,
            "glass.regular" | "regular" => MaterialTier::Regular,
            "glass.thick" | "thick" => MaterialTier::Thick,
            "paper" => MaterialTier::Paper,
            _ => return None,
        })
    }

    /// All Glass tiers + paper, stable order.
    pub const ALL: [MaterialTier; 5] = [
        MaterialTier::Ultrathin,
        MaterialTier::Thin,
        MaterialTier::Regular,
        MaterialTier::Thick,
        MaterialTier::Paper,
    ];

    /// Opaque paper fallback (no blur).
    pub const fn is_paper(self) -> bool {
        matches!(self, MaterialTier::Paper)
    }

    /// Effective tier for a GPU tier + `reduced_effects`. T0 → paper;
    /// paper fallback; O1 default paper.
    pub fn effective(self, gpu: GpuTier, reduced_effects: bool) -> MaterialTier {
        if reduced_effects || gpu == GpuTier::T0 || self.is_paper() {
            MaterialTier::Paper
        } else {
            self
        }
    }
}

/// Kawase dual-pass parameters + composite (§1.2). `start_divisor`
/// resolution `1/2` or `1/4`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurSpec {
    /// down+up iterations `n`.
    pub iterations: u32,
    pub offset: f64,
    /// start resolution divisor (2 = 1/2, 4 = 1/4).
    pub start_divisor: u32,
    /// tint α.
    pub tint_alpha: f64,
    /// saturation multiplier.
    pub saturation: f64,
    /// grain percentage (0.02 = 2 %).
    pub grain: f64,
}

/// `paper` composite (no blur).
pub const PAPER: BlurSpec = BlurSpec {
    iterations: 0,
    offset: 0.0,
    start_divisor: 1,
    tint_alpha: 0.94, // opaque 0.94 + paper grain set
    saturation: 1.0,
    grain: 0.0, // paper grain set texture (texture.rs external); tint opaque
};

/// Tier blur spec (§1.2 table). `paper` = no blur, 0.94 opaque.
pub fn blur_spec(tier: MaterialTier) -> BlurSpec {
    match tier {
        MaterialTier::Ultrathin => BlurSpec {
            iterations: 2,
            offset: 2.0,
            start_divisor: 2,
            tint_alpha: 0.18,
            saturation: 1.35,
            grain: 0.02,
        },
        MaterialTier::Thin => BlurSpec {
            iterations: 3,
            offset: 2.5,
            start_divisor: 2,
            tint_alpha: 0.30,
            saturation: 1.45,
            grain: 0.03,
        },
        MaterialTier::Regular => BlurSpec {
            iterations: 3,
            offset: 3.5,
            start_divisor: 4,
            tint_alpha: 0.45,
            saturation: 1.50,
            grain: 0.03,
        },
        MaterialTier::Thick => BlurSpec {
            iterations: 4,
            offset: 3.5,
            start_divisor: 4,
            tint_alpha: 0.62,
            saturation: 1.40,
            grain: 0.03,
        },
        MaterialTier::Paper => PAPER,
    }
}

/// `glaze_rim` 1 pt top inner highlight (§1.1). `#FFFFFF8C` light /
/// `#FFFFFF1F` dark (`Palette.glaze_rim`).
pub const GLAZE_RIM_TOP_PX: f64 = 1.0;
/// Hard warm offset below icons (§1.3 tile finish). 1.5 pt.
pub const TILE_HARD_OFFSET_PX: f64 = 1.5;
/// Dither ±1/255 kills banding (§1.2).
pub const DITHER_LSB: f64 = 1.0 / 255.0;
/// Grain pre-tiled 256² (§1.2).
pub const GRAIN_TILE_PX: u32 = 256;

/// Live blur budget: ≤25 % GPU frame, ≤2 live materials/frame (§1.2).
pub const LIVE_BLUR_BUDGET_FRAC: f64 = 0.25;
pub const MAX_LIVE_MATERIALS: usize = 2;
/// Backdrop refresh ≤30 Hz T2 / every frame T3 / frozen T1 (§6.4).
pub const T1_FROZEN_BACKDROP: bool = true;
pub const T2_BACKDROP_REFRESH_HZ: f64 = 30.0;
/// T2 re-blur at most every 2nd frame at 60 Hz (§6.4).
pub const T2_BLUR_EVERY_N_FRAMES: u32 = 2;

// --------------------------------------------------------- GPU tiers
/// GPU tier (§6.1). Detected by `GL_RENDERER` + microbench; cached
/// `~/.cache/glaze/gpu-tier.toml`. **External**; model here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum GpuTier {
    /// Software `llvmpipe`/`softpipe`/pixman; **paper only**; ≤60 Hz.
    #[default]
    T0,
    /// Low; cached-wallpaper blur; frozen backdrop T1; ≤60.
    T1,
    /// Mid; live blur 1/4, ≤30 Hz backdrop; ≤90.
    T2,
    /// High; live blur every frame; ≤120.
    T3,
}

impl GpuTier {
    /// §6.1 table: software renderer string → T0.
    pub fn from_renderer(renderer: &str) -> GpuTier {
        let r = renderer.to_lowercase();
        if r.contains("llvmpipe")
            || r.contains("softpipe")
            || r.contains("pixman")
            || r.contains("swrast")
        {
            GpuTier::T0
        } else {
            // unknown without microbench → conservative T1
            GpuTier::T1
        }
    }

    /// Microbench thresholds (§6.1): `>3ms`→T1, `0.8..=3`→T2, `<0.8`→T3.
    pub fn from_microbench_ms(ms: f64) -> GpuTier {
        if ms > 3.0 {
            GpuTier::T1
        } else if ms >= 0.8 {
            GpuTier::T2
        } else {
            GpuTier::T3
        }
    }

    /// Max refresh Hz (§6.1).
    pub const fn max_hz(self) -> u32 {
        match self {
            GpuTier::T0 | GpuTier::T1 => 60,
            GpuTier::T2 => 90,
            GpuTier::T3 => 120,
        }
    }

    /// Materials allowed? T0 paper only.
    pub const fn materials(self) -> bool {
        !matches!(self, GpuTier::T0)
    }

    /// Live blur allowed? T2+ live 1/4; T1 frozen/cached; T0 none.
    pub const fn live_blur(self) -> bool {
        matches!(self, GpuTier::T2 | GpuTier::T3)
    }
}

/// Runtime demotion/promotion (§6.1). `p95_2s` vs `budget_ms`;
/// demote one tier if `p95 > 0.9·budget`; promote after 30 s under
/// `0.6·budget`.
pub const DEMOTE_FRAC: f64 = 0.9;
pub const PROMOTE_FRAC: f64 = 0.6;
pub const PROMOTE_HOLD_S: f64 = 30.0;

/// Adjust tier. `under_low_s` seconds continuously under promote bound.
pub fn adjust_tier(current: GpuTier, p95_2s_ms: f64, budget_ms: f64, under_low_s: f64) -> GpuTier {
    if p95_2s_ms > DEMOTE_FRAC * budget_ms {
        // drop one
        return match current {
            GpuTier::T3 => GpuTier::T2,
            GpuTier::T2 => GpuTier::T1,
            GpuTier::T1 => GpuTier::T0,
            GpuTier::T0 => GpuTier::T0,
        };
    }
    if under_low_s >= PROMOTE_HOLD_S && p95_2s_ms < PROMOTE_FRAC * budget_ms {
        return match current {
            GpuTier::T0 => GpuTier::T1,
            GpuTier::T1 => GpuTier::T2,
            GpuTier::T2 => GpuTier::T3,
            GpuTier::T3 => GpuTier::T3,
        };
    }
    current
}

// -------------------------------------------------------- vibrancy
/// Label set on material (§1.2 vibrancy). Primary α0.88, secondary
/// 0.60, tertiary 0.35; light/dark picked by `material_luma`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelSet {
    Light,
    #[default]
    Dark,
}

pub const LABEL_PRIMARY_ALPHA: f64 = 0.88;
pub const LABEL_SECONDARY_ALPHA: f64 = 0.60;
pub const LABEL_TERTIARY_ALPHA: f64 = 0.35;

/// `material_luma` event rate ≤4 Hz; hysteresis `0.08` L (§1.2).
pub const MATERIAL_LUMA_HZ: f64 = 4.0;
pub const MATERIAL_LUMA_HYSTERESIS: f64 = 0.08;

/// Vibrancy tracker: 1x1 last-mip mean; pick label set; ≤4 Hz; hysteresis.
#[derive(Debug, Clone, Default)]
pub struct Vibrancy {
    luma: Option<f64>,
    label: LabelSet,
}

impl Vibrancy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label_set(&self) -> LabelSet {
        self.label
    }

    pub fn luma(&self) -> Option<f64> {
        self.luma
    }

    /// Feed `material_luma` `l` in `0..1`. Switches only on
    /// hysteresis `0.08` L around `0.5` midpoint; caller rate-limits
    /// `material_luma` ≤4 Hz. Returns whether label set changed.
    pub fn on_material_luma(&mut self, l: f64) -> bool {
        let l = l.clamp(0.0, 1.0);
        let prev = self.label;
        let new = match prev {
            LabelSet::Dark if l >= 0.5 + MATERIAL_LUMA_HYSTERESIS => LabelSet::Light,
            LabelSet::Light if l <= 0.5 - MATERIAL_LUMA_HYSTERESIS => LabelSet::Dark,
            _ => prev,
        };
        self.luma = Some(l);
        self.label = new;
        new != prev
    }
}

// ------------------------------------------------- cached wallpaper
/// Static backdrops use cached blurred wallpaper (§1.2/§6.4 static
/// path): rendered once per wallpaper/size/tier, 1/4 res,
/// `~/.cache/glaze/blur/<hash>.png`, zero per-frame blur; parallax UV.
pub const CACHED_BLUR_RESOLUTION_DIVISOR: u32 = 4;
/// Folders/dock over home dim icons under them (§1.2 approximation).
pub const FOLDER_DIM: f64 = 0.12; // 12 % ink
pub const FOLDER_WALLPAPER_ONLY: bool = true;
pub const WALLPAPER_ONLY_BLUR_SIGMA_PX: f64 = 22.0; // §11.1
pub const WALLPAPER_ONLY_DIM: f64 = 0.12; // §11.1
pub const FOLDER_DIM_MOCKUP: f64 = 0.28; // §11.1 folder 28 %

/// Cache key `(wallpaper_sha256, w, h, tier)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlurCacheKey {
    pub wallpaper_sha256: String,
    pub width: u32,
    pub height: u32,
    pub tier: MaterialTier,
}

/// Cache path under `~/.cache/glaze/blur/<hash>.png`.
pub fn cached_blur_path(cache_dir: &str, key: &BlurCacheKey) -> String {
    let h = stable_hash(&format!(
        "{}:{}:{}:{}",
        key.wallpaper_sha256,
        key.width,
        key.height,
        key.tier.token()
    ));
    format!("{}/{h}.png", cache_dir.trim_end_matches('/'))
}

/// `~/.cache/glaze/blur`.
pub const BLUR_CACHE_SUBDIR: &str = "glaze/blur";

fn stable_hash(s: &str) -> u64 {
    // FNV-1a 64
    let mut h = 0xcbf29ce484222325u64;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_tokens_roundtrip() {
        for t in MaterialTier::ALL {
            assert_eq!(MaterialTier::from_token(t.token()), Some(t));
        }
        assert_eq!(MaterialTier::from_token("nope"), None);
        assert!(MaterialTier::Paper.is_paper());
        assert!(!MaterialTier::Regular.is_paper());
    }

    #[test]
    fn blur_table_matches_design() {
        let u = blur_spec(MaterialTier::Ultrathin);
        assert_eq!((u.iterations, u.offset, u.start_divisor), (2, 2.0, 2));
        assert_eq!((u.tint_alpha, u.saturation, u.grain), (0.18, 1.35, 0.02));
        let thin = blur_spec(MaterialTier::Thin);
        assert_eq!(
            (thin.iterations, thin.offset, thin.start_divisor),
            (3, 2.5, 2)
        );
        assert_eq!(
            (thin.tint_alpha, thin.saturation, thin.grain),
            (0.30, 1.45, 0.03)
        );
        let r = blur_spec(MaterialTier::Regular);
        assert_eq!((r.iterations, r.offset, r.start_divisor), (3, 3.5, 4));
        assert_eq!((r.tint_alpha, r.saturation, r.grain), (0.45, 1.50, 0.03));
        let thick = blur_spec(MaterialTier::Thick);
        assert_eq!(
            (thick.iterations, thick.offset, thick.start_divisor),
            (4, 3.5, 4)
        );
        assert_eq!(
            (thick.tint_alpha, thick.saturation, thick.grain),
            (0.62, 1.40, 0.03)
        );
        let p = blur_spec(MaterialTier::Paper);
        assert_eq!(p.iterations, 0);
        assert_eq!(p.tint_alpha, 0.94); // opaque
        assert_eq!(p.saturation, 1.0);
        assert_eq!(DITHER_LSB, 1.0 / 255.0);
        assert_eq!(GRAIN_TILE_PX, 256);
        assert_eq!(GLAZE_RIM_TOP_PX, 1.0);
        assert_eq!(TILE_HARD_OFFSET_PX, 1.5);
    }

    #[test]
    fn paper_fallback_default_t0_reduced() {
        assert_eq!(
            MaterialTier::Regular.effective(GpuTier::T0, false),
            MaterialTier::Paper
        );
        assert_eq!(
            MaterialTier::Regular.effective(GpuTier::T2, true),
            MaterialTier::Paper
        );
        assert_eq!(
            MaterialTier::Regular.effective(GpuTier::T2, false),
            MaterialTier::Regular
        );
        assert_eq!(
            MaterialTier::Thick.effective(GpuTier::T1, false),
            MaterialTier::Thick
        );
    }

    #[test]
    fn gpu_tier_detection() {
        assert_eq!(GpuTier::from_renderer("llvmpipe (LLVM 18)"), GpuTier::T0);
        assert_eq!(GpuTier::from_renderer("softpipe"), GpuTier::T0);
        assert_eq!(GpuTier::from_renderer("pixman"), GpuTier::T0);
        assert_eq!(GpuTier::from_renderer("AMD Radeon"), GpuTier::T1);
        assert_eq!(GpuTier::from_microbench_ms(5.0), GpuTier::T1);
        assert_eq!(GpuTier::from_microbench_ms(1.0), GpuTier::T2);
        assert_eq!(GpuTier::from_microbench_ms(0.5), GpuTier::T3);
        assert_eq!(GpuTier::T0.max_hz(), 60);
        assert_eq!(GpuTier::T2.max_hz(), 90);
        assert_eq!(GpuTier::T3.max_hz(), 120);
        assert!(!GpuTier::T0.materials());
        assert!(!GpuTier::T1.live_blur());
        assert!(GpuTier::T2.live_blur());
        assert!(GpuTier::T3.live_blur());
    }

    #[test]
    fn runtime_demote_promote() {
        assert_eq!(
            adjust_tier(GpuTier::T3, 0.95 * 16.6, 16.6, 0.0),
            GpuTier::T2
        );
        assert_eq!(adjust_tier(GpuTier::T0, 999.0, 16.6, 0.0), GpuTier::T0);
        // promote after 30s under 0.6
        assert_eq!(adjust_tier(GpuTier::T1, 5.0, 16.6, 30.0), GpuTier::T2);
        assert_eq!(adjust_tier(GpuTier::T1, 5.0, 16.6, 29.0), GpuTier::T1);
        assert_eq!(DEMOTE_FRAC, 0.9);
        assert_eq!(PROMOTE_FRAC, 0.6);
        assert_eq!(PROMOTE_HOLD_S, 30.0);
    }

    #[test]
    fn vibrancy_hysteresis_4hz() {
        let mut v = Vibrancy::new();
        assert_eq!(v.label_set(), LabelSet::Dark);
        // mid small swings don't flip
        assert!(!v.on_material_luma(0.52));
        assert_eq!(v.label_set(), LabelSet::Dark);
        // cross 0.5+0.08 → light
        assert!(v.on_material_luma(0.6));
        assert_eq!(v.label_set(), LabelSet::Light);
        assert!(!v.on_material_luma(0.55));
        // cross 0.5-0.08 → dark
        assert!(v.on_material_luma(0.4));
        assert_eq!(v.label_set(), LabelSet::Dark);
        assert_eq!(MATERIAL_LUMA_HYSTERESIS, 0.08);
        assert_eq!(MATERIAL_LUMA_HZ, 4.0);
        assert_eq!(LABEL_PRIMARY_ALPHA, 0.88);
        assert_eq!(LABEL_SECONDARY_ALPHA, 0.60);
        assert_eq!(LABEL_TERTIARY_ALPHA, 0.35);
    }

    #[test]
    fn cached_blur() {
        let key = BlurCacheKey {
            wallpaper_sha256: "abc".into(),
            width: 1080,
            height: 2340,
            tier: MaterialTier::Regular,
        };
        let p = cached_blur_path("~/.cache/glaze/blur", &key);
        assert!(p.starts_with("~/.cache/glaze/blur/"));
        assert!(p.ends_with(".png"));
        assert_eq!(cached_blur_path("x", &key), cached_blur_path("x", &key));
        assert_eq!(CACHED_BLUR_RESOLUTION_DIVISOR, 4);
        assert_eq!(BLUR_CACHE_SUBDIR, "glaze/blur");
    }

    #[test]
    fn live_blur_budget() {
        assert_eq!(LIVE_BLUR_BUDGET_FRAC, 0.25);
        assert_eq!(MAX_LIVE_MATERIALS, 2);
        assert_eq!(T2_BACKDROP_REFRESH_HZ, 30.0);
        assert_eq!(T2_BLUR_EVERY_N_FRAMES, 2);
    }
}
