//! Selects and owns the image's transport, and runs the sender thread that moves
//! messages from the [`TransportEmitter`] queue to that transport.
//!
//! Queueing (PIN-TPL-010): emitter queue (128) → sender thread → transport queue
//! (128) → transport worker. Registration and system messages block at each stage;
//! runtime events are dropped when a stage is full. Since audit Phase 2B every drop
//! is counted ([`DropCounters`]) and the sender thread reports the totals as one
//! Medium SysLog (source `"log"`) every [`REPORT_INTERVAL`].
//!
//! Authentication (Phase 2B, PIN-TPL-003): the manager opens the NVS [`KeyStore`]
//! before the radio starts, hands it to the radio transport, and starts the USB
//! [`console`] reader in every image. In the Serial image the console is also the
//! command source.

use esp_idf_svc::{
    eventloop::{EspEventLoop, System},
    hal::modem::Modem,
    nvs::{EspNvsPartition, NvsDefault},
};

use pinora_protocol::{registration::ProtocolMessage, IncomingCommand, LogPriority};
use std::sync::{
    mpsc::{self, Receiver},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};

use crate::core::transport::auth_gate::peer_log;
use crate::core::transport::console;
use crate::core::transport::device_key::KeyStore;
use crate::core::transport::drop_stats::{DropCounters, Stage, REPORT_INTERVAL};
use crate::core::transport::serial;
use crate::core::transport::wifi::Wifi;
use crate::core::transport::{bluetooth::Bluetooth, emitter::TransportEmitter};

/// Which transport this firmware image uses. Chosen in source; no runtime switching.
#[derive(Debug, Clone, Copy)]
pub enum TransportType {
    Wifi,
    Bluetooth,
    Serial,
}

enum Core {
    Wifi(Wifi),
    Bluetooth(Bluetooth),
}

pub struct TransportCore {
    pub transport_type: TransportType,
    core: Option<Arc<Core>>,
    pub emitter: TransportEmitter,
    /// Serial image only: commands read by the USB console.
    console_commands: Mutex<Option<Receiver<IncomingCommand>>>,
}

impl TransportCore {
    pub fn new(
        transport_type: TransportType,
        sys_loop: EspEventLoop<System>,
        nvs: EspNvsPartition<NvsDefault>,
        modem: Modem<'static>,
    ) -> anyhow::Result<Self> {
        let (emitter, receiver) = TransportEmitter::new();
        let drops = emitter.drop_counters();
        // Opened before the radio starts; keys are generated later with the radio on,
        // except in the Serial image.
        let radio_active = !matches!(transport_type, TransportType::Serial);
        let keys = Arc::new(KeyStore::open(nvs.clone(), radio_active)?);

        // Firmware selects one ingress/egress transport at startup; protocol messages stay shared.
        let core = match transport_type {
            TransportType::Wifi => Some(Arc::new(Core::Wifi(Wifi::new(
                sys_loop,
                nvs,
                modem,
                drops,
                keys.clone(),
            )?))),
            TransportType::Bluetooth => Some(Arc::new(Core::Bluetooth(Bluetooth::new(
                modem,
                nvs,
                drops,
                keys.clone(),
            )?))),
            TransportType::Serial => None,
        };
        let (forward, console_commands) = if matches!(transport_type, TransportType::Serial) {
            let (sender, receiver) = mpsc::sync_channel::<IncomingCommand>(128);
            (Some(sender), Some(receiver))
        } else {
            (None, None)
        };
        console::spawn(keys, forward)?;
        let transport_core = TransportCore {
            transport_type,
            core,
            emitter,
            console_commands: Mutex::new(console_commands),
        };
        transport_core.build_sender(transport_type, receiver)?;
        Ok(transport_core)
    }

    fn build_sender(
        &self,
        transport: TransportType,
        receiver: Receiver<ProtocolMessage>,
    ) -> anyhow::Result<()> {
        let core = self.core.clone();
        let drops = self.emitter.drop_counters();

        thread::Builder::new()
            .name("transport-sender".into())
            .stack_size(8192)
            .spawn(move || {
                let mut last_report = Instant::now();
                loop {
                    match receiver.recv_timeout(Duration::from_millis(500)) {
                        Ok(event) => {
                            if let Err(error) =
                                Self::send(event, transport, core.as_deref(), &drops)
                            {
                                log::error!("Failed to emit event: {error}");
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                    if last_report.elapsed() >= REPORT_INTERVAL {
                        last_report = Instant::now();
                        Self::report_drops(&drops, transport, core.as_deref());
                    }
                }
            })?;
        Ok(())
    }

    /// Sends one SysLog summarizing the drops since the last report, if there were any.
    fn report_drops(drops: &DropCounters, transport: TransportType, core: Option<&Core>) {
        let Some(report) = drops.take() else {
            return;
        };
        let text = report.describe();
        log::warn!("{text}");
        let message = peer_log(&text, LogPriority::Medium);
        if let Err(error) = Self::send(message, transport, core, drops) {
            log::error!("Failed to report dropped telemetry: {error}");
        }
    }

    fn send(
        data: ProtocolMessage,
        mode: TransportType,
        core: Option<&Core>,
        drops: &DropCounters,
    ) -> Result<(), String> {
        match (mode, core) {
            (TransportType::Wifi, Some(Core::Wifi(wifi))) => wifi.event(data),
            (TransportType::Bluetooth, Some(Core::Bluetooth(bluetooth))) => bluetooth.event(data),
            (TransportType::Serial, _) => {
                if let Err(error) = serial::send(&data) {
                    drops.record(Stage::Link);
                    return Err(error);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The receiver of commands from the selected transport. Call it once: a second
    /// call is an error (before Phase 2B it returned a receiver that never yielded,
    /// PIN-TPL-016).
    pub fn handle_incoming(&self) -> anyhow::Result<Receiver<IncomingCommand>> {
        match (self.transport_type, self.core.as_deref()) {
            (TransportType::Wifi, Some(Core::Wifi(wifi))) => wifi.take_incoming(),
            (TransportType::Bluetooth, Some(Core::Bluetooth(bluetooth))) => {
                bluetooth.take_incoming()
            }
            (TransportType::Serial, _) => self
                .console_commands
                .lock()
                .map_err(|_| anyhow::anyhow!("console lock poisoned"))?
                .take(),
            _ => None,
        }
        .ok_or_else(|| anyhow::anyhow!("the transport's command receiver was already taken"))
    }
}
