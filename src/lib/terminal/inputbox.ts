// Claude Code draws its own input box: a rule across the screen, the prompt "❯ …", and a
// second rule. Odyn types from its own talk bar, so the pane covers that box.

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
