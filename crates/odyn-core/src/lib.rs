//! Core types and logic for Odyn, shared by the desktop app and the CLI.

pub mod attention;
pub mod card;
pub mod control;
pub mod conversations;
pub mod details;
pub mod event;
pub mod hooks;
pub mod id;
pub mod launch;
pub mod master;
pub mod name;
pub mod notes;
pub mod notice;
pub mod paste;
pub mod project;
pub mod pty;
pub mod registry;
pub mod session;
pub mod socket;
pub mod status;
pub mod statusline;
pub mod steer;
pub mod store;
pub mod timestamp;
pub mod transcript;

pub use details::Details;
pub use event::{AttentionReason, Event, EventKind, InputSource, SessionStatus};
pub use id::{EventId, ProjectId, SessionId};
pub use name::NameError;
pub use notice::{Message, Notice, NoticeError};
pub use project::{Project, Projects, Refused};
pub use pty::{CommandBuilder, Exit, Pty, Size};
pub use registry::{Registry, Reported, RunState, SessionInfo, SessionKind, StoreProblem};
pub use session::{Session, default_shell};
pub use store::{Saved, SavedSession, Store, StoreError};
pub use timestamp::Timestamp;
