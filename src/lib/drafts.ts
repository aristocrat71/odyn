// The unsent text of the talk bar, one draft for each agent. Kept in memory only.
import type { Browse } from "$lib/history";
import { kept, nextNumber, tag, type Picture } from "$lib/pictures";

export type Draft = {
  /** The id of the agent. */
  id: string;
  text: string;
  pictures: Picture[];
  problem: string | null;
  browse: Browse;
  /** The history that `browse` goes through. Another agent can add to the project's list. */
  walked: string[];
};

const blank = (id: string): Draft => ({
  id,
  text: "",
  pictures: [],
  problem: null,
  browse: null,
  walked: [],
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
