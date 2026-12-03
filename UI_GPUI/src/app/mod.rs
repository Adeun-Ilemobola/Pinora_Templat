//! Application shell, navigation routes, and global keyboard shortcuts.

pub mod shell;

use gpui_kit::{App, KeyBinding};

pub use shell::AppShell;

gpui_kit::actions!(
    pinora,
    [
        GoDashboard,
        GoLidar,
        GoLogs,
        GoSettings,
        ToggleSidebar,
        CycleAppearance
    ]
);

/// Top-level navigation destinations in Pinora Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Dashboard,
    Lidar,
    Logs,
    Settings,
}

impl Route {
    pub fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Lidar => "lidar",
            Self::Logs => "logs",
            Self::Settings => "settings",
        }
    }

    pub fn breadcrumb(self) -> &'static str {
        match self {
            Self::Dashboard => "Overview",
            Self::Lidar => "LiDAR",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Lidar => "LiDAR",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
        }
    }

    pub fn shortcut_hint(self) -> &'static str {
        match self {
            Self::Dashboard => "Ctrl+1",
            Self::Lidar => "Ctrl+2",
            Self::Logs => "Ctrl+3",
            Self::Settings => "Ctrl+,",
        }
    }
}

/// Registers global Pinora Studio desktop keyboard shortcuts.
pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-1", GoDashboard, None),
        KeyBinding::new("ctrl-2", GoLidar, None),
        KeyBinding::new("ctrl-3", GoLogs, None),
        KeyBinding::new("ctrl-4", GoSettings, None),
        KeyBinding::new("ctrl-,", GoSettings, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-shift-t", CycleAppearance, None),
    ]);
}
