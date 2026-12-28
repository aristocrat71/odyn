// The unsent text of the talk bar, one draft for each agent. Kept in memory only.
import type { Browse } from "$lib/history";
import { kept, nextNumber, tag, type Picture } from "$lib/pictures";
import { completed, completedMention, isMention, isSlash, retype } from "$lib/slash";

export type Draft = {
  /** The id of the agent. */
  id: string;
  text: string;
  pictures: Picture[];
  problem: string | null;
  browse: Browse;
  /** The history that `browse` goes through. Another agent can add to the project's list. */
  walked: string[];
  /** What the bar typed into Claude Code's box for a "/" command, so its menu shows. */
  mirrored: string;
  /** How many Tab completions Claude Code still works on. */
  completing: number;
};

type Typing = (id: string, bytes: string) => void;

const blank = (id: string): Draft => ({
  id,
  text: "",
  pictures: [],
  problem: null,
  browse: null,
  walked: [],
  mirrored: "",
  completing: 0,
});

export class Drafts {
  #all = new Map<string, Draft>();
  #make: (draft: Draft) => Draft;

  /** `make` lets the page wrap each new draft in its reactive state. */
  constructor(make: (draft: Draft) => Draft = (draft) => draft) {
    this.#make = make;
  }

  of(id: string): Draft {
    let draft = this.#all.get(id);
    if (!draft) this.#all.set(id, (draft = this.#make(blank(id))));
    return draft;
  }

  /** False for the draft of an agent that closed. */
  holds(draft: Draft): boolean {
    return this.#all.get(draft.id) === draft;
  }

  drop(id: string) {
    const draft = this.#all.get(id);
    if (draft) clear(draft);
    this.#all.delete(id);
  }
}

/** Empties the draft. What Claude Code's box holds of it is not touched. */
export function clear(draft: Draft) {
  draft.text = "";
  draft.problem = null;
  draft.browse = null;
  prune(draft);
}

/** A picture goes when its tag leaves the text, and its thumbnail leaves memory. */
export function prune(draft: Draft) {
  const left = kept(draft.text, draft.pictures);
  if (left.length === draft.pictures.length) return;
  for (const one of draft.pictures) if (!left.includes(one)) URL.revokeObjectURL(one.url);
  draft.pictures = left;
}

/** Adds a picture, its tag in place of `from` to `to`. Gives the place after the tag. */
export function addPicture(
  draft: Draft,
  { path, url }: { path: string; url: string },
  from = draft.text.length,
  to = from,
): number {
  const words = tag(nextNumber(draft.pictures));
  draft.pictures = [...draft.pictures, { n: nextNumber(draft.pictures), path, url }];
  const before = draft.text.slice(0, from);
  const start = before && !/\s$/.test(before) ? `${before} ` : before;
  draft.text = `${start}${words} ${draft.text.slice(to)}`;
  return start.length + words.length + 1;
}

/** The text that Claude Code's box must hold for its menu. */
export function wanted({ text, pictures }: Draft): string {
  return (isSlash(text) && !pictures.length) || isMention(text) ? text : "";
}

export function mirror(draft: Draft, text: string, type: Typing) {
  if (text === draft.mirrored) return;
  type(draft.id, retype(draft.mirrored, text));
  draft.mirrored = text;
}

/** Takes the draft out of the box of an agent that is not open any more. A completion in
 * progress still changes the box, so `finish` does it then. */
export function release(draft: Draft, type: Typing) {
  if (!draft.completing) mirror(draft, "", type);
}

/** Ends a Tab completion: the draft takes over what Claude Code completed in its `box`. */
export function finish(draft: Draft, box: string, open: boolean, type: Typing) {
  draft.completing--;
  const { mirrored } = draft;
  const done = isSlash(mirrored) ? completed(box) : completedMention(mirrored, box);
  if (done && mirrored) {
    type(draft.id, done.keys);
    draft.mirrored = draft.text = done.text;
  }
  if (!open) release(draft, type);
}
