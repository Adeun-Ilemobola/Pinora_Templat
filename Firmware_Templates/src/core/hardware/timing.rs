//! Time helpers used by the cooperative main loop.
//!
//! Uses `u64` microseconds directly from `esp_timer_get_time()` so classic ESP32
//! avoids software `f64` conversions on the 1 ms main loop hot path.

use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::sys;

pub fn rtos_sleep_ms(ms: u32) {
    FreeRtos::delay_ms(ms);
}

/// Microseconds since boot from `esp_timer`.
pub fn now_us() -> u64 {
    // SAFETY: `esp_timer_get_time` has no preconditions once ESP-IDF has started.
    unsafe { sys::esp_timer_get_time().max(0) as u64 }
}

/// A polled periodic deadline (integer microseconds).
pub struct TimerState {
    period_us: u64,
    next_deadline_us: u64,
}

impl TimerState {
    pub fn from_ms(period_ms: f64) -> Self {
        let period_us = if period_ms.is_finite() && period_ms > 0.0 {
            (period_ms * 1_000.0).round().max(1.0) as u64
        } else {
            1
        };
        let now = now_us();

        Self {
            period_us,
            next_deadline_us: now.saturating_add(period_us),
        }
    }

    pub fn ready(&mut self) -> bool {
        let now = now_us();

        if now < self.next_deadline_us {
            return false;
        }

        self.next_deadline_us = self.next_deadline_us.saturating_add(self.period_us);

        // Do not rapidly replay hundreds of missed timer intervals.
        if self.next_deadline_us <= now {
            self.next_deadline_us = now.saturating_add(self.period_us);
        }

        true
    }

    pub fn reset(&mut self) {
        self.next_deadline_us = now_us().saturating_add(self.period_us);
    }
}
