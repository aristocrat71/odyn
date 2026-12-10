//! Which waits of the sessions are new, and the words of the system notification for
//! one. A session waits on the owner for a permission, for input, or after a failure.

use std::collections::HashMap;

use crate::status::{Report, Status};
use crate::{AttentionReason, SessionId, Timestamp};

/// The waits that are known, by session. The time a wait began tells it from the next one.
#[derive(Debug, Default)]
pub struct Waits {
    began: HashMap<SessionId, Timestamp>,
}

impl Waits {
    /// Takes the new status of a session. True only when the session began to wait
    /// with it: a second report of the same wait is false.
    pub fn began(&mut self, id: SessionId, report: Option<&Report>) -> bool {
        let Some(report) = report.filter(|report| report.status == Status::Waiting) else {
            self.began.remove(&id);
            return false;
        };
        self.began.insert(id, report.since) != Some(report.since)
    }
}

/// The text of one notification. It never holds text of the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub body: String,
}

/// The notification for a session named `agent` in `project` that began to wait.
pub fn words(agent: &str, project: &str, report: &Report) -> Words {
    let body = match (report.reason, &report.tool) {
        (Some(AttentionReason::Permission), Some(tool)) => format!("Needs permission for {tool}"),
        (Some(AttentionReason::Permission), None) => "Needs permission".into(),
        (Some(AttentionReason::Failed), _) => "Stopped on an error".into(),
        _ => "Needs an answer".into(),
    };
    let title = format!("{agent} in {project} is waiting on you");
    Words { title, body }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARLY: &str = "2026-12-04T10:15:00Z";
    const LATE: &str = "2026-12-04T10:16:00Z";

    fn report(status: Status, reason: Option<AttentionReason>, since: &str) -> Report {
        let tool = (reason == Some(AttentionReason::Permission)).then(|| "Bash".to_string());
        let since = since.parse().unwrap();
        Report {
            status,
            tool,
            reason,
            since,
        }
    }

    fn waiting(since: &str) -> Report {
        report(Status::Waiting, Some(AttentionReason::Permission), since)
    }

    #[test]
    fn only_the_change_into_waiting_is_a_new_wait() {
        let mut waits = Waits::default();
        let id = SessionId::generate();
        let working = report(Status::Working, None, EARLY);
        assert!(!waits.began(id, Some(&working)));
        assert!(waits.began(id, Some(&waiting(EARLY))));
        // The same wait again, as with a changed tool name, is not news.
        let mut same = waiting(EARLY);
        same.tool = None;
        assert!(!waits.began(id, Some(&same)));
    }

    #[test]
    fn a_wait_after_the_last_one_ended_is_new() {
        let mut waits = Waits::default();
        let id = SessionId::generate();
        assert!(waits.began(id, Some(&waiting(EARLY))));
        assert!(!waits.began(id, Some(&report(Status::Working, None, LATE))));
        assert!(waits.began(id, Some(&waiting(LATE))));
        // A restart of the program clears the status.
        assert!(!waits.began(id, None));
        assert!(waits.began(id, Some(&waiting(LATE))));
        // A failure straight after a permission prompt is another wait.
        let failed = report(Status::Waiting, Some(AttentionReason::Failed), EARLY);
        assert!(waits.began(id, Some(&failed)));
    }

    #[test]
    fn each_session_has_its_own_wait() {
        let mut waits = Waits::default();
        let (ash, birch) = (SessionId::generate(), SessionId::generate());
        assert!(waits.began(ash, Some(&waiting(EARLY))));
        assert!(waits.began(birch, Some(&waiting(EARLY))));
        assert!(!waits.began(ash, Some(&waiting(EARLY))));
    }

    #[test]
    fn the_words_name_the_agent_the_project_and_the_reason() {
        let asked = words("birch", "odyn", &waiting(EARLY));
        assert_eq!(asked.title, "birch in odyn is waiting on you");
        assert_eq!(asked.body, "Needs permission for Bash");
        let body = |reason, tool: Option<&str>| {
            let mut report = report(Status::Waiting, reason, EARLY);
            report.tool = tool.map(String::from);
            words("birch", "odyn", &report).body
        };
        assert_eq!(
            body(Some(AttentionReason::Permission), None),
            "Needs permission"
        );
        assert_eq!(
            body(Some(AttentionReason::Failed), Some("Bash")),
            "Stopped on an error"
        );
        assert_eq!(body(Some(AttentionReason::Input), None), "Needs an answer");
        assert_eq!(body(None, None), "Needs an answer");
    }
}
