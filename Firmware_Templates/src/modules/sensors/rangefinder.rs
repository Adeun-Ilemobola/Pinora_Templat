use crate::core::hardware::{now_us, RangefinderI2c};
use crate::core::module::{Module, ModuleCore, ModuleError};
use crate::core::transport::emitter::{EmitterError, TransportEmitter};
use crate::utilities::rate_limit::{with_suppressed, Admission, RateLimiter};
use pinora_protocol::{
    command::ModuleCommand,
    global_definitions::ModuleType,
    module_event::{LogPriority, ModuleEvent, SysLogEvent},
};
use vl53l1x_uld::{DistanceMode, IOVoltage, RangeStatus, DEFAULT_ADDRESS, VL53L1X};

pub use pinora_protocol::module::range_finder::{
    RangefinderCommandPayload, RangefinderDistanceMode, RangefinderEvent,
};
pub struct Rangefinder<'d> {
    pub core: ModuleCore,
    pub sensor: VL53L1X<RangefinderI2c<'d>>,

    pub range_mm: u16,
    pub is_ranging: bool,
    pub timing_budget_ms: u16,
    pub distance_mode: DistanceMode,
    /// At most one "Failed to update range" SysLog per second (Phase 2B,
    /// PIN-TPL-010); before, one was sent on every failed tick.
    pub error_limit: RateLimiter,
}

impl<'d> Rangefinder<'d> {
    pub fn new(
        rangefinder_i2c: RangefinderI2c<'d>,
        manual_id: String,
        cluster_id: Option<String>,
        sender: TransportEmitter,
    ) -> anyhow::Result<Rangefinder<'d>> {
        let mut sensor = VL53L1X::new(rangefinder_i2c, DEFAULT_ADDRESS);

        let sensor_id = sensor
            .get_sensor_id()
            .map_err(|error| anyhow::anyhow!("Failed to read VL53L1X sensor ID: {error:?}"))?;

        if sensor_id != 0xEACC {
            anyhow::bail!("Unexpected VL53L1X sensor ID: 0x{sensor_id:04X}");
        }

        sensor
            .init(IOVoltage::Volt2_8)
            .map_err(|error| anyhow::anyhow!("VL53L1X initialization failed: {error:?}"))?;

        sensor
            .set_distance_mode(DistanceMode::Long)
            .map_err(|error| anyhow::anyhow!("Failed to set VL53L1X distance mode: {error:?}"))?;

        sensor
            .set_timing_budget_ms(33)
            .map_err(|error| anyhow::anyhow!("Failed to set VL53L1X timing budget: {error:?}"))?;

        sensor
            .set_inter_measurement_period_ms(33)
            .map_err(|error| {
                anyhow::anyhow!("Failed to set VL53L1X inter-measurement period: {error:?}")
            })?;

        let rangefinder = Self {
            core: ModuleCore::new(ModuleType::Rangefinder, &manual_id, cluster_id, sender),
            sensor,
            range_mm: 0,
            is_ranging: false,
            timing_budget_ms: 33,
            distance_mode: DistanceMode::Long,
            error_limit: RateLimiter::per_second(1),
        };

        Ok(rangefinder)
    }

    pub fn start_ranging(&mut self) -> anyhow::Result<()> {
        if self.is_ranging {
            return Ok(());
        }

        self.sensor
            .start_ranging()
            .map_err(|error| anyhow::anyhow!("Failed to start VL53L1X ranging: {error:?}"))?;

        self.is_ranging = true;

        self.emit(ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
            is_ranging: self.is_ranging,
        }));

        Ok(())
    }

    pub fn stop_ranging(&mut self) -> anyhow::Result<()> {
        if !self.is_ranging {
            return Ok(());
        }

        self.sensor
            .stop_ranging()
            .map_err(|error| anyhow::anyhow!("Failed to stop VL53L1X ranging: {error:?}"))?;

        self.is_ranging = false;

        self.emit(ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
            is_ranging: self.is_ranging,
        }));

        Ok(())
    }

    pub fn update_range(&mut self) -> Result<(), ModuleError> {
        let ready = match self.sensor.is_data_ready() {
            Ok(ready) => ready,
            Err(error) => {
                self.report_failure("VL53L1X data-ready check failed", format!("{error:?}"));
                return Err(ModuleError::OperationFailed);
            }
        };

        if !ready {
            return Err(ModuleError::SensorNotReady);
        }

        let status = match self.sensor.get_range_status() {
            Ok(status) => status,
            Err(error) => {
                self.report_failure("VL53L1X range-status read failed", format!("{error:?}"));
                return Err(ModuleError::OperationFailed);
            }
        };

        let distance = match self.sensor.get_distance() {
            Ok(distance) => distance,
            Err(error) => {
                self.report_failure("VL53L1X distance read failed", format!("{error:?}"));
                return Err(ModuleError::OperationFailed);
            }
        };

        if let Err(error) = self.sensor.clear_interrupt() {
            self.report_failure("VL53L1X interrupt clear failed", format!("{error:?}"));
            return Err(ModuleError::OperationFailed);
        }

        if status != RangeStatus::Valid {
            // Normal when nothing is in range, so an event rather than an error log.
            self.emit(ModuleEvent::Rangefinder(
                RangefinderEvent::InvalidMeasurement {
                    status: format!("{status:?}"),
                },
            ));
            return Err(ModuleError::InvalidReading);
        }
        self.range_mm = distance;

        Ok(())
    }

    pub fn range(&self) -> u16 {
        self.range_mm
    }

    pub fn timing_budget_ms(&self) -> u16 {
        self.timing_budget_ms
    }

    /// At most one failure SysLog per second: a broken bus fails on every tick.
    fn report_failure(&mut self, text: &str, raw_err: String) {
        if let Admission::Admit { suppressed } = self.error_limit.admit(now_us()) {
            self.emit(ModuleEvent::SysLog(SysLogEvent {
                text: with_suppressed(text, suppressed),
                raw_err: Some(raw_err),
                priority: LogPriority::Critical,
            }));
        }
    }
}

impl<'d> Module for Rangefinder<'d> {
    fn tick(&mut self) -> Result<(), ModuleError> {
        if !self.is_ranging {
            return Ok(());
        }
        match self.update_range() {
            Ok(()) => {
                self.emit(ModuleEvent::Rangefinder(RangefinderEvent::Range {
                    millimeters: self.range(),
                }));
                Ok(())
            }
            // Between measurements, invalid readings, and rate-limited I2C failures are
            // already reported above so `TickErrorReporter` does not double-log them.
            Err(
                ModuleError::SensorNotReady
                | ModuleError::InvalidReading
                | ModuleError::OperationFailed,
            ) => Ok(()),
        }
    }
    fn core(&self) -> &ModuleCore {
        &self.core
    }
    fn first_emit(&mut self) -> Result<(), EmitterError> {
        self.emit(ModuleEvent::Rangefinder(RangefinderEvent::TimingBudget {
            milliseconds: self.timing_budget_ms,
        }));
        self.emit(ModuleEvent::Rangefinder(RangefinderEvent::DistanceMode {
            mode: match self.distance_mode {
                DistanceMode::Short => RangefinderDistanceMode::Short,
                DistanceMode::Long => RangefinderDistanceMode::Long,
            },
        }));
        self.emit(ModuleEvent::Rangefinder(RangefinderEvent::RangingState {
            is_ranging: self.is_ranging,
        }));
        Ok(())
    }

    fn handle_command(&mut self, command: &ModuleCommand) -> anyhow::Result<()> {
        let ModuleCommand::Rangefinder(command) = command else {
            return Ok(());
        };

        match command {
            RangefinderCommandPayload::StartRanging => {
                self.start_ranging()?;
            }

            RangefinderCommandPayload::StopRanging => {
                self.stop_ranging()?;
            }

            RangefinderCommandPayload::SetTimingBudget { milliseconds } => {
                self.sensor
                    .set_timing_budget_ms(*milliseconds)
                    .map_err(|error| anyhow::anyhow!("Failed to set timing budget: {error:?}"))?;
                self.sensor
                    .set_inter_measurement_period_ms(*milliseconds)
                    .map_err(|error| {
                        anyhow::anyhow!("Failed to set inter-measurement period: {error:?}")
                    })?;

                self.timing_budget_ms = *milliseconds;

                self.emit(ModuleEvent::Rangefinder(RangefinderEvent::TimingBudget {
                    milliseconds: *milliseconds,
                }));
            }

            RangefinderCommandPayload::SetDistanceMode { mode } => {
                let sensor_mode = match mode {
                    RangefinderDistanceMode::Short => DistanceMode::Short,
                    RangefinderDistanceMode::Long => DistanceMode::Long,
                };

                self.sensor
                    .set_distance_mode(sensor_mode)
                    .map_err(|error| anyhow::anyhow!("Failed to set distance mode: {error:?}"))?;

                self.distance_mode = sensor_mode;

                self.emit(ModuleEvent::Rangefinder(RangefinderEvent::DistanceMode {
                    mode: mode.to_owned(),
                }));
            }
        }

        Ok(())
    }
}
