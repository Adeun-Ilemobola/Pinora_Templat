//! Rate-limited reporting of `tick()` errors (PIN-TPL-001, Phase 1B).
//!
//! Before Phase 1B tick errors were discarded silently. Now the first error from a
//! module is reported at once as a `SysLog`. After that, a module is reported at most
//! once per [`REPORT_INTERVAL_US`], and each report says how many errors were
//! suppressed since the previous one, so a sensor failing on every tick cannot flood
//! the transport queues.
//!
//! Pure (no ESP-IDF): delegates to [`crate::utilities::rate_limit::RateLimiter`] on
//! `u64` microseconds so it is tested on the host (`tests/firmware-host`).

use std::collections::HashMap;

use pinora_protocol::{LogPriority, SysLogEvent};

use crate::core::module::{Module, ModuleError};
use crate::utilities::rate_limit::{Admission, RateLimiter};

/// Minimum time between two reports for the same module (5 s, in microseconds).
pub const REPORT_INTERVAL_US: u64 = 5_000_000;

/// Per-module error bookkeeping. Allocates only once a module has failed.
#[derive(Default)]
pub struct TickErrorReporter {
    per_module: HashMap<String, RateLimiter>,
}

impl TickErrorReporter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one tick error from `module` at time `now_us`. Returns `true` when a
    /// report was sent.
    pub fn record(&mut self, module: &dyn Module, error: ModuleError, now_us: u64) -> bool {
        let limiter = match self.per_module.get_mut(module.id()) {
            Some(limiter) => limiter,
            None => self
                .per_module
                .entry(module.id().to_string())
                .or_insert_with(|| RateLimiter::new(REPORT_INTERVAL_US)),
        };
        match limiter.admit(now_us) {
            Admission::Suppress => false,
            Admission::Admit { suppressed } => {
                report(module, error, suppressed);
                true
            }
        }
    }
}

fn report(module: &dyn Module, error: ModuleError, suppressed: u32) {
    let text = if suppressed == 0 {
        format!("Tick failed: {error:?}")
    } else {
        format!("Tick failed: {error:?} ({suppressed} more since last report)")
    };
    log::warn!("Module id={}: {text}", module.id());
    module.log(SysLogEvent {
        text,
        raw_err: None,
        priority: LogPriority::Medium,
    });
}
