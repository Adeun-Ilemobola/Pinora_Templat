//! Multi-theme color palettes and centralized semantic tokens for Pinora Studio.
//!
//! Adding a new palette requires only adding a variant to [`ColorPalette`], its
//! metadata, and its light/dark [`PaletteTokens`] in this file. Every component,
//! chart, sidebar, and visualization chrome consumes semantic tokens via
//! `cx.theme()` without per-view color edits.

use gpui_kit::{Hsla, WindowAppearance, component::ThemeMode, rgb};
use serde::{Deserialize, Serialize};

/// User-selected appearance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppearanceMode {
    /// Follow the host operating system light/dark preference dynamically.
    #[default]
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn resolve(self, os_appearance: WindowAppearance) -> ThemeMode {
        match self {
            Self::System => ThemeMode::from(os_appearance),
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
        }
    }
}

/// Selectable Pinora Studio color palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorPalette {
    /// Default brand palette extracted directly from legacy `UI/src/index.css`.
    #[default]
    PinoraSage,
    /// Deep botanical emerald & warm limestone.
    CanopyMoss,
    /// Cool architectural engineering slate & steel blue.
    SlateBlueprint,
    /// Warm bench-instrument graphite & copper amber.
    AmberLab,
    /// High-contrast neutral studio & telemetry cobalt.
    CobaltTelemetry,
}

impl ColorPalette {
    pub const ALL: [Self; 5] = [
        Self::PinoraSage,
        Self::CanopyMoss,
        Self::SlateBlueprint,
        Self::AmberLab,
        Self::CobaltTelemetry,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::PinoraSage => "pinora-sage",
            Self::CanopyMoss => "canopy-moss",
            Self::SlateBlueprint => "slate-blueprint",
            Self::AmberLab => "amber-lab",
            Self::CobaltTelemetry => "cobalt-telemetry",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PinoraSage => "Pinora Sage",
            Self::CanopyMoss => "Canopy Moss",
            Self::SlateBlueprint => "Slate Blueprint",
            Self::AmberLab => "Amber Lab",
            Self::CobaltTelemetry => "Cobalt Telemetry",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::PinoraSage => "Original Pinora organic sage & warm parchment brand palette.",
            Self::CanopyMoss => "Botanical emerald accent with limestone and deep pine surfaces.",
            Self::SlateBlueprint => "Precision CAD slate neutrals with calm steel-blue accents.",
            Self::AmberLab => {
                "Bench-instrument charcoal and warm ivory with copper-amber highlights."
            }
            Self::CobaltTelemetry => {
                "Crisp high-contrast instrument neutral with telemetry cobalt."
            }
        }
    }

    pub fn tokens(self, mode: ThemeMode) -> PaletteTokens {
        match (self, mode) {
            (Self::PinoraSage, ThemeMode::Light) => pinora_sage_light(),
            (Self::PinoraSage, ThemeMode::Dark) => pinora_sage_dark(),
            (Self::CanopyMoss, ThemeMode::Light) => canopy_moss_light(),
            (Self::CanopyMoss, ThemeMode::Dark) => canopy_moss_dark(),
            (Self::SlateBlueprint, ThemeMode::Light) => slate_blueprint_light(),
            (Self::SlateBlueprint, ThemeMode::Dark) => slate_blueprint_dark(),
            (Self::AmberLab, ThemeMode::Light) => amber_lab_light(),
            (Self::AmberLab, ThemeMode::Dark) => amber_lab_dark(),
            (Self::CobaltTelemetry, ThemeMode::Light) => cobalt_telemetry_light(),
            (Self::CobaltTelemetry, ThemeMode::Dark) => cobalt_telemetry_dark(),
        }
    }
}

/// Centralized semantic tokens for a single `(ColorPalette, ThemeMode)` pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaletteTokens {
    pub background: Hsla,
    pub foreground: Hsla,
    pub surface: Hsla,
    pub elevated_surface: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub sidebar_border: Hsla,
    pub success: Hsla,
    pub success_foreground: Hsla,
    pub warning: Hsla,
    pub warning_foreground: Hsla,
    pub danger: Hsla,
    pub danger_foreground: Hsla,
    pub info: Hsla,
    pub info_foreground: Hsla,
    pub charts: [Hsla; 5],
}

#[inline]
pub fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// Shared status semantics for Light mode (independent of accent palette).
fn light_status() -> (Hsla, Hsla, Hsla, Hsla, Hsla, Hsla, Hsla, Hsla) {
    (
        hex(0x377a37), // success (from legacy UI/src/index.css)
        hex(0xffffff),
        hex(0x9a5b13), // warning (AA contrast on light surface)
        hex(0xffffff),
        hex(0xbd3945), // danger (from legacy UI/src/index.css)
        hex(0xffffff),
        hex(0x2c5d8a), // info
        hex(0xffffff),
    )
}

/// Shared status semantics for Dark mode (independent of accent palette).
fn dark_status() -> (Hsla, Hsla, Hsla, Hsla, Hsla, Hsla, Hsla, Hsla) {
    (
        hex(0x83c76a), // success (from legacy UI/src/index.css)
        hex(0x142012),
        hex(0xe3b341), // warning
        hex(0x241a08),
        hex(0xf08b8c), // danger (from legacy UI/src/index.css)
        hex(0x2b1214),
        hex(0x79b8ff), // info
        hex(0x0f1d2e),
    )
}

fn pinora_sage_light() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        light_status();
    PaletteTokens {
        background: hex(0xefefeb),
        foreground: hex(0x252824),
        surface: hex(0xfafbf8),
        elevated_surface: hex(0xfcfcfa),
        muted: hex(0xe9ebe5),
        muted_foreground: hex(0x656b62),
        border: hex(0xdaddd4),
        input: hex(0xcfd4c8),
        ring: hex(0x6e8165),
        primary: hex(0x505f4c),
        primary_foreground: hex(0xffffff),
        secondary: hex(0xe4e8df),
        secondary_foreground: hex(0x414d3c),
        accent: hex(0xe3e6df),
        accent_foreground: hex(0x252824),
        sidebar: hex(0xe8eae4),
        sidebar_foreground: hex(0x61685d),
        sidebar_accent: hex(0xdde2d6),
        sidebar_accent_foreground: hex(0x252824),
        sidebar_border: hex(0xdaddd4),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x657b5b),
            hex(0x9b8c68),
            hex(0x7e8e89),
            hex(0xb68b54),
            hex(0x9a7b78),
        ],
    }
}

fn pinora_sage_dark() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        dark_status();
    PaletteTokens {
        background: hex(0x101211),
        foreground: hex(0xe8eae4),
        surface: hex(0x1b1e1c),
        elevated_surface: hex(0x252925),
        muted: hex(0x242825),
        muted_foreground: hex(0xa0a79d),
        border: hex(0x303630),
        input: hex(0x3d453b),
        ring: hex(0xa6b89a),
        primary: hex(0xd0d8c3),
        primary_foreground: hex(0x22291e),
        secondary: hex(0x2d352b),
        secondary_foreground: hex(0xccd5c4),
        accent: hex(0x2c312c),
        accent_foreground: hex(0xe8eae4),
        sidebar: hex(0x141715),
        sidebar_foreground: hex(0xa0a79d),
        sidebar_accent: hex(0x272d27),
        sidebar_accent_foreground: hex(0xe8eae4),
        sidebar_border: hex(0x292f29),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0xc7d3bc),
            hex(0xada68b),
            hex(0x8fa29a),
            hex(0xc39b61),
            hex(0xc19a94),
        ],
    }
}

fn canopy_moss_light() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        light_status();
    PaletteTokens {
        background: hex(0xf0f3ef),
        foreground: hex(0x18261f),
        surface: hex(0xfafcf9),
        elevated_surface: hex(0xffffff),
        muted: hex(0xe4ece6),
        muted_foreground: hex(0x4d6357),
        border: hex(0xcfdcd3),
        input: hex(0xc2d3c8),
        ring: hex(0x3a8564),
        primary: hex(0x236649),
        primary_foreground: hex(0xffffff),
        secondary: hex(0xdbe8df),
        secondary_foreground: hex(0x1e4c38),
        accent: hex(0xdce8e0),
        accent_foreground: hex(0x18261f),
        sidebar: hex(0xe6ede7),
        sidebar_foreground: hex(0x475e52),
        sidebar_accent: hex(0xd4e3d8),
        sidebar_accent_foreground: hex(0x18261f),
        sidebar_border: hex(0xcfdcd3),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x2b7a58),
            hex(0x5d8c6a),
            hex(0x3b7d8c),
            hex(0xa88240),
            hex(0x8e6478),
        ],
    }
}

fn canopy_moss_dark() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        dark_status();
    PaletteTokens {
        background: hex(0x0d1411),
        foreground: hex(0xe4efe8),
        surface: hex(0x14201b),
        elevated_surface: hex(0x1c2b24),
        muted: hex(0x1b2923),
        muted_foreground: hex(0x93ada0),
        border: hex(0x273a31),
        input: hex(0x324b3f),
        ring: hex(0x7fd1a8),
        primary: hex(0x7fd1a8),
        primary_foreground: hex(0x0e241a),
        secondary: hex(0x21362c),
        secondary_foreground: hex(0xc5e4d4),
        accent: hex(0x22362d),
        accent_foreground: hex(0xe4efe8),
        sidebar: hex(0x101915),
        sidebar_foreground: hex(0x93ada0),
        sidebar_accent: hex(0x1e3028),
        sidebar_accent_foreground: hex(0xe4efe8),
        sidebar_border: hex(0x23352d),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x7fd1a8),
            hex(0x79b8c7),
            hex(0xa5c985),
            hex(0xd4ad6a),
            hex(0xc78ea8),
        ],
    }
}

fn slate_blueprint_light() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        light_status();
    PaletteTokens {
        background: hex(0xf1f4f8),
        foreground: hex(0x1b2430),
        surface: hex(0xfbfcfe),
        elevated_surface: hex(0xffffff),
        muted: hex(0xe6ebf2),
        muted_foreground: hex(0x526275),
        border: hex(0xd1dae6),
        input: hex(0xc2cede),
        ring: hex(0x3f76a8),
        primary: hex(0x2c5d8a),
        primary_foreground: hex(0xffffff),
        secondary: hex(0xdfe7f1),
        secondary_foreground: hex(0x244666),
        accent: hex(0xe0e8f2),
        accent_foreground: hex(0x1b2430),
        sidebar: hex(0xe9eef5),
        sidebar_foreground: hex(0x4b5c70),
        sidebar_accent: hex(0xd7e1ee),
        sidebar_accent_foreground: hex(0x1b2430),
        sidebar_border: hex(0xd1dae6),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x2c5d8a),
            hex(0x4f849c),
            hex(0x6c75a8),
            hex(0xb38348),
            hex(0x9b667c),
        ],
    }
}

fn slate_blueprint_dark() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        dark_status();
    PaletteTokens {
        background: hex(0x0f141b),
        foreground: hex(0xe5ecf4),
        surface: hex(0x171f2a),
        elevated_surface: hex(0x202b3a),
        muted: hex(0x1d2734),
        muted_foreground: hex(0x95a5ba),
        border: hex(0x2a384a),
        input: hex(0x36475e),
        ring: hex(0x8ab8e6),
        primary: hex(0x8ab8e6),
        primary_foreground: hex(0x102133),
        secondary: hex(0x233245),
        secondary_foreground: hex(0xc8dcf0),
        accent: hex(0x243346),
        accent_foreground: hex(0xe5ecf4),
        sidebar: hex(0x121821),
        sidebar_foreground: hex(0x95a5ba),
        sidebar_accent: hex(0x1f2b3b),
        sidebar_accent_foreground: hex(0xe5ecf4),
        sidebar_border: hex(0x253244),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x8ab8e6),
            hex(0x7ac4cf),
            hex(0xa3a8e0),
            hex(0xd9ae6c),
            hex(0xd496ad),
        ],
    }
}

fn amber_lab_light() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        light_status();
    PaletteTokens {
        background: hex(0xf5f2ec),
        foreground: hex(0x29231d),
        surface: hex(0xfdfbf8),
        elevated_surface: hex(0xffffff),
        muted: hex(0xede7dd),
        muted_foreground: hex(0x6e6255),
        border: hex(0xdfd6c8),
        input: hex(0xd2c7b6),
        ring: hex(0xb56d25),
        primary: hex(0x9c5614),
        primary_foreground: hex(0xffffff),
        secondary: hex(0xefe4d4),
        secondary_foreground: hex(0x663b12),
        accent: hex(0xeee5d8),
        accent_foreground: hex(0x29231d),
        sidebar: hex(0xeee9e0),
        sidebar_foreground: hex(0x665a4e),
        sidebar_accent: hex(0xe4dacb),
        sidebar_accent_foreground: hex(0x29231d),
        sidebar_border: hex(0xdfd6c8),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0xb56d25),
            hex(0x62805b),
            hex(0x4b788a),
            hex(0xa35a4b),
            hex(0x866996),
        ],
    }
}

fn amber_lab_dark() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        dark_status();
    PaletteTokens {
        background: hex(0x141210),
        foreground: hex(0xf0eae1),
        surface: hex(0x1f1c19),
        elevated_surface: hex(0x2b2621),
        muted: hex(0x27231e),
        muted_foreground: hex(0xb0a496),
        border: hex(0x3a332b),
        input: hex(0x4a4136),
        ring: hex(0xe8a855),
        primary: hex(0xe8a855),
        primary_foreground: hex(0x261706),
        secondary: hex(0x362c20),
        secondary_foreground: hex(0xf0d7b4),
        accent: hex(0x332b23),
        accent_foreground: hex(0xf0eae1),
        sidebar: hex(0x181512),
        sidebar_foreground: hex(0xb0a496),
        sidebar_accent: hex(0x2c261f),
        sidebar_accent_foreground: hex(0xf0eae1),
        sidebar_border: hex(0x322c25),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0xe8a855),
            hex(0x8ec484),
            hex(0x7eb8cc),
            hex(0xe08d7d),
            hex(0xbd9ed1),
        ],
    }
}

fn cobalt_telemetry_light() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        light_status();
    PaletteTokens {
        background: hex(0xf3f4f6),
        foreground: hex(0x161922),
        surface: hex(0xffffff),
        elevated_surface: hex(0xffffff),
        muted: hex(0xe8ebf0),
        muted_foreground: hex(0x555d70),
        border: hex(0xd4d9e3),
        input: hex(0xc5ccd9),
        ring: hex(0x3c60e8),
        primary: hex(0x274bdb),
        primary_foreground: hex(0xffffff),
        secondary: hex(0xe1e7fa),
        secondary_foreground: hex(0x1f389e),
        accent: hex(0xe5e9f5),
        accent_foreground: hex(0x161922),
        sidebar: hex(0xebedf2),
        sidebar_foreground: hex(0x4e5668),
        sidebar_accent: hex(0xdce2f5),
        sidebar_accent_foreground: hex(0x161922),
        sidebar_border: hex(0xd4d9e3),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x274bdb),
            hex(0x1e8a7a),
            hex(0x7c4dff),
            hex(0xc47b2b),
            hex(0xc44b74),
        ],
    }
}

fn cobalt_telemetry_dark() -> PaletteTokens {
    let (success, success_fg, warning, warning_fg, danger, danger_fg, info, info_fg) =
        dark_status();
    PaletteTokens {
        background: hex(0x0e1017),
        foreground: hex(0xebeef5),
        surface: hex(0x161a24),
        elevated_surface: hex(0x1f2533),
        muted: hex(0x1d2230),
        muted_foreground: hex(0x98a1b8),
        border: hex(0x2b3245),
        input: hex(0x384159),
        ring: hex(0x82a0ff),
        primary: hex(0x82a0ff),
        primary_foreground: hex(0x0d1638),
        secondary: hex(0x222b45),
        secondary_foreground: hex(0xcad6ff),
        accent: hex(0x232a3d),
        accent_foreground: hex(0xebeef5),
        sidebar: hex(0x11141d),
        sidebar_foreground: hex(0x98a1b8),
        sidebar_accent: hex(0x1e2538),
        sidebar_accent_foreground: hex(0xebeef5),
        sidebar_border: hex(0x252c3e),
        success,
        success_foreground: success_fg,
        warning,
        warning_foreground: warning_fg,
        danger,
        danger_foreground: danger_fg,
        info,
        info_foreground: info_fg,
        charts: [
            hex(0x82a0ff),
            hex(0x5ad4c2),
            hex(0xb394ff),
            hex(0xe8b068),
            hex(0xeb84a6),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_has_distinct_light_and_dark_surfaces() {
        for palette in ColorPalette::ALL {
            let light = palette.tokens(ThemeMode::Light);
            let dark = palette.tokens(ThemeMode::Dark);
            assert!(
                light.background.l > 0.85,
                "{:?} light bg should be light: {}",
                palette,
                light.background.l
            );
            assert!(
                dark.background.l < 0.15,
                "{:?} dark bg should be dark: {}",
                palette,
                dark.background.l
            );
            assert!(
                (light.foreground.l - light.background.l).abs() > 0.65,
                "{:?} light contrast too low",
                palette
            );
            assert!(
                (dark.foreground.l - dark.background.l).abs() > 0.65,
                "{:?} dark contrast too low",
                palette
            );
        }
    }

    #[test]
    fn status_semantics_remain_independent_of_accent_palette() {
        let base_light = ColorPalette::PinoraSage.tokens(ThemeMode::Light);
        let base_dark = ColorPalette::PinoraSage.tokens(ThemeMode::Dark);
        for palette in ColorPalette::ALL {
            let l = palette.tokens(ThemeMode::Light);
            let d = palette.tokens(ThemeMode::Dark);
            assert_eq!(l.success, base_light.success);
            assert_eq!(l.warning, base_light.warning);
            assert_eq!(l.danger, base_light.danger);
            assert_eq!(l.info, base_light.info);
            assert_eq!(d.success, base_dark.success);
            assert_eq!(d.warning, base_dark.warning);
            assert_eq!(d.danger, base_dark.danger);
            assert_eq!(d.info, base_dark.info);
        }
    }

    #[test]
    fn appearance_mode_resolves_system_and_explicit_modes() {
        assert_eq!(
            AppearanceMode::System.resolve(WindowAppearance::Dark),
            ThemeMode::Dark
        );
        assert_eq!(
            AppearanceMode::System.resolve(WindowAppearance::Light),
            ThemeMode::Light
        );
        assert_eq!(
            AppearanceMode::Light.resolve(WindowAppearance::Dark),
            ThemeMode::Light
        );
        assert_eq!(
            AppearanceMode::Dark.resolve(WindowAppearance::Light),
            ThemeMode::Dark
        );
    }
}
