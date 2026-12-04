//! Dedicated [`ModuleHandler`] managing desktop module registration, lookup,
//! availability/visibility, typed access, event routing, lifecycle, and rendering.

use std::collections::HashMap;

use gpui_kit::{AnyElement, App, Entity, Window};
use pinora_protocol::ids::{LidarChildRole, ModuleLookupId};
use pinora_protocol::{EventPackage, ModuleEvent, ModuleType, Registration};

use crate::modules::Module;
use crate::modules::button::ButtonModule;
use crate::modules::imu::ImuModule;
use crate::modules::led::LedModule;
use crate::modules::lidar::LidarModule;
use crate::modules::rangefinder::RangefinderModule;
use crate::modules::remote_receiver::RemoteReceiverModule;
use crate::modules::rfid::RfidModule;
use crate::modules::servo::ServoModule;
use crate::modules::stepper::StepperModule;
use crate::state::AppState;

/// Resolved child modules owned by a composite LiDAR assembly.
#[derive(Clone, Copy)]
pub struct LidarChildren<'a> {
    pub servo_x: Option<&'a ServoModule>,
    pub servo_y: Option<&'a ServoModule>,
    pub rangefinder: Option<&'a RangefinderModule>,
}

/// Central desktop module handler preserving deterministic device insertion order
/// with O(1) runtime-ID and lookup-ID retrieval.
#[derive(Default)]
pub struct ModuleHandler {
    modules: Vec<Box<dyn Module>>,
    id_to_index: HashMap<String, usize>,
    lookup_to_id: HashMap<ModuleLookupId, String>,
    duplicate_lookups: Vec<String>,
    event_seq: u64,
}

impl ModuleHandler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Single module factory mapping protocol [`ModuleType`] to its concrete desktop
    /// implementation. Adding a new hardware family requires one line here.
    fn create_module(reg: &Registration) -> Option<Box<dyn Module>> {
        match reg.module_type {
            ModuleType::Led => Some(Box::new(LedModule::new(reg))),
            ModuleType::Servo => Some(Box::new(ServoModule::new(reg))),
            ModuleType::Button => Some(Box::new(ButtonModule::new(reg))),
            ModuleType::Imu => Some(Box::new(ImuModule::new(reg))),
            ModuleType::Rangefinder => Some(Box::new(RangefinderModule::new(reg))),
            ModuleType::RemoteReceiver => Some(Box::new(RemoteReceiverModule::new(reg))),
            ModuleType::Rfid => Some(Box::new(RfidModule::new(reg))),
            ModuleType::StepperMotor => Some(Box::new(StepperModule::new(reg))),
            ModuleType::Lidar => Some(Box::new(LidarModule::new(reg))),
            ModuleType::LedCluster | ModuleType::SysLog | ModuleType::JoyStick => None,
        }
    }

    /// Registers a module from a protocol [`Registration`] message.
    ///
    /// Rediscovery preserves live state and retained GPUI views when `id` and
    /// `module_type` are unchanged. Duplicate lookup IDs owned by distinct runtime
    /// UUIDs are recorded in [`Self::duplicate_lookups`].
    pub fn register(&mut self, reg: &Registration) {
        if let Some(&existing_idx) = self.id_to_index.get(&reg.id)
            && self.modules[existing_idx].module_type() == reg.module_type
        {
            self.modules[existing_idx].on_rediscover(reg);
            return;
        }

        let Some(module) = Self::create_module(reg) else {
            return;
        };
        self.register_module(module);
    }

    /// Registers a concrete boxed [`Module`] directly (useful for extensibility and tests).
    pub fn register_module(&mut self, module: Box<dyn Module>) {
        let id = module.id().to_owned();
        let lookup = module.lookup_id().clone();

        if !lookup.is_empty()
            && let Some(owner) = self.lookup_to_id.get(&lookup)
            && owner != &id
        {
            log::warn!(
                "Duplicate module lookup ID '{}' (existing={}, new={})",
                lookup,
                owner,
                id
            );
            let dup = lookup.as_str().to_string();
            if !self.duplicate_lookups.contains(&dup) {
                self.duplicate_lookups.push(dup);
            }
        }

        // Remove stale lookup aliases previously pointing to this runtime ID.
        self.lookup_to_id
            .retain(|alias, target_id| target_id != &id || alias == &lookup);
        if !lookup.is_empty() {
            self.lookup_to_id.insert(lookup, id.clone());
        }

        if let Some(&existing_idx) = self.id_to_index.get(&id) {
            self.modules[existing_idx].on_disconnect();
            self.modules[existing_idx] = module;
        } else {
            let idx = self.modules.len();
            self.modules.push(module);
            self.id_to_index.insert(id, idx);
        }
    }

    /// Tears down all modules cleanly on disconnect or session replacement.
    pub fn clear(&mut self) {
        for module in &mut self.modules {
            module.on_disconnect();
        }
        self.modules.clear();
        self.id_to_index.clear();
        self.lookup_to_id.clear();
        self.duplicate_lookups.clear();
    }

    pub fn len(&self) -> usize {
        self.modules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    pub fn duplicate_lookups(&self) -> &[String] {
        &self.duplicate_lookups
    }

    /// Iterates over all registered modules in deterministic registration order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Module> {
        self.modules.iter().map(|m| m.as_ref())
    }

    /// Retrieves a module by its runtime UUID.
    pub fn get(&self, id: &str) -> Option<&dyn Module> {
        self.id_to_index
            .get(id)
            .map(|&idx| self.modules[idx].as_ref())
    }

    /// Retrieves a mutable module by its runtime UUID.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut dyn Module> {
        let &idx = self.id_to_index.get(id)?;
        Some(self.modules[idx].as_mut())
    }

    /// Retrieves a module using a centralized [`ModuleLookupId`].
    pub fn get_by_lookup(&self, lookup_id: &ModuleLookupId) -> Option<&dyn Module> {
        self.lookup_to_id.get(lookup_id).and_then(|id| self.get(id))
    }

    /// Retrieves a module using a lookup ID string slice (e.g. `pinora_protocol::ids::lookup::LIDAR`).
    pub fn get_by_lookup_str(&self, lookup_id: &str) -> Option<&dyn Module> {
        self.get_by_lookup(&ModuleLookupId::from(lookup_id))
    }

    /// Downcasts a registered module to its concrete type `M` by runtime UUID.
    pub fn get_typed<M: Module>(&self, id: &str) -> Option<&M> {
        self.get(id)?.as_any().downcast_ref::<M>()
    }

    /// Downcasts a registered module to its concrete type `M` by lookup ID.
    pub fn get_typed_by_lookup<M: Module>(&self, lookup_id: &str) -> Option<&M> {
        self.get_by_lookup_str(lookup_id)?
            .as_any()
            .downcast_ref::<M>()
    }

    /// Updates a module's availability flag.
    pub fn set_available(&mut self, id: &str, available: bool) -> bool {
        let Some(module) = self.get_mut(id) else {
            return false;
        };
        module.meta_mut().available = available;
        true
    }

    /// Updates a module's visibility flag.
    pub fn set_visible(&mut self, id: &str, visible: bool) -> bool {
        let Some(module) = self.get_mut(id) else {
            return false;
        };
        module.meta_mut().visible = visible;
        true
    }

    /// Routes an incoming protocol [`EventPackage`] directly to the target module.
    ///
    /// Returns `true` if a registered module accepted and applied the event.
    pub fn route_event(&mut self, pkg: &EventPackage) -> bool {
        if matches!(pkg.event, ModuleEvent::SysLog(_)) {
            return false;
        }
        let Some(&idx) = self.id_to_index.get(&pkg.id) else {
            log::warn!("Module event received for unregistered ID '{}'", pkg.id);
            return false;
        };

        self.event_seq += 1;
        let seq = self.event_seq;
        let module = self.modules[idx].as_mut();
        if module.handle_event(&pkg.event) {
            module.meta_mut().last_event_seq = seq;
            true
        } else {
            log::warn!(
                "Module event kind {:?} mismatch for '{}' (registered as {:?})",
                pkg.event.event_id(),
                pkg.id,
                module.module_type()
            );
            false
        }
    }

    /// Returns the number of modules currently visible on the Dashboard grid.
    pub fn dashboard_count(&self) -> usize {
        self.modules
            .iter()
            .filter(|m| m.is_visible_on_dashboard())
            .count()
    }

    /// Renders every visible Dashboard module card through the [`Module`] trait.
    pub fn render_dashboard_modules(
        &mut self,
        state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        self.modules
            .iter_mut()
            .filter(|m| m.is_visible_on_dashboard())
            .filter_map(|m| m.render_card(state, window, cx))
            .collect()
    }

    /// Returns the first registered composite LiDAR module, if present.
    pub fn first_lidar(&self) -> Option<&LidarModule> {
        self.modules
            .iter()
            .find_map(|m| m.as_any().downcast_ref::<LidarModule>())
    }

    /// Clears accumulated scan measurements for a registered composite LiDAR module.
    ///
    /// Returns `true` when the module existed and was cleared (ignored while actively scanning).
    pub fn clear_lidar_scan(&mut self, id: &str) -> bool {
        let Some(module) = self.get_mut(id) else {
            return false;
        };
        let Some(lidar) = module.as_any_mut().downcast_mut::<LidarModule>() else {
            return false;
        };
        if lidar.state().scan_state == pinora_protocol::ScanState::Scanning {
            return false;
        }
        lidar.clear_scan();
        true
    }

    /// Resolves a composite LiDAR assembly's children by explicit `parent_id == lidar_id`
    /// first, using shared [`LidarChildRole`] lookup IDs, then falling back to legacy
    /// top-level lookup IDs if firmware omitted `parent_id` (`ISS-0045`).
    pub fn resolve_lidar_children(&self, lidar_id: &str) -> LidarChildren<'_> {
        let mut servo_x: Option<&ServoModule> = None;
        let mut servo_y: Option<&ServoModule> = None;
        let mut unmatched_servos: Vec<&ServoModule> = Vec::new();
        let mut rangefinder: Option<&RangefinderModule> = None;

        for module in &self.modules {
            if module.parent_id() != Some(lidar_id) {
                continue;
            }
            if let Some(servo) = module.as_any().downcast_ref::<ServoModule>() {
                match LidarChildRole::from_lookup_id(servo.lookup_id().as_str()) {
                    Some(LidarChildRole::ServoX) => servo_x = Some(servo),
                    Some(LidarChildRole::ServoY) => servo_y = Some(servo),
                    _ => unmatched_servos.push(servo),
                }
            } else if rangefinder.is_none()
                && let Some(rf) = module.as_any().downcast_ref::<RangefinderModule>()
            {
                rangefinder = Some(rf);
            }
        }

        for extra in unmatched_servos {
            if servo_x.is_none() {
                servo_x = Some(extra);
            } else if servo_y.is_none() {
                servo_y = Some(extra);
            }
        }

        if servo_x.is_none() {
            servo_x = self.get_typed_by_lookup::<ServoModule>(LidarChildRole::ServoX.lookup_id());
        }
        if servo_y.is_none() {
            servo_y = self.get_typed_by_lookup::<ServoModule>(LidarChildRole::ServoY.lookup_id());
        }
        if rangefinder.is_none() {
            rangefinder = self
                .get_typed_by_lookup::<RangefinderModule>(LidarChildRole::Rangefinder.lookup_id());
        }

        LidarChildren {
            servo_x,
            servo_y,
            rangefinder,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::ids::lookup;
    use pinora_protocol::{LedEvent, LidarEvent, RangPoint, ScanState};

    fn reg(id: &str, module_type: ModuleType, lookup_id: &str, parent: &str) -> Registration {
        Registration {
            id: id.into(),
            module_type,
            lool_up_id: lookup_id.into(),
            parent_id: parent.into(),
        }
    }

    #[test]
    fn rediscovery_preserves_existing_module_state_and_records_duplicates() {
        let mut handler = ModuleHandler::new();
        handler.register(&reg("u1", ModuleType::Led, "led1", ""));
        assert!(handler.route_event(&EventPackage {
            id: "u1".into(),
            event: ModuleEvent::Led(LedEvent::Brightness { level: 64 }),
        }));

        // Rediscover u1 — brightness must remain 64.
        handler.register(&reg("u1", ModuleType::Led, "led1", ""));
        let led = handler.get_typed::<LedModule>("u1").expect("led module");
        assert_eq!(led.state().brightness, Some(64));

        // Lookup by ModuleLookupId works without scanning.
        let by_lookup = handler
            .get_typed_by_lookup::<LedModule>("led1")
            .expect("lookup led1");
        assert_eq!(by_lookup.id(), "u1");

        // Duplicate lookup name on a different UUID is recorded.
        handler.register(&reg("u2", ModuleType::Led, "led1", ""));
        assert_eq!(handler.duplicate_lookups(), &["led1".to_string()]);
    }

    #[test]
    fn visibility_and_availability_control_dashboard_listing() {
        let mut handler = ModuleHandler::new();
        handler.register(&reg("u1", ModuleType::Led, "led1", ""));
        handler.register(&reg("l1", ModuleType::Lidar, lookup::LIDAR, ""));
        assert_eq!(handler.dashboard_count(), 1);

        assert!(handler.set_visible("u1", false));
        assert_eq!(handler.dashboard_count(), 0);

        assert!(handler.set_visible("u1", true));
        assert!(handler.set_available("u1", false));
        assert_eq!(handler.dashboard_count(), 0);
    }

    #[test]
    fn lidar_chunk_accumulation_resets_on_chunk_one_and_new_scan_start() {
        let mut handler = ModuleHandler::new();
        handler.register(&reg("l1", ModuleType::Lidar, lookup::LIDAR, ""));

        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::PointMap {
                max_chunk: 2,
                curr_chunk: 1,
                map: vec![RangPoint {
                    x: 0,
                    y: 0,
                    distant: 500,
                }],
            }),
        });
        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::PointMap {
                max_chunk: 2,
                curr_chunk: 2,
                map: vec![RangPoint {
                    x: 5,
                    y: 0,
                    distant: 750,
                }],
            }),
        });
        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::ScanState {
                state: ScanState::Scanning,
                scan_time: 0.0,
            }),
        });
        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::PointMap {
                max_chunk: 2,
                curr_chunk: 1,
                map: vec![RangPoint {
                    x: -10,
                    y: 10,
                    distant: 900,
                }],
            }),
        });
        // Replayed Scanning while already Scanning must NOT clear chunks.
        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::ScanState {
                state: ScanState::Scanning,
                scan_time: 0.4,
            }),
        });
        let lidar = handler.get_typed::<LidarModule>("l1").expect("lidar");
        assert_eq!(lidar.state().points.len(), 1);
        assert_eq!(lidar.state().points[0].distant, 900);

        // New chunk 1 replaces previous scan points cleanly.
        handler.route_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::PointMap {
                max_chunk: 1,
                curr_chunk: 1,
                map: vec![RangPoint {
                    x: 1,
                    y: 2,
                    distant: 0,
                }],
            }),
        });
        let lidar = handler.get_typed::<LidarModule>("l1").expect("lidar");
        assert_eq!(lidar.state().points.len(), 1);
        assert_eq!(lidar.state().points[0].distant, 0);
    }

    #[test]
    fn lidar_child_resolution_prefers_parent_id_and_falls_back_to_lookup() {
        let mut handler = ModuleHandler::new();
        handler.register(&reg("lidar-a", ModuleType::Lidar, "lidar_primary", ""));
        handler.register(&reg("sx-custom", ModuleType::Servo, "pan_x", "lidar-a"));
        handler.register(&reg("sy-custom", ModuleType::Servo, "tilt_y", "lidar-a"));
        handler.register(&reg("rf-custom", ModuleType::Rangefinder, "tof", "lidar-a"));

        let children = handler.resolve_lidar_children("lidar-a");
        assert_eq!(children.servo_x.map(|m| m.id()), Some("sx-custom"));
        assert_eq!(children.servo_y.map(|m| m.id()), Some("sy-custom"));
        assert_eq!(children.rangefinder.map(|m| m.id()), Some("rf-custom"));

        // Fallback when parent_id is empty:
        let mut legacy = ModuleHandler::new();
        legacy.register(&reg("lidar-b", ModuleType::Lidar, lookup::LIDAR, ""));
        legacy.register(&reg("s1", ModuleType::Servo, lookup::LIDAR_SERVO_X, ""));
        legacy.register(&reg("s2", ModuleType::Servo, lookup::LIDAR_SERVO_Y, ""));
        legacy.register(&reg(
            "r1",
            ModuleType::Rangefinder,
            lookup::LIDAR_RANGEFINDER,
            "",
        ));
        let fallback = legacy.resolve_lidar_children("lidar-b");
        assert_eq!(fallback.servo_x.map(|m| m.id()), Some("s1"));
        assert_eq!(fallback.servo_y.map(|m| m.id()), Some("s2"));
        assert_eq!(fallback.rangefinder.map(|m| m.id()), Some("r1"));
    }
}
