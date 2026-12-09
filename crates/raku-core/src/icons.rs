//! App-icon colours from the wallpaper, matugen style (design §1.6).
//!
//! Matugen derives primary, secondary and tertiary tonal palettes from one
//! wallpaper seed (Material colour). Raku does the same in OKLCH on top of
//! [`crate::dynamic`]: icon SVGs are templates with role tokens, and the shell
//! fills them for the current wallpaper. Icons stay flat shapes with no tile;
//! only their colours follow the scheme.

use crate::dynamic::{
    DynamicPalette, Lch, clamp_chroma, lch_to_color, linear_to_oklab, u8_to_linear,
};
use crate::theme::Color;

/// Role tokens used in icon templates (`assets/icons/mobile/*.svg`).
pub const TOKEN_PRIMARY: &str = "@primary@";
pub const TOKEN_SECONDARY: &str = "@secondary@";
pub const TOKEN_TERTIARY: &str = "@tertiary@";
pub const TOKEN_ON: &str = "@on@";

/// Seed when the wallpaper has no usable colour (the pack's blue).
pub const FALLBACK_SEED: Color = Color::rgb(0x1A, 0x73, 0xE8);

/// Tones, tuned for icons over the wallpaper. Primary carries the main shape,
/// secondary the quieter second shape, tertiary a small accent (hue +60°, as
/// Material does), `on` the details drawn on top of a filled shape.
pub const PRIMARY_L: f64 = 0.70;
pub const PRIMARY_MIN_C: f64 = 0.12;
pub const SECONDARY_L: f64 = 0.84;
pub const SECONDARY_C_FACTOR: f64 = 0.45;
pub const TERTIARY_L: f64 = 0.80;
pub const TERTIARY_HUE_SHIFT: f64 = 60.0;
pub const TERTIARY_MIN_C: f64 = 0.10;
pub const ON_L: f64 = 0.98;
pub const ON_C: f64 = 0.015;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconScheme {
    pub primary: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub on: Color,
}

impl IconScheme {
    /// Scheme from an OKLCH seed `[L, C, h]`.
    pub fn from_seed(seed: Lch) -> IconScheme {
        let (c, h) = (seed[1], seed[2]);
        let tone = |l: f64, c: f64, h: f64| lch_to_color(clamp_chroma(l, c, h.rem_euclid(360.0)));
        IconScheme {
            primary: tone(PRIMARY_L, c.max(PRIMARY_MIN_C), h),
            secondary: tone(SECONDARY_L, c.max(PRIMARY_MIN_C) * SECONDARY_C_FACTOR, h),
            tertiary: tone(TERTIARY_L, c.max(TERTIARY_MIN_C), h + TERTIARY_HUE_SHIFT),
            on: tone(ON_L, ON_C, h),
        }
    }

    pub fn from_color(seed: Color) -> IconScheme {
        let lab = linear_to_oklab([
            u8_to_linear(seed.r),
            u8_to_linear(seed.g),
            u8_to_linear(seed.b),
        ]);
        let c = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
        let h = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
        IconScheme::from_seed([lab[0], c, h])
    }

    pub fn fallback() -> IconScheme {
        IconScheme::from_color(FALLBACK_SEED)
    }

    /// Scheme for a wallpaper palette; grey wallpapers get the fallback.
    pub fn from_palette(p: &DynamicPalette) -> IconScheme {
        if p.chromatic_seed {
            IconScheme::from_seed(p.seed)
        } else {
            IconScheme::fallback()
        }
    }

    /// Fill an icon template.
    pub fn apply(&self, template: &str) -> String {
        template
            .replace(TOKEN_PRIMARY, &self.primary.to_hex())
            .replace(TOKEN_SECONDARY, &self.secondary.to_hex())
            .replace(TOKEN_TERTIARY, &self.tertiary.to_hex())
            .replace(TOKEN_ON, &self.on.to_hex())
    }

    /// Stable short key for a themed-icon cache directory.
    pub fn cache_key(&self) -> String {
        [self.primary, self.secondary, self.tertiary, self.on]
            .iter()
            .map(|c| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamic::color_lightness;

    fn hue(c: Color) -> f64 {
        let lab = linear_to_oklab([u8_to_linear(c.r), u8_to_linear(c.g), u8_to_linear(c.b)]);
        lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0)
    }

    #[test]
    fn apply_replaces_every_token() {
        let t = format!(
            "<path fill=\"{TOKEN_PRIMARY}\"/><path fill=\"{TOKEN_SECONDARY}\"/><path fill=\"{TOKEN_TERTIARY}\"/><path fill=\"{TOKEN_ON}\"/>"
        );
        let out = IconScheme::fallback().apply(&t);
        assert!(!out.contains('@'), "{out}");
    }

    #[test]
    fn roles_keep_hue_and_tertiary_shifts() {
        for seed in [
            FALLBACK_SEED,
            Color::rgb(0xD3, 0x3A, 0x26),
            Color::rgb(0x2E, 0x8B, 0x57),
        ] {
            let s = IconScheme::from_color(seed);
            let d = |a: f64, b: f64| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs();
            assert!(d(hue(s.primary), hue(seed)) < 8.0, "{seed:?}");
            assert!(d(hue(s.tertiary), hue(s.primary)) > 35.0, "{seed:?}");
        }
    }

    #[test]
    fn on_reads_on_primary_and_tones_order() {
        for seed in [
            FALLBACK_SEED,
            Color::rgb(0xD3, 0x3A, 0x26),
            Color::rgb(0x80, 0x80, 0x80),
        ] {
            let s = IconScheme::from_color(seed);
            assert!(s.on.contrast_ratio(s.primary) >= 2.0, "{seed:?}");
            assert!(color_lightness(s.secondary) > color_lightness(s.primary));
        }
    }

    #[test]
    fn grey_seed_still_has_colour() {
        let s = IconScheme::from_color(Color::rgb(0x80, 0x80, 0x80));
        assert_ne!(s.primary.r, s.primary.b);
    }

    #[test]
    fn deterministic_cache_key() {
        assert_eq!(
            IconScheme::fallback().cache_key(),
            IconScheme::fallback().cache_key()
        );
        assert_eq!(IconScheme::fallback().cache_key().len(), 24);
    }
}

/// Where icon templates are installed; `RAKU_ICON_DIR` overrides.
pub const TEMPLATE_DIRS: [&str; 2] = ["/usr/share/raku/icons/mobile", "assets/icons/mobile"];

/// Write `raku-<name>.svg` filled with `scheme` under
/// `cache_root/<scheme key>/` (once per scheme) and return its path.
/// `None` when no template exists for `name`.
pub fn themed_icon_path(
    template_dirs: &[std::path::PathBuf],
    cache_root: &std::path::Path,
    scheme: &IconScheme,
    name: &str,
) -> Option<std::path::PathBuf> {
    let file = format!("{name}.svg");
    let out = cache_root.join(scheme.cache_key()).join(&file);
    if out.exists() {
        return Some(out);
    }
    let template = template_dirs
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(&file)).ok())?;
    std::fs::create_dir_all(out.parent()?).ok()?;
    let tmp = out.with_extension("svg.tmp");
    std::fs::write(&tmp, scheme.apply(&template)).ok()?;
    std::fs::rename(&tmp, &out).ok()?;
    Some(out)
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn themed_icon_written_once_and_filled() {
        let root = std::env::temp_dir().join(format!("raku-icons-{}", std::process::id()));
        let tpl = root.join("tpl");
        std::fs::create_dir_all(&tpl).unwrap();
        std::fs::write(
            tpl.join("raku-x.svg"),
            format!("<path fill=\"{TOKEN_PRIMARY}\"/>"),
        )
        .unwrap();
        let s = IconScheme::fallback();
        let p = themed_icon_path(
            std::slice::from_ref(&tpl),
            &root.join("cache"),
            &s,
            "raku-x",
        )
        .unwrap();
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.contains(&s.primary.to_hex()) && !body.contains('@'));
        assert_eq!(
            themed_icon_path(&[tpl], &root.join("cache"), &s, "raku-x"),
            Some(p)
        );
        assert!(themed_icon_path(&[], &root.join("cache2"), &s, "raku-missing").is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn shipped_templates_use_only_role_tokens() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/mobile");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let body = std::fs::read_to_string(e.unwrap().path()).unwrap();
            // No hard-coded colours: every fill/stroke is a role token or "none".
            for attr in ["fill=\"", "stroke=\""] {
                for part in body.split(attr).skip(1) {
                    let v = &part[..part.find('"').unwrap()];
                    assert!(v == "none" || v.starts_with('@'), "{v}");
                }
            }
            assert!(!body.contains("Gradient") && !body.contains("filter"));
            n += 1;
        }
        assert_eq!(n, 24);
    }
}
