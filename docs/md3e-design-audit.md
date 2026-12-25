# DrCom NSH — Material 3 Expressive (MD3E) Design Audit & Implementation Spec

> **Target crate:** `crates/drcom-nsh-ui` (Longbridge NSH `=0.11.0`, Pure-Rust desktop backend)  
> **Scope:** Authoritative visual tokens, dynamic color derivation, contrast contract, screen-by-screen layout spec, and Slint→NSH adaptation guide.  
> **Status:** Complete specification verified directly against `drcom-rs/docs/drcom-m3-expressive.pen` via Pencil MCP (Pages 01–07) plus shipped MD3E implementation and screenshots.

---

## Audit Sources & Pencil `.pen` Verification

> [!NOTE]
> **Direct Pencil MCP Verification (2026-12-24):** Connected to the running Pencil desktop app and directly inspected `file:///c:/Users/ZincG/drcom-net-client/drcom-rs/docs/drcom-m3-expressive.pen` across all 7 pages:
> - `01 · M3 Expressive 设计系统与组件库` (`A6RSEM`) — exact `GetVariables()` Light/Dark/Wallpaper/Custom token matrix
> - `02 · 连接主流程与全状态` (`ITPL7`, S1–S5) — `MG7VJ`, `mU4ZI`, `y3Wupu`, `NPHsr`, `qVv25`
> - `03 · 网络诊断与静态 IPv4 编辑器` (`GjOXE`, S6–S9) — `B1hm2`, `VLBFP`, `dLr0A`, `VvFwz`
> - `04 · 设置中心与系统弹窗` (`e6fM6`, S10–S13) — `CzVDx`, `rufkP`, `n272R0`, `oLto8`
> - `05 · 软件更新与安全确认` (`uv8I4`)
> - `06 · 过渡态、全局反馈与跨平台适配规范` (`U65Rr`)
> - `07 · 外观与动态配色` (`gFt3p`) — `zJNEU`, `gGdwK`, `MtIYs`, `hOaki`, `V3Dz5h`, `qB60r`, `K7cHE`, `X9h63z`
>
> **Applied in `crates/drcom-nsh-ui`:** Exact 8-lobe `Scallop` SVG path (`100×106` viewBox) and 27 crisp `24×24` vector icons rendered natively via NSH `0.11.0`'s built-in `canvas` + `Painter` (`src/icons.rs`, zero extra crates), exact `56px` MD3 filled inputs (`r: [4,4,0,0]`, inline single-line `"显示"`/`"隐藏"`), per-tab app bars (S1/S4/S6/S10), `40px/800` online timer hero, and exact `GetVariables()` hex tokens.
>
> Supporting shipped references also cross-checked:
> - **Screenshots (all 7 inspected at high resolution):** `appearance-light.png`, `connected-dark.png`, `connected-light.png`, `custom-dark.png`, `network-tab-dark.png`, `settings-tab-light.png`, `wallpaper-light.png`
> - **Slint UI source (all 12 files):** `app.slint`, `theme.slint`, `components/{expressive,cards,controls}.slint`, `views/{connect_view,network_view,settings_view,appearance,network_editor,task_dialog,arrears_dialog}.slint`
> - **Rust presentation & color source:** `crates/drcom-gui/src/{appearance.rs,ui_backend/presentation.rs,main.rs,ui_backend.rs}`
> - **MD3E benchmark doc:** `docs/performance-md3e.md`

---

## 1. Shipped MD3E Audit Findings & NSH Improvements

### 1.1 Contrast & Color Findings (WCAG 2.1 ≥ 4.5:1 Verified)

All color pairs below were programmatically evaluated with sRGB linearization (`≤ 0.04045 ? c/12.92 : ((c+0.055)/1.055)^2.4`) and WCAG 2.1 relative luminance (`0.2126R + 0.7152G + 0.0722B`).

| # | Area | Shipped MD3E Issue | Measured Ratio | Action for `drcom-nsh-ui` |
|---|---|---|---|---|
| **C1** | Button inside Hero `TonalPanel` (`connected-light.png` → `同步余额`) | `ActionButton(secondary)` uses `surface_container` (`#E9EEFA`) directly on `primary_container` (`#DAE6FF`). The button edge practically disappears in Light mode across **all** preset seeds. | `#2563EB`: **1.08:1** (L), **1.70:1** (D)<br>Other 5 presets: **1.01–1.02:1** (L), **1.41–1.48:1** (D) | Add a dedicated `ButtonKind::OnTonal` (or hero surface variant): **Light** `surface_background` (`#FFFFFF`) fill + `1px` `outline_variant` border; **Dark** `surface_container_highest` (or `surface_background`) fill + `1px` `on_primary_container` at 24% alpha. Keep foreground `heading_text` / `on_primary_container` ≥ 7:1. |
| **C2** | `warning` foreground on `warning_container` | In `theme.slint`, light `warning` (`#9C5700`) on `warning_container` (`#FFE0B5`) falls slightly below AA text threshold. (`cards.slint` already avoided it by using `on_warning_container` `#331900`.) | **4.39:1** (Light) | **Never** place `warning` text directly on `warning_container`; always pair `warning_container` with `on_warning_container` (`#331900` L / `#FFE0B5` D, **> 13:1**). |
| **C3** | `accent` text on `primary_container` | Light `#2563EB` on `#DAE6FF` is below 4.5:1 for normal-sized text. | **4.12:1** (Light) | Always use `on_primary_container` (`#002F78` L, **9.98:1**; `#DCE8FF` D, **7.60:1**) for any text or icon inside `primary_container`. |
| **C4** | Preset seed mismatch (`#006B60` vs `#008C79`) | `appearance.slint` defines preset 3 (深青) as `#006B60`, while `theme.slint` only has hand-tuned tables for `#2563EB`, `#BD5335`, and `#008C79`. Thus preset 3 fell through to generic `.mix()`. | Functional (passes contrast) but inconsistent with curated teal tokens | Unify around the **6 canonical presets** in Section 2.3 and test every preset + arbitrary edge seeds (`#FFFFFF`, `#000000`, `#FFFF00`, `#00FF00`, `#FF0000`, `#0000FF`, `#808080`). |
| **C5** | Color swatch checkmark luma formula | `appearance.slint` uses BT.601 luma (`0.299R + 0.587G + 0.114B > 145`) to pick dark vs white checkmark. | Edge-case drift on saturated hues | Replace with WCAG relative luminance crossover `relative_luminance(rgb) > 0.1791` (where contrast vs `#10141C` equals contrast vs `#FFFFFF`). |
| **C6** | Unchecked switch track outline | `outline` (`#727888` L / `#8D95A6` D) against `surface_container_highest` (`#DBE3F1` L / `#323843` D). | **3.42:1** (L), **3.92:1** (D) | Passes WCAG 1.4.11 non-text UI **3.0:1** requirement. Do not lighten `outline` further; keep `1.5px` stroke width. |
| **C7** | `InputField` bottom indicator | Uses `outline` (`3.42:1`)? No — `controls.slint` actually uses `body_text` (`7.12:1` L / `7.04:1` D) unfocused and `accent` (`2px`) focused. | **7.12:1** (L), **7.04:1** (D) | Preserve this strong indicator contrast in NSH. |

### 1.2 Visual Hierarchy, Alignment & Density Findings

| # | Observation (with Screenshot Evidence) | Improvement to Apply in `drcom-nsh-ui` |
|---|---|---|
| **L1** | **Header & `StatusPill` disappear on Tabs 1 & 2 on Windows/macOS** (`app.slint` line 238 gates header on `custom_chrome \|\| active_tab == 0`; visible in `network-tab-dark.png` and `settings-tab-light.png`). Users lose live connection state when switching to Diagnostics or Settings. | Keep a compact persistent top bar (`34–36px`) with app badge, current page/brand title, and `StatusPill` visible on **all 3 tabs** (unless inside `NetworkEditor`, `AppearanceView`, `TaskDialog`, or `ArrearsDialog`). Remove duplicate oversized tab titles when the top bar already identifies the tab, reclaiming ~40px vertical space above the fold! |
| **L2** | **`NetworkView` cuts through buttons at `400×500`** (`network-tab-dark.png` slices vertically right across `剪贴板导入` / `文件导入`). | Tighten `NetworkView` card vertical padding (`10–12px` instead of `14px`) and eliminate the duplicate header row (per L1) so Status Hero + 3 Probes + Report Group + Adapter Card + IPv4/Import actions fit cleanly without awkward mid-control clipping at default `400×500`. |
| **L3** | **`NetworkView` status `TonalPanel` padding collapses to `6px` when `probe_detail != ""`** (`network_view.slint` line 122). | Keep a consistent floor of `10–12px` padding inside `TonalPanel` regardless of `probe_detail` presence; tighten outer `spacing` instead (`6px`). |
| **L4** | **Initial dialog focus ring looks heavy** (`appearance-light.png`, `custom-dark.png`, `wallpaper-light.png` show a solid accent outline on `取消` immediately upon opening). | Keep `取消` as the safe initial keyboard focus target (Enter/Space cancels, Esc cancels), and render focus rings subtly (`1.5px`, rounded to match pill/radius, with `2px` offset if supported by NSH) — ideally only prominent on keyboard navigation. |
| **L5** | **Disconnected Connect Hero shows clean emblem + `连接校园网`** (`26px`), saved-account card shows masked ID (`30px`), online card shows `12:34` tabular duration (`38px`). | Use tabular/monospaced numerals (`font-variant-numeric: tabular-nums` or clean equal-width digits) on the online timer so seconds ticking never jitter horizontally. |
| **L6** | **Segmented `SubPanel` & `SwitchRow` groups** (`connected-light.png`, `settings-tab-light.png`) look crisp and modern with `2px` gaps, `20px` outer caps, and `4px` inner corners. | Preserve this exact MD3E segmented-group signature across Connect info rows, Probe rows, Adapter details, and Settings groups! |
| **L7** | **Bottom `SegmentedTabs`** (`64px` tall, `56×32` active indicator pill, `2px`–`4px` label gap) is visually strong in both light and dark screenshots. | Verify active label contrast: `#485F86` on `#E9EEFA` = **5.55:1** (L), `#B7C9EC` on `#1D222C` = **9.55:1** (D). Keep active label `font_weight: 700` and inactive `500`. |

---

## 2. Complete MD3E Design Token Specification (Rust-Ready)

### 2.1 Core Color Math & WCAG `ink()` Clamping

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self { Self { r, g, b } }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
        }
    }

    /// Matches Slint `a.mix(b, f)` = `a * f + b * (1.0 - f)`.
    pub fn mix(self, other: Rgb, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| ((a as f32 * f + b as f32 * (1.0 - f)).round()).clamp(0.0, 255.0) as u8;
        Self::new(ch(self.r, other.r), ch(self.g, other.g), ch(self.b, other.b))
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Format for NSH rgba(r, g, b, a) or hex colors.
    pub fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

pub fn relative_luminance(c: Rgb) -> f64 {
    let ch = |v: u8| {
        let x = f64::from(v) / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
}

pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Keep the raw seed intact in pickers; clamp luminance only for text and filled controls.
/// Guarantees contrast >= 4.5:1 against white (#FFFFFF) and light surfaces (#F8F9FF).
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

/// Crossover luminance where contrast vs #10141C equals contrast vs #FFFFFF.
pub fn is_light_swatch(c: Rgb) -> bool {
    relative_luminance(c) > 0.1791
}
```

### 2.2 Canonical Light & Dark Surface Hierarchy (Default Seed `#2563EB`)

| Token | Light | Dark | Role |
|---|---|---|---|
| `window_background` | `#F8F9FF` | `#10141C` | Root viewport canvas |
| `surface_background` | `#FFFFFF` | `#0B0F17` | `Card`, `FailureBanner` source pill, Hero secondary button (L) |
| `surface_subtle` | `#EFF3FF` | `#181C25` | `SubPanel`, segmented `SwitchRow`, adapter card, `connecting` hero |
| `surface_container` | `#E9EEFA` | `#1D222C` | `SegmentedTabs` dock, `secondary` button default, `probe_detail` box |
| `surface_container_high` | `#E2E9F7` | `#272D37` | `StatusPill` (offline), `BalancePill` (neutral), `ArrearsDialog` |
| `surface_container_highest` | `#DBE3F1` | `#323843` | `InputField` background, unchecked switch track, Hero button (D) |
| `heading_text` | `#141C2A` | `#E0E6F3` | Primary titles, input text, row values |
| `body_text` / `muted_text` | `#404858` | `#C2C8D8` | Secondary labels, captions, unfocused input underline |
| `outline` | `#727888` | `#8D95A6` | Unchecked switch/checkbox border, subtle strokes (≥ 3:1 non-text) |
| `outline_variant` / `divider` | `#C2C8D8` | `#424857` | Hairline dividers, disabled borders, URL box border |

### 2.3 Preset Seeds (6 Canonical Presets)

```rust
pub const PRESET_SEEDS: &[(&str, u32)] = &[
    ("图标蓝", 0x2563EB), // Default DrCom brand blue (L=0.153 -> ink=#235EDF, L=0.137)
    ("紫罗兰", 0x6742B9), // Violet (L=0.103 -> unchanged)
    ("深青",   0x006B60), // Deep teal (L=0.114 -> unchanged)
    ("陶土",   0x8A4932), // Terracotta (L=0.104 -> unchanged)
    ("玫红",   0x934466), // Dusty rose (L=0.113 -> unchanged)
    ("石墨",   0x555966), // Graphite neutral (L=0.100 -> unchanged)
];
```

*(Legacy Pencil reference seeds `#BD5335` and `#008C79` are kept only as regression test cases for dynamic derivation.)*

### 2.4 Dynamic Tonal Derivation from Arbitrary RGB Seed

```rust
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

pub fn derive_tokens(seed: Rgb, dark: bool) -> ThemeTokens {
    let k = ink(seed);
    let is_default_blue = seed == Rgb::from_hex(0x2563EB);
    let tint = |base: u32| {
        let b = Rgb::from_hex(base);
        if is_default_blue { b } else { b.mix(seed, 0.97) }
    };

    let (win, surf, sub, cont, cont_h, cont_hi) = if dark {
        (tint(0x10141C), tint(0x0B0F17), tint(0x181C25),
         tint(0x1D222C), tint(0x272D37), tint(0x323843))
    } else {
        (tint(0xF8F9FF), tint(0xFFFFFF), tint(0xEFF3FF),
         tint(0xE9EEFA), tint(0xE2E9F7), tint(0xDBE3F1))
    };

    let (accent, primary_button_text, primary_container, on_primary_container,
         secondary, on_secondary, secondary_container, on_secondary_container) =
        if is_default_blue {
            if dark {
                (Rgb::from_hex(0xAFC6FF), Rgb::from_hex(0x002C72),
                 Rgb::from_hex(0x003FA3), Rgb::from_hex(0xDCE8FF),
                 Rgb::from_hex(0xB7C9EC), Rgb::from_hex(0x1A3053),
                 Rgb::from_hex(0x31486D), Rgb::from_hex(0xE5EFFF))
            } else {
                (Rgb::from_hex(0x2563EB), Rgb::from_hex(0xFFFFFF),
                 Rgb::from_hex(0xDAE6FF), Rgb::from_hex(0x002F78),
                 Rgb::from_hex(0x485F86), Rgb::from_hex(0xFFFFFF),
                 Rgb::from_hex(0xD0E1FF), Rgb::from_hex(0x132D55))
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
        (Rgb::from_hex(0x62DEBB), Rgb::from_hex(0x00382D),
         Rgb::from_hex(0x005142), Rgb::from_hex(0xA4FFE0))
    } else {
        (Rgb::from_hex(0x006B59), Rgb::from_hex(0xFFFFFF),
         Rgb::from_hex(0x99F6D6), Rgb::from_hex(0x00392D))
    };

    let (heading_text, body_text, outline, outline_variant) = if dark {
        (Rgb::from_hex(0xE0E6F3), Rgb::from_hex(0xC2C8D8),
         Rgb::from_hex(0x8D95A6), Rgb::from_hex(0x424857))
    } else {
        (Rgb::from_hex(0x141C2A), Rgb::from_hex(0x404858),
         Rgb::from_hex(0x727888), Rgb::from_hex(0xC2C8D8))
    };

    let mix_target = if dark { Rgb::from_hex(0xFFFFFF) } else { Rgb::from_hex(0x001641) };
    let (warning_dot, warning_container, on_warning_container) = if dark {
        (Rgb::from_hex(0xFFB95C), Rgb::from_hex(0x5C3200), Rgb::from_hex(0xFFE0B5))
    } else {
        (Rgb::from_hex(0x9C5700), Rgb::from_hex(0xFFE0B5), Rgb::from_hex(0x331900))
    };
    let (danger_text, error_container, on_error_container) = if dark {
        (Rgb::from_hex(0xFFD9DF), Rgb::from_hex(0x8E0B29), Rgb::from_hex(0xFFD9DF))
    } else {
        (Rgb::from_hex(0x870022), Rgb::from_hex(0xFFD9DF), Rgb::from_hex(0x41000F))
    };
    let (inverse_surface, inverse_on_surface) = if dark {
        (Rgb::from_hex(0xE9E5F0), Rgb::from_hex(0x302D36))
    } else {
        (Rgb::from_hex(0x322F39), Rgb::from_hex(0xF5F0FB))
    };

    let (on_tonal_btn_bg, on_tonal_btn_hover, on_tonal_btn_fg, on_tonal_btn_border) = if dark {
        (cont_hi, cont_hi.mix(on_primary_container, 0.88), heading_text, on_primary_container.mix(cont_hi, 0.30))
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
```

### 2.5 Mandatory Contrast Unit Test Matrix

In `crates/drcom-nsh-ui/src/theme.rs`, assert `contrast_ratio(bg, fg) >= 4.5` for **both** `dark = false` and `dark = true` across all 6 `PRESET_SEEDS` **plus** `[#BD5335, #008C79, #FFFFFF, #000000, #FFFF00, #FF0000, #00FF00, #0000FF, #808080]`:
- `(accent, primary_button_text)`, `(accent_hover, primary_button_text)`, `(accent_pressed, primary_button_text)`
- `(window_background, accent)`, `(surface_background, accent)`
- `(primary_container, on_primary_container)`, `(primary_container, heading_text)`, `(primary_container, on_tertiary_container)` (status pill/dot on hero)
- `(on_tonal_btn_bg, on_tonal_btn_fg)`
- `(secondary_container, on_secondary_container)`, `(surface_container, secondary)` (active tab label)
- `(tertiary_container, on_tertiary_container)`, `(tertiary_container, tertiary)`
- `(warning_container, on_warning_container)`, `(error_container, on_error_container)`, `(error_container, danger_text)`
- `(surface_background, heading_text)`, `(surface_background, body_text)`, `(surface_subtle, body_text)`, `(surface_container_highest, heading_text)`
- `(inverse_surface, inverse_on_surface)`
- Non-text UI check `>= 3.0`: `(surface_container_highest, outline)`

### 2.6 Semantic Tone Mapping

| State / Role | Background | Foreground | Dot / Icon |
|---|---|---|---|
| **Online / Healthy** (`phase == 2`, `probe == 1`, `balance == 1`) | `tertiary_container` | `on_tertiary_container` | `tertiary` |
| **Connecting / Active** (`phase ∈ {1, 3, 5}`) | `primary_container` | `on_primary_container` | `on_primary_container` |
| **Warning / Zero / Estimate / MAC / Recovery** (`balance ∈ {2, 3}`, `probe == 2`) | `warning_container` | `on_warning_container` | `on_warning_container` |
| **Danger / Error / Arrears / Failed Probe** (`balance == 4`, `probe == 3`) | `error_container` | `on_error_container` / `danger_text` | `on_error_container` |
| **Neutral / Offline / Unchecked** (`phase ∈ {0, 4}`, `probe ∈ {0, 4}`) | `surface_container_high` | `body_text` | `body_text` |
| **Transient Toast (`notice`)** | `inverse_surface` | `inverse_on_surface` | `inverse_on_surface` |

### 2.7 Radii Scale & Segmented Corner Rules

| Token | Value (px) | Usage |
|---|---:|---|
| `R_HERO_TOP` | **32** | `TonalPanel` top-left / top-right (expressive hero cap) |
| `R_MODAL` | **28** | `ArrearsDialog` modal card |
| `R_ENTRY` | **24** | `SettingsView` Appearance entry card, `TaskDialog` scroll container |
| `R_CARD` | **20** | `Card`, `FailureBanner`, adapter card, live preview bar, segmented group outer caps |
| `R_BANNER` | **16** | `MacMismatchBanner`, warning callouts, toast, `SegmentedTabs` active pill (`32/2`) |
| `R_SUBPANEL` | **14** | Standalone `SubPanel`, selected color swatch (`44×44`), URL box |
| `R_HERO_BOTTOM` | **12** | `TonalPanel` bottom corners, `BalancePill` (`24/2`), `StatusPill` (`26/2`), badge pills |
| `R_BUTTON_INNER` | **8** | Connected horizontal button-group inner corners, pressed button morph target |
| `R_SEGMENT_INNER` | **4** | Stacked vertical `SubPanel` / `SwitchRow` inner corners, `InputField` top corners, checkbox |
| `R_PILL` | `h / 2` | `ActionButton` outer/single corners, `ToggleSwitch` (`52×32 → 16`), trailing input pill |

**Segmented Vertical Group (`SubPanel` / `SwitchRow`):**
- `Single`: top `14` / bottom `14` (or `12` for standalone `SwitchRow`)
- `Top`: top `20` / bottom `4`
- `Middle`: top `4` / bottom `4`
- `Bottom`: top `4` / bottom `20`
- Gap between items: **`2px`**

**Connected Horizontal Button Group (`ActionButton`):**
- `Single`: left `h/2` / right `h/2`
- `Left`: left `h/2` / right `8`
- `Middle`: left `8` / right `8`
- `Right`: left `8` / right `h/2`
- Gap between buttons: **`2px`**

### 2.8 Spacing, Typography, Compact Height & Reduced Motion

**Spacing:**
- Outer horizontal page padding: **`16px`**
- Section gap: **`8px`** (compact `< 470px`: **`6px`**)
- Card padding: **`14px`** (NetworkView compact: **`10–12px`**, TonalPanel hero: **`16px`** horizontal / **`12px`** vertical, compact `10px`)
- Item gap inside segmented group: **`2px`**
- Button pair gap (non-connected): **`8px`**
- Inline icon-to-text gap: **`6px`–`10px`**

**Typography:**

| Role | Size (px) | Weight | Notes |
|---|---:|---:|---|
| Update progress percentage | `48` | `700` | Hero metric (`update_phase == 3`) |
| Online duration timer (`12:34`) | `38` | `700` | Use tabular digits if supported |
| Saved masked username | `30` | `700` | `ConnectView` saved-account hero |
| Connect Hero heading | `26` | `700` | `连接校园网` (offline) |
| View / Dialog Heading | `21`–`22` | `700` | `网络诊断`, `设置`, `外观与颜色`, `编辑 IPv4`, `TaskDialog` |
| Header brand title | `14`–`16` | `700` | `DrCom` (online/compact) or `DrCom 校园网助手` |
| Input text / Primary CTA | `15`–`16` | `400` / `600` | `InputField` text `15px`; Hero Connect CTA `16px` |
| Section header / Row value | `13.5`–`14` | `700` / `500–600` | `SectionHeader` `14px` bold; `SwitchRow` title `13px` |
| Body / Button label | `12.5`–`13` | `400` / `500–600` | Primary/Tonal/Danger button `600`; Secondary/Ghost `500` |
| Caption / Badge / Tab label | `11`–`12` | `500–600` | Active tab label `700`; source/version pill `11px` |

**Compact Mode (`window_height < 470px`):**
- Root top padding: `12px → 8px`; vertical spacing: `8px → 6px`; scroll bottom padding: `12px → 6px`.
- Header title collapses to `"DrCom"`.
- `ConnectView` hides decorative offline hero emblem block and bottom credential hint; `InputField` height `36px → 32px` (unlabeled) / `52px` (labeled); primary Connect CTA `56px → 48px`; adapter card `64px → 54px`.
- `SettingsView` section spacing `10px → 6px`; `网络` card vertical padding `12px → 8px`.

**Reduced Motion Rules (`reduced_motion: bool`):**
- `fast_ms`: `0` if reduced, else **`140`** ms (background hover/press, bar fill, switch track color).
- `spatial_ms`: `0` if reduced, else **`300`** ms (tab indicator slide, button corner morph, switch thumb, swatch radius morph).
- `ProgressStrip` / `Wave`: disable animation ticker completely when `reduced_motion == true`; render a clean static rounded capsule bar instead.

---

## 3. Screen-by-Screen NSH Pure-Rust Layout & Component Spec

**Window Geometry & Chrome:**
- Default: **`400×500`**, Min: **`360×410`**, Max: **`540×700`** logical px, `resizable: true`, `close_on_press: false`.
- Title: `DrCom 校园网助手`.
- Icon: PE resource ID `1` (`assets/icon.ico` embedded via `build.rs` on Windows; `AppOptions::icon` fallback if needed). **DO NOT call `set_tray(...)` in `drcom-nsh-ui`**.
- **Top Header Bar** (`height: 36px` compact / `34px` regular, horizontal padding `16px`, gap `8px`):
  - Left: `28×28` rounded-`10` `primary_container` badge + app mark/icon + title (`"DrCom"` when compact or online, else tab title or `"DrCom 校园网助手"`).
  - Right: `StatusPill` (`height: 26px`, radius `13px`, `6px` status dot + `connection_state` text, colored per Section 2.6).
  - *Improvement L1:* Visible on **all 3 tabs** whenever `!network_editor_visible && !appearance_editing && !show_task && !arrears_dialog_visible`.
  - Linux only: optional `−` minimize & `×` close `30×30` tonal buttons if `custom_chrome` is enabled.
- **Bottom `SegmentedTabs`** (`height: 64px`, `surface_container` fill, docked below scroll region):
  - 3 equal-width tabs: **`连接` (0)**, **`网络诊断` (1)**, **`设置` (2)**.
  - Active pill indicator: `56×32` rounded-`16` `secondary_container` centered behind active icon.
  - Icon (`20–24px`) at top, `12px` label below (`700` active `secondary`, `500` inactive `body_text`).
  - Keyboard: `Left` / `Right` wrap modulo 3. Switching to Tab 2 triggers `AdapterChoices` refresh.
  - Hidden when `network_editor_visible`, `appearance_editing`, `show_task`, or `arrears_dialog_visible`.
  - Reset scroll offset to top and reset `show_password = false` on tab change, editor toggle, or `session_active` transition on Tab 0.
- **Bottom Docked Banners** (outside scroll viewport, above `SegmentedTabs`, `16px` horizontal margin):
  1. `recovery_pending && active_tab != 1 && !network_editor_visible`: full-width `danger` button `"上次网络操作未完成 · 前往网络诊断"` → jumps to Tab 1.
  2. `notice != "" && !arrears_dialog_visible`: `inverse_surface` rounded-`16` toast (`padding: 9px 8px 9px 12px`), `12px` message (max 5 lines), right `"关闭"` pill button. Auto-dismisses after **`6s`** (timer resets on each new notice).

### 3.1 `ConnectView` (Tab 0)

Exact vertical states driven by `session_active` and `online`:

1. **Offline (`!session_active`):**
   - If `has_failure` (`!online && last_failure != "" && last_failure != "本次运行尚未发生连接问题"`): **`FailureBanner`** (`error_container`, `r=20`, `padding: 11px 13px`) with warning icon, `"上次失败"`, optional `source` pill (`surface_background`), optional `"去缴费"` primary mini-button (`62×28` when `failure_arrears`), `"详情"/"收起"` ghost toggle (`50×28`), error message, and collapsible details block (`code`, `stage · duration · retry`, `time`).
   - If `!use_saved && !compact && !has_failure`: Offline Hero row (`height: 68px`, `60×60` emblem badge + `26px` `"连接校园网"` + 2-line `status_detail`).
   - If `use_saved`: **`TonalPanel`** (`primary_container`, `r=32/32/12/12`, `padding: 16px`) showing user emblem, `"已保存账号"`, masked username (`30px` bold), `status_detail`, and connected button pair: `"切换账号"` (left, clears username & fires `username_edited`) | `"重新输入密码"` (right, clears password).
   - If `!use_saved && saved_account != ""`: ghost button `"返回已保存账号"`.
   - If `!use_saved`:
     - **`InputField`** `"校园网账号"` (`placeholder: "请输入账号"`). Typing resets `show_password = false` and clears `auto_login`. **Enter focuses password field** (`password_ref.focus()`).
     - **`InputField`** `"密码"` (`placeholder: "请输入密码"`, `.masked(!show_password)`), trailing pill `"显示"`/`"隐藏"` (`48px` wide; blurs reset `show_password = false`). **Enter submits connect** when `!network_busy`.
   - Primary CTA row (`spacing: 8px`): `"连接校园网"` / `"重新连接"` / `"网络设置中…"` (`primary`, `height: 56px` / compact `48px`, flex-1) + when `!use_saved`, `"保存账号"` (`tonal`, `width: 108px`).
   - Hint caption (non-compact, `!use_saved`, `!has_failure`): `config_status` or `"保存账号后，密码将存入系统安全存储"`.
   - Adapter card (`height: 64px` / compact `54px`, `surface_subtle`, `r=20`): adapter icon, adapter name or `"未找到可用网卡"`, `"IPv4  <addr>"`, ghost `"刷新"` button.
   - Balance bar (when `compact || use_saved || balance_available`): `balance_display` or `"尚未同步余额"` + ghost `"同步余额"` button.

2. **Connecting / Reconnecting / Waiting / Disconnecting (`session_active && !online`):**
   - `TonalPanel` (`surface_subtle` fill, `padding: 18px`): sync badge + `connection_state` heading + `status_detail` + **`ProgressStrip`** (active unless `phase == 5` or `reduced_motion`) + stage caption (`"网卡就绪 › 认证握手 › 建立保活"` or `"正在等待可用的网络连接"`).
   - Current adapter caption + auto-reconnect explanatory text.
   - Full-width `tonal` button (`height: 48px`): `"取消连接"` (or disabled `"正在断开…"` when `phase == 4`).

3. **Online (`session_active && online`):**
   - **`TonalPanel`** (`primary_container`, `r=32/32/12/12`, `padding: 12px 16px`):
     - Top row: accent emblem (`56×56`–`64×64`), `"在线时长 · 分 / 秒"` (or `"时 / 分"`), formatted timer (`38px` bold, `HH:MM` or `MM:SS` or `00:SS`), right pill (`"UDP 保活"` when `phase == 2`, `tertiary_container` / `on_tertiary_container`).
     - Bottom row: balance heading (`16px` bold) + when `session_username != "" && balance_available`, `"同步余额"` **`OnTonal`** button (fixed contrast per C1!).
   - **Segmented 3-row info stack** (`SubPanel` `top` / `middle` / `bottom`, `gap: 2px`, `height: 34px` each): `账号` (masked), `网卡`, `IPv4` (masked).
   - Summary row: `connection_summary` (flex-1) + `checked_at` (right).
   - Action row (`height: 48px`, `gap: 8px`):
     - When `session_username != ""`: `"校园网之窗"` (`tonal`, enabled only when `phase == 2`).
     - **`断开连接`** button (`secondary`, switches to `danger` on hover if rare easter egg is active; disabled `"正在断开…"` when `phase == 4`).
     - **Easter Egg (`disconnect_copy`):** roll `0..20` once per UI window creation (NOT on tab switches):
       - `0` → label `"我老了！退网！"`, hover hint `"江湖再见，后会有期。"`
       - `1` → label `"老了就退网"`, hover hint `"是时候安享晚年了。"`
       - `2..20` → label `"断开连接"`, hint `""`
   - Hint/note caption below actions: shows `disconnect_hint` when hovering Disconnect, else `balance_note`.
   - If `!balance_available || session_username == ""`: ghost `"同步余额"` button.
   - Always render **`MacMismatchBanner`** (`warning_container`, `r=16`) whenever `mac_mismatch_warning != ""`.

### 3.2 `NetworkView` (Tab 1)

- Compact action bar (per L1, no duplicate giant heading): status summary / `"网络诊断"` subtle label + right `primary` `"一键诊断"` / `"重新检测"` / `"检测中…"` (`probe_requested(2)`).
- **Status Hero `TonalPanel`** (`min_height: 68px`, consistent padding `10–12px` per L3):
  - Tone: `warning_container` if `recovery_pending || balance_source == "server"`; `tertiary_container` if `campus_state == 1 && ipv4_state == 1`; else `primary_container`.
  - Shows conclusion string + `checked_at`.
- Conditional action row when `recovery_pending` or `balance_source == "server"`: `"恢复修改前的配置"` (`danger`) and/or `"打开缴费平台"` (`secondary`).
- **3 Segmented Probe Cards** (`SubPanel` `top`/`middle`/`bottom`, `gap: 2px`):
  - `校园网` / `IPv4` / `IPv6`, each with `7px` status dot + label + right-aligned result string.
  - Dot/text color by state: `1` (online/tertiary), `2` (warning), `3` (danger), `0`/`4` (muted/body).
- Conditional `probe_detail` banner (`surface_container`, `r=12`, `padding: 6px 10px`, `11.5px`).
- **Connected Diagnostics Report Group** (`gap: 2px`, `height: 38–40px`, `tonal`): `"复制脱敏报告"` (left) | `"导出完整报告"` (right).
- **Adapter Card** (`surface_subtle`, `r=20`, `padding: 8px 12px`): adapter name + IPv4 + ghost `"刷新"` (disabled while `session_active`).
- **Edit & Import Row** (`gap: 8px`): `"编辑 IPv4"` (`tonal`, opens `NetworkEditorView`) + `"登录导入配置"` (`secondary`).
- **Connected Import Group** (`gap: 2px`, `tonal`): `"剪贴板导入"` (left) | `"文件导入"` (right). Disabled while `session_active || self_service_busy`.
- **Segmented Adapter Detail Rows** (`gap: 2px`): `网关`, `DNS`, `IPv6` (prefixed `"已禁用 · "` when `disable_ipv6`), `MAC` (`char-wrap` so long IPv6 never overflows).
- Conditional `MacMismatchBanner` + `认证网页` & `BalancePill` sub-panel.
- **`网络恢复` Card** (`surface_background`, `r=20`, `padding: 12px`): optional pending warning banner, `"恢复修改前的配置"` (`danger` if pending else `tonal`), and connected pair `"自动获取 IP 和 DNS"` (left) | `"恢复原始 IPv6"` (right).

### 3.3 `NetworkEditorView` (Full-View Overlay)

- Hides `SegmentedTabs`. `Esc` closes (when `!network_busy`).
- Header: `"← 返回"` (`tonal`, `72×40`), `"编辑 IPv4"` / `"导入预览"` (`21px` bold), adapter pill (`secondary_container`).
- 3-way connected tonal bar (`gap: 2px`): `"登录导入"` | `"剪贴板导入"` | `"文件导入"`.
- 4 labeled `InputField`s (`gap: 4px`): `"IPv4 地址"`, `"子网掩码"`, `"默认网关"`, `"DNS · 留空或地址相同时保留原列表"`.
- Helper/error text (`network_message` or default admin-privilege warning) + optional `MacMismatchBanner`.
- Bottom row (`height: 48px`, `gap: 8px`): `"系统网络"` (`secondary`, `104px`) + `"应用 IPv4 设置"` (`primary`, flex-1, disabled if adapter empty or busy).

### 3.4 `SettingsView` (Tab 2)

- Compact status caption: `"已保存 <masked_account>"` or `"偏好自动保存"`.
- **`外观与颜色` Entry Card** (`primary_container`, `r=24`, `height: 68px`, `padding: 12px`): palette emblem, `"外观与颜色"` (`16px` bold), subtitle `"<跟随系统|浅色|深色> · <主题色|壁纸颜色|自定义> · <preset>"`, right `›`. Clicking opens `AppearanceView`.
- **`登录与启动` Group** (`accent` section label, 3-row segmented `SwitchRow`, `gap: 2px`, disabled while `session_active`): `自动登录`, `自动重连`, `开机启动`.
- **`应用行为` Group** (`muted` label + hairline divider, 2-row segmented `SwitchRow`): `关闭窗口时收起到托盘` (or `关闭窗口后在后台运行` when `!tray_available`), `登录后打开校园网之窗`.
- Conditional ghost button: `"撤回校园网之窗授权并关闭自动打开"` (when `portal_consent`).
- **`网络` Card** (`surface_background`, `r=20`): header `"网络"` + `"编辑 IPv4"` (`tonal`) + `"系统网络"` (`ghost`) + `SwitchRow` `"禁用 IPv6（立即生效）"`.
- **2-Step Clear Saved Password Row** (safety invariant: keep `"取消"` in the **exact original spot** of `"清除密码"` so double-clicking cannot accidentally confirm!):
  - Idle: ghost `"清除密码"` (`76px`) + right `"偏好自动保存"`. Also show ghost danger `"退出程序"` when `!tray_available` (or provide an explicit `"退出程序"` button in `关于` / footer so users can always quit from Settings in NSH).
  - Confirming (`error_container`, `r=18`): `"取消"` (`secondary`, left) + `"清除密码并关闭自动登录？"` + `"确认清除"` (`danger`, right).
- **`外观与后台` Card**: `SwitchRow` `"登录成功后自动隐藏"`, `"认证网卡"` selector (`Select` / picker + `"刷新列表"` tonal button, disabled while `session_active`).
- **`软件更新` Card**: `"立即检查"`, segmented toggles (`自动检查稳定版本`, `安装包下载失败后使用镜像`), optional mirror `InputField` with `"保存"` trailing button, `update_status`, `"查看更新详情"` / `"查看下载进度"` button when `update_phase >= 2`.
- **`关于` Card**: title, version pill (`v<app_version>`), git revision, and explicit `"退出程序"` danger-ghost action.

### 3.5 `AppearanceView` (Full-View Editor)

- Hides main tabs & header. Edits a **draft** (`draft_scheme`, `draft_source`, `draft_rgb`, `draft_reduced`) with live preview; closing via `←`, `取消`, or `Esc` discards uncommitted draft and restores applied tokens!
- Header: `"←"` ghost back button (`48px`), `"外观与颜色"` (`21px` bold), `"恢复默认"` ghost button (resets source=Theme, `#2563EB`, scheme=System, reduced_motion=false).
- 3-way connected mode group: **`跟随系统` (0)** | **`浅色` (1)** | **`深色` (2)**.
- 3-way connected source group: **`主题色` (0)** | **`壁纸颜色` (1)** | **`自定义` (2)**.
- Scroll body:
  - Source 0 (`主题色`): emblem + hex/name caption + 6 horizontal rounded swatches (`44×44`, selected `r=14`, unselected `r=22`, checkmark color via `is_light_swatch()`).
  - Source 1 (`壁纸颜色`): wallpaper image sampling (optional in initial NSH port if no native OS wallpaper picker is wired yet — show informative caption `"仅在本机取色，保存选中的颜色，不保存图片。"`).
  - Source 2 (`自定义`): `40×40` color preview dot + `"十六进制颜色 HEX"` input + 3-column `R` / `G` / `B` inputs (bidirectional sync, `0..=255` integer & 6-digit hex validation, error caption in `danger_text`).
  - `SwitchRow`: `"减少动态效果"`.
- Live Hero Preview bar (`height: 60px`, `r=20`, `primary_container`): emblem + `"连接校园网"` + `"✓ 已连接"` (or hex).
- Bottom actions (`height: 48px`, `gap: 8px`): `"取消"` (`secondary`, `106px`, initial focus) + `"应用配色"` (`primary`, flex-1, disabled if `!valid`).

### 3.6 Dialogs & Overlays (`TaskDialog` & `ArrearsDialog`)

- **`TaskDialog`** (full-viewport overlay, `padding: 16px`, `Esc` cancels, `cancel` gets initial focus):
  - Header: `36×36` tonal icon tile (`r=12`), `21px` bold title, optional `24px` pill badge.
  - Scrollable body (`r=24`) containing dialog content.
  - Footer (`height: 48px`, `gap: 10px`): cancel button (`116px`, `secondary`) + optional confirm button (flex-1, `primary` or `danger`).
  - Used for:
    1. **Clipboard/File/WebView Import Preview & Confirm:** summary text (masked IP/account/MAC), warning banner if switching accounts (`preview_switch && import_account`), segmented checkboxes (`填入账号`, `同步余额`, `同步登记 MAC`, `填入网络编辑器`), cancel `"取消导入"`, confirm `"切换并导入"` / `"确认导入"`.
    2. **Generic / Portal Consent / Static IPv4 Confirmation:** `warning_container` Hero panel + structured detail rows (portal consent 3 rows or IPv4 config summary).
    3. **Software Update Dialog:** reflects `update_phase` `0..=5` (`48px` progress readout + `ProgressStrip` when `3`, package picker when `2`, verification details when `4`).
- **`ArrearsDialog`** (centered modal card `max-width: 344px`, `r=28`, `surface_container_high`, dimmed backdrop `#110F1B99`):
  - Warning/error icon badge (`56×56`), title (`"欠费、停机或服务受限"` / `"预计余额不足"` / `"预计欠费"`), message, disclaimer, bordered URL pill (`surface_subtle` + `outline_variant`), buttons **`"关闭"`** (`secondary`, safe default focus) & **`"前往缴费"`** (`primary`). Trap `Tab`/`Shift+Tab` inside modal; `Esc` dismisses.

### 3.7 Backend Enum Integer Contracts

| Enum | Exact Values |
|---|---|
| `connection_phase` | `0` Disconnected, `1` Connecting, `2` Connected, `3` Reconnecting, `4` Disconnecting, `5` WaitingForNetwork |
| `probe_kind` | `0` Campus, `1` Internet, `2` All |
| `probe_state` | `0` Unchecked, `1` OK, `2` Warning/Intercepted, `3` Failed, `4` Disabled |
| `balance_status` | `0` None, `1` OK, `2` Zero, `3` Estimate, `4` Server/Arrears |
| `update_phase` | `0` Idle, `1` Checking, `2` Available, `3` Downloading, `4` Verified, `5` Failed |

---

## 4. Adapting Slint-Only Effects to NSH 0.11.0 Pure-Rust Primitives

Per `docs/performance-md3e.md`, the Slint `Wave` SVG path animated at `33ms` was the **#1 CPU frame cost** (`+0.300 ms` P50 per frame, ~14.6% regression on the Connecting view). Meanwhile NSH `0.11.0` already has rich native Direct2D/CoreAnimation/GTK4 flex layout, rounded corners, borders, opacity, and native `nsh_base` controls (`button`, `input`, `scroll`, `dialog`).

| Slint Primitive / Effect | NSH `0.11.0` Pure-Rust Adaptation | Rationale |
|---|---|---|
| `Path` scalloped 12-lobe `Emblem` | Rounded-square/squircle or circular container (`r = size * 0.38` or `size / 2`, optional subtle rotated `border` or clean two-layer tonal ring) + crisp centered glyph/label | Zero SVG parser/path bloat; clean MD3E expressive feel in pure Direct2D rounded rects. |
| `Symbol` (`Path` vector icons) | Compact semantic Unicode/geometric glyphs (`◉`, `⟳`, `⚙`, `◈`, `↗`, `⏻`, `✓`, `←`, `⚠`) OR simple multi-rect CSS-style micro-icons where needed (e.g. Wi-Fi arc/bars, checkmark). Validate glyph availability on Windows Segoe UI / Segoe MDL2 / YaHei before shipping! | Avoids shipping external SVG assets or icon fonts; keeps binary lean and crisp at 100%–200% DPI. |
| `Wave` (`33ms` SVG sine path timer) | Replace with **`ProgressStrip`**: flat `8px`-tall rounded capsule track (`secondary_container`) + filled bar (`accent`) + end dot (`4×4` circle). When active and `!reduced_motion`, step a gentle `250ms`–`500ms` indeterminate pill slide or subtle segment highlight — **no 30 fps path repainting**! When `reduced_motion`, strictly static! | Preserves MD3E visual language (track gap + end stop-dot) while keeping CPU near `0%`. |
| `spring(0.78)` / `spring(0.82)` animations | Use discrete press/hover state styling and short linear/ease-out transitions supported natively by NSH; respect `reduced_motion` (`0ms`). | Prevents jitter and unnecessary frame invalidations in NSH. |
| `ComboBox` (`std-widgets.slint`) | Use NSH native picker/select control if available, or an expandable inline rounded card / `dialog` picker list for `认证网卡`. | Guarantees keyboard accessibility and clean theme token styling in both Light & Dark modes. |
| `SystemTrayIcon` (`AppTray`) | **Excluded from `drcom-nsh-ui`!** Owned strictly by `drcom-nsh-host` via native `windows-sys` `Shell_NotifyIconW`. | Enforces the two-process rebuild-on-open architecture (~1–3 MiB idle tray RAM). |
| `i-slint-backend-testing` | Replace with `nsh-testing = { version = "=0.11.0", default-features = false, features = ["live"] }` (`Headless::start`). | Native headless UI verification for tab switching, Enter focus chain, appearance presets, and close-to-tray exit. |
| `WindowMoveArea` (Linux custom chrome) | Standard OS window frame on Windows/macOS (default). On Linux, only enable custom chrome if NSH exposes native window-drag API; otherwise prefer native GTK4 header bar / frame. | Avoids fragile custom hit-testing across Wayland/X11. |

---

## 5. Checklist for `drcom-nsh-ui` Implementation

- [ ] `theme.rs`: exact `PRESET_SEEDS`, `ink()`, `is_light_swatch()`, `derive_tokens()`, `on_tonal_btn_*` tokens, and WCAG ≥ 4.5:1 unit test covering all 6 presets + 9 edge/legacy seeds in Light & Dark.
- [ ] `components.rs`: `TonalPanel`, `StatusPill`, `SegmentedTabs`, `ActionButton` (incl. `OnTonal` & connected corners), `InputField` (masked + trailing toggle + Enter submit), `SwitchRow` (segmented corners + toggle/checkbox), `SubPanel` / `InfoRow`, `BalancePill`, `MacMismatchBanner`, `FailureBanner`, `ProgressStrip` (respects `reduced_motion`).
- [ ] Persistent compact header with `StatusPill` across all 3 tabs (audit improvement L1).
- [ ] `ConnectView`: offline login, saved-account hero, connecting wave/strip, online timer + `同步余额` contrast fix + `校园网之窗` + `disconnect_copy` easter egg rolled once per window creation.
- [ ] `NetworkView`: 3 probe cards, compact fold layout (audit improvement L2/L3), report copy/export, adapter details, clipboard/file/webview import, `网络恢复` card.
- [ ] `NetworkEditorView`: full-view IPv4 editor overlay hiding tabs.
- [ ] `SettingsView`: toggles, adapter picker, 2-step `清除密码` keeping `取消` stationary, `退出程序`.
- [ ] `AppearanceView`: System/Light/Dark, 6 presets, custom HEX/RGB bidirectional validation, live preview, `减少动态效果`, `恢复默认`.
- [ ] `TaskDialog` & `ArrearsDialog` (incl. keyboard Esc & Tab safety).
- [ ] Zero calls to `set_tray(...)` inside `drcom-nsh-ui`; zero modifications to `drcom-rs`.
