//! Core types and logic for Odyn, shared by the desktop app and the CLI.

pub mod id;
pub mod timestamp;

pub use id::{EventId, ProjectId, SessionId};
pub use timestamp::Timestamp;
