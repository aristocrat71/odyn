//! The one-line notes that wake the master agent: a child began to wait, finished its
//! turn, or ended. A note never holds text of the conversation.

use std::collections::HashMap;

use crate::attention;
use crate::status::{Report, Status};
use crate::{SessionId, Timestamp};

/// The last news of each session, so a second report of the same change is no news.
#[derive(Debug, Default)]
pub struct News {
    told: HashMap<SessionId, (Status, Timestamp)>,
}

impl News {
    /// Takes the new status of a session. Gives it when the master must hear of it.
    pub fn of(&mut self, id: SessionId, report: Option<&Report>) -> Option<Report> {
        let report = report.filter(|report| {
            matches!(
                report.status,
                Status::Waiting | Status::Done | Status::Ended
            )
        });
        let Some(report) = report else {
            self.told.remove(&id);
            return None;
        };
        let now = (report.status, report.since);
        (self.told.insert(id, now) != Some(now)).then(|| report.clone())
    }
}

/// The note for the agent `id`, named `agent`, in `project`.
pub fn line(id: SessionId, agent: &str, project: &str, report: &Report) -> String {
    let what = match report.status {
        Status::Waiting => {
            let body = attention::words(agent, project, report).body;
            let mut chars = body.chars();
            let first = chars.next().map(|c| c.to_lowercase().collect::<String>());
            format!(
                "is waiting: {}{}",
                first.unwrap_or_default(),
                chars.as_str()
            )
        }
        Status::Done => "finished its turn".into(),
        _ => "ended".into(),
    };
    format!("[odyn] \"{agent}\" ({id}) in {project} {what}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AttentionReason;

    const ID: &str = "019ae8a4-3c00-7000-8000-000000000001";

    fn report(status: Status, since: &str) -> Report {
        let waiting = status == Status::Waiting;
        Report {
            status,
            tool: waiting.then(|| "Bash".into()),
            reason: waiting.then_some(AttentionReason::Permission),
            since: since.parse().unwrap(),
        }
    }

    #[test]
    fn a_wait_a_finished_turn_and_an_end_are_news_once_each() {
        let mut news = News::default();
        let id = ID.parse().unwrap();
        let at = "2026-12-17T09:00:00Z";
        assert!(news.of(id, Some(&report(Status::Working, at))).is_none());
        assert!(news.of(id, Some(&report(Status::Waiting, at))).is_some());
        assert!(news.of(id, Some(&report(Status::Waiting, at))).is_none());
        assert!(news.of(id, Some(&report(Status::Done, at))).is_some());
        assert!(news.of(id, Some(&report(Status::Working, at))).is_none());
        assert!(news.of(id, Some(&report(Status::Done, at))).is_some());
        assert!(news.of(id, Some(&report(Status::Ended, at))).is_some());
        assert!(news.of(id, None).is_none());
        assert!(news.of(id, Some(&report(Status::Ended, at))).is_some());
    }

    #[test]
    fn the_line_names_the_agent_its_id_its_project_and_the_reason() {
        let id = ID.parse().unwrap();
        let line = |status| {
            line(
                id,
                "Fix resize",
                "tablo",
                &report(status, "2026-12-17T09:00:00Z"),
            )
        };
        let named = format!("[odyn] \"Fix resize\" ({ID}) in tablo");
        assert_eq!(
            line(Status::Waiting),
            format!("{named} is waiting: needs permission for Bash")
        );
        assert_eq!(line(Status::Done), format!("{named} finished its turn"));
        assert_eq!(line(Status::Ended), format!("{named} ended"));
    }
}
