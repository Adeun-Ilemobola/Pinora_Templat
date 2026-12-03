//! Pinora Studio theme orchestration over GPUI Kit's global [`Theme`].

pub mod palettes;

use gpui_kit::{
    App, Global, Hsla, Window,
    component::{Colorize as _, Theme, ThemeColor, ThemeMode},
    px,
};

pub use palettes::{AppearanceMode, ColorPalette, PaletteTokens};

/// Active Pinora theme metadata stored as a GPUI global so every view can read
/// the current palette, appearance preference, and visualization chart colors.
#[derive(Debug, Clone)]
pub struct PinoraThemeState {
    pub appearance: AppearanceMode,
    pub palette: ColorPalette,
    pub resolved_mode: ThemeMode,
    pub tokens: PaletteTokens,
}

impl Global for PinoraThemeState {}

impl PinoraThemeState {
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}

/// Applies the resolved `(palette, mode)` onto GPUI Kit's global [`Theme`]
/// using [`Theme::update`] so all component colors, Base projections, and open
/// windows update atomically without restarting.
pub fn apply_theme(
    appearance: AppearanceMode,
    palette: ColorPalette,
    window: Option<&mut Window>,
    cx: &mut App,
) -> ThemeMode {
    let os_appearance = window
        .as_ref()
        .map(|w| w.appearance())
        .unwrap_or_else(|| cx.window_appearance());
    let mode = appearance.resolve(os_appearance);
    let tokens = palette.tokens(mode);

    // Ensure GPUI Kit's base mode & default theme tokens match light/dark first.
    Theme::change(mode, window, cx);

    let mut colors = match mode {
        ThemeMode::Light => *ThemeColor::light(),
        ThemeMode::Dark => *ThemeColor::dark(),
    };
    overlay_tokens(&mut colors, &tokens, mode);

    Theme::update(cx, |theme| {
        theme.mode = mode;
        theme.colors = colors;
        theme.radius = px(10.0);
        theme.radius_lg = px(14.0);
        theme.font_size = px(14.0);
        theme.mono_font_size = px(13.0);
        theme.shadow = true;
    });

    cx.set_global(PinoraThemeState {
        appearance,
        palette,
        resolved_mode: mode,
        tokens,
    });

    mode
}

fn hover_shift(color: Hsla, mode: ThemeMode) -> Hsla {
    match mode {
        ThemeMode::Light => color.darken(0.06),
        ThemeMode::Dark => color.lighten(0.06),
    }
}

fn active_shift(color: Hsla, mode: ThemeMode) -> Hsla {
    match mode {
        ThemeMode::Light => color.darken(0.11),
        ThemeMode::Dark => color.lighten(0.11),
    }
}

fn overlay_tokens(colors: &mut ThemeColor, t: &PaletteTokens, mode: ThemeMode) {
    let primary_hover = hover_shift(t.primary, mode);
    let primary_active = active_shift(t.primary, mode);
    let secondary_hover = hover_shift(t.secondary, mode);
    let secondary_active = active_shift(t.secondary, mode);
    let success_hover = hover_shift(t.success, mode);
    let success_active = active_shift(t.success, mode);
    let warning_hover = hover_shift(t.warning, mode);
    let warning_active = active_shift(t.warning, mode);
    let danger_hover = hover_shift(t.danger, mode);
    let danger_active = active_shift(t.danger, mode);
    let info_hover = hover_shift(t.info, mode);
    let info_active = active_shift(t.info, mode);

    // Core surfaces & typography
    colors.background = t.background;
    colors.foreground = t.foreground;
    colors.group_box = t.surface;
    colors.group_box_foreground = t.foreground;
    colors.popover = t.elevated_surface;
    colors.popover_foreground = t.foreground;
    colors.muted = t.muted;
    colors.muted_foreground = t.muted_foreground;
    colors.border = t.border;
    colors.input = t.input;
    colors.ring = t.ring;
    colors.caret = t.primary;
    colors.selection = t.primary.opacity(0.24);
    colors.skeleton = t.muted;
    colors.accordion = t.surface;

    // Brand & interactive accents
    colors.primary = t.primary;
    colors.primary_foreground = t.primary_foreground;
    colors.primary_hover = primary_hover;
    colors.primary_active = primary_active;
    colors.secondary = t.secondary;
    colors.secondary_foreground = t.secondary_foreground;
    colors.secondary_hover = secondary_hover;
    colors.secondary_active = secondary_active;
    colors.accent = t.accent;
    colors.accent_foreground = t.accent_foreground;
    colors.link = t.primary;
    colors.link_hover = primary_hover;
    colors.link_active = primary_active;

    // Buttons
    colors.button = t.surface;
    colors.button_foreground = t.foreground;
    colors.button_hover = t.accent;
    colors.button_active = t.secondary;
    colors.button_primary = t.primary;
    colors.button_primary_foreground = t.primary_foreground;
    colors.button_primary_hover = primary_hover;
    colors.button_primary_active = primary_active;
    colors.button_secondary = t.secondary;
    colors.button_secondary_foreground = t.secondary_foreground;
    colors.button_secondary_hover = secondary_hover;
    colors.button_secondary_active = secondary_active;
    colors.button_success = t.success;
    colors.button_success_foreground = t.success_foreground;
    colors.button_success_hover = success_hover;
    colors.button_success_active = success_active;
    colors.button_warning = t.warning;
    colors.button_warning_foreground = t.warning_foreground;
    colors.button_warning_hover = warning_hover;
    colors.button_warning_active = warning_active;
    colors.button_danger = t.danger;
    colors.button_danger_foreground = t.danger_foreground;
    colors.button_danger_hover = danger_hover;
    colors.button_danger_active = danger_active;
    colors.button_info = t.info;
    colors.button_info_foreground = t.info_foreground;
    colors.button_info_hover = info_hover;
    colors.button_info_active = info_active;

    // Independent status semantics
    colors.success = t.success;
    colors.success_foreground = t.success_foreground;
    colors.success_hover = success_hover;
    colors.success_active = success_active;
    colors.warning = t.warning;
    colors.warning_foreground = t.warning_foreground;
    colors.warning_hover = warning_hover;
    colors.warning_active = warning_active;
    colors.danger = t.danger;
    colors.danger_foreground = t.danger_foreground;
    colors.danger_hover = danger_hover;
    colors.danger_active = danger_active;
    colors.info = t.info;
    colors.info_foreground = t.info_foreground;
    colors.info_hover = info_hover;
    colors.info_active = info_active;

    // Sidebar, title bar & status bar
    colors.sidebar = t.sidebar;
    colors.sidebar_foreground = t.sidebar_foreground;
    colors.sidebar_primary = t.primary;
    colors.sidebar_primary_foreground = t.primary_foreground;
    colors.sidebar_accent = t.sidebar_accent;
    colors.sidebar_accent_foreground = t.sidebar_accent_foreground;
    colors.sidebar_border = t.sidebar_border;
    colors.title_bar = t.background;
    colors.title_bar_border = t.border;
    colors.status_bar = t.sidebar;
    colors.status_bar_border = t.sidebar_border;
    colors.window_border = t.border;

    // Controls, lists, tabs & sliders
    colors.slider_bar = t.primary;
    colors.slider_thumb = t.surface;
    colors.switch = t.input;
    colors.switch_thumb = t.surface;
    colors.progress_bar = t.primary;
    colors.list = t.surface;
    colors.list_even = t.muted.opacity(0.45);
    colors.list_head = t.muted;
    colors.list_hover = t.accent;
    colors.list_active = t.primary.opacity(0.14);
    colors.list_active_border = t.primary;
    colors.list_highlight_foreground = t.primary;
    colors.tab_bar = t.muted;
    colors.tab_bar_segmented = t.muted;
    colors.tab = t.muted;
    colors.tab_foreground = t.muted_foreground;
    colors.tab_active = t.surface;
    colors.tab_active_foreground = t.foreground;
    colors.scrollbar = t.background.opacity(0.0);
    colors.scrollbar_thumb = t.border;
    colors.scrollbar_thumb_hover = t.muted_foreground.opacity(0.5);
}
