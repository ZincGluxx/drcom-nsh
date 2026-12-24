//! Material 3 Expressive (MD3E) dynamic color palette & WCAG 2.1 contrast engine.
//!
//! Strictly implements `docs/md3e-design-audit.md`:
//! - 6 canonical presets (`#2563EB`, `#6742B9`, `#006B60`, `#8A4932`, `#934466`, `#555966`)
//! - Dynamic tonal derivation from arbitrary RGB seeds with luminance-clamped `ink()`
//! - `on_tonal_btn_*` tokens fixing Hero secondary button contrast (audit finding C1)
//! - WCAG relative luminance crossover `> 0.1791` for swatch checkmarks (audit finding C5)

use nsh_core::prelude::{AdaptiveColor, Hsla, rgb, rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
        }
    }

    pub const fn from_array(arr: [u8; 3]) -> Self {
        Self {
            r: arr[0],
            g: arr[1],
            b: arr[2],
        }
    }

    pub const fn to_array(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// Matches Slint `a.mix(b, f)` = `a * f + b * (1.0 - f)`.
    pub fn mix(self, other: Rgb, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| {
            (a as f32 * f + b as f32 * (1.0 - f))
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self::new(
            ch(self.r, other.r),
            ch(self.g, other.g),
            ch(self.b, other.b),
        )
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn to_hsla(self) -> Hsla {
        rgb(self.to_u32()).to_hsla()
    }

    pub fn to_adaptive(self) -> AdaptiveColor {
        AdaptiveColor::from(self.to_hsla())
    }

    pub fn with_alpha(self, alpha: u8) -> Hsla {
        rgba((self.to_u32() << 8) | (alpha as u32)).to_hsla()
    }
}

/// Parses `#RRGGBB` or `RRGGBB` (case-insensitive, trimmed).
pub fn parse_hex_color(input: &str) -> Option<Rgb> {
    let trimmed = input.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(Rgb::from_hex(v))
}

/// Parses a single RGB channel integer `0..=255`.
pub fn parse_rgb_channel(input: &str) -> Option<u8> {
    input.trim().parse::<u8>().ok()
}

pub fn relative_luminance(c: Rgb) -> f64 {
    let ch = |v: u8| {
        let x = f64::from(v) / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
}

pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Keeps the raw seed intact in pickers; clamps luminance only for text & filled controls.
/// Guarantees contrast >= 4.5:1 against white (`#FFFFFF`) and light surfaces (`#F8F9FF`).
pub fn ink(seed: Rgb) -> Rgb {
    let mut vals = [seed.r, seed.g, seed.b];
    for _ in 0..32 {
        if relative_luminance(Rgb::new(vals[0], vals[1], vals[2])) <= 0.145 {
            break;
        }
        vals = vals.map(|x| (u16::from(x) * 95 / 100) as u8);
    }
    Rgb::new(vals[0], vals[1], vals[2])
}

/// WCAG crossover luminance where contrast vs `#10141C` equals contrast vs `#FFFFFF`.
pub fn is_light_swatch(c: Rgb) -> bool {
    relative_luminance(c) > 0.1791
}

/// Returns the human-readable name for one of the 6 canonical preset seeds, if matched.
pub fn preset_name(seed: Rgb) -> Option<&'static str> {
    PRESET_SEEDS
        .iter()
        .find(|(_, hex)| Rgb::from_hex(*hex) == seed)
        .map(|(name, _)| *name)
}

pub const DEFAULT_SEED_HEX: u32 = 0x2563EB;

pub const PRESET_SEEDS: &[(&str, u32)] = &[
    ("图标蓝", 0x2563EB),
    ("紫罗兰", 0x6742B9),
    ("深青", 0x006B60),
    ("陶土", 0x8A4932),
    ("玫红", 0x934466),
    ("石墨", 0x555966),
];

/// Complete radii scale from `docs/md3e-design-audit.md` §2.7.
pub mod radii {
    pub const HERO_TOP: f32 = 32.0;
    pub const MODAL: f32 = 28.0;
    pub const ENTRY: f32 = 24.0;
    pub const CARD: f32 = 20.0;
    pub const BANNER: f32 = 16.0;
    pub const SUBPANEL: f32 = 14.0;
    pub const HERO_BOTTOM: f32 = 12.0;
    pub const BUTTON_INNER: f32 = 8.0;
    pub const SEGMENT_INNER: f32 = 4.0;
}

/// Complete resolved MD3E palette for one `(seed, dark)` pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeTokens {
    pub dark: bool,
    // Surfaces
    pub window_background: Rgb,
    pub surface_background: Rgb,
    pub surface_subtle: Rgb,
    pub surface_container: Rgb,
    pub surface_container_high: Rgb,
    pub surface_container_highest: Rgb,
    // Primary / Accent
    pub accent: Rgb,
    pub primary_button_text: Rgb,
    pub accent_hover: Rgb,
    pub accent_pressed: Rgb,
    pub primary_container: Rgb,
    pub on_primary_container: Rgb,
    // Hero-embedded secondary button (fixes audit finding C1)
    pub on_tonal_btn_bg: Rgb,
    pub on_tonal_btn_hover: Rgb,
    pub on_tonal_btn_fg: Rgb,
    pub on_tonal_btn_border: Rgb,
    // Secondary
    pub secondary: Rgb,
    pub on_secondary: Rgb,
    pub secondary_container: Rgb,
    pub on_secondary_container: Rgb,
    pub secondary_container_hover: Rgb,
    pub secondary_container_pressed: Rgb,
    // Tertiary / Online
    pub tertiary: Rgb,
    pub on_tertiary: Rgb,
    pub tertiary_container: Rgb,
    pub on_tertiary_container: Rgb,
    // Text & Outlines
    pub heading_text: Rgb,
    pub body_text: Rgb,
    pub outline: Rgb,
    pub outline_variant: Rgb,
    // Semantic
    pub warning_dot: Rgb,
    pub warning_container: Rgb,
    pub on_warning_container: Rgb,
    pub danger_text: Rgb,
    pub error_container: Rgb,
    pub on_error_container: Rgb,
    pub danger_hover: Rgb,
    pub inverse_surface: Rgb,
    pub inverse_on_surface: Rgb,
}

impl ThemeTokens {
    /// Dimmed modal scrim color (`#110F1B99`).
    pub fn modal_scrim() -> Hsla {
        rgba(0x110F1B99).to_hsla()
    }
}

pub fn derive_tokens(seed: Rgb, dark: bool) -> ThemeTokens {
    let k = ink(seed);
    let is_default_blue = seed == Rgb::from_hex(DEFAULT_SEED_HEX);
    let tint = |base: u32| {
        let b = Rgb::from_hex(base);
        if is_default_blue {
            b
        } else {
            b.mix(seed, 0.97)
        }
    };

    let (win, surf, sub, cont, cont_h, cont_hi) = if dark {
        (
            tint(0x10141C),
            tint(0x0B0F17),
            tint(0x181C25),
            tint(0x1D222C),
            tint(0x272D37),
            tint(0x323843),
        )
    } else {
        (
            tint(0xF8F9FF),
            tint(0xFFFFFF),
            tint(0xEFF3FF),
            tint(0xE9EEFA),
            tint(0xE2E9F7),
            tint(0xDBE3F1),
        )
    };

    let (
        accent,
        primary_button_text,
        primary_container,
        on_primary_container,
        secondary,
        on_secondary,
        secondary_container,
        on_secondary_container,
    ) = if is_default_blue {
        if dark {
            (
                Rgb::from_hex(0xAFC6FF),
                Rgb::from_hex(0x002C72),
                Rgb::from_hex(0x003FA3),
                Rgb::from_hex(0xDCE8FF),
                Rgb::from_hex(0xB7C9EC),
                Rgb::from_hex(0x1A3053),
                Rgb::from_hex(0x31486D),
                Rgb::from_hex(0xE5EFFF),
            )
        } else {
            (
                Rgb::from_hex(0x2563EB),
                Rgb::from_hex(0xFFFFFF),
                Rgb::from_hex(0xDAE6FF),
                Rgb::from_hex(0x002F78),
                Rgb::from_hex(0x485F86),
                Rgb::from_hex(0xFFFFFF),
                Rgb::from_hex(0xD0E1FF),
                Rgb::from_hex(0x132D55),
            )
        }
    } else if dark {
        (
            seed.mix(Rgb::from_hex(0xFFFFFF), 0.36),
            Rgb::from_hex(0x09121E),
            k.mix(Rgb::from_hex(0x080C15), 0.62),
            seed.mix(Rgb::from_hex(0xFFFFFF), 0.09),
            seed.mix(Rgb::from_hex(0xFFFFFF), 0.28),
            Rgb::from_hex(0x151920),
            k.mix(Rgb::from_hex(0x151920), 0.48),
            Rgb::from_hex(0xF7F8FF),
        )
    } else {
        (
            k,
            Rgb::from_hex(0xFFFFFF),
            seed.mix(Rgb::from_hex(0xFFFFFF), 0.14),
            k.mix(Rgb::from_hex(0x050A14), 0.53),
            k,
            Rgb::from_hex(0xFFFFFF),
            seed.mix(Rgb::from_hex(0xFFFFFF), 0.19),
            Rgb::from_hex(0x141C2A),
        )
    };

    let (tertiary, on_tertiary, tertiary_container, on_tertiary_container) = if dark {
        (
            Rgb::from_hex(0x62DEBB),
            Rgb::from_hex(0x00382D),
            Rgb::from_hex(0x005142),
            Rgb::from_hex(0xA4FFE0),
        )
    } else {
        (
            Rgb::from_hex(0x006B59),
            Rgb::from_hex(0xFFFFFF),
            Rgb::from_hex(0x99F6D6),
            Rgb::from_hex(0x00392D),
        )
    };

    let (heading_text, body_text, outline, outline_variant) = if dark {
        (
            Rgb::from_hex(0xE0E6F3),
            Rgb::from_hex(0xC2C8D8),
            Rgb::from_hex(0x8D95A6),
            Rgb::from_hex(0x424857),
        )
    } else {
        (
            Rgb::from_hex(0x141C2A),
            Rgb::from_hex(0x404858),
            Rgb::from_hex(0x727888),
            Rgb::from_hex(0xC2C8D8),
        )
    };

    let mix_target = if dark {
        Rgb::from_hex(0xFFFFFF)
    } else {
        Rgb::from_hex(0x001641)
    };
    let (warning_dot, warning_container, on_warning_container) = if dark {
        (
            Rgb::from_hex(0xFFB95C),
            Rgb::from_hex(0x5C3200),
            Rgb::from_hex(0xFFE0B5),
        )
    } else {
        (
            Rgb::from_hex(0x9C5700),
            Rgb::from_hex(0xFFE0B5),
            Rgb::from_hex(0x331900),
        )
    };
    let (danger_text, error_container, on_error_container) = if dark {
        (
            Rgb::from_hex(0xFFD9DF),
            Rgb::from_hex(0x8E0B29),
            Rgb::from_hex(0xFFD9DF),
        )
    } else {
        (
            Rgb::from_hex(0x870022),
            Rgb::from_hex(0xFFD9DF),
            Rgb::from_hex(0x41000F),
        )
    };
    let (inverse_surface, inverse_on_surface) = if dark {
        (Rgb::from_hex(0xE9E5F0), Rgb::from_hex(0x302D36))
    } else {
        (Rgb::from_hex(0x322F39), Rgb::from_hex(0xF5F0FB))
    };

    let (on_tonal_btn_bg, on_tonal_btn_hover, on_tonal_btn_fg, on_tonal_btn_border) = if dark {
        (
            cont_hi,
            cont_hi.mix(on_primary_container, 0.88),
            heading_text,
            on_primary_container.mix(cont_hi, 0.30),
        )
    } else {
        (surf, sub, on_primary_container, outline_variant)
    };

    ThemeTokens {
        dark,
        window_background: win,
        surface_background: surf,
        surface_subtle: sub,
        surface_container: cont,
        surface_container_high: cont_h,
        surface_container_highest: cont_hi,
        accent,
        primary_button_text,
        accent_hover: accent.mix(mix_target, 0.92),
        accent_pressed: accent.mix(mix_target, 0.86),
        primary_container,
        on_primary_container,
        on_tonal_btn_bg,
        on_tonal_btn_hover,
        on_tonal_btn_fg,
        on_tonal_btn_border,
        secondary,
        on_secondary,
        secondary_container,
        on_secondary_container,
        secondary_container_hover: secondary_container.mix(on_secondary_container, 0.92),
        secondary_container_pressed: secondary_container.mix(on_secondary_container, 0.88),
        tertiary,
        on_tertiary,
        tertiary_container,
        on_tertiary_container,
        heading_text,
        body_text,
        outline,
        outline_variant,
        warning_dot,
        warning_container,
        on_warning_container,
        danger_text,
        error_container,
        on_error_container,
        danger_hover: error_container.mix(on_error_container, 0.94),
        inverse_surface,
        inverse_on_surface,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcag_contrast_matrix_all_presets_and_edge_seeds() {
        let mut seeds: Vec<Rgb> = PRESET_SEEDS
            .iter()
            .map(|(_, hex)| Rgb::from_hex(*hex))
            .collect();
        // Legacy & extreme edge seeds required by docs/md3e-design-audit.md §2.5
        for extra in [
            0xBD5335, 0x008C79, 0xFFFFFF, 0x000000, 0xFFFF00, 0xFF0000, 0x00FF00, 0x0000FF,
            0x808080,
        ] {
            seeds.push(Rgb::from_hex(extra));
        }

        for seed in seeds {
            for dark in [false, true] {
                let t = derive_tokens(seed, dark);
                let label = format!("seed={} dark={dark}", seed.to_hex_string());
                let pairs = [
                    ("accent/btn_fg", t.accent, t.primary_button_text),
                    ("accent_hover/btn_fg", t.accent_hover, t.primary_button_text),
                    (
                        "accent_pressed/btn_fg",
                        t.accent_pressed,
                        t.primary_button_text,
                    ),
                    ("window/accent", t.window_background, t.accent),
                    ("surface/accent", t.surface_background, t.accent),
                    (
                        "primary_c/on_primary_c",
                        t.primary_container,
                        t.on_primary_container,
                    ),
                    ("on_tonal_btn", t.on_tonal_btn_bg, t.on_tonal_btn_fg),
                    (
                        "secondary_c/on_secondary_c",
                        t.secondary_container,
                        t.on_secondary_container,
                    ),
                    ("surface_c/secondary", t.surface_container, t.secondary),
                    (
                        "tertiary_c/on_tertiary_c",
                        t.tertiary_container,
                        t.on_tertiary_container,
                    ),
                    ("tertiary_c/tertiary", t.tertiary_container, t.tertiary),
                    (
                        "warning_c/on_warning_c",
                        t.warning_container,
                        t.on_warning_container,
                    ),
                    (
                        "error_c/on_error_c",
                        t.error_container,
                        t.on_error_container,
                    ),
                    ("error_c/danger_text", t.error_container, t.danger_text),
                    ("surface/heading", t.surface_background, t.heading_text),
                    ("surface/body", t.surface_background, t.body_text),
                    ("subtle/body", t.surface_subtle, t.body_text),
                    (
                        "cont_highest/heading",
                        t.surface_container_highest,
                        t.heading_text,
                    ),
                    ("inverse", t.inverse_surface, t.inverse_on_surface),
                ];

                for (name, bg, fg) in pairs {
                    let ratio = contrast_ratio(bg, fg);
                    assert!(
                        ratio >= 4.5,
                        "WCAG AA failure ({name}) for {label}: bg={} fg={} ratio={ratio:.2}",
                        bg.to_hex_string(),
                        fg.to_hex_string()
                    );
                }

                // Non-text UI check (>= 3.0)
                let outline_ratio = contrast_ratio(t.surface_container_highest, t.outline);
                assert!(
                    outline_ratio >= 3.0,
                    "WCAG 1.4.11 failure (outline) for {label}: ratio={outline_ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn hex_and_rgb_parsing() {
        assert_eq!(parse_hex_color("#2563eb"), Some(Rgb::from_hex(0x2563EB)));
        assert_eq!(parse_hex_color("006B60"), Some(Rgb::from_hex(0x006B60)));
        assert_eq!(parse_hex_color("  #ffffff "), Some(Rgb::new(255, 255, 255)));
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#zzzzzz"), None);
        assert_eq!(parse_rgb_channel("255"), Some(255));
        assert_eq!(parse_rgb_channel("256"), None);
        assert_eq!(parse_rgb_channel("-1"), None);
    }

    #[test]
    fn swatch_luminance_crossover() {
        assert!(is_light_swatch(Rgb::from_hex(0xFFFFFF)));
        assert!(is_light_swatch(Rgb::from_hex(0xFFFF00)));
        assert!(!is_light_swatch(Rgb::from_hex(0x2563EB)));
        assert!(!is_light_swatch(Rgb::from_hex(0x000000)));
        assert!(!is_light_swatch(Rgb::from_hex(0x6742B9)));
    }
}
