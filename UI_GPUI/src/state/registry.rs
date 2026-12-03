//! Insertion-ordered native module registry covering all 9 Pinora desktop module
//! families plus parent-child LiDAR resolution (`ISS-0045`).

use std::collections::{BTreeMap, HashMap};

use pinora_protocol::{
    Axes, ButtonEvent, EventPackage, ImuEvent, LedEvent, LidarEvent, MddeRfid, ModuleEvent,
    ModuleType, MpuDeviceMode, PivotPoint, Point, RangPoint, RangefinderDistanceMode,
    RangefinderEvent, RawAxes, Registration, RemoteButton, RemoteButtonEvent, RfidEvent, ScanState,
    ServoEvent, StepperMotorEvent, StepperStateType, WriteState,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedState {
    /// Reported brightness (`0..=100`); `None` until the device reports it.
    pub brightness: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServoState {
    pub min_pivot: Option<i32>,
    pub max_pivot: Option<i32>,
    pub offset: Option<i32>,
    /// Reported angle in degrees; `None` until first report.
    pub angle: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub click_count: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImuState {
    pub gyro: Option<(RawAxes, Axes)>,
    pub accel: Option<(RawAxes, Axes)>,
    pub mode: Option<MpuDeviceMode>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RangefinderState {
    pub range_mm: Option<u16>,
    pub is_ranging: Option<bool>,
    pub timing_budget_ms: Option<u16>,
    pub distance_mode: Option<RangefinderDistanceMode>,
    pub invalid_status: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteReceiverState {
    pub last_key: Option<RemoteButton>,
    pub click_count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RfidState {
    pub card_uid: Option<String>,
    pub card_data: Option<String>,
    pub mode: Option<MddeRfid>,
    pub write_state: Option<(WriteState, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepperState {
    /// Reported `(angle_deg, step_count)`.
    pub angle: Option<(f32, f32)>,
    pub pivot_min: Option<f32>,
    pub pivot_max: Option<f32>,
    pub mode: Option<StepperStateType>,
    pub origin_reported: bool,
    pub origin: Option<f32>,
    pub pivot_point: Option<PivotPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LidarState {
    pub roi_min: Point,
    pub roi_max: Point,
    pub target: Point,
    pub target_reported: bool,
    pub scan_state: ScanState,
    pub scan_time: f32,
    pub max_chunk: i32,
    pub curr_chunk: i32,
    pub chunks: BTreeMap<i32, Vec<RangPoint>>,
    pub points: Vec<RangPoint>,
    /// Incremented whenever `points` changes so canvas caches can detect updates in O(1).
    pub points_revision: u64,
}

impl Default for LidarState {
    fn default() -> Self {
        Self {
            roi_min: Point { x: 0, y: 0 },
            roi_max: Point { x: 0, y: 0 },
            target: Point { x: 0, y: 0 },
            target_reported: false,
            scan_state: ScanState::Idol,
            scan_time: 0.0,
            max_chunk: 0,
            curr_chunk: 0,
            chunks: BTreeMap::new(),
            points: Vec::new(),
            points_revision: 0,
        }
    }
}

impl LidarState {
    pub fn apply(&mut self, event: &LidarEvent) {
        match event {
            LidarEvent::Roi { min, max } => {
                self.roi_min = min.clone();
                self.roi_max = max.clone();
            }
            LidarEvent::Target { point } => {
                self.target = point.clone();
                self.target_reported = true;
            }
            LidarEvent::ScanState { state, scan_time } => {
                // A replayed `Scanning` after rediscovery belongs to the same scan.
                let starting =
                    *state == ScanState::Scanning && self.scan_state != ScanState::Scanning;
                if starting {
                    self.chunks.clear();
                    self.points.clear();
                    self.max_chunk = 0;
                    self.curr_chunk = 0;
                    self.points_revision += 1;
                }
                self.scan_state = *state;
                self.scan_time = *scan_time;
            }
            LidarEvent::PointMap {
                max_chunk,
                curr_chunk,
                map,
            } => {
                if *curr_chunk < 1 {
                    return;
                }
                // Recover if the `ScanState::Scanning` start event was missed: chunk 1
                // is the only protocol-level boundary starting a fresh scan map.
                if *curr_chunk == 1 {
                    self.chunks.clear();
                }
                self.chunks.insert(*curr_chunk, map.clone());
                self.max_chunk = *max_chunk;
                self.curr_chunk = *curr_chunk;
                self.points = self.chunks.values().flatten().cloned().collect();
                self.points_revision += 1;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModuleState {
    Led(LedState),
    Servo(ServoState),
    Button(ButtonState),
    Imu(ImuState),
    Rangefinder(RangefinderState),
    RemoteReceiver(RemoteReceiverState),
    Rfid(RfidState),
    StepperMotor(StepperState),
    Lidar(LidarState),
}

impl ModuleState {
    pub fn from_type(module_type: &ModuleType) -> Option<Self> {
        match module_type {
            ModuleType::Led => Some(Self::Led(LedState::default())),
            ModuleType::Servo => Some(Self::Servo(ServoState::default())),
            ModuleType::Button => Some(Self::Button(ButtonState::default())),
            ModuleType::Imu => Some(Self::Imu(ImuState::default())),
            ModuleType::Rangefinder => Some(Self::Rangefinder(RangefinderState::default())),
            ModuleType::RemoteReceiver => {
                Some(Self::RemoteReceiver(RemoteReceiverState::default()))
            }
            ModuleType::Rfid => Some(Self::Rfid(RfidState::default())),
            ModuleType::StepperMotor => Some(Self::StepperMotor(StepperState::default())),
            ModuleType::Lidar => Some(Self::Lidar(LidarState::default())),
            ModuleType::LedCluster | ModuleType::SysLog | ModuleType::JoyStick => None,
        }
    }
}

/// Registered hardware module entry in [`ModuleRegistry`].
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleEntry {
    pub id: String,
    pub lookup_id: String,
    pub parent_id: Option<String>,
    pub module_type: ModuleType,
    pub state: ModuleState,
    pub last_event_seq: u64,
}

impl ModuleEntry {
    pub fn has_parent(&self) -> bool {
        self.parent_id.is_some()
    }

    pub fn display_name(&self) -> &str {
        if self.lookup_id.trim().is_empty() {
            &self.id
        } else {
            &self.lookup_id
        }
    }
}

/// Resolved child modules of a composite LiDAR module.
#[derive(Debug, Clone, Copy)]
pub struct LidarChildren<'a> {
    pub servo_x: Option<&'a ModuleEntry>,
    pub servo_y: Option<&'a ModuleEntry>,
    pub rangefinder: Option<&'a ModuleEntry>,
}

/// Authoritative device module registry for the active connection.
#[derive(Debug, Default)]
pub struct ModuleRegistry {
    entries: Vec<ModuleEntry>,
    id_to_index: HashMap<String, usize>,
    lookup_to_id: HashMap<String, String>,
    duplicate_lookups: Vec<String>,
    event_seq: u64,
}

impl ModuleRegistry {
    pub fn clear(&mut self) {
        self.entries.clear();
        self.id_to_index.clear();
        self.lookup_to_id.clear();
        self.duplicate_lookups.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[ModuleEntry] {
        &self.entries
    }

    pub fn duplicate_lookups(&self) -> &[String] {
        &self.duplicate_lookups
    }

    pub fn get(&self, id: &str) -> Option<&ModuleEntry> {
        self.id_to_index.get(id).map(|&idx| &self.entries[idx])
    }

    pub fn get_by_lookup(&self, lookup_id: &str) -> Option<&ModuleEntry> {
        self.lookup_to_id.get(lookup_id).and_then(|id| self.get(id))
    }

    pub fn first_lidar(&self) -> Option<&ModuleEntry> {
        self.entries
            .iter()
            .find(|entry| entry.module_type == ModuleType::Lidar)
    }

    /// Resolves LiDAR children by explicit `parent_id == lidar_id` first, falling
    /// back to legacy lookup names (`servo_x`, `servo_y`, `rangefinder`) if a
    /// firmware build omits `parent_id` (`ISS-0045`).
    pub fn resolve_lidar_children(&self, lidar_id: &str) -> LidarChildren<'_> {
        let mut servo_x: Option<&ModuleEntry> = None;
        let mut servo_y: Option<&ModuleEntry> = None;
        let mut unmatched_servos: Vec<&ModuleEntry> = Vec::new();
        let mut rangefinder: Option<&ModuleEntry> = None;

        for entry in &self.entries {
            if entry.parent_id.as_deref() != Some(lidar_id) {
                continue;
            }
            match entry.module_type {
                ModuleType::Servo => {
                    let lower = entry.lookup_id.to_ascii_lowercase();
                    if lower == "servo_x" || lower.ends_with("_x") {
                        servo_x = Some(entry);
                    } else if lower == "servo_y" || lower.ends_with("_y") {
                        servo_y = Some(entry);
                    } else {
                        unmatched_servos.push(entry);
                    }
                }
                ModuleType::Rangefinder if rangefinder.is_none() => {
                    rangefinder = Some(entry);
                }
                _ => {}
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
            servo_x = self
                .get_by_lookup("servo_x")
                .filter(|e| e.module_type == ModuleType::Servo);
        }
        if servo_y.is_none() {
            servo_y = self
                .get_by_lookup("servo_y")
                .filter(|e| e.module_type == ModuleType::Servo);
        }
        if rangefinder.is_none() {
            rangefinder = self
                .get_by_lookup("rangefinder")
                .filter(|e| e.module_type == ModuleType::Rangefinder);
        }

        LidarChildren {
            servo_x,
            servo_y,
            rangefinder,
        }
    }

    /// Registers a module from a `ProtocolMessage::Registration`.
    ///
    /// Rediscovery preserves an existing module's live state if its `module_type`
    /// is unchanged. Duplicate lookup names owned by distinct UUIDs are recorded
    /// in [`Self::duplicate_lookups`].
    pub fn register(&mut self, reg: &Registration) {
        let Some(initial_state) = ModuleState::from_type(&reg.module_type) else {
            return;
        };

        let parent_id = (!reg.parent_id.trim().is_empty()).then(|| reg.parent_id.clone());

        if let Some(&existing_idx) = self.id_to_index.get(&reg.id)
            && self.entries[existing_idx].module_type == reg.module_type
        {
            // Rediscovery: preserve live telemetry state. Backfill parent_id if newly present.
            if self.entries[existing_idx].parent_id.is_none() && parent_id.is_some() {
                self.entries[existing_idx].parent_id = parent_id;
            }
            return;
        }

        let lookup = reg.lool_up_id.clone();
        if !lookup.is_empty()
            && let Some(owner) = self.lookup_to_id.get(&lookup)
            && owner != &reg.id
        {
            log::warn!(
                "Duplicate module lookup name '{}' (existing={}, new={})",
                lookup,
                owner,
                reg.id
            );
            if !self.duplicate_lookups.contains(&lookup) {
                self.duplicate_lookups.push(lookup.clone());
            }
        }

        // Remove stale lookup aliases pointing to this UUID when re-registering with a new kind/name.
        self.lookup_to_id
            .retain(|alias, target_id| target_id != &reg.id || alias == &lookup);
        if !lookup.is_empty() {
            self.lookup_to_id.insert(lookup.clone(), reg.id.clone());
        }

        let entry = ModuleEntry {
            id: reg.id.clone(),
            lookup_id: lookup,
            parent_id,
            module_type: reg.module_type.clone(),
            state: initial_state,
            last_event_seq: 0,
        };

        if let Some(&existing_idx) = self.id_to_index.get(&reg.id) {
            self.entries[existing_idx] = entry;
        } else {
            let idx = self.entries.len();
            self.entries.push(entry);
            self.id_to_index.insert(reg.id.clone(), idx);
        }
    }

    /// Applies a `ProtocolMessage::ModuleEvent` to the matching registered module.
    pub fn apply_event(&mut self, pkg: &EventPackage) {
        if matches!(pkg.event, ModuleEvent::SysLog(_)) {
            return;
        }
        let Some(&idx) = self.id_to_index.get(&pkg.id) else {
            log::warn!("Module event received for unregistered ID '{}'", pkg.id);
            return;
        };

        self.event_seq += 1;
        let seq = self.event_seq;
        let entry = &mut self.entries[idx];

        let matched = match (&mut entry.state, &pkg.event) {
            (ModuleState::Led(s), ModuleEvent::Led(ev)) => {
                match ev {
                    LedEvent::Brightness { level } => s.brightness = Some(*level),
                }
                true
            }
            (ModuleState::Servo(s), ModuleEvent::Servo(ev)) => {
                match ev {
                    ServoEvent::GetAngle { angle } => s.angle = Some(*angle),
                    ServoEvent::GetMinPivot { min_pivot } => s.min_pivot = Some(*min_pivot),
                    ServoEvent::GetMaxPivot { max_pivot } => s.max_pivot = Some(*max_pivot),
                    ServoEvent::GetOffset { angle } => s.offset = Some(*angle),
                }
                true
            }
            (ModuleState::Button(s), ModuleEvent::Button(ev)) => {
                match ev {
                    ButtonEvent::Ckick {} => s.click_count += 1,
                }
                true
            }
            (ModuleState::Imu(s), ModuleEvent::Imu(ev)) => {
                match ev {
                    ImuEvent::Gyro { raw_axes, axes } => s.gyro = Some((*raw_axes, *axes)),
                    ImuEvent::Accel { raw_axes, axes } => s.accel = Some((*raw_axes, *axes)),
                    ImuEvent::Mode { mode } => s.mode = Some(*mode),
                }
                true
            }
            (ModuleState::Rangefinder(s), ModuleEvent::Rangefinder(ev)) => {
                match ev {
                    RangefinderEvent::Range { millimeters } => s.range_mm = Some(*millimeters),
                    RangefinderEvent::RangingState { is_ranging } => {
                        s.is_ranging = Some(*is_ranging)
                    }
                    RangefinderEvent::TimingBudget { milliseconds } => {
                        s.timing_budget_ms = Some(*milliseconds)
                    }
                    RangefinderEvent::DistanceMode { mode } => s.distance_mode = Some(mode.clone()),
                    RangefinderEvent::InvalidMeasurement { status } => {
                        s.invalid_status = Some(status.clone())
                    }
                }
                true
            }
            (ModuleState::RemoteReceiver(s), ModuleEvent::RemoteReceiver(ev)) => {
                match ev {
                    RemoteButtonEvent::Click { key } => {
                        s.last_key = Some(*key);
                        s.click_count += 1;
                    }
                }
                true
            }
            (ModuleState::Rfid(s), ModuleEvent::Rfid(ev)) => {
                match ev {
                    RfidEvent::GetCard {
                        card_uid,
                        card_data,
                    } => {
                        s.card_uid = Some(card_uid.clone());
                        s.card_data = Some(card_data.clone());
                    }
                    RfidEvent::GetMode { mode } => s.mode = Some(*mode),
                    RfidEvent::GetWriteState { state, info } => {
                        s.write_state = Some((*state, info.clone()))
                    }
                }
                true
            }
            (ModuleState::StepperMotor(s), ModuleEvent::StepperMotor(ev)) => {
                match ev {
                    StepperMotorEvent::GetAngle { angle, step } => s.angle = Some((*angle, *step)),
                    StepperMotorEvent::GetPivotMin { pivot_min } => s.pivot_min = Some(*pivot_min),
                    StepperMotorEvent::GetPivotMax { pivot_max } => s.pivot_max = Some(*pivot_max),
                    StepperMotorEvent::GetMode { mode } => s.mode = Some(*mode),
                    StepperMotorEvent::GetOrigin { origin } => {
                        s.origin_reported = true;
                        s.origin = *origin;
                    }
                    StepperMotorEvent::GetPivotPoint { pivot_point } => {
                        s.pivot_point = Some(*pivot_point)
                    }
                }
                true
            }
            (ModuleState::Lidar(s), ModuleEvent::Lidar(ev)) => {
                s.apply(ev);
                true
            }
            _ => false,
        };

        if matched {
            entry.last_event_seq = seq;
        } else {
            log::warn!(
                "Module event kind mismatch for '{}' (registered as {:?})",
                pkg.id,
                entry.module_type
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg(id: &str, module_type: ModuleType, lookup: &str, parent: &str) -> Registration {
        Registration {
            id: id.into(),
            module_type,
            lool_up_id: lookup.into(),
            parent_id: parent.into(),
        }
    }

    #[test]
    fn rediscovery_preserves_existing_module_state_and_records_duplicates() {
        let mut registry = ModuleRegistry::default();
        registry.register(&reg("u1", ModuleType::Led, "led1", ""));
        registry.apply_event(&EventPackage {
            id: "u1".into(),
            event: ModuleEvent::Led(LedEvent::Brightness { level: 64 }),
        });

        // Rediscover u1 — brightness must remain 64.
        registry.register(&reg("u1", ModuleType::Led, "led1", ""));
        let ModuleState::Led(led) = &registry.get("u1").unwrap().state else {
            panic!("expected led");
        };
        assert_eq!(led.brightness, Some(64));

        // Duplicate lookup name on a different UUID is recorded.
        registry.register(&reg("u2", ModuleType::Led, "led1", ""));
        assert_eq!(registry.duplicate_lookups(), &["led1".to_string()]);
    }

    #[test]
    fn lidar_chunk_accumulation_resets_on_chunk_one_and_new_scan_start() {
        let mut registry = ModuleRegistry::default();
        registry.register(&reg("l1", ModuleType::Lidar, "lidar", ""));

        registry.apply_event(&EventPackage {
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
        registry.apply_event(&EventPackage {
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
        // Replayed Scanning while already Scanning must NOT clear chunks.
        registry.apply_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::ScanState {
                state: ScanState::Scanning,
                scan_time: 0.0,
            }),
        });
        // Wait: state transitioned from Idol -> Scanning so starting==true cleared it.
        // Push chunks during active scan, then replay Scanning:
        registry.apply_event(&EventPackage {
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
        registry.apply_event(&EventPackage {
            id: "l1".into(),
            event: ModuleEvent::Lidar(LidarEvent::ScanState {
                state: ScanState::Scanning,
                scan_time: 0.4,
            }),
        });
        let ModuleState::Lidar(lidar) = &registry.get("l1").unwrap().state else {
            panic!("expected lidar");
        };
        assert_eq!(lidar.points.len(), 1);
        assert_eq!(lidar.points[0].distant, 900);

        // New chunk 1 replaces previous scan points cleanly.
        registry.apply_event(&EventPackage {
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
        let ModuleState::Lidar(lidar) = &registry.get("l1").unwrap().state else {
            panic!("expected lidar");
        };
        assert_eq!(lidar.points.len(), 1);
        assert_eq!(lidar.points[0].distant, 0);
    }

    #[test]
    fn lidar_child_resolution_prefers_parent_id_and_falls_back_to_lookup() {
        let mut registry = ModuleRegistry::default();
        registry.register(&reg("lidar-a", ModuleType::Lidar, "lidar_primary", ""));
        registry.register(&reg("sx-custom", ModuleType::Servo, "pan_x", "lidar-a"));
        registry.register(&reg("sy-custom", ModuleType::Servo, "tilt_y", "lidar-a"));
        registry.register(&reg("rf-custom", ModuleType::Rangefinder, "tof", "lidar-a"));

        let children = registry.resolve_lidar_children("lidar-a");
        assert_eq!(children.servo_x.map(|e| e.id.as_str()), Some("sx-custom"));
        assert_eq!(children.servo_y.map(|e| e.id.as_str()), Some("sy-custom"));
        assert_eq!(
            children.rangefinder.map(|e| e.id.as_str()),
            Some("rf-custom")
        );

        // Fallback when parent_id is empty:
        let mut legacy = ModuleRegistry::default();
        legacy.register(&reg("lidar-b", ModuleType::Lidar, "lidar", ""));
        legacy.register(&reg("s1", ModuleType::Servo, "servo_x", ""));
        legacy.register(&reg("s2", ModuleType::Servo, "servo_y", ""));
        legacy.register(&reg("r1", ModuleType::Rangefinder, "rangefinder", ""));
        let fallback = legacy.resolve_lidar_children("lidar-b");
        assert_eq!(fallback.servo_x.map(|e| e.id.as_str()), Some("s1"));
        assert_eq!(fallback.servo_y.map(|e| e.id.as_str()), Some("s2"));
        assert_eq!(fallback.rangefinder.map(|e| e.id.as_str()), Some("r1"));
    }
}
