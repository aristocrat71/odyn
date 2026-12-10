// A "/" command or an "@" mention goes into Claude Code's own input box while the owner types
// it. Claude Code then shows its own menu, which the pane leaves uncovered.

const BACKSPACE = "\x7f";

/** True for text that Claude Code's command menu answers: one line that starts with "/". */
export const isSlash = (text: string) => text.startsWith("/") && !text.includes("\n");

/** True while the last word of one line is an "@" mention, as of a file. */
export const isMention = (text: string) => !text.includes("\n") && /(^|\s)@\S*$/.test(text);

/** The keys that turn the box's text `from` into `to`: backspaces, then the new end. */
export function retype(from: string, to: string): string {
  const [old, wanted] = [[...from], [...to]];
  let same = 0;
  while (same < old.length && same < wanted.length && old[same] === wanted[same]) same++;
  return BACKSPACE.repeat(old.length - same) + wanted.slice(same).join("");
}

/** After Tab, the command that Claude Code completed in its box, with a space to go on.
 * The box also shows a hint for the arguments, such as "[model]", which is not taken. */
export function completed(box: string): { text: string; keys: string } | null {
  const command = box.split(/\s+/).find((word) => word.startsWith("/"));
  if (!command) return null;
  const text = `${command} `;
  return { text, keys: BACKSPACE.repeat([...command].length + 1) + text };
}

/** After Tab, the mention that Claude Code completed in its box takes the place of the one
 * in `text`. `keys` types the whole text again over the box. A folder stays open, without the
 * space, so that Claude Code lists what is in it. */
export function completedMention(text: string, box: string): { text: string; keys: string } | null {
  const mention = box.match(/@("[^"]*"|\S+)/g)?.at(-1);
  if (!mention || !isMention(text)) return null;
  const done = text.replace(/@\S*$/, mention);
  const next = mention.endsWith("/") ? done : `${done} `;
  return { text: next, keys: BACKSPACE.repeat([...done].length + 1) + next };
}

/** The mention one folder up: "@src/lib/" and "@src/li" become "@src/", "@src/" becomes "@". */
export function upMention(text: string): string | null {
  const mention = /@\S*$/.exec(text);
  if (!mention || !isMention(text)) return null;
  const path = mention[0].slice(1).replace(/\/$/, "");
  const cut = path.lastIndexOf("/");
  return text.slice(0, mention.index) + "@" + (cut < 0 ? "" : path.slice(0, cut + 1));
}
