// The key map of the requirements (O24): which keys Odyn passes to the open
// session, and the bytes a terminal sends for each.

export type Platform = "mac" | "windows" | "linux";

export type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">;

/** A key with its place on the keyboard. Alt changes the letter of a key, but not its code. */
export type CodedKey = Key & Pick<KeyboardEvent, "code">;

export type PaneAction = { send: string } | "focus-talk" | "copy" | null;
export type TalkAction = { send: string } | "submit" | "clear" | null;
/** What a shortcut of Odyn does. `project` counts the tabs from 0. */
export type OdynAction = { project: number } | { cycle: 1 | -1 } | "new-agent" | "close-agent";

/** Where a key is pressed: with an agent open, in the talk bar, or on the wall. */
export type Place =
  | { at: "pane"; appCursor: boolean }
  | { at: "talk"; hasSelection: boolean }
  | { at: "wall" };
export type Route = { odyn: OdynAction } | PaneAction | TalkAction;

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

// With Alt, macOS gives a sign such as "†" for a letter. Then the key's code decides.
function altLetter(e: CodedKey, wanted: string) {
  return /^[a-z]$/i.test(e.key) ? letter(e) === wanted : e.code === `Key${wanted.toUpperCase()}`;
}

/** Odyn's own shortcuts. The project keys are ⌘1 to ⌘9 on macOS and Ctrl+1 to Ctrl+9 elsewhere. */
export function odynKey(e: CodedKey, platform: Platform, at: Place["at"]): OdynAction | null {
  const { ctrlKey: ctrl, altKey: alt, metaKey: meta, shiftKey: shift } = e;
  const tab = e.key === "Tab" || e.code === "Tab";
  if (tab && ctrl && !alt && !meta) return { cycle: shift ? -1 : 1 };
  // The code is the digit also where the digit row types other signs, as on AZERTY.
  const digit = /^Digit([1-9])$/.exec(e.code);
  const main = platform === "mac" ? meta && !ctrl : ctrl && !meta;
  if (digit && main && !alt && !shift) return { project: Number(digit[1]) - 1 };
  // In the talk bar Alt types signs. AltGr reports Ctrl with Alt, so it is not a shortcut.
  if (at === "talk" || !alt || ctrl || meta || shift) return null;
  if (altLetter(e, "t")) return "new-agent";
  // On the wall no agent shows as open, so there is none to close.
  return altLetter(e, "w") && at === "pane" ? "close-agent" : null;
}

/** Where a key goes: to Odyn, to the open agent as bytes, or to the talk bar. Null: nowhere. */
export function routeKey(
  e: CodedKey & { isComposing?: boolean },
  platform: Platform,
  place: Place,
): Route {
  const odyn = e.isComposing ? null : odynKey(e, platform, place.at);
  if (odyn !== null) return { odyn };
  if (place.at === "pane") return paneKey(e, platform, place.appCursor);
  return place.at === "talk" ? talkKey(e, platform, place.hasSelection) : null;
}
