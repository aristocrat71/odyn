// Which agent a command in the talk bar is for. A command that starts with the name of
// an agent of the open project is for that agent. Nothing here sends.

/** An agent that a command can name. */
export type Named = { id: string; name: string; status: "running" | "stopped" };

/** `unclear`: the first words fit two or more agents equally well. `text` is what is sent. */
export type Route =
  | { to: "open"; text: string }
  | { to: "named"; agent: Named; text: string }
  | { to: "unclear"; names: string[]; text: string };

/** Words that can stand before a name. */
const FILLERS = new Set("hey hi ok okay yo um uh so and agent session".split(" "));

/** After a name with no pause, these make it the subject of a sentence, not the one addressed. */
const LINKS = new Set(
  "is isnt are was were has had have and or will would should can could did does needs".split(" "),
);

/** What a speech model writes for a tree name, where the spelling is too far to measure. */
export const SOUNDS: Record<string, string[]> = {
  ash: ["ashe", "asch"],
  birch: ["bertch", "burtch", "perch"],
  cedar: ["seeder", "seder", "sedar", "cider"],
  elm: ["alm", "elem", "helm"],
  fir: ["fur", "fer", "furr"],
  oak: ["oke", "oake"],
  hazel: ["hazle", "haizel"],
  rowan: ["roen", "rowing"],
  yew: ["you", "ewe", "yu"],
  alder: ["older", "elder", "altar"],
  maple: ["maypull", "maypole"],
  willow: ["wilo", "willoh"],
};

/** A word as it is compared: lower case, letters and digits only. */
export const plain = (word: string) => word.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

/** True when a pause follows the word: "birch," or "birch." or "birch:". */
export const paused = (word: string) => /[,.:;!?…–—-]$/.test(word);

/** How many letters of a name may be wrong: none in a name of 3, one up to 6, then two. */
export const allowed = (name: string) => (name.length <= 3 ? 0 : name.length <= 6 ? 1 : 2);

/** The number of letters to add, remove or change to make one word from the other. */
export function distance(from: string, to: string): number {
  let row = Array.from({ length: to.length + 1 }, (_, i) => i);
  for (let i = 1; i <= from.length; i++) {
    const next = [i];
    for (let j = 1; j <= to.length; j++) {
      const change = row[j - 1] + (from[i - 1] === to[j - 1] ? 0 : 1);
      next[j] = Math.min(change, row[j] + 1, next[j - 1] + 1);
    }
    row = next;
  }
  return row[to.length];
}

/** How far the said words are from a name: 0 the name, 1 a plural or a sound-alike, then
 * 1 more for each wrong letter. Null: not this name. */
function miss(said: string, name: string, pause: boolean, after: string | null): number | null {
  if (!said || !name) return null;
  if (said === name) return pause || after === null || !LINKS.has(after) ? 0 : null;
  // A near miss counts only before a pause: "pin the version" is not for pine.
  if (!pause) return null;
  const forms = [said, said.replace(/s$/, ""), said.replace(/es$/, "")];
  if (forms.includes(name) || forms.some((form) => SOUNDS[name]?.includes(form))) return 1;
  // The first letter must be right: "Fine, do it" is not for pine.
  if (said[0] !== name[0]) return null;
  const far = Math.min(...forms.map((form) => distance(form, name)));
  return far <= allowed(name) ? far + 1 : null;
}

/** Those of `among` whose name the said words are, as a whole. More than one: equally near. */
export function fits<T extends { name: string }>(said: string, among: T[]): T[] {
  let best = { far: Infinity, found: [] as T[] };
  for (const one of among) {
    const far = miss(plain(said), plain(one.name), true, null);
    if (far === null || far > best.far) continue;
    if (far < best.far) best = { far, found: [] };
    best.found.push(one);
  }
  return best.found;
}

/** Finds the agent that the text names in its first words, and the command that is left. */
export function route(text: string, agents: Named[]): Route {
  const words = [...text.matchAll(/\S+/g)].map((m) => ({ raw: m[0], end: m.index + m[0].length }));
  const word = (at: number) => (at < words.length ? plain(words[at].raw) : null);
  let fillers = 0;
  while (fillers < 3 && FILLERS.has(word(fillers) ?? "")) fillers++;
  let best = { score: Infinity, agents: [] as Named[], next: 0 };
  // A name can be heard as up to three words: "see der" is cedar. It can start with a filler.
  for (let start = fillers; start >= 0; start--) {
    for (let count = 1; count <= 3 && start + count <= words.length; count++) {
      const next = start + count;
      if (count > 1 && paused(words[next - 2].raw)) break;
      const said = words.slice(start, next).map((w) => plain(w.raw)).join("");
      const pause = paused(words[next - 1].raw) || word(next) === "";
      for (const agent of agents) {
        const far = miss(said, plain(agent.name), pause, word(next));
        if (far === null) continue;
        // Nearer is better. Of two that are as near, the one that takes more words.
        const score = far * 10 - count;
        if (score < best.score) best = { score, agents: [agent], next };
        else if (score === best.score && !best.agents.includes(agent)) best.agents.push(agent);
      }
    }
  }
  let rest = best.next;
  while (word(rest) === "") rest++;
  const command = rest > 0 ? text.slice(words[rest - 1].end).trimStart() : "";
  // A name with no command after it is not a command for that agent.
  if (!best.agents.length || !command) return { to: "open", text };
  if (best.agents.length > 1) return { to: "unclear", names: best.agents.map((a) => a.name), text };
  return { to: "named", agent: best.agents[0], text: command };
}
