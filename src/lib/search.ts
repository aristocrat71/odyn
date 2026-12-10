// The search of the left bar: the agents of the open project by name, and Claude Code's
// saved conversations of the project by title and prompt, as its /resume finds them.
import { invoke } from "@tauri-apps/api/core";

/** A saved conversation. `changed` is UTC, as RFC 3339 text. `title` can be empty. */
export type Conversation = { id: string; title: string; prompt: string; changed: string };

/** The most conversations the bar lists at once. */
export const MOST_FOUND = 30;

/** True when each word of the query is somewhere in the texts. Case does not count. */
export function matches(query: string, ...texts: string[]): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const all = texts.join("\n").toLowerCase();
  return words.every((word) => all.includes(word));
}

/** The project's saved conversations, the newest first. None that an agent has open. */
export function listConversations(project: string): Promise<Conversation[]> {
  return invoke<Conversation[]>("conversations_list", { project });
}
