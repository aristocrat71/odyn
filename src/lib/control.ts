// The commands that Odyn does itself (FR-V6): new agent, stop, open an agent, switch project,
// next waiting. A text is one only as a whole: one more word makes it a sentence for the agent.

import { fits, paused, plain, type Named } from "./route";

/** A project that a command can name. */
export type Titled = { id: string; name: string };

/** `stop` with no agent: the open one. `unclear`: the name fits two or more equally well. */
export type Control =
  | { do: "new" }
  | { do: "next" }
  | { do: "stop"; agent: Named | null }
  | { do: "focus"; agent: Named }
  | { do: "project"; project: Titled }
  | { do: "unclear"; names: string[] };

/** Words that can stand before a command, and after it. They change nothing. */
const BEFORE = new Set("hey hi ok okay um uh so and please now".split(" "));
const AFTER = new Set("please now thanks".split(" "));
/** What a speech model writes for "Odyn". The owner can start a command with it. */
const ODYN = new Set("odyn odin oden odeen odyne odine odinn odan auden ohdin".split(" "));

const GO = "focus on|focus|open|show|select|go to|switch to|jump to|change to|bring up";
const ONE = "agent|session";
const NEW = new RegExp(
  `^(?:(?:start|open|create|add|make) (?:a |an |another )?(?:new )?|new |another )(?:${ONE})$`,
);
const NEXT = new RegExp(
  `^(?:(?:${GO}) )?(?:the )?next ` +
    `(?:(?:waiting|weighting)(?: (?:${ONE}|one))?|(?:${ONE}|one) waiting)$`,
);
const STOP = new RegExp(
  `^(?:stop|close|kill|end) (?:the |this )?(?:(${ONE})$|(?:(${ONE}) )?(.+)$)`,
);
const GOTO = new RegExp(
  `^(?:(${GO}|switch) )?(?:the )?(?:(${ONE}|project) )?(.+?)( project)?$`,
);

/** The ones that the name fits. "agent 2" can be the whole name of an agent. */
function pick<T extends { name: string }>(name: string, kind: string | undefined, among: T[]): T[] {
  const found = fits(name, among);
  return found.length || !kind ? found : fits(kind + name, among);
}

/** The command for Odyn that the whole text is, or null: the text is for an agent. */
export function control(text: string, agents: Named[], projects: Titled[]): Control | null {
  const words = text.split(/\s+/).filter(Boolean);
  const at = (i: number) => plain(words[i] ?? "");
  let from = 0;
  while (BEFORE.has(at(from))) from++;
  if (ODYN.has(at(from))) from++;
  // "Oh din" is Odyn too.
  else if (words[from] && !paused(words[from]) && ODYN.has(at(from) + at(from + 1))) from += 2;
  while (BEFORE.has(at(from))) from++;
  let to = words.length;
  while (to > from && (AFTER.has(at(to - 1)) || !at(to - 1))) to--;
  const core = words.slice(from, to);
  // A pause inside makes two sentences: "Stop. Birch, go on" and "next, run the tests".
  if (core.slice(0, -1).some((word) => paused(word) || !plain(word))) return null;
  const said = core.map(plain).join(" ");
  if (NEW.test(said)) return { do: "new" };
  if (NEXT.test(said)) return { do: "next" };
  const unclear = (names: string[]): Control => ({ do: "unclear", names });
  const stop = STOP.exec(said);
  if (stop) {
    if (stop[1]) return { do: "stop", agent: null };
    const found = pick(stop[3], stop[2], agents);
    if (found.length > 1) return unclear(found.map((agent) => agent.name));
    return found.length ? { do: "stop", agent: found[0] } : null;
  }
  const go = GOTO.exec(said);
  if (!go) return null;
  const [, verb, kind, name, tail] = go;
  const project = kind === "project" || tail !== undefined;
  // "odyn" alone and "switch birch" are not commands: they need the word "project".
  if ((!verb || verb === "switch") && !project) return null;
  const ones = project ? [] : pick(name, kind, agents);
  const places = kind && !project ? [] : pick(name, kind, projects);
  if (ones.length + places.length > 1) {
    return unclear([...ones.map((a) => a.name), ...places.map((p) => `project ${p.name}`)]);
  }
  if (ones.length) return { do: "focus", agent: ones[0] };
  return places.length ? { do: "project", project: places[0] } : null;
}
