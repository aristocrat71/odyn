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

/** The bytes of Claude Code's image paste key: Ctrl+V, or Alt+V on Windows. */
export function imagePasteKey(platform: Platform): string {
  return platform === "windows" ? ESC + "v" : "\x16";
}

/** True when a paste holds an image and no text, such as a copied screenshot. */
export function isImagePaste(items: readonly { kind: string; type: string }[]): boolean {
  const image = items.some((item) => item.kind === "file" && item.type.startsWith("image/"));
  return image && !items.some((item) => item.kind === "string" && item.type === "text/plain");
}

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
    const paste = platform === "windows" ? e.altKey : e.ctrlKey;
    return paste ? { send: imagePasteKey(platform) } : null;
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
  // On Linux the image paste key is also the text paste key, so the paste event decides.
  if (letter(e) === "v" && !e.metaKey && !e.shiftKey && platform !== "linux") {
    const paste = platform === "windows" ? e.altKey && !e.ctrlKey : e.ctrlKey && !e.altKey;
    if (paste) return { send: imagePasteKey(platform) };
  }
  if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && letter(e) === "c") {
    // Outside macOS, Ctrl+C copies selected text. Otherwise it stops the program.
    return platform !== "mac" && hasSelection ? null : { send: "\x03" };
  }
  return null;
}

/** ⌥W closes the open agent, as in the mock. The key's letter changes with Alt, so this reads the code. */
export function isCloseKey(e: Omit<Key, "key"> & { code: string }): boolean {
  return e.code === "KeyW" && e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey;
}
