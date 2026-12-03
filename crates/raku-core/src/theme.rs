//! Own design tokens ("Glaze Glass" paper tier, design §1.1 / §11.3).
//!
//! Raku stands alone: no dependency on any external design crate. Every colour
//! is a [`Color`]; roles come from a [`Palette`]; contrast uses WCAG relative
//! luminance (`contrast_ratio`) so readability is unit-tested.

/// 8-bit RGBA colour. `a` = 255 opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    /// Parse `#RRGGBB` or `#RRGGBBAA`. Returns `None` on malformed input.
    pub fn parse_hex(s: &str) -> Option<Color> {
        let h = s.strip_prefix('#')?;
        let n = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        match h.len() {
            6 => Some(Color::rgb(n(0)?, n(2)?, n(4)?)),
            8 => Some(Color::rgba(n(0)?, n(2)?, n(4)?, n(6)?)),
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }

    /// WCAG relative luminance of the RGB channels (alpha ignored).
    pub fn luminance(self) -> f64 {
        fn lin(c: u8) -> f64 {
            let c = c as f64 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// WCAG contrast ratio in `[1, 21]`, order-insensitive.
    pub fn contrast_ratio(self, other: Color) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// Named colour roles. Surfaces ask for a role; the palette resolves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeRole {
    Canvas,
    Surface,
    SurfaceRaised,
    Border,
    TextPrimary,
    TextSecondary,
    Accent,
    AccentText,
    Danger,
    Success,
    Warning,
    /// Icon and glyph strokes.
    Ink,
    /// Soft accent tint.
    AccentSoft,
    /// 1 pt top inner highlight.
    GlazeRim,
    /// Hairline separator.
    Separator,
    /// Glass tint over the backdrop.
    MaterialTint,
}

/// Light or dark scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    Light,
    Dark,
}

/// Brand terracotta (design §1.1 fallback accent).
pub const BRAND_ACCENT: Color = Color::rgb(0xD9, 0x77, 0x57);
/// Black ink used on accent (design §11.3 call key green uses own colour).
pub const ACCENT_TEXT: Color = Color::rgb(0x2B, 0x1A, 0x12);

/// The full palette for one scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub canvas: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub ink: Color,
    pub accent_soft: Color,
    pub glaze_rim: Color,
    pub separator: Color,
    pub material_tint: Color,
}

impl Palette {
    /// Glaze Glass static fallback palette (design §1.1), paper tier colours
    /// (§11.3). Semantic colours are chosen to meet WCAG AA on canvas.
    pub const fn glass(scheme: ColorScheme) -> Palette {
        match scheme {
            ColorScheme::Light => Palette {
                canvas: Color::rgb(0xF5, 0xF2, 0xEA), // paper
                surface: Color::rgb(0xF5, 0xF2, 0xEA),
                surface_raised: Color::rgb(0xFB, 0xF9, 0xF4),
                border: Color::rgb(0x3A, 0x37, 0x33),
                text_primary: Color::rgb(0x2B, 0x29, 0x26),
                text_secondary: Color::rgb(0x6E, 0x67, 0x5D),
                accent: BRAND_ACCENT,
                accent_text: ACCENT_TEXT,
                danger: Color::rgb(0xC4, 0x44, 0x2B),
                success: Color::rgb(0x3F, 0xA7, 0x6A),
                warning: Color::rgb(0xB0, 0x6A, 0x1E),
                ink: Color::rgb(0x2B, 0x29, 0x26),
                accent_soft: Color::rgb(0xF3, 0xDF, 0xD5),
                glaze_rim: Color::rgba(0xFF, 0xFF, 0xFF, 0x8C),
                separator: Color::rgba(0x3A, 0x37, 0x33, 0x26),
                material_tint: Color::rgb(0xF5, 0xF2, 0xEA),
            },
            ColorScheme::Dark => Palette {
                canvas: Color::rgb(0x1E, 0x1B, 0x18), // warm ink
                surface: Color::rgb(0x1E, 0x1B, 0x18),
                surface_raised: Color::rgb(0x2B, 0x29, 0x26),
                border: Color::rgb(0xF3, 0xEF, 0xE6),
                text_primary: Color::rgb(0xF3, 0xEF, 0xE6),
                text_secondary: Color::rgb(0xB4, 0xAC, 0x9F),
                accent: Color::rgb(0xE8, 0x90, 0x6F),
                accent_text: ACCENT_TEXT,
                danger: Color::rgb(0xE0, 0x65, 0x4B),
                success: Color::rgb(0x5F, 0xBF, 0x85),
                warning: Color::rgb(0xE0, 0xA9, 0x4F),
                ink: Color::rgb(0xF3, 0xEF, 0xE6),
                accent_soft: Color::rgb(0x3A, 0x2A, 0x24),
                glaze_rim: Color::rgba(0xFF, 0xFF, 0xFF, 0x1F),
                separator: Color::rgba(0xF3, 0xEF, 0xE6, 0x22),
                material_tint: Color::rgb(0x1E, 0x1B, 0x18),
            },
        }
    }

    pub fn get(&self, role: ThemeRole) -> Color {
        match role {
            ThemeRole::Canvas => self.canvas,
            ThemeRole::Surface => self.surface,
            ThemeRole::SurfaceRaised => self.surface_raised,
            ThemeRole::Border => self.border,
            ThemeRole::TextPrimary => self.text_primary,
            ThemeRole::TextSecondary => self.text_secondary,
            ThemeRole::Accent => self.accent,
            ThemeRole::AccentText => self.accent_text,
            ThemeRole::Danger => self.danger,
            ThemeRole::Success => self.success,
            ThemeRole::Warning => self.warning,
            ThemeRole::Ink => self.ink,
            ThemeRole::AccentSoft => self.accent_soft,
            ThemeRole::GlazeRim => self.glaze_rim,
            ThemeRole::Separator => self.separator,
            ThemeRole::MaterialTint => self.material_tint,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let c = Color::parse_hex("#D97757").unwrap();
        assert_eq!(c, BRAND_ACCENT);
        assert_eq!(c.to_hex(), "#D97757");
        let a = Color::parse_hex("#3A373326").unwrap();
        assert_eq!(a.a, 0x26);
        assert!(Color::parse_hex("red").is_none());
        assert!(Color::parse_hex("#12345").is_none());
    }

    #[test]
    fn contrast_extremes() {
        let black = Color::rgb(0, 0, 0);
        let white = Color::rgb(255, 255, 255);
        assert!((black.contrast_ratio(white) - 21.0).abs() < 0.01);
        assert!((black.contrast_ratio(black) - 1.0).abs() < 0.01);
        assert!((white.contrast_ratio(black) - black.contrast_ratio(white)).abs() < 1e-9);
    }

    #[test]
    fn glass_palette_meets_aa() {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let p = Palette::glass(scheme);
            // Body text on canvas >= 4.5:1.
            assert!(p.text_primary.contrast_ratio(p.canvas) >= 4.5, "{scheme:?}");
            assert!(
                p.text_secondary.contrast_ratio(p.canvas) >= 4.5,
                "{scheme:?}"
            );
            // Accent text on accent >= 4.5:1 (design marks dark accent "verify").
            assert!(p.accent_text.contrast_ratio(p.accent) >= 4.5, "{scheme:?}");
            // Static fallback values from design §1.1.
            assert_eq!(
                p.material_tint.to_hex(),
                match scheme {
                    ColorScheme::Light => "#F5F2EA",
                    ColorScheme::Dark => "#1E1B18",
                }
            );
        }
        let light = Palette::glass(ColorScheme::Light);
        assert_eq!(light.text_primary.to_hex(), "#2B2926");
        assert_eq!(light.accent.to_hex(), "#D97757");
        let dark = Palette::glass(ColorScheme::Dark);
        assert_eq!(dark.text_primary.to_hex(), "#F3EFE6");
        assert_eq!(dark.text_secondary.to_hex(), "#B4AC9F");
        assert_eq!(dark.accent.to_hex(), "#E8906F");
        assert_eq!(light.accent_text.to_hex(), "#2B1A12");
    }
}
