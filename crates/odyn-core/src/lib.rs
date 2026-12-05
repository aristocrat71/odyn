//! Core types and logic for Odyn, shared by the desktop app and the CLI.

pub mod event;
pub mod id;
pub mod launch;
pub mod paste;
pub mod pty;
pub mod session;
pub mod timestamp;

pub use event::{AttentionReason, Event, EventKind, InputSource, SessionStatus};
pub use id::{EventId, ProjectId, SessionId};
pub use pty::{CommandBuilder, Exit, Pty, Size};
pub use session::{Session, default_shell};
pub use timestamp::Timestamp;
