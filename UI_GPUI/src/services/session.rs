//! Backward-compatible re-export of the central communication [`Service`].
//!
//! New code should import [`crate::services::Service`] directly.

pub use crate::services::service::{
    ConnectOutcome, ConnectionRequest, SecurityCommand, Service as SessionManager, Service,
    ServiceError,
};
