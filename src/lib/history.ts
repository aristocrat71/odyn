// The texts sent from the talk bar, newest last, one list for each project. ↑ and ↓ in the
// bar go through them, as in Claude Code's own box. Kept in this window's storage.

const KEPT = "odyn.history.";
const MOST = 200;

/** Where the bar is in the history: the entry it shows, and the text it had before. */
export type Browse = { at: number; draft: string } | null;

export function savedHistory(project: string): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEPT + project) ?? "[]");
    if (Array.isArray(list)) return list.filter((entry) => typeof entry === "string");
  } catch {
    // A broken entry is an empty history.
  }
  return [];
}

export function keepHistory(project: string, list: string[]) {
  localStorage.setItem(KEPT + project, JSON.stringify(list));
}

/** The history with `text` as its newest entry. An earlier copy of it goes. */
export function remembered(list: string[], text: string): string[] {
  const entry = text.trim();
  if (!entry) return list;
  return [...list.filter((old) => old !== entry), entry].slice(-MOST);
}

/** One entry back (`by` -1) or forward (+1). Past the newest, the text from before comes
 * back. Null: there is no entry that way. */
export function step(list: string[], browse: Browse, text: string, by: -1 | 1) {
  const at = (browse?.at ?? list.length) + by;
  if (at < 0 || at > list.length || (!browse && by > 0)) return null;
  const draft = browse?.draft ?? text;
  if (at === list.length) return { browse: null, text: draft };
  return { browse: { at, draft }, text: list[at] };
}
