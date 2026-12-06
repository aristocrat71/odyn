// The text of the talk bar: what the owner types, and what Odyn hears. Nothing here
// sends: a transcript only becomes text in the bar, and the owner's Enter sends it.

import { control, type Control, type Titled } from "./control";
import { route, type Named } from "./route";
import type { OdynAction } from "./terminal/keys";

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

/** What Odyn does itself. The keys do the same through `OdynAction`. */
export type Act = OdynAction | { open: string } | { close: string };

/** What a command can name besides the agents: the projects, and the open agent. */
export type Around = { projects: Titled[]; open: Titled | null };

/** What the bar shows for its text, and what Enter does. */
export type Plan = {
  /** The agent that the text names, or what Odyn does, to show before the text. */
  to: string | null;
  /** True when the text names an agent and Enter cannot send it there. */
  held: boolean;
  hint: string;
  /** What Enter sends. `id` is null for the open agent. */
  send: { text: string; id: string | null } | null;
  /** True when the text is a command for Odyn itself. Enter then does `act`, and sends nothing. */
  odyn?: true;
  act?: Act;
};

/** Enter for a command that Odyn does itself. */
function own(found: Control, { projects, open }: Around): Plan {
  const plan = (to: string, does: string, act: Act): Plan => {
    return { to, held: false, hint: `Enter ${does}. Esc cancels.`, send: null, odyn: true, act };
  };
  if (found.do === "new") return plan("new agent", "starts a new agent", "new-agent");
  if (found.do === "next") return plan("next waiting", "opens the next that waits", "next-waiting");
  if (found.do === "focus") {
    const { id, name } = found.agent;
    return plan(`open ${name}`, `opens ${name}`, { open: id });
  }
  if (found.do === "project") {
    const { id, name } = found.project;
    const project = projects.findIndex((one) => one.id === id);
    return plan(`project ${name}`, `opens the project ${name}`, { project });
  }
  if (found.do === "stop") {
    const name = (found.agent ?? open)?.name;
    const act = found.agent ? { close: found.agent.id } : "close-agent";
    if (name) return plan(`stop ${name}`, `closes ${name}`, act);
  }
  const names = found.do === "unclear" ? found.names.join(" or ") : "stop";
  const hint = found.do === "unclear" ? "Two names fit this. Change it." : "No agent is open.";
  return { to: `${names}?`, held: true, hint, send: null, odyn: true };
}

/**
 * Enter for a text that can be a command for Odyn, or name an agent of the open project.
 * A stopped agent and a name that fits two send nothing. `direct`: the owner wants the open
 * agent, whatever the text is.
 */
export function plan(
  draft: Draft,
  agents: Named[],
  direct = false,
  around: Around = { projects: [], open: null },
): Plan {
  const text = command(draft);
  if (text === null) return { to: null, held: false, hint: "", send: null };
  const mine = direct ? null : control(text, agents, around.projects);
  if (mine) return own(mine, around);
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
