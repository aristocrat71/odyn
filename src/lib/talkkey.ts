// The talk key: one key that records while it is held alone. The owner picks it in the help
// panel, and it is kept in this window's storage.
import type { CodedKey, Platform } from "$lib/terminal/keys";

export type TalkKey = { code: string; label: string };

export const DEFAULT_TALK_KEY: TalkKey = { code: "Backslash", label: "\\" };
const KEPT = "odyn.talkKey";
const MODIFIER = /^(Alt|Control|Meta|Shift)(Left|Right)$/;
/** Keys that do something of their own, and so cannot talk. */
const BUSY = ["Escape", "Enter", "Tab", "Backspace", "Delete", "CapsLock"];

export function savedTalkKey(): TalkKey {
  try {
    const kept = JSON.parse(localStorage.getItem(KEPT) ?? "null");
    if (typeof kept?.code === "string" && typeof kept?.label === "string") return kept;
  } catch {
    // A broken entry is the default key.
  }
  return DEFAULT_TALK_KEY;
}

export function keepTalkKey(key: TalkKey) {
  localStorage.setItem(KEPT, JSON.stringify(key));
}

/** True for Option, Control, Command or Shift: held, they type nothing. */
export const isModifier = (key: TalkKey) => MODIFIER.test(key.code);

/** The pressed key as a talk key, or null for a key that cannot be one. */
export function talkKeyOf(e: CodedKey, platform: Platform): TalkKey | null {
  if (BUSY.includes(e.key) || e.key.startsWith("Arrow")) return null;
  const modifier = MODIFIER.exec(e.code);
  if (modifier) {
    const mac = { Alt: "⌥", Control: "⌃", Meta: "⌘", Shift: "⇧" };
    const other = { Alt: "Alt", Control: "Ctrl", Meta: "Win", Shift: "Shift" };
    const name = (platform === "mac" ? mac : other)[modifier[1] as keyof typeof mac];
    return { code: e.code, label: `${modifier[2].toLowerCase()} ${name}` };
  }
  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || !e.code) return null;
  const label = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return { code: e.code, label };
}

/** True for the talk key held alone: no other modifier is down. */
export function isTalkKey(e: CodedKey, key: TalkKey): boolean {
  if (e.code !== key.code) return false;
  const own = MODIFIER.exec(key.code)?.[1];
  const down = { Alt: e.altKey, Control: e.ctrlKey, Meta: e.metaKey, Shift: e.shiftKey };
  return Object.entries(down).every(([name, on]) => name === own || !on);
}
