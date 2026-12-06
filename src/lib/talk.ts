// The text of the talk bar: what the owner types, and what Odyn hears. Nothing here
// sends: a transcript only becomes text in the bar, and the owner's Enter sends it.

import { route, type Named } from "./route";

/** The bar's text. `heard` is the last transcript: the same as `text` until the owner edits it. */
export type Draft = { text: string; heard: string | null };

export const EMPTY: Draft = { text: "", heard: null };

/**
 * A transcript arrives. It takes the place of an empty bar or of an untouched transcript,
 * so saying it again corrects it. After text of the owner it is added, with a space.
 */
export function hear(draft: Draft, transcript: string): Draft {
  const said = transcript.trim();
  if (!said) return draft;
  const own = draft.text.trim() !== "" && draft.text !== draft.heard;
  if (!own) return { text: said, heard: said };
  const gap = /\s$/.test(draft.text) ? "" : " ";
  return { text: draft.text + gap + said, heard: null };
}

/** Enter: the command to send, or null when the bar has no text. */
export function command(draft: Draft): string | null {
  return draft.text.trim() ? draft.text : null;
}

/** What the bar shows for its text, and what Enter does. */
export type Plan = {
  /** The agent that the text names, to show before the text. Null: the open agent. */
  to: string | null;
  /** True when the text names an agent and Enter cannot send it there. */
  held: boolean;
  hint: string;
  /** What Enter sends. `id` is null for the open agent. */
  send: { text: string; id: string | null } | null;
};

/**
 * Enter for a text that can name an agent of the open project. A stopped agent and a name
 * that fits two agents send nothing. `direct`: the owner wants the open agent, name or not.
 */
export function plan(draft: Draft, agents: Named[], direct = false): Plan {
  const text = command(draft);
  if (text === null) return { to: null, held: false, hint: "", send: null };
  const found = route(text, direct ? [] : agents);
  if (found.to === "open") {
    return { to: null, held: false, hint: "Enter sends. Esc cancels.", send: { text, id: null } };
  }
  if (found.to === "unclear") {
    const hint = "Two agents fit this name. Change it.";
    return { to: `${found.names.join(" or ")}?`, held: true, hint, send: null };
  }
  const { id, name, status } = found.agent;
  if (status !== "running") {
    const hint = `${name} does not run. Start it, or change the name.`;
    return { to: name, held: true, hint, send: null };
  }
  const hint = `Enter sends to ${name}. Esc cancels.`;
  return { to: name, held: false, hint, send: { text: found.text, id } };
}
