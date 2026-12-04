//! Modular desktop hardware module system: [`Module`] trait, [`ModuleHandler`],
//! and self-contained implementations for every Pinora device module family.
//!
//! Each submodule under `modules/` owns everything for its hardware family in one
//! readable file:
//! - Module-specific state struct
//! - Concrete `<Family>Module` implementing [`Module`] (event handling, command
//!   helpers, lifecycle, and rendering)
//! - GPUI view/card rendering (stateless or lazily retained `Entity`)
//!
//! Adding a new module family requires creating one file here and adding one
//! factory line in [`handler::ModuleHandler`] — without modifying `DashboardPage`
//! or `AppShell`.

pub mod button;
pub mod handler;
pub mod imu;
pub mod led;
pub mod lidar;
pub mod rangefinder;
pub mod remote_receiver;
pub mod rfid;
pub mod servo;
pub mod stepper;

pub use handler::{LidarChildren, ModuleHandler};

use std::any::Any;

use gpui_kit::{AnyElement, App, Entity, Window};
use pinora_protocol::ids::ModuleLookupId;
use pinora_protocol::{IncomingCommand, ModuleCommand, ModuleEvent, ModuleType, Registration};

use crate::state::AppState;
use crate::state::commands::AppCommand;

/// Shared identity, hierarchy, and visibility metadata owned by every [`Module`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleMeta {
    pub id: String,
    pub lookup_id: ModuleLookupId,
    pub parent_id: Option<String>,
    pub module_type: ModuleType,
    pub available: bool,
    pub visible: bool,
    pub last_event_seq: u64,
}

impl ModuleMeta {
    pub fn from_registration(reg: &Registration) -> Self {
        Self {
            id: reg.id.clone(),
            lookup_id: ModuleLookupId::new(reg.lookup_id()),
            parent_id: reg.has_parent().then(|| reg.parent_id.clone()),
            module_type: reg.module_type,
            available: true,
            visible: true,
            last_event_seq: 0,
        }
    }

    pub fn has_parent(&self) -> bool {
        self.parent_id.is_some()
    }

    pub fn display_name(&self) -> &str {
        if self.lookup_id.is_empty() {
            &self.id
        } else {
            self.lookup_id.as_str()
        }
    }
}

/// Common interface implemented by every Pinora desktop hardware module.
///
/// Mirrors the firmware's `Module` trait conceptually while remaining native to
/// GPUI's entity and rendering model. Shared identity, visibility, lifecycle, and
/// command-dispatch behavior have default implementations so concrete modules focus
/// strictly on their domain state, protocol events, and UI rendering.
pub trait Module: Any {
    /// Returns this module's shared identity and lifecycle metadata.
    fn meta(&self) -> &ModuleMeta;

    /// Returns mutable access to this module's metadata (used by [`ModuleHandler`]).
    fn meta_mut(&mut self) -> &mut ModuleMeta;

    /// Runtime UUID assigned by the ESP32 for the active boot session.
    fn id(&self) -> &str {
        &self.meta().id
    }

    /// Stable functional lookup ID (`Registration::lool_up_id`).
    fn lookup_id(&self) -> &ModuleLookupId {
        &self.meta().lookup_id
    }

    /// Parent composite module UUID, if this module is owned by another module.
    fn parent_id(&self) -> Option<&str> {
        self.meta().parent_id.as_deref()
    }

    fn has_parent(&self) -> bool {
        self.meta().has_parent()
    }

    fn module_type(&self) -> ModuleType {
        self.meta().module_type
    }

    fn display_name(&self) -> &str {
        self.meta().display_name()
    }

    fn is_available(&self) -> bool {
        self.meta().available
    }

    fn is_visible(&self) -> bool {
        self.meta().visible
    }

    /// Whether this module should render a card in the Dashboard grid.
    ///
    /// Defaults to visible, available top-level modules (`!has_parent()`). Modules
    /// with a dedicated route (such as [`lidar::LidarModule`]) override this to `false`.
    fn is_visible_on_dashboard(&self) -> bool {
        self.is_available() && self.is_visible() && !self.has_parent()
    }

    /// Lifecycle hook called when the device re-announces the same runtime ID during
    /// rediscovery. Preserves live state while backfilling any newly reported `parent_id`.
    fn on_rediscover(&mut self, reg: &Registration) {
        let meta = self.meta_mut();
        if meta.parent_id.is_none() && reg.has_parent() {
            meta.parent_id = Some(reg.parent_id.clone());
        }
        meta.available = true;
    }

    /// Lifecycle hook called before removal or disconnect teardown.
    fn on_disconnect(&mut self) {}

    /// Processes a protocol [`ModuleEvent`] addressed to this module.
    ///
    /// Modules ignore event variants outside their family and return `false`.
    /// Returns `true` when the event belongs to this module and was applied.
    fn handle_event(&mut self, event: &ModuleEvent) -> bool;

    /// Wraps a strongly typed protocol [`ModuleCommand`] addressed to this module's ID.
    fn command(&self, command: ModuleCommand) -> IncomingCommand {
        IncomingCommand {
            id: self.id().to_owned(),
            command,
        }
    }

    /// Dispatches a strongly typed protocol [`ModuleCommand`] through [`AppState`]
    /// and the central [`crate::services::Service`].
    fn dispatch_command(&self, command: ModuleCommand, state: &Entity<AppState>, cx: &mut App) {
        let outgoing = self.command(command);
        state.update(cx, |s, cx| {
            s.dispatch(AppCommand::SendDeviceCommand(outgoing), cx);
        });
    }

    /// Renders this module's Dashboard card if applicable.
    ///
    /// Stateful modules lazily construct and retain their GPUI `Entity` on first
    /// render so widget handles (`SliderState`, `InputState`, etc.) persist across
    /// frames without recreating state on every render.
    fn render_card(
        &mut self,
        _state: &Entity<AppState>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<AnyElement> {
        None
    }

    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
