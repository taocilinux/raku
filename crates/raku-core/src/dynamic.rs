//! Dynamic colour from the wallpaper (design §1.1), pure Rust, no image
//! decoding here: callers hand in raw RGBA8 pixels.
//!
//! Pipeline:
//! 1. Box-downsample to 112x112 in linear sRGB, convert to OKLab.
//! 2. Weighted k-means, k = 8, k-means++ with fixed seed (deterministic),
//!    10 iterations.
//! 3. Seed: clusters with share ≥ 5 % and chroma C ≥ 0.04;
//!    `score = share^0.5 · C`; best wins. None chromatic: brand terracotta
//!    `#D97757`.
//! 4. Taoci warmth (default on):
//!    `hue' = hue + clamp(0.15 · Δ(hue_brand − hue), ±15°)`.
//! 5. Tonal ramp OKLCH, `L ∈ {0.98,0.95,0.90,0.80,0.70,0.60,0.50,0.40,0.30,
//!    0.20,0.12}`, `C = min(C_seed, gamut_max(L, h))`.
//! 6. Roles: `accent` L 0.62 light / 0.76 dark; `accent_text` for ≥ 4.5:1;
//!    `material_tint` L 0.96 C 0.012 light / L 0.18 C 0.015 dark;
//!    `label_on_wallpaper` from mean L of top 15 % / bottom 8 % strips.
//!
//! Contrast reuses [`crate::theme::Color::contrast_ratio`] (`color::contrast_ratio`
//! in the design). GM0 acceptance `dynamic_roles_meet_aa`.

use crate::theme::{BRAND_ACCENT, Color, ColorScheme};

/// Downsample target (design §1.1).
pub const SAMPLE_SIZE: usize = 112;
pub const K_CLUSTERS: usize = 8;
pub const KMEANS_ITERS: usize = 10;
/// Minimum cluster share to be a seed candidate.
pub const MIN_SHARE: f64 = 0.05;
/// Minimum cluster chroma to be a seed candidate.
pub const MIN_CHROMA: f64 = 0.04;
/// k-means++ fixed seed (deterministic).
pub const KMEANS_SEED: u64 = 0x5241_4b55; // "RAKU"
/// Warmth pull toward brand hue: factor and clamp in degrees.
pub const WARMTH_FACTOR: f64 = 0.15;
pub const WARMTH_MAX_DEG: f64 = 15.0;
/// Tonal ramp lightnesses.
pub const RAMP_L: [f64; 11] = [
    0.98, 0.95, 0.90, 0.80, 0.70, 0.60, 0.50, 0.40, 0.30, 0.20, 0.12,
];
/// accent lightness per scheme.
pub const ACCENT_L_LIGHT: f64 = 0.62;
pub const ACCENT_L_DARK: f64 = 0.76;
/// material_tint per scheme.
pub const TINT_L_LIGHT: f64 = 0.96;
pub const TINT_C_LIGHT: f64 = 0.012;
pub const TINT_L_DARK: f64 = 0.18;
pub const TINT_C_DARK: f64 = 0.015;
/// WCAG AA for accent_text on accent.
pub const MIN_ACCENT_TEXT_RATIO: f64 = 4.5;
/// Label-on-wallpaper strips.
pub const TOP_STRIP_FRAC: f64 = 0.15;
pub const BOTTOM_STRIP_FRAC: f64 = 0.08;
/// `label_on_wallpaper` inks (warm paper / warm ink).
pub const LABEL_LIGHT: Color = Color::rgb(0xF3, 0xEF, 0xE6);
pub const LABEL_DARK: Color = Color::rgb(0x2B, 0x29, 0x26);

// ------------------------------------------------------------- colour spaces

/// Linear sRGB triple.
pub type LinRgb = [f64; 3];
/// OKLab triple `[L, a, b]`.
pub type Lab = [f64; 3];
/// OKLCH triple `[L, C, h_deg]`.
pub type Lch = [f64; 3];

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn u8_to_linear(c: u8) -> f64 {
    srgb_to_linear(c as f64 / 255.0)
}

/// linear sRGB -> OKLab (Ottosson).
pub fn linear_to_oklab(rgb: LinRgb) -> Lab {
    let [r, g, b] = rgb;
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l_, m_, s_) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
        1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
        0.025_904_037_1 * l_ + 0.782_771_766_9 * m_ - 0.808_675_766_0 * s_,
    ]
}

/// OKLab -> linear sRGB (not clamped; check gamut with [`in_gamut`]).
pub fn oklab_to_linear(lab: Lab) -> LinRgb {
    let [l, a, b] = lab;
    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
        -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3,
    ]
}

pub fn lch_to_lab(lch: Lch) -> Lab {
    let [l, c, h_deg] = lch;
    let h = h_deg.to_radians();
    [l, c * h.cos(), c * h.sin()]
}

pub fn lab_to_lch(lab: Lab) -> Lch {
    let [l, a, b] = lab;
    let c = (a * a + b * b).sqrt();
    let h = if c < 1e-9 {
        0.0
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    };
    [l, c, h]
}

pub fn in_gamut(rgb: LinRgb) -> bool {
    rgb.iter().all(|c| *c >= -1e-4 && *c <= 1.0 + 1e-4)
}

pub fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Linear sRGB -> 8-bit sRGB `Color`, clamped.
pub fn linear_to_color(rgb: LinRgb) -> Color {
    let f = |c: f64| (clamp01(linear_to_srgb(c)) * 255.0).round() as u8;
    Color::rgb(f(rgb[0]), f(rgb[1]), f(rgb[2]))
}

/// OKLCH -> clamped sRGB `Color`.
pub fn lch_to_color(lch: Lch) -> Color {
    linear_to_color(oklab_to_linear(lch_to_lab(lch)))
}

/// OKLab lightness `L` of an 8-bit colour.
pub fn color_lightness(c: Color) -> f64 {
    linear_to_oklab([u8_to_linear(c.r), u8_to_linear(c.g), u8_to_linear(c.b)])[0]
}

/// Chroma `C` of an OKLCH triple; `gamut_max(L, h)`.
pub fn gamut_max(l: f64, h_deg: f64) -> f64 {
    // Binary search largest chroma keeping linear sRGB in [0,1].
    let mut lo = 0.0f64;
    let mut hi = 0.4f64;
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if in_gamut(oklab_to_linear(lch_to_lab([l, mid, h_deg]))) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// OKLCH with chroma clamped to gamut: `C = min(c, gamut_max(L, h))`.
pub fn clamp_chroma(l: f64, c: f64, h_deg: f64) -> Lch {
    [l, c.min(gamut_max(l, h_deg)), h_deg]
}

// ------------------------------------------------------------ box downsample

/// Box-downsample RGBA8 to `out_w x out_h`, averaging in linear sRGB.
/// Returns linear-RGB samples, row-major. Alpha is ignored (treated opaque);
/// `rgba.len()` must be `w*h*4`.
pub fn box_downsample(rgba: &[u8], w: usize, h: usize, out_w: usize, out_h: usize) -> Vec<LinRgb> {
    assert_eq!(rgba.len(), w * h * 4, "rgba buffer size");
    let mut out = vec![[0.0; 3]; out_w * out_h];
    for oy in 0..out_h {
        // source rect for this output cell
        let sy0 = oy * h / out_h;
        let sy1 = ((oy + 1) * h / out_h).max(sy0 + 1).min(h);
        for ox in 0..out_w {
            let sx0 = ox * w / out_w;
            let sx1 = ((ox + 1) * w / out_w).max(sx0 + 1).min(w);
            let mut acc = [0.0; 3];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = (sy * w + sx) * 4;
                    acc[0] += u8_to_linear(rgba[i]);
                    acc[1] += u8_to_linear(rgba[i + 1]);
                    acc[2] += u8_to_linear(rgba[i + 2]);
                    n += 1;
                }
            }
            let n = n.max(1) as f64;
            out[oy * out_w + ox] = [acc[0] / n, acc[1] / n, acc[2] / n];
        }
    }
    out
}

// ------------------------------------------------------------------ k-means

/// Deterministic PRNG (xorshift64*), fixed seed.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.max(1))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in `[0,1)`.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    pub center: Lab,
    /// Fraction of total weight in `[0,1]`.
    pub share: f64,
}

fn dist2(a: Lab, b: Lab) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// Weighted k-means in OKLab. `points` = (lab, weight). k-means++ init with
/// `seed`, `iters` iterations. Empty clusters keep their seeded centre.
pub fn kmeans(points: &[(Lab, f64)], k: usize, iters: usize, seed: u64) -> Vec<Cluster> {
    let total_w: f64 = points.iter().map(|p| p.1).sum();
    if points.is_empty() || total_w <= 0.0 || k == 0 {
        return Vec::new();
    }
    let k = k.min(points.len());
    let mut rng = Rng::new(seed);

    // ---- k-means++ seeding (weighted, deterministic)
    let mut centers: Vec<Lab> = Vec::with_capacity(k);
    // first centre: weighted pick
    let pick_weighted = |rng: &mut Rng, weights: &[f64]| -> usize {
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            return 0;
        }
        let mut r = rng.next_f64() * total;
        for (i, w) in weights.iter().enumerate() {
            r -= w;
            if r <= 0.0 {
                return i;
            }
        }
        weights.len() - 1
    };
    let w0: Vec<f64> = points.iter().map(|p| p.1).collect();
    centers.push(points[pick_weighted(&mut rng, &w0)].0);
    while centers.len() < k {
        // weight = min distance^2 to any chosen centre, times point weight
        let d2: Vec<f64> = points
            .iter()
            .map(|(lab, w)| {
                let d = centers
                    .iter()
                    .map(|c| dist2(*lab, *c))
                    .fold(f64::INFINITY, f64::min);
                d * w
            })
            .collect();
        centers.push(points[pick_weighted(&mut rng, &d2)].0);
    }

    // ---- iterations
    let mut assign = vec![0usize; points.len()];
    for _ in 0..iters {
        // assign
        for (i, (lab, _)) in points.iter().enumerate() {
            let mut best = 0;
            let mut best_d = f64::INFINITY;
            for (c, center) in centers.iter().enumerate() {
                let d = dist2(*lab, *center);
                if d < best_d {
                    best_d = d;
                    best = c;
                }
            }
            assign[i] = best;
        }
        // update centres (weighted mean); keep old centre for empty cluster
        let mut sums = vec![[0.0; 3]; k];
        let mut wsums = vec![0.0f64; k];
        for (i, (lab, w)) in points.iter().enumerate() {
            let c = assign[i];
            sums[c][0] += lab[0] * w;
            sums[c][1] += lab[1] * w;
            sums[c][2] += lab[2] * w;
            wsums[c] += w;
        }
        for (c, center) in centers.iter_mut().enumerate() {
            if wsums[c] > 0.0 {
                *center = [
                    sums[c][0] / wsums[c],
                    sums[c][1] / wsums[c],
                    sums[c][2] / wsums[c],
                ];
            }
        }
    }

    // final assign + shares
    let mut wsums = vec![0.0f64; k];
    for (i, (lab, w)) in points.iter().enumerate() {
        let mut best = 0;
        let mut best_d = f64::INFINITY;
        for (c, center) in centers.iter().enumerate() {
            let d = dist2(*lab, *center);
            if d < best_d {
                best_d = d;
                best = c;
            }
        }
        let _ = i;
        wsums[best] += w;
    }
    centers
        .into_iter()
        .enumerate()
        .map(|(c, center)| Cluster {
            center,
            share: wsums[c] / total_w,
        })
        .collect()
}

// ------------------------------------------------------------------ palette

/// Hue of brand terracotta in OKLCH degrees.
pub fn brand_hue() -> f64 {
    lab_to_lch(linear_to_oklab([
        u8_to_linear(BRAND_ACCENT.r),
        u8_to_linear(BRAND_ACCENT.g),
        u8_to_linear(BRAND_ACCENT.b),
    ]))[2]
}

/// Shortest angular difference `a - b` in degrees, `[-180, 180]`.
pub fn hue_delta(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// Taoci warmth harmonisation: `hue + clamp(0.15·Δ(brand − hue), ±15°)`.
pub fn warm_hue(hue: f64, warmth: bool) -> f64 {
    if !warmth {
        return hue.rem_euclid(360.0);
    }
    let d = hue_delta(brand_hue(), hue);
    (hue + (WARMTH_FACTOR * d).clamp(-WARMTH_MAX_DEG, WARMTH_MAX_DEG)).rem_euclid(360.0)
}

/// Published dynamic palette.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPalette {
    /// Seed cluster centre in OKLCH `[L, C, h]` (harmonised hue).
    pub seed: Lch,
    pub accent: Color,
    pub accent_text: Color,
    pub material_tint: Color,
    /// Tonal ramp, `RAMP_L` order, OKLCH.
    pub ramp: Vec<Lch>,
    pub label_on_wallpaper_top: Color,
    pub label_on_wallpaper_bottom: Color,
    /// False when no chromatic cluster qualified; brand fallback used.
    pub chromatic_seed: bool,
}

/// Pick `accent_text` (≥ `MIN_ACCENT_TEXT_RATIO` on `accent`).
fn pick_accent_text(accent: Color, hue: f64, accent_l: f64, chroma: f64) -> Color {
    // Candidates: near-black / near-white inks in the seed hue + pure ends.
    let dark = lch_to_color(clamp_chroma(0.12, chroma.min(0.02), hue));
    let light = lch_to_color(clamp_chroma(0.98, chroma.min(0.02), hue));
    let black = Color::rgb(0x14, 0x12, 0x10); // Ember ink #141210
    let white = Color::rgb(0xFF, 0xFF, 0xFF);
    let mut best = black;
    let mut best_ratio = accent.contrast_ratio(black);
    for c in [dark, light, black, white, Color::rgb(0x2B, 0x1A, 0x12)] {
        let r = accent.contrast_ratio(c);
        if r > best_ratio {
            best_ratio = r;
            best = c;
        }
    }
    let _ = accent_l;
    best
}

fn mean_lightness(samples: &[LinRgb]) -> f64 {
    if samples.is_empty() {
        return 0.5;
    }
    samples.iter().map(|p| linear_to_oklab(*p)[0]).sum::<f64>() / samples.len() as f64
}

fn label_for(mean_l: f64) -> Color {
    if mean_l < 0.5 {
        LABEL_LIGHT
    } else {
        LABEL_DARK
    }
}

/// Compute the dynamic palette from a raw RGBA8 image.
pub fn palette_from_rgba(
    rgba: &[u8],
    w: usize,
    h: usize,
    scheme: ColorScheme,
    warmth: bool,
) -> DynamicPalette {
    let grid = box_downsample(rgba, w, h, SAMPLE_SIZE, SAMPLE_SIZE);
    palette_from_grid(&grid, scheme, warmth)
}

/// Compute the dynamic palette from a `SAMPLE_SIZE x SAMPLE_SIZE` linear-RGB
/// grid (or any `n x n` grid; strips are proportional).
pub fn palette_from_grid(grid: &[LinRgb], scheme: ColorScheme, warmth: bool) -> DynamicPalette {
    let n = (grid.len() as f64).sqrt().round() as usize;
    let points: Vec<(Lab, f64)> = grid.iter().map(|p| (linear_to_oklab(*p), 1.0)).collect();
    let clusters = kmeans(&points, K_CLUSTERS, KMEANS_ITERS, KMEANS_SEED);

    // ---- seed selection
    let mut best: Option<(f64, Lch)> = None;
    for c in &clusters {
        let [l, chroma, hue] = lab_to_lch(c.center);
        if c.share >= MIN_SHARE && chroma >= MIN_CHROMA {
            let score = c.share.sqrt() * chroma;
            if best.is_none() || score > best.unwrap().0 {
                best = Some((score, [l, chroma, warm_hue(hue, warmth)]));
            }
        }
    }
    let (seed, chromatic) = match best {
        Some((_, s)) => (s, true),
        None => {
            // no chromatic cluster: brand terracotta (warmth keeps it in place)
            let b = BRAND_ACCENT;
            let lch = lab_to_lch(linear_to_oklab([
                u8_to_linear(b.r),
                u8_to_linear(b.g),
                u8_to_linear(b.b),
            ]));
            ([lch[0], lch[1], warm_hue(lch[2], warmth)], false)
        }
    };

    let [_, seed_c, seed_h] = seed;

    // ---- tonal ramp
    let ramp: Vec<Lch> = RAMP_L
        .iter()
        .map(|&l| clamp_chroma(l, seed_c, seed_h))
        .collect();

    // ---- roles
    let accent_l = match scheme {
        ColorScheme::Light => ACCENT_L_LIGHT,
        ColorScheme::Dark => ACCENT_L_DARK,
    };
    let accent = lch_to_color(clamp_chroma(accent_l, seed_c, seed_h));
    let accent_text = pick_accent_text(accent, seed_h, accent_l, seed_c);

    let (tint_l, tint_c) = match scheme {
        ColorScheme::Light => (TINT_L_LIGHT, TINT_C_LIGHT),
        ColorScheme::Dark => (TINT_L_DARK, TINT_C_DARK),
    };
    let material_tint = lch_to_color(clamp_chroma(tint_l, tint_c, seed_h));

    // ---- label on wallpaper
    let cols = n.max(1);
    let rows = grid.len() / cols;
    let top_rows = ((rows as f64 * TOP_STRIP_FRAC).round() as usize)
        .max(1)
        .min(rows.max(1));
    let bottom_rows = ((rows as f64 * BOTTOM_STRIP_FRAC).round() as usize)
        .max(1)
        .min(rows.max(1));
    let top: Vec<LinRgb> = grid.iter().take(top_rows * cols).copied().collect();
    let bottom: Vec<LinRgb> = grid
        .iter()
        .skip(rows.saturating_sub(bottom_rows) * cols)
        .copied()
        .collect();

    DynamicPalette {
        seed,
        accent,
        accent_text,
        material_tint,
        ramp,
        label_on_wallpaper_top: label_for(mean_lightness(&top)),
        label_on_wallpaper_bottom: label_for(mean_lightness(&bottom)),
        chromatic_seed: chromatic,
    }
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(r: u8, g: u8, b: u8, w: usize, h: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            v.extend_from_slice(&[r, g, b, 255]);
        }
        v
    }

    /// Deterministic pseudo-random image.
    fn random_image(w: usize, h: usize, rng: &mut Rng) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            v.push(rng.next_u64() as u8);
            v.push(rng.next_u64() as u8);
            v.push(rng.next_u64() as u8);
            v.push(255);
        }
        v
    }

    fn check_aa(p: &DynamicPalette, tag: &str) {
        assert!(
            p.accent.contrast_ratio(p.accent_text) >= MIN_ACCENT_TEXT_RATIO - 1e-6,
            "{tag}: accent_text ratio {}",
            p.accent.contrast_ratio(p.accent_text)
        );
        // ramp monotonic in L
        for w in p.ramp.windows(2) {
            assert!(w[0][0] > w[1][0], "{tag}: ramp not descending");
        }
        // chroma clamped to gamut
        for [l, c, h] in &p.ramp {
            assert!(*c <= gamut_max(*l, *h) + 1e-6, "{tag}: chroma out of gamut");
        }
        // text on tint >= AA
        let tint = p.material_tint;
        let on_tint = if tint.contrast_ratio(Color::rgb(0x2B, 0x29, 0x26))
            >= tint.contrast_ratio(Color::rgb(0xF3, 0xEF, 0xE6))
        {
            Color::rgb(0x2B, 0x29, 0x26)
        } else {
            Color::rgb(0xF3, 0xEF, 0xE6)
        };
        assert!(tint.contrast_ratio(on_tint) >= 4.5 - 1e-6, "{tag}: tint AA");
    }

    #[test]
    fn color_space_round_trip() {
        for c in [
            Color::rgb(0, 0, 0),
            Color::rgb(255, 255, 255),
            BRAND_ACCENT,
            Color::rgb(18, 52, 86),
        ] {
            let lin = [u8_to_linear(c.r), u8_to_linear(c.g), u8_to_linear(c.b)];
            let lab = linear_to_oklab(lin);
            let back = linear_to_color(oklab_to_linear(lab));
            assert!((back.r as i32 - c.r as i32).abs() <= 1, "{c:?} -> {back:?}");
            assert!((back.g as i32 - c.g as i32).abs() <= 1);
            assert!((back.b as i32 - c.b as i32).abs() <= 1);
        }
        // LCH round trip
        let lch = [0.62, 0.12, 45.0];
        let lab = lch_to_lab(lch);
        let lch2 = lab_to_lch(lab);
        assert!(
            (lch[0] - lch2[0]).abs() < 1e-9
                && (lch[1] - lch2[1]).abs() < 1e-9
                && (lch[2] - lch2[2]).abs() < 1e-9
        );
        // white has L≈1, black L≈0
        assert!((color_lightness(Color::rgb(255, 255, 255)) - 1.0).abs() < 1e-3);
        assert!(color_lightness(Color::rgb(0, 0, 0)) < 1e-3);
    }

    #[test]
    fn gamut_max_is_edge_of_srgb() {
        // At L=0.5 no hue can exceed gamut boundary.
        for h in [0.0, 60.0, 120.0, 180.0, 240.0, 300.0] {
            let cmax = gamut_max(0.5, h);
            assert!(cmax > 0.0);
            assert!(in_gamut(oklab_to_linear(lch_to_lab([0.5, cmax, h]))));
            assert!(!in_gamut(oklab_to_linear(lch_to_lab([
                0.5,
                cmax + 0.02,
                h
            ]))));
        }
        // Black/white ramp ends are in gamut at C=0.
        assert!(in_gamut(oklab_to_linear(lch_to_lab([0.98, 0.0, 0.0]))));
    }

    #[test]
    fn kmeans_deterministic_and_clusters() {
        // two well-separated colour clouds
        let mut pts: Vec<(Lab, f64)> = Vec::new();
        let mut rng = Rng::new(42);
        for _ in 0..50 {
            pts.push(([0.8, 0.02, 0.02], 1.0));
            let jitter = rng.next_f64() * 0.01;
            pts.push(([0.2 + jitter, -0.01, 0.01], 1.0));
        }
        let a = kmeans(&pts, 8, 10, KMEANS_SEED);
        let b = kmeans(&pts, 8, 10, KMEANS_SEED);
        assert_eq!(a, b, "deterministic");
        assert_eq!(a.len(), 8);
        let total: f64 = a.iter().map(|c| c.share).sum();
        assert!((total - 1.0).abs() < 1e-9);
        // non-empty clusters sit near the two clouds
        let nonzero: Vec<&Cluster> = a.iter().filter(|c| c.share > 0.0).collect();
        assert!(nonzero.len() >= 2);
    }

    #[test]
    fn warmth_harmonisation() {
        let bh = brand_hue();
        // hue at brand unchanged; hue opposite moves toward brand by 15% capped at 15°
        assert!((warm_hue(bh, true) - bh).abs() < 1e-9);
        let opposite = (bh + 180.0).rem_euclid(360.0);
        let d = hue_delta(opposite, bh); // ~±180
        let warmed = warm_hue(opposite, true);
        let moved = hue_delta(warmed, opposite).abs();
        assert!(moved <= WARMTH_MAX_DEG + 1e-9, "moved {moved}");
        assert!((hue_delta(warmed, bh).abs()) < hue_delta(opposite, bh).abs());
        assert_eq!(warm_hue(123.0, false), 123.0);
        // hue_delta wraps
        assert!((hue_delta(350.0, 10.0) - -20.0).abs() < 1e-9);
        assert!((hue_delta(10.0, 350.0) - 20.0).abs() < 1e-9);
        let _ = d;
    }

    #[test]
    fn no_chromatic_cluster_falls_back_to_brand() {
        // pure grey wallpaper: no cluster reaches C >= 0.04
        let img = solid(128, 128, 128, 64, 64);
        let p = palette_from_rgba(&img, 64, 64, ColorScheme::Light, true);
        assert!(!p.chromatic_seed);
        // seed hue = brand hue; accent reproduces brand terracotta family
        let bh = brand_hue();
        assert!((hue_delta(p.seed[2], bh)).abs() < 1e-6);
        check_aa(&p, "grey");
    }

    #[test]
    fn chromatic_seed_picked_from_dominant_cluster() {
        // 90% teal + 10% red
        let mut img = solid(0x10, 0x80, 0x78, 64, 64);
        for i in 0..(64 * 64 / 10) {
            let idx = i * 4;
            img[idx] = 0xC0;
            img[idx + 1] = 0x20;
            img[idx + 2] = 0x20;
        }
        let p = palette_from_rgba(&img, 64, 64, ColorScheme::Light, false);
        assert!(p.chromatic_seed);
        assert!(p.seed[1] >= MIN_CHROMA, "seed chroma {}", p.seed[1]);
        check_aa(&p, "teal");
    }

    /// GM0 acceptance: `dynamic_roles_meet_aa` over synthetic wallpapers
    /// (6 shipped-wallpaper stand-ins) + 200 random images.
    #[test]
    fn dynamic_roles_meet_aa() {
        let mut cases: Vec<Vec<u8>> = vec![
            solid(0xF5, 0xF2, 0xEA, 64, 64), // paper
            solid(0x1E, 0x1B, 0x18, 64, 64), // ink
            solid(0x10, 0x80, 0x78, 64, 64), // teal (Tidepool-like)
            solid(0xD9, 0x77, 0x57, 64, 64), // terracotta
            solid(0x20, 0x30, 0x60, 64, 64), // navy
            solid(0x80, 0x80, 0x80, 64, 64), // grey
        ];
        // gradient wallpaper
        let mut grad = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u32 {
            for x in 0..64u32 {
                grad.extend_from_slice(&[(x * 4) as u8, (y * 4) as u8, 128, 255]);
            }
        }
        cases.push(grad);

        let mut rng = Rng::new(0xC0FFEE);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for (i, img) in cases.iter().enumerate() {
                let p = palette_from_rgba(img, 64, 64, scheme, true);
                check_aa(&p, &format!("case{i}"));
            }
            for i in 0..200 {
                let img = random_image(32, 32, &mut rng);
                let p = palette_from_rgba(&img, 32, 32, scheme, true);
                check_aa(&p, &format!("random{i}"));
            }
        }
    }

    #[test]
    fn label_on_wallpaper_strips() {
        // top half black, bottom half white
        let mut img = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u32 {
            for _ in 0..64u32 {
                let v = if y < 32 { 0 } else { 255 };
                img.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let p = palette_from_rgba(&img, 64, 64, ColorScheme::Light, true);
        assert_eq!(p.label_on_wallpaper_top, LABEL_LIGHT); // dark top -> light label
        assert_eq!(p.label_on_wallpaper_bottom, LABEL_DARK); // light bottom -> dark label
    }

    #[test]
    fn box_downsample_averages_in_linear_space() {
        // 2x2: black + white -> linear 0.5 in each channel
        let img = [
            0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
        ];
        let out = box_downsample(&img, 2, 2, 1, 1);
        assert!((out[0][0] - 0.5).abs() < 1e-9);
        // averaging sRGB naively would give ~0.5 sRGB (~0.21 linear); linear averaging gives 0.5
        // identity when sizes match
        let same = box_downsample(&img, 2, 2, 2, 2);
        assert_eq!(same.len(), 4);
    }

    #[test]
    fn deterministic_given_same_input() {
        let mut rng = Rng::new(7);
        let img = random_image(48, 48, &mut rng);
        let a = palette_from_rgba(&img, 48, 48, ColorScheme::Dark, true);
        let b = palette_from_rgba(&img, 48, 48, ColorScheme::Dark, true);
        assert_eq!(a, b);
    }

    // ---------- real shipped assets (pure-Rust png, dev-only) ----------

    fn png_to_rgba8(buf: &[u8], ct: png::ColorType, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n * 4);
        match ct {
            png::ColorType::Rgba => out.extend_from_slice(buf),
            png::ColorType::Rgb => {
                for px in buf.as_chunks::<3>().0 {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            png::ColorType::Grayscale => {
                for &g in buf {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for px in buf.as_chunks::<2>().0 {
                    out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                }
            }
            png::ColorType::Indexed => out.extend_from_slice(buf), // not produced after EXPAND
        }
        out
    }

    fn load_png_rgba(path: &std::path::Path) -> Option<(Vec<u8>, usize, usize)> {
        let file = std::fs::File::open(path).ok()?;
        let mut dec = png::Decoder::new(std::io::BufReader::new(file));
        dec.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut r = dec.read_info().ok()?;
        let (w, h) = (r.info().width as usize, r.info().height as usize);
        let mut buf = vec![0u8; r.output_buffer_size().unwrap_or(w * h * 4)];
        r.next_frame(&mut buf).ok()?;
        let (ct, _) = r.output_color_type();
        Some((png_to_rgba8(&buf, ct, w * h), w, h))
    }

    #[test]
    fn dynamic_roles_meet_aa_on_shipped_pngs_plus_200_random() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/mockups/png");
        let mut tested = 0usize;
        if dir.is_dir() {
            let mut entries: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "png"))
                .collect();
            entries.sort();
            for png_path in entries {
                let Some((img, w, h)) = load_png_rgba(&png_path) else {
                    continue;
                };
                for scheme in [ColorScheme::Light, ColorScheme::Dark] {
                    let p = palette_from_rgba(&img, w, h, scheme, true);
                    check_aa(&p, &png_path.display().to_string());
                }
                tested += 1;
            }
        }
        // + 200 random images (deterministic)
        let mut rng = Rng::new(0x5EED);
        for i in 0..200 {
            let img = random_image(32, 32, &mut rng);
            let p = palette_from_rgba(&img, 32, 32, ColorScheme::Light, true);
            check_aa(&p, &format!("random{i}"));
        }
        assert!(
            tested >= 1,
            "expected shipped PNG assets in docs/mockups/png, tested={tested}"
        );
    }
}
