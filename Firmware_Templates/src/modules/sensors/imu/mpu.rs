use crate::{
    core::{
        hardware::{now_us, SharedI2cDevice},
        module::{Module, ModuleCore, ModuleError},
        transport::emitter::{EmitterError, TransportEmitter},
    },
    modules::sensors::imu::types::{
        Axes, ImuError, ImuEvent, ImuModel, Mpu, MpuDevice, MpuDeviceErr, MpuDeviceMode, RawAxes,
        ACCEL_SENSITIVITY, ACCEL_XOUT_H, GYRO_SENSITIVITY, GYRO_XOUT_H,
    },
    utilities::rate_limit::{Admission, RateLimiter},
};
use embedded_hal::i2c::I2c;
use esp_idf_svc::hal::i2c::I2cError;
use pinora_protocol::{
    command::ModuleCommand,
    global_definitions::ModuleType,
    module_event::{EventPackage, LogPriority, ModuleEvent, SysLogEvent},
    registration::ProtocolMessage,
};

/// Most samples per second sent for each of the gyro and accel streams. Before Phase 2B
/// the IMU emitted on every tick whose reading changed, which for a noisy sensor is
/// every tick (PIN-TPL-010).
const IMU_SAMPLES_PER_SECOND: u32 = 20;

impl<'d> Mpu<'d> {
    pub fn identify(
        mut i2c_bus: SharedI2cDevice<'d>,
        device_address: u8,
    ) -> Result<Mpu<'d>, ImuError<I2cError>> {
        let mut buffer = [0; 1];
        i2c_bus.write_read(device_address, &[0x75], &mut buffer)?;

        match buffer[0] {
            0x70 => Ok(Self {
                i2c: i2c_bus,
                model: ImuModel::Mpu6500,
                device_address: device_address,
            }),

            0x71 => Ok(Self {
                i2c: i2c_bus,
                model: ImuModel::Mpu9250,
                device_address: device_address,
            }),

            0x73 => Ok(Self {
                i2c: i2c_bus,
                model: ImuModel::Mpu9255,
                device_address: device_address,
            }),
            _ => Err(ImuError::UnknownDevice(buffer[0])),
        }
    }
}

impl<'d> MpuDevice<'d> {
    pub fn new(
        i2c: SharedI2cDevice<'d>,
        device_address: u8,
        sender: TransportEmitter,
        core_id: &str,
        parent_id: Option<String>,
    ) -> Result<MpuDevice<'d>, MpuDeviceErr> {
        // Allocate the runtime UUID first so identification failures have a source.
        let core = ModuleCore::new(ModuleType::Imu, core_id, parent_id, sender.clone());
        let new_mpi = Mpu::identify(i2c, device_address).map_err(|err| {
            let err_data = MpuDeviceErr::InitI2c {
                info: Some(String::from("Failed during MPU identification")),
                i2c_err: format!("{:?}", err),
            };

            sender.any(ProtocolMessage::ModuleEvent(EventPackage {
                id: core.id.clone(),
                event: ModuleEvent::SysLog(SysLogEvent {
                    priority: LogPriority::Critical,
                    text: "MPU identification failed".to_string(),
                    raw_err: Some(format!("{:?}", err_data)),
                }),
            }));

            err_data
        })?;

        let zero_axes = Axes {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let imu = MpuDevice {
            mpu: new_mpi,
            core,
            mode: MpuDeviceMode::Collecting,
            point_count: 0,
            point_count_max: 200,

            accel_raw: RawAxes { x: 0, z: 0, y: 0 },
            accel: zero_axes,
            bias_accel: zero_axes,
            bias_sum_accel: zero_axes,

            gyro: zero_axes,
            gyro_raw: RawAxes { x: 0, z: 0, y: 0 },
            bias_gyro: zero_axes,
            bias_sum_gyro: zero_axes,

            gyro_limit: RateLimiter::per_second(IMU_SAMPLES_PER_SECOND),
            accel_limit: RateLimiter::per_second(IMU_SAMPLES_PER_SECOND),
            gyro_dirty: false,
            accel_dirty: false,
        };

        Ok(imu)
    }
    pub fn raw_gyro(&mut self) -> Result<RawAxes, ImuError<I2cError>> {
        let mut bytes = [0_u8; 6];

        self.mpu
            .i2c
            .write_read(self.mpu.device_address, &[GYRO_XOUT_H], &mut bytes)?;

        let x = i16::from_be_bytes([bytes[0], bytes[1]]);
        let y = i16::from_be_bytes([bytes[2], bytes[3]]);
        let z = i16::from_be_bytes([bytes[4], bytes[5]]);

        Ok(RawAxes { x, y, z })
    }
    pub fn raw_accel(&mut self) -> Result<RawAxes, ImuError<I2cError>> {
        let mut bytes = [0_u8; 6];

        self.mpu
            .i2c
            .write_read(self.mpu.device_address, &[ACCEL_XOUT_H], &mut bytes)?;

        let x = i16::from_be_bytes([bytes[0], bytes[1]]);
        let y = i16::from_be_bytes([bytes[2], bytes[3]]);
        let z = i16::from_be_bytes([bytes[4], bytes[5]]);

        Ok(RawAxes { x, y, z })
    }
    fn tick_inner(&mut self) -> Result<(), ()> {
        if matches!(self.mode, MpuDeviceMode::Off) {
            return Ok(());
        }

        // Propagate I2C faults so `TickErrorReporter` rate-limits SysLogs (avoids
        // 1,000 Critical SysLogs/s flooding the transport queue).
        let new_gyro = self.raw_gyro().map_err(|_| ())?;
        let new_accel = self.raw_accel().map_err(|_| ())?;

        match self.mode {
            MpuDeviceMode::Collecting => {
                let scaled_accel = new_accel.scale(ACCEL_SENSITIVITY);
                let scaled_gyro = new_gyro.scale(GYRO_SENSITIVITY);
                self.bias_sum_accel = self.bias_sum_accel.add(&scaled_accel);
                self.bias_sum_gyro = self.bias_sum_gyro.add(&scaled_gyro);
                self.point_count += 1;

                if self.point_count >= self.point_count_max {
                    let count = self.point_count.max(1);
                    self.bias_accel = self.bias_sum_accel.divide(count);
                    self.bias_gyro = self.bias_sum_gyro.divide(count);
                    self.bias_sum_accel = Axes {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    };
                    self.bias_sum_gyro = Axes {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    };
                    self.point_count = 0;
                    self.mode = MpuDeviceMode::Idle;
                    self.emit(ModuleEvent::Imu(ImuEvent::Mode {
                        mode: self.mode.clone(),
                    }));
                }
            }
            MpuDeviceMode::Idle => {
                self.update_gyro(new_gyro);
                self.update_accel(new_accel);
            }
            MpuDeviceMode::Off => {}
        }

        Ok(())
    }
    fn update_gyro(&mut self, new_gyro: RawAxes) {
        if new_gyro != self.gyro_raw {
            self.gyro_raw = new_gyro;
            let cover = self.gyro_raw.scale(GYRO_SENSITIVITY);
            self.gyro.x = cover.x - self.bias_gyro.x;
            self.gyro.z = cover.z - self.bias_gyro.z;
            self.gyro.y = cover.y - self.bias_gyro.y;
            self.gyro_dirty = true;
        }
        // Coalesced: the latest reading is sent at most IMU_SAMPLES_PER_SECOND times.
        if self.gyro_dirty && matches!(self.gyro_limit.admit(now_us()), Admission::Admit { .. }) {
            self.gyro_dirty = false;
            self.emit(ModuleEvent::Imu(ImuEvent::Gyro {
                raw_axes: self.gyro_raw,
                axes: self.gyro,
            }));
        }
    }

    fn update_accel(&mut self, new_accel: RawAxes) {
        if new_accel != self.accel_raw {
            self.accel_raw = new_accel;
            let cover = self.accel_raw.scale(ACCEL_SENSITIVITY);
            self.accel.x = cover.x - self.bias_accel.x;
            self.accel.z = cover.z - self.bias_accel.z;
            self.accel.y = cover.y - self.bias_accel.y;
            self.accel_dirty = true;
        }
        if self.accel_dirty && matches!(self.accel_limit.admit(now_us()), Admission::Admit { .. }) {
            self.accel_dirty = false;
            self.emit(ModuleEvent::Imu(ImuEvent::Accel {
                raw_axes: self.accel_raw,
                axes: self.accel,
            }));
        }
    }
}
impl<'d> Module for MpuDevice<'d> {
    /// Replays the current IMU mode (at boot and on rediscovery).
    fn first_emit(&mut self) -> Result<(), EmitterError> {
        self.emit(ModuleEvent::Imu(ImuEvent::Mode {
            mode: self.mode.clone(),
        }));
        Ok(())
    }

    fn tick(&mut self) -> Result<(), ModuleError> {
        self.tick_inner().map_err(ModuleError::from)
    }

    fn core(&self) -> &ModuleCore {
        &self.core
    }
    fn handle_command(&mut self, _command: &ModuleCommand) -> anyhow::Result<()> {
        Ok(())
    }
}
