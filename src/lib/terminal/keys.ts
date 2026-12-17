// The key map of the requirements (O24): which keys Odyn passes to the open
// session, and the bytes a terminal sends for each.

export type Platform = "mac" | "windows" | "linux";

export type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">;

/** A key with its place on the keyboard. Alt changes the letter of a key, but not its code. */
export type CodedKey = Key & Pick<KeyboardEvent, "code">;

export type PaneAction = { send: string } | { type: string } | "focus-talk" | "copy" | null;
export type TalkAction = { send: string } | "submit" | "submit-now" | "clear" | null;
/** What a shortcut of Odyn does. `project` counts the tabs from 0. */
export type OdynAction =
  | { project: number }
  | { cycle: 1 | -1 }
  | "new-agent"
  | "add-project"
  | "close-agent"
  | "next-waiting";

/** Where a key is pressed: with an agent open, in the talk bar, or on the wall. */
export type Place =
  | { at: "pane"; appCursor: boolean }
  | { at: "talk"; hasSelection: boolean; empty?: boolean; appCursor?: boolean }
  | { at: "wall" };
export type Route = { odyn: OdynAction } | PaneAction | TalkAction;

const ESC = "\x1b";
/** Claude Code's key to send its queued messages now: Ctrl+X, then Ctrl+S. */
export const SEND_QUEUED = "\x18\x13";

export function platformOf(name: string): Platform {
  if (/mac|iphone|ipad/i.test(name)) return "mac";
  return /^win/i.test(name) ? "windows" : "linux";
}

const letter = (e: Key) => e.key.toLowerCase();
const ctrlEnter = (e: Key) =>
  e.key === "Enter" && e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;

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
  if (ctrlEnter(e)) return { send: SEND_QUEUED };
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
  // A sign goes to the talk bar, as for the free answer of a question. Digits pick in a menu.
  if ([...e.key].length === 1 && /[^\s1-9]/u.test(e.key)) return { type: e.key };
  if (e.shiftKey) return null;
  if (e.key === "Escape") return { send: ESC };
  return menuKey(e, appCursor) ?? (/^[1-9]$/.test(e.key) ? { send: e.key } : null);
}

/** Enter and the arrows, which choose in a menu of the program, such as that of /resume. */
function menuKey(e: Key, appCursor: boolean): { send: string } | null {
  const arrow = appCursor ? ESC + "O" : ESC + "[";
  if (e.key === "Enter") return { send: "\r" };
  if (e.key === "ArrowUp") return { send: arrow + "A" };
  return e.key === "ArrowDown" ? { send: arrow + "B" } : null;
}

/** A key pressed in the talk bar. `null` leaves the key to the text field. `empty`: the
 * bar has no text, so Enter and the arrows go to the program, with its `appCursor` mode. */
export function talkKey(
  e: Key & { isComposing?: boolean },
  platform: Platform,
  hasSelection: boolean,
  empty: { appCursor: boolean } | null = null,
): TalkAction {
  // While an input method composes a character, Enter and Esc belong to it.
  if (e.isComposing) return null;
  const plain = !e.ctrlKey && !e.altKey && !e.metaKey;
  if (empty && plain && !e.shiftKey) {
    const menu = menuKey(e, empty.appCursor);
    if (menu) return menu;
  }
  if (e.key === "Enter" && plain && !e.shiftKey) return "submit";
  if (ctrlEnter(e)) return "submit-now";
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

// With Alt, macOS gives a sign such as "†" for a letter. Then the key's code decides.
function isLetter(e: CodedKey, wanted: string) {
  return /^[a-z]$/i.test(e.key) ? letter(e) === wanted : e.code === `Key${wanted.toUpperCase()}`;
}

/** Odyn's own shortcuts. The project keys, "next waiting", ⌘T and ⌘O use ⌘ on macOS and
 * Ctrl elsewhere. */
export function odynKey(e: CodedKey, platform: Platform, at: Place["at"]): OdynAction | null {
  const { ctrlKey: ctrl, altKey: alt, metaKey: meta, shiftKey: shift } = e;
  const tab = e.key === "Tab" || e.code === "Tab";
  if (tab && ctrl && !alt && !meta) return { cycle: shift ? -1 : 1 };
  // The code is the digit also where the digit row types other signs, as on AZERTY.
  const digit = /^Digit([1-9])$/.exec(e.code);
  const main = platform === "mac" ? meta && !ctrl : ctrl && !meta;
  if (digit && main && !alt && !shift) return { project: Number(digit[1]) - 1 };
  if (main && !alt && !shift && isLetter(e, "j")) return "next-waiting";
  if (main && !alt && !shift && isLetter(e, "t")) return "new-agent";
  if (main && !alt && !shift && isLetter(e, "o")) return "add-project";
  // In the talk bar Alt types signs. AltGr reports Ctrl with Alt, so it is not a shortcut.
  if (at === "talk" || !alt || ctrl || meta || shift) return null;
  if (isLetter(e, "t")) return "new-agent";
  // On the wall no agent shows as open, so there is none to close.
  return isLetter(e, "w") && at === "pane" ? "close-agent" : null;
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
  if (place.at !== "talk") return null;
  const empty = place.empty ? { appCursor: place.appCursor ?? false } : null;
  return talkKey(e, platform, place.hasSelection, empty);
}
