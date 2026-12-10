// Claude Code sets the terminal's title to the topic of its conversation. Odyn names the
// agent after it, until the owner gives the agent a name of their own.

// The talk bar hears a name of up to three words, so it can still be said.
const MOST_WORDS = 3;
/** As `MAX_CHARS` in crates/odyn-core/src/name.rs. */
const MOST_CHARS = 24;
const DEFAULT = "claude code";
const OWNER_NAMED = "odyn.owner-named";

/** The agent's name in a title: no status sign, at most 3 words and 24 characters.
 * Null for Claude Code's own name, which it shows before there is a topic. */
export function titleName(title: string): string | null {
  // A name holds letters, digits, spaces, "-", "_" and ".". The sign before the topic goes.
  const words = title
    .replace(/[^\p{L}\p{N} ._-]/gu, " ")
    .split(/\s+/)
    .filter((word) => /[\p{L}\p{N}]/u.test(word))
    .slice(0, MOST_WORDS);
  while (words.length > 1 && words.join(" ").length > MOST_CHARS) words.pop();
  const name = words.join(" ").slice(0, MOST_CHARS).trim();
  return name && name.toLowerCase() !== DEFAULT ? name : null;
}

/** The names to try in turn: another agent of the project may have the same topic. */
export function nameChoices(name: string): string[] {
  const numbered = [2, 3].map((n) => `${name.slice(0, MOST_CHARS - 2).trim()} ${n}`);
  return [name, ...numbered];
}

function ownerNamed(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(OWNER_NAMED) ?? "[]"));
  } catch {
    return new Set();
  }
}

/** True when the owner named the agent. Its name then stays. */
export function isOwnerNamed(id: string): boolean {
  return ownerNamed().has(id);
}

export function markOwnerNamed(id: string) {
  const ids = ownerNamed().add(id);
  localStorage.setItem(OWNER_NAMED, JSON.stringify([...ids]));
}
