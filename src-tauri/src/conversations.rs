//! The search of the left bar: Claude Code's saved conversations of a project.

use odyn_core::conversations::{Conversation, Conversations};
use odyn_core::{ProjectId, Refused, Registry, statusline};
use tauri::State;

/// The project's conversations, the newest first, but none that an agent has open now.
#[tauri::command]
pub async fn conversations_list(
    registry: State<'_, Registry>,
    conversations: State<'_, Conversations>,
    project: ProjectId,
) -> Result<Vec<Conversation>, String> {
    let folder = registry
        .project(project)
        .ok_or(Refused::NoSuchProject.to_string())?
        .folder;
    let config = statusline::config_dir().ok_or("Odyn found no folder of Claude Code.")?;
    let open: Vec<String> = registry
        .list()
        .iter()
        .filter_map(|session| registry.reported(session.id)?.agent_session_id)
        .collect();
    let mut found = conversations.list(&config, &folder);
    found.retain(|conversation| !open.contains(&conversation.id));
    Ok(found)
}
