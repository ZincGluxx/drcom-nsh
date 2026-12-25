//! Crisp native Direct2D vector icons & the exact 8-lobe MD3 Expressive
//! `Scallop` emblem extracted from `drcom-m3-expressive.pen`, rendered via
//! NSH `0.11.0`'s built-in `canvas` + `Painter` (zero extra crates, zero SVG deps).

use nsh_core::{
    canvas::{LineCap, LineJoin},
    prelude::*,
};

use crate::theme::Rgb;

/// Exact 8-lobe scalloped blob from `drcom-m3-expressive.pen` (`100×106` viewBox).
pub const SCALLOP_PATH: &str = "M50 4c7 0 11 7 17 9 7 2 14-1 19 4 5 5 2 12 4 19 2 6 9 10 9 17 0 7-7 11-9 17-2 7 1 14-4 19-5 5-12 2-19 4-6 2-10 9-17 9-7 0-11-7-17-9-7-2-14 1-19-4-5-5-2-12-4-19-2-6-9-10-9-17 0-7 7-11 9-17 2-7-1-14 4-19 5-5 12-2 19-4 6-2 10-9 17-9z";

/// `24×24` stroke icons matching `drcom-m3-expressive.pen` & `expressive.slint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Wifi,
    WifiOff,
    NetworkDiag,
    Settings,
    Palette,
    Person,
    Lan,
    Public,
    School,
    Language,
    Check,
    CheckCircle,
    Refresh,
    Sync,
    OpenInNew,
    Power,
    Lock,
    Copy,
    Download,
    Edit,
    Upload,
    ArrowBack,
    ChevronRight,
    ChevronDown,
    Warning,
    Wallet,
    VerifiedUser,
}

impl Icon {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Wifi => "M2 8 Q12 0 22 8 M5 12 Q12 6 19 12 M9 16 Q12 13 15 16 M12 20 v-0.4",
            Self::WifiOff => {
                "M2 8 Q12 0 22 8 M5 12 Q8 9.5 11.2 9 M15.2 9.5 Q17.3 10.4 19 12 M9 16 Q12 13 15 16 M12 20 v-0.4 M3 3 L21 21"
            }
            Self::NetworkDiag => {
                "M3 9 Q8 5 14 6 M20 8 L21 9 M7 14 L10 13 M16 13 L17 14 M12 18 L18 4 M11 19 L13 19"
            }
            Self::Settings => {
                "M10 2 h4 l1 3 3 1 3 0 1 4 -2 2 2 2 -1 4 -3 0 -3 1 -1 3 h-4 l-1 -3 -3 -1 -3 0 -1 -4 2 -2 -2 -2 1 -4 3 0 3 -1 Z M12 8 a4 4 0 1 0 0 8 a4 4 0 1 0 0 -8"
            }
            Self::Palette => {
                "M12 2 A10 10 0 0 0 12 22 C18 22 8 15 16 15 Q22 15 22 10 Q21 3 12 2 Z M6 11 v0.2 M9 7 v0.2 M14 6 v0.2 M18 10 v0.2"
            }
            Self::Person => "M12 3 a4 4 0 1 0 0 8 a4 4 0 1 0 0 -8 M4 21 v-2 c0 -7 16 -7 16 0 v2 Z",
            Self::Lan => {
                "M8 3 H16 V9 H8 Z M12 9 V13 M5 16 V13 H19 V16 M2 16 H8 V21 H2 Z M16 16 H22 V21 H16 Z"
            }
            Self::Public => {
                "M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2 Z M2 12 H22 M12 2 C15.5 6 15.5 18 12 22 M12 2 C8.5 6 8.5 18 12 22"
            }
            Self::School => {
                "M2 9 L12 4 L22 9 L12 14 Z M6 11 V17 C9 19.5 15 19.5 18 17 V11 M22 9 V15"
            }
            Self::Language => {
                "M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2 Z M3.5 8 H20.5 M3.5 16 H20.5 M12 2 V22"
            }
            Self::Check => "M4 12 L10 18 L21 6",
            Self::CheckCircle => {
                "M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2 Z M7.5 12.2 L10.5 15.2 L16.5 9"
            }
            Self::Refresh => {
                "M4 11 A8 8 0 0 1 18 6 L20 8 M20 3 V8 H15 M20 13 A8 8 0 0 1 6 18 L4 16 M4 21 V16 H9"
            }
            Self::Sync => {
                "M4 10 A8 8 0 0 1 17.5 6.2 L19.5 8 M19.5 3.5 V8 H15 M20 14 A8 8 0 0 1 6.5 17.8 L4.5 16 M4.5 20.5 V16 H9"
            }
            Self::OpenInNew => "M10 5 H4 V20 H19 V14 M11 13 L21 3 M14 3 H21 V10",
            Self::Power => "M12 2 V12 M6 6 A9 9 0 1 0 18 6",
            Self::Lock => "M6 11 H18 V21 H6 Z M8 11 V8 A4 4 0 0 1 16 8 V11 M12 15 v2",
            Self::Copy => "M9 9 H20 V20 H9 Z M5 15 H4 V4 H15 V5",
            Self::Download => "M12 3 V15 M6 10 L12 16 L18 10 M4 16 V21 H20 V16",
            Self::Edit => "M4 20 H8 L19 9 L15 5 L4 16 Z M13 7 L17 11",
            Self::Upload => "M12 16 V4 M6 9 L12 3 L18 9 M4 16 V21 H20 V16",
            Self::ArrowBack => "M20 12 H4 M11 5 L4 12 L11 19",
            Self::ChevronRight => "M9 5 L16 12 L9 19",
            Self::ChevronDown => "M5 9 L12 16 L19 9",
            Self::Warning => "M12 2 L22 21 H2 Z M12 9 V14 M12 17 V17.1",
            Self::Wallet => "M3 7 H21 V19 H3 Z M3 7 L17 4 V7 M16 13 H18",
            Self::VerifiedUser => {
                "M12 2 L20 5.5 V11.5 C20 16.5 16.5 20.5 12 22 C7.5 20.5 4 16.5 4 11.5 V5.5 Z M8.5 12.2 L11 14.7 L15.8 9.8"
            }
        }
    }

    pub const fn stroke_width(self) -> f32 {
        match self {
            Self::Check => 2.6,
            Self::ChevronRight | Self::ChevronDown | Self::ArrowBack => 2.3,
            Self::Wifi | Self::WifiOff => 2.2,
            _ => 2.0,
        }
    }
}

/// Renders a crisp `24×24`-viewBox stroke icon at `size_px` points.
pub fn vector_icon(
    icon: Icon,
    size_px: f32,
    color: impl Fn() -> Rgb + 'static,
) -> impl IntoElement {
    let scale = size_px / 24.0;
    let d = icon.path();
    let sw = icon.stroke_width();
    canvas(move || {
        Painter::new()
            .save()
            .scale(scale, scale)
            .stroke_color(color().to_hsla())
            .line_width(sw)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round)
            .stroke_svg(d)
            .restore()
            .finish()
    })
    .w(px(size_px))
    .h(px(size_px))
}

/// Renders the exact 8-lobe MD3 Expressive `Scallop` badge (`100×106` viewBox)
/// with a centered 50%-scale vector `Icon` inside one Direct2D canvas.
pub fn scallop_emblem(
    icon: Icon,
    size_px: f32,
    tone: impl Fn() -> Rgb + 'static,
    ink: impl Fn() -> Rgb + 'static,
) -> impl IntoElement {
    let sx = size_px / 100.0;
    let sy = size_px / 106.0;
    let icon_size = size_px * 0.5;
    let icon_off = (size_px - icon_size) * 0.5;
    let icon_scale = icon_size / 24.0;
    let d = icon.path();
    let sw = icon.stroke_width();
    canvas(move || {
        Painter::new()
            .save()
            .scale(sx, sy)
            .fill_color(tone().to_hsla())
            .fill_svg(SCALLOP_PATH)
            .restore()
            .save()
            .translate(icon_off, icon_off)
            .scale(icon_scale, icon_scale)
            .stroke_color(ink().to_hsla())
            .line_width(sw)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round)
            .stroke_svg(d)
            .restore()
            .finish()
    })
    .w(px(size_px))
    .h(px(size_px))
}
