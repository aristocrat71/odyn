// The key map of the requirements (O24): which keys Odyn passes to the open
// session, and the bytes a terminal sends for each.

export type Platform = "mac" | "windows" | "linux";

export type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">;

export type PaneAction = { send: string } | "focus-talk" | "copy" | null;
export type TalkAction = { send: string } | "submit" | "clear" | null;

const ESC = "\x1b";

export function platformOf(name: string): Platform {
  if (/mac|iphone|ipad/i.test(name)) return "mac";
  return /^win/i.test(name) ? "windows" : "linux";
}

const letter = (e: Key) => e.key.toLowerCase();

// Ctrl+C is the session's stop key, so copy is ⌘C on macOS and Ctrl+Shift+C elsewhere.
function isCopy(e: Key, platform: Platform) {
  if (letter(e) !== "c" || e.altKey) return false;
  return platform === "mac" ? e.metaKey && !e.ctrlKey : e.ctrlKey && e.shiftKey && !e.metaKey;
}

/** A key pressed while the talk bar is not focused. `appCursor` is the program's DECCKM mode. */
export function paneKey(e: Key, platform: Platform, appCursor: boolean): PaneAction {
  if (isCopy(e, platform)) return "copy";
  if (e.metaKey) return null;
  if (e.ctrlKey || e.altKey) {
    if (e.shiftKey || (e.ctrlKey && e.altKey)) return null;
    if (e.ctrlKey && letter(e) === "c") return { send: "\x03" };
    // The image paste key of Claude Code: Ctrl+V, or Alt+V on Windows.
    if (letter(e) !== "v") return null;
    if (platform === "windows") return e.altKey ? { send: ESC + "v" } : null;
    return e.ctrlKey ? { send: "\x16" } : null;
  }
  if (e.key === "Tab") return { send: e.shiftKey ? ESC + "[Z" : "\t" };
  // Some keyboard layouts type "/" with Shift.
  if (e.key === "/") return "focus-talk";
  if (e.shiftKey) return null;
  const arrow = appCursor ? ESC + "O" : ESC + "[";
  switch (e.key) {
    case "Enter":
      return { send: "\r" };
    case "Escape":
      return { send: ESC };
    case "ArrowUp":
      return { send: arrow + "A" };
    case "ArrowDown":
      return { send: arrow + "B" };
  }
  return /^[1-9]$/.test(e.key) ? { send: e.key } : null;
}

/** A key pressed in the talk bar. `null` leaves the key to the text field. */
export function talkKey(
  e: Key & { isComposing?: boolean },
  platform: Platform,
  hasSelection: boolean,
): TalkAction {
  // While an input method composes a character, Enter and Esc belong to it.
  if (e.isComposing) return null;
  const plain = !e.ctrlKey && !e.altKey && !e.metaKey;
  if (e.key === "Enter" && plain && !e.shiftKey) return "submit";
  if (e.key === "Escape" && plain && !e.shiftKey) return "clear";
  if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && letter(e) === "c") {
    // Outside macOS, Ctrl+C copies selected text. Otherwise it stops the program.
    return platform !== "mac" && hasSelection ? null : { send: "\x03" };
  }
  return null;
}
