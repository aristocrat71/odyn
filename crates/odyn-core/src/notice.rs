//! What `odyn notify` sends to the app: one status event of one hook of the agent.
//! The status line command sends the details of a session on the same socket.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::details::Update;
use crate::{Event, SessionId};

/// The variable with Odyn's id of the pane. Odyn sets it on the agent, and hooks inherit it.
pub const SESSION_ENV: &str = "ODYN_SESSION_ID";
/// The variable with the project of the pane. A `session_started` event needs it.
pub const PROJECT_ENV: &str = "ODYN_PROJECT_ID";

/// The largest message, in bytes. An event is a few hundred bytes.
pub const MAX_BYTES: usize = 16 * 1024;

/// One message from `odyn notify`. In JSON it is one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub event: Event,
    /// The agent's own id of its conversation. Every hook reports it, for Resume.
    pub agent_session_id: Option<String>,
}

/// One line on the socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Status(Notice),
    Details(Update),
}

/// Why a message was refused. A refused message changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeError {
    TooLarge,
    /// Not JSON, or not an event of the schema.
    Format(String),
    NoSuchSession(SessionId),
    /// A `session_started` event that names another project than the session's.
    WrongProject,
}

impl fmt::Display for NoticeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the message is larger than {MAX_BYTES} bytes"),
            Self::Format(error) => write!(f, "the message is not a status event: {error}"),
            Self::NoSuchSession(id) => write!(f, "there is no session {id}"),
            Self::WrongProject => write!(f, "the session is in another project"),
        }
    }
}

impl std::error::Error for NoticeError {}

impl Message {
    /// Reads one message. A message with `details` is an update of the details.
    /// Every other message is read as a status event, with the strict parsing of an event.
    pub fn parse(bytes: &[u8]) -> Result<Self, NoticeError> {
        if bytes.len() > MAX_BYTES {
            return Err(NoticeError::TooLarge);
        }
        let format = |error: serde_json::Error| NoticeError::Format(error.to_string());
        let value: Value = serde_json::from_slice(bytes).map_err(format)?;
        if value.get("details").is_some() {
            return serde_json::from_value(value)
                .map(Self::Details)
                .map_err(format);
        }
        serde_json::from_value(value)
            .map(Self::Status)
            .map_err(format)
    }
}

impl Update {
    /// The message as one line of JSON, without the line end.
    pub fn to_line(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

impl Notice {
    /// Reads one message. Parsing is strict, as for an event.
    pub fn parse(bytes: &[u8]) -> Result<Self, NoticeError> {
        if bytes.len() > MAX_BYTES {
            return Err(NoticeError::TooLarge);
        }
        serde_json::from_slice(bytes).map_err(|error| NoticeError::Format(error.to_string()))
    }

    /// The message as one line of JSON, without the line end.
    pub fn to_line(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}
