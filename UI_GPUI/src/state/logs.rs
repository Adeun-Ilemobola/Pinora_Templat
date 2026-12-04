//! Bounded protocol log history (`5,000` entries), cached summaries/search
//! haystacks, JSON export, and bounded raw device console history.

use std::collections::VecDeque;
use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use pinora_protocol::{
    AuthMessage, ButtonEvent, ImuEvent, LedEvent, LidarEvent, LogPriority, ModuleEvent,
    ProtocolMessage, RangefinderEvent, RemoteButtonEvent, RfidEvent, ServoEvent, StepperMotorEvent,
};
use serde::Serialize;

/// Maximum protocol log messages retained in memory before rolling over.
pub const LOG_CAPACITY: usize = 5_000;

/// Maximum raw device console lines retained in memory before rolling over.
pub const CONSOLE_CAPACITY: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogCategory {
    #[default]
    All,
    Registration,
    SystemLogs,
    SystemTelemetry,
    ModuleEvents,
}

impl LogCategory {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Registration,
        Self::SystemLogs,
        Self::SystemTelemetry,
        Self::ModuleEvents,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All logs",
            Self::Registration => "Registration events",
            Self::SystemLogs => "System logs",
            Self::SystemTelemetry => "System telemetry",
            Self::ModuleEvents => "Module events",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriorityFilter {
    #[default]
    All,
    Low,
    Medium,
    High,
    Critical,
}

impl PriorityFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Critical,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All priorities",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }

    pub fn matches(self, priority: Option<LogPriority>) -> bool {
        match self {
            Self::All => true,
            Self::Low => priority == Some(LogPriority::Low),
            Self::Medium => priority == Some(LogPriority::Medium),
            Self::High => priority == Some(LogPriority::High),
            Self::Critical => priority == Some(LogPriority::Critical),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogFilters {
    pub category: LogCategory,
    pub priority: PriorityFilter,
    pub search: String,
}

impl LogFilters {
    pub fn is_default(&self) -> bool {
        self.category == LogCategory::All
            && self.priority == PriorityFilter::All
            && self.search.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSummary {
    pub category: LogCategory,
    pub variant: String,
    pub source: String,
    pub text: String,
    pub priority: Option<LogPriority>,
}

/// One protocol message received from the ESP32 with precomputed display summary
/// and lowercase search text so filtering stays O(n) without re-serializing.
#[derive(Debug, Clone)]
pub struct LogRecord {
    pub receipt_id: u64,
    pub received_at_ms: i64,
    pub message: Arc<ProtocolMessage>,
    pub summary: LogSummary,
    search_haystack: String,
}

impl LogRecord {
    pub fn matches(&self, filters: &LogFilters) -> bool {
        if filters.category != LogCategory::All && self.summary.category != filters.category {
            return false;
        }
        if !filters.priority.matches(self.summary.priority) {
            return false;
        }
        let query = filters.search.trim();
        if query.is_empty() {
            return true;
        }
        self.search_haystack.contains(&query.to_lowercase())
    }

    /// Formats the receipt timestamp as local `HH:MM:SS` for table rows.
    pub fn formatted_time(&self) -> String {
        DateTime::<Utc>::from_timestamp_millis(self.received_at_ms)
            .map(|dt| {
                dt.with_timezone(&chrono::Local)
                    .format("%H:%M:%S")
                    .to_string()
            })
            .unwrap_or_else(|| "--:--:--".into())
    }

    /// Formats the raw wire JSON for expanded inspection.
    pub fn pretty_json(&self) -> String {
        serde_json::to_string_pretty(self.message.as_ref())
            .unwrap_or_else(|err| format!("{{\"error\": \"{err}\"}}"))
    }
}

/// Summarizes any [`ProtocolMessage`] for log display. Never panics.
pub fn describe_message(message: &ProtocolMessage) -> LogSummary {
    match message {
        ProtocolMessage::Registration(reg) => {
            let module_type = format!("{:?}", reg.module_type);
            let display_name = if reg.lool_up_id.is_empty() {
                &reg.id
            } else {
                &reg.lool_up_id
            };
            LogSummary {
                category: LogCategory::Registration,
                variant: module_type.clone(),
                source: reg.id.clone(),
                text: format!("Registered {module_type} · {display_name}"),
                priority: None,
            }
        }
        ProtocolMessage::System(info) => LogSummary {
            category: LogCategory::SystemTelemetry,
            variant: "System".into(),
            source: "Device".into(),
            text: format!(
                "System snapshot · ESP-IDF {} · Free heap {}",
                info.esp_idf_version, info.current_free_heap
            ),
            priority: None,
        },
        ProtocolMessage::Auth(auth) => {
            let variant = match auth {
                AuthMessage::Challenge { .. } => "Challenge",
                AuthMessage::Result { .. } => "Result",
                AuthMessage::Unprovisioned { .. } => "Unprovisioned",
                AuthMessage::Key { .. } => "Key",
                AuthMessage::KeyCleared { .. } => "KeyCleared",
            };
            LogSummary {
                category: LogCategory::SystemLogs,
                variant: "Auth".into(),
                source: "Auth".into(),
                text: format!("Auth · {variant}"),
                priority: None,
            }
        }
        ProtocolMessage::ModuleEvent(pkg) => match &pkg.event {
            ModuleEvent::SysLog(sys) => LogSummary {
                category: LogCategory::SystemLogs,
                variant: "SysLog".into(),
                source: pkg.id.clone(),
                text: sys.text.clone(),
                priority: Some(sys.priority),
            },
            other => {
                let (kind, variant) = describe_module_event(other);
                LogSummary {
                    category: LogCategory::ModuleEvents,
                    variant: kind.into(),
                    source: pkg.id.clone(),
                    text: format!("{kind} · {variant}"),
                    priority: None,
                }
            }
        },
    }
}

fn describe_module_event(event: &ModuleEvent) -> (&'static str, &'static str) {
    match event {
        ModuleEvent::Led(ev) => (
            "Led",
            match ev {
                LedEvent::Brightness { .. } => "Brightness",
            },
        ),
        ModuleEvent::Servo(ev) => (
            "Servo",
            match ev {
                ServoEvent::GetAngle { .. } => "GetAngle",
                ServoEvent::GetMinPivot { .. } => "GetMinPivot",
                ServoEvent::GetMaxPivot { .. } => "GetMaxPivot",
                ServoEvent::GetOffset { .. } => "GetOffset",
            },
        ),
        ModuleEvent::Lidar(ev) => (
            "Lidar",
            match ev {
                LidarEvent::Roi { .. } => "Roi",
                LidarEvent::PointMap { .. } => "PointMap",
                LidarEvent::Target { .. } => "Target",
                LidarEvent::ScanState { .. } => "ScanState",
            },
        ),
        ModuleEvent::Button(ev) => (
            "Button",
            match ev {
                ButtonEvent::Ckick {} => "Ckick",
            },
        ),
        ModuleEvent::Rangefinder(ev) => (
            "Rangefinder",
            match ev {
                RangefinderEvent::Range { .. } => "Range",
                RangefinderEvent::RangingState { .. } => "RangingState",
                RangefinderEvent::TimingBudget { .. } => "TimingBudget",
                RangefinderEvent::DistanceMode { .. } => "DistanceMode",
                RangefinderEvent::InvalidMeasurement { .. } => "InvalidMeasurement",
            },
        ),
        ModuleEvent::StepperMotor(ev) => (
            "StepperMotor",
            match ev {
                StepperMotorEvent::GetAngle { .. } => "GetAngle",
                StepperMotorEvent::GetPivotMin { .. } => "GetPivotMin",
                StepperMotorEvent::GetPivotMax { .. } => "GetPivotMax",
                StepperMotorEvent::GetMode { .. } => "GetMode",
                StepperMotorEvent::GetOrigin { .. } => "GetOrigin",
                StepperMotorEvent::GetPivotPoint { .. } => "GetPivotPoint",
            },
        ),
        ModuleEvent::Imu(ev) => (
            "Imu",
            match ev {
                ImuEvent::Gyro { .. } => "Gyro",
                ImuEvent::Accel { .. } => "Accel",
                ImuEvent::Mode { .. } => "Mode",
            },
        ),
        ModuleEvent::Rfid(ev) => (
            "Rfid",
            match ev {
                RfidEvent::GetCard { .. } => "GetCard",
                RfidEvent::GetMode { .. } => "GetMode",
                RfidEvent::GetWriteState { .. } => "GetWriteState",
            },
        ),
        ModuleEvent::RemoteReceiver(ev) => (
            "RemoteReceiver",
            match ev {
                RemoteButtonEvent::Click { .. } => "Click",
            },
        ),
        ModuleEvent::SysLog(_) => ("SysLog", "SysLog"),
    }
}

/// Bounded ring buffer of received protocol messages.
#[derive(Debug)]
pub struct LogHistory {
    entries: VecDeque<LogRecord>,
    capacity: usize,
    next_receipt_id: u64,
    total_received: u64,
}

impl Default for LogHistory {
    fn default() -> Self {
        Self::with_capacity(LOG_CAPACITY)
    }
}

impl LogHistory {
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            entries: VecDeque::with_capacity(cap.min(1024)),
            capacity: cap,
            next_receipt_id: 1,
            total_received: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_received(&self) -> u64 {
        self.total_received
    }

    pub fn push(&mut self, message: ProtocolMessage) -> u64 {
        self.push_at(message, Utc::now().timestamp_millis())
    }

    pub fn push_at(&mut self, message: ProtocolMessage, received_at_ms: i64) -> u64 {
        let receipt_id = self.next_receipt_id;
        self.next_receipt_id += 1;
        self.total_received += 1;

        let summary = describe_message(&message);
        let raw_json = serde_json::to_string(&message).unwrap_or_default();
        let search_haystack = format!(
            "{} {} {} {}",
            summary.category.label(),
            summary.source,
            summary.text,
            raw_json
        )
        .to_lowercase();

        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(LogRecord {
            receipt_id,
            received_at_ms,
            message: Arc::new(message),
            summary,
            search_haystack,
        });
        receipt_id
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn records(&self) -> &VecDeque<LogRecord> {
        &self.entries
    }

    /// Returns matching records in newest-first order (matching legacy `LogViewer`).
    pub fn filtered_newest_first<'a>(&'a self, filters: &LogFilters) -> Vec<&'a LogRecord> {
        self.entries
            .iter()
            .rev()
            .filter(|rec| rec.matches(filters))
            .collect()
    }

    /// Exports the retained history in the exact legacy JSON format:
    /// `[{"received": "<ISO-8601 UTC>", "message": <ProtocolMessage>}, ...]`.
    pub fn export_json(&self) -> Result<String, String> {
        self.export_snapshot().to_json()
    }

    pub(crate) fn export_snapshot(&self) -> LogExport {
        LogExport(
            self.entries
                .iter()
                .map(|record| (record.received_at_ms, Arc::clone(&record.message)))
                .collect(),
        )
    }
}

/// A point-in-time history view that can be encoded on a background worker.
pub(crate) struct LogExport(Vec<(i64, Arc<ProtocolMessage>)>);

impl LogExport {
    pub(crate) fn to_json(&self) -> Result<String, String> {
        #[derive(Serialize)]
        struct ExportRow<'a> {
            received: Option<String>,
            message: &'a ProtocolMessage,
        }

        let rows: Vec<ExportRow<'_>> = self
            .0
            .iter()
            .map(|(received_at, message)| ExportRow {
                received: DateTime::<Utc>::from_timestamp_millis(*received_at)
                    .map(|dt| dt.to_rfc3339_opts(SecondsFormat::Millis, true)),
                message,
            })
            .collect();

        serde_json::to_string_pretty(&rows).map_err(|err| err.to_string())
    }
}

/// One non-protocol device console line received over USB serial / Bluetooth SPP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleRecord {
    pub seq: u64,
    pub received_at_ms: i64,
    pub line: String,
}

impl ConsoleRecord {
    pub fn formatted_time(&self) -> String {
        DateTime::<Utc>::from_timestamp_millis(self.received_at_ms)
            .map(|dt| {
                dt.with_timezone(&chrono::Local)
                    .format("%H:%M:%S")
                    .to_string()
            })
            .unwrap_or_else(|| "--:--:--".into())
    }
}

/// Bounded ring buffer of raw non-protocol device console lines (`espConsole`).
#[derive(Debug)]
pub struct ConsoleHistory {
    entries: VecDeque<ConsoleRecord>,
    capacity: usize,
    next_seq: u64,
}

impl Default for ConsoleHistory {
    fn default() -> Self {
        Self::with_capacity(CONSOLE_CAPACITY)
    }
}

impl ConsoleHistory {
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            entries: VecDeque::with_capacity(cap.min(512)),
            capacity: cap,
            next_seq: 1,
        }
    }

    pub fn push(&mut self, line: String) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(ConsoleRecord {
            seq,
            received_at_ms: Utc::now().timestamp_millis(),
            line,
        });
        seq
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn records(&self) -> &VecDeque<ConsoleRecord> {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinora_protocol::{EventPackage, ModuleType, Registration, SysLogEvent, SystemInfo};

    fn sample_syslog(text: &str, priority: LogPriority) -> ProtocolMessage {
        ProtocolMessage::ModuleEvent(EventPackage {
            id: "log".into(),
            event: ModuleEvent::SysLog(SysLogEvent {
                text: text.into(),
                raw_err: None,
                priority,
            }),
        })
    }

    #[test]
    fn bounded_history_rolls_over_with_monotonic_receipt_ids() {
        let mut history = LogHistory::with_capacity(5);
        for i in 0..12 {
            let id = history.push(sample_syslog(&format!("msg-{i}"), LogPriority::Low));
            assert_eq!(id, (i + 1) as u64);
        }
        assert_eq!(history.len(), 5);
        assert_eq!(history.total_received(), 12);
        let ids: Vec<u64> = history.records().iter().map(|r| r.receipt_id).collect();
        assert_eq!(ids, vec![8, 9, 10, 11, 12]);
    }

    #[test]
    fn filtering_matches_category_priority_and_case_insensitive_search() {
        let mut history = LogHistory::default();
        history.push(ProtocolMessage::Registration(Registration {
            id: "led-1".into(),
            module_type: ModuleType::Led,
            lool_up_id: "status_led".into(),
            parent_id: String::new(),
        }));
        history.push(sample_syslog("Overheat detected", LogPriority::Critical));
        history.push(ProtocolMessage::System(SystemInfo {
            protocol_version: 2,
            esp_idf_version: "v5.5.3".into(),
            total_heap: "300 KiB".into(),
            current_free_heap: "210 KiB".into(),
            lowest_free_heap: "190 KiB".into(),
            largest_allocation: "100 KiB".into(),
            maximum_app_slot: "3 MiB".into(),
            flash: "4 MiB".into(),
        }));

        let crit = history.filtered_newest_first(&LogFilters {
            category: LogCategory::SystemLogs,
            priority: PriorityFilter::Critical,
            search: "overheat".into(),
        });
        assert_eq!(crit.len(), 1);
        assert_eq!(crit[0].summary.text, "Overheat detected");

        let reg = history.filtered_newest_first(&LogFilters {
            category: LogCategory::Registration,
            priority: PriorityFilter::All,
            search: "STATUS_LED".into(),
        });
        assert_eq!(reg.len(), 1);
        assert_eq!(reg[0].summary.text, "Registered Led · status_led");
    }

    #[test]
    fn export_json_preserves_legacy_received_and_message_schema() {
        let mut history = LogHistory::default();
        history.push_at(
            sample_syslog("boot ok", LogPriority::Medium),
            1_700_000_000_000,
        );
        let exported = history.export_json().expect("export");
        let parsed: serde_json::Value = serde_json::from_str(&exported).expect("json");
        let arr = parsed.as_array().expect("array");
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["received"], "2023-11-14T22:13:20.000Z");
        assert_eq!(arr[0]["message"]["ModuleEvent"]["id"], "log");
    }
}
