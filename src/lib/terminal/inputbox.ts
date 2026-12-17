// Claude Code draws its own input box: a rule across the screen, the prompt "❯ …", and a
// second rule. Odyn types from its own talk bar, so the pane covers that box.

import { MENTION } from "$lib/slash";

/** The most lines of text the box holds before Claude Code scrolls it. */
const MOST = 20;

const isRule = (line: string, cols: number) => line.length >= cols - 2 && /^─+$/.test(line);
// ❯ is the prompt, ! is shell mode. An empty prompt is the sign alone once trimmed.
const isPrompt = (line: string) => /^[❯>!](\s|$)/.test(line);

/** The first and last row of the input box among the screen's lines. Null: it does not show. */
export function inputBox(lines: string[], cols: number): { from: number; to: number } | null {
  const plain = lines.map((line) => line.trimEnd());
  for (let from = plain.length - 3; from >= 0; from--) {
    if (!isRule(plain[from], cols) || !isPrompt(plain[from + 1])) continue;
    const last = Math.min(plain.length - 1, from + MOST + 1);
    for (let to = from + 2; to <= last; to++) {
      if (isRule(plain[to], cols)) return { from, to };
    }
  }
  return null;
}

/** The last row to cover: the box, then the mode row and hints under it. When Claude Code's
 * command menu takes their place, only the box is covered and the menu stays in sight. */
export function coverEnd(lines: string[], box: { from: number; to: number }): number {
  const command = /^[❯>]?\s*\//;
  const mention = MENTION.test(lines[box.to - 1]?.trimEnd() ?? "");
  const menu = mention || command.test(lines[box.from + 1]?.trimStart() ?? "");
  return menu || command.test(lines[box.to + 1]?.trimStart() ?? "") ? box.to : lines.length - 1;
}

/** The prompt Claude Code suggests, from the cells inside its box: the dim text, unless the
 * box holds text of its own. Its "Try …" placeholder for a new session is no suggestion. */
export function suggestionOf(rows: { char: string; dim: boolean }[][]): string {
  let dim = "";
  for (const row of rows) {
    for (const { char, dim: faint } of row) {
      // Claude Code can draw the spaces between dim words as plain cells.
      if (faint || !char.trim()) dim += char;
      else if (char !== "❯") return "";
    }
    dim += " ";
  }
  const text = dim.replace(/\s+/g, " ").trim();
  return /^Try ".*"$/.test(text) ? "" : text;
}

/** True when the box holds text that is not Claude Code's own: its suggestions and its
 * placeholder are dim. */
export function holdsText(rows: { char: string; dim: boolean }[][]): boolean {
  return rows.some((row) => row.some(({ char, dim }) => !dim && char.trim() && char !== "❯"));
}

/** Claude Code's hint for its queued messages names its key: Ctrl+X, then Ctrl+S. */
const QUEUE_KEY = /ctrl\s*\+\s*x\s+ctrl\s*\+\s*s/i;
/** How many rows above the box the queued messages and their hint can take. */
const QUEUE_ROWS = 8;

/** The row of Claude Code's hint for its queued messages, near its box. -1: no message waits.
 * Text further up is the conversation, which can name the same keys. */
export function queueHint(lines: string[], box: { from: number; to: number }): number {
  const below = lines.findIndex((line, row) => row > box.to && QUEUE_KEY.test(line));
  for (let row = box.from - 1; row >= Math.max(0, box.from - QUEUE_ROWS); row--) {
    if (QUEUE_KEY.test(lines[row])) return row;
  }
  return below;
}

/** Claude Code's count of its background work, from the row under its box that offers to
 * manage it: such as ["1 shell", "2 agents"]. Empty when nothing runs in the background. */
export function backgroundTasks(lines: string[], box: { from: number; to: number }): string[] {
  const row = lines.slice(box.to + 1).find((line) => /↓ to manage|to view tasks/.test(line));
  const parts = row?.split("·").map((part) => part.trim()) ?? [];
  return parts.filter((part) => /^\d+ [\p{L} ]+$/u.test(part));
}
