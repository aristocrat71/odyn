//! Requests of `odyn-cli agent` to the app, and their answers. Each is one line of JSON
//! on the control socket.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::SessionId;
use crate::socket::MAX_ANSWER;

/// One request. `caller` is the `ODYN_SESSION_ID` of the program that asks, if it has one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub caller: Option<SessionId>,
    pub ask: Ask,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    Ping,
    /// Every agent, or those of one project, named or by id, and of one status.
    List {
        project: Option<String>,
        status: Option<String>,
    },
    Show {
        id: SessionId,
    },
    /// The agents that hold `text` on their card, in their edited files or in their messages.
    Search {
        text: String,
        project: Option<String>,
    },
    /// The last `last` messages of the agent `id`.
    Read {
        id: SessionId,
        last: Option<usize>,
    },
    /// Starts an agent in `project`, named or by id, with `task` as its first prompt.
    /// Without `model` or `effort`, Claude Code's own default applies.
    New {
        project: String,
        task: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
    },
    /// Types `text` into the agent `id` as the input bar does.
    Send {
        id: SessionId,
        text: String,
    },
    /// Closes the agent `id`. `force` also closes one that works or waits for a permission.
    Close {
        id: SessionId,
        #[serde(default)]
        force: bool,
    },
    /// The master's notes for the master that replaces it, when Odyn asked for them.
    Handoff {
        text: String,
    },
}

/// In JSON, `{"data": ...}` or `{"error": "..."}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Data(Value),
    Error(String),
}

impl Answer {
    pub fn error(reason: impl Into<String>) -> Self {
        Self::Error(reason.into())
    }

    /// The answer as one line of JSON, without the line end. One that is too large
    /// becomes an error that says so.
    pub fn to_line(&self) -> Vec<u8> {
        let line = serde_json::to_vec(self).unwrap_or_default();
        if line.len() <= MAX_ANSWER {
            return line;
        }
        let reason = format!("the answer is larger than {MAX_ANSWER} bytes");
        serde_json::to_vec(&Self::Error(reason)).unwrap_or_default()
    }
}

impl Request {
    /// The request as one line of JSON, without the line end.
    pub fn to_line(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Reads one request line, gives it to `respond`, and gives the answer line.
pub fn serve(line: &[u8], respond: impl FnOnce(Request) -> Answer) -> Vec<u8> {
    let answer = match serde_json::from_slice(line) {
        Ok(request) => respond(request),
        Err(error) => Answer::error(format!("the request is not understood: {error}")),
    };
    answer.to_line()
}
