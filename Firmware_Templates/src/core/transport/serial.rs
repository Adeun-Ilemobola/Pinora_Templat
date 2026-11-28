//! Serial (UART0 stdio) transport output: newline-delimited JSON on the console.
//!
//! Protocol output shares UART0 with ESP-IDF log lines; the desktop ignores lines
//! that are not JSON objects. This transport has no registration cache; since audit
//! Phase 2A the desktop requests discovery with `Rediscover` (PIN-TPL-012). Input is
//! read by [`super::console`], which runs in every image since Phase 2B.

use std::io::{self, Write};

use pinora_protocol::framing::encode_line;
use pinora_protocol::registration::ProtocolMessage;

/// Writes one protocol message as a bounded JSON line on stdout.
pub fn send(data: &ProtocolMessage) -> Result<(), String> {
    let frame = encode_line(data).map_err(|error| error.to_string())?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(&frame).map_err(|error| error.to_string())
}
