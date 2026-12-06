// The text of the talk bar: what the owner types, and what Odyn hears. Nothing here
// sends: a transcript only becomes text in the bar, and the owner's Enter sends it.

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
