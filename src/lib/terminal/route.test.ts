// The key map of the requirements (section 11), row by row, in each place and on each platform.
// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { isTalkKey, odynKey, routeKey, talkKeyName, type CodedKey, type Place, type Platform, type Route } from "./keys";

const PLATFORMS: Platform[] = ["mac", "windows", "linux"];
const PLACES: Place[] = [
  { at: "pane", appCursor: false },
  { at: "talk", hasSelection: false },
  { at: "wall" },
];
type Mods = Partial<Pick<CodedKey, "ctrlKey" | "altKey" | "metaKey" | "shiftKey">>;

const key = (name: string, code: string, mods: Mods = {}): CodedKey => ({
  key: name,
  code,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  shiftKey: false,
  ...mods,
});
const ctrl: Mods = { ctrlKey: true };
const alt: Mods = { altKey: true };
const shift: Mods = { shiftKey: true };
/** ⌘ on macOS, Ctrl elsewhere. */
const main = (platform: Platform): Mods => (platform === "mac" ? { metaKey: true } : ctrl);
/** macOS types a sign for ⌥ with a letter. Elsewhere the letter stays. */
const option = (letter: string, sign: string, platform: Platform) =>
  key(platform === "mac" ? sign : letter, `Key${letter.toUpperCase()}`, alt);

type Goes = "odyn" | "session" | "bar" | "nowhere";
function goes(route: Route): Goes | "copy" {
  if (route === null) return "nowhere";
  if (typeof route === "string") return route === "copy" ? "copy" : "bar";
  return "odyn" in route ? "odyn" : "session";
}

type Row = [string, (platform: Platform) => CodedKey, pane: Goes, talk: Goes, wall: Goes];
const digits = [..."123456789"];
const ROWS: Row[] = [
  // Space is no talk key: the page holds Option for that. In the bar it types a space.
  ["Space", () => key(" ", "Space"), "nowhere", "nowhere", "nowhere"],
  ["/", () => key("/", "Slash"), "bar", "nowhere", "nowhere"],
  ...digits.map((d): Row => [`⌘${d}`, (p) => key(d, `Digit${d}`, main(p)), "odyn", "odyn", "odyn"]),
  ["⌃Tab", () => key("Tab", "Tab", ctrl), "odyn", "odyn", "odyn"],
  ["⌃⇧Tab", () => key("Tab", "Tab", { ...ctrl, ...shift }), "odyn", "odyn", "odyn"],
  ["⌘J", (p) => key("j", "KeyJ", main(p)), "odyn", "odyn", "odyn"],
  ["⌘T", (p) => key("t", "KeyT", main(p)), "odyn", "odyn", "odyn"],
  ["⌘O", (p) => key("o", "KeyO", main(p)), "odyn", "odyn", "odyn"],
  ["⌥T", (p) => option("t", "†", p), "odyn", "nowhere", "odyn"],
  ["⌥W", (p) => option("w", "∑", p), "odyn", "nowhere", "nowhere"],
  ["Enter", () => key("Enter", "Enter"), "session", "bar", "nowhere"],
  ["↑", () => key("ArrowUp", "ArrowUp"), "session", "nowhere", "nowhere"],
  ["↓", () => key("ArrowDown", "ArrowDown"), "session", "nowhere", "nowhere"],
  ...digits.map((d): Row => [d, () => key(d, `Digit${d}`), "session", "nowhere", "nowhere"]),
  ["Tab", () => key("Tab", "Tab"), "session", "nowhere", "nowhere"],
  ["⇧Tab", () => key("Tab", "Tab", shift), "session", "nowhere", "nowhere"],
  ["Ctrl+C", () => key("c", "KeyC", ctrl), "session", "session", "nowhere"],
  ["Esc", () => key("Escape", "Escape"), "session", "bar", "nowhere"],
  ["⇧Enter", () => key("Enter", "Enter", shift), "nowhere", "nowhere", "nowhere"],
];

test("each key of the key map goes where the map says, in each place, on each platform", () => {
  for (const platform of PLATFORMS) {
    for (const [name, press, ...wanted] of ROWS) {
      PLACES.forEach((place, at) => {
        const got = goes(routeKey(press(platform), platform, place));
        expect(`${platform} ${place.at} ${name}: ${got}`).toBe(
          `${platform} ${place.at} ${name}: ${wanted[at]}`,
        );
      });
    }
  }
});

test("the image paste key goes to the session: Ctrl+V, or Alt+V on Windows", () => {
  const [pane, talk, wall] = PLACES;
  const paste = (p: Platform) => key("v", "KeyV", p === "windows" ? alt : ctrl);
  for (const platform of PLATFORMS) {
    const bytes = platform === "windows" ? "\x1bv" : "\x16";
    expect(routeKey(paste(platform), platform, pane)).toEqual({ send: bytes });
    expect(routeKey(paste(platform), platform, wall)).toBeNull();
  }
  expect(routeKey(paste("mac"), "mac", talk)).toEqual({ send: "\x16" });
  expect(routeKey(paste("windows"), "windows", talk)).toEqual({ send: "\x1bv" });
  // On Linux Ctrl+V also pastes text into the bar, so the paste event decides there.
  expect(routeKey(paste("linux"), "linux", talk)).toBeNull();
});

test("an empty talk bar gives Enter and the arrows to the menu of the program", () => {
  const empty: Place = { at: "talk", hasSelection: false, empty: true, appCursor: false };
  for (const platform of PLATFORMS) {
    expect(routeKey(key("ArrowUp", "ArrowUp"), platform, empty)).toEqual({ send: "\x1b[A" });
    expect(routeKey(key("ArrowDown", "ArrowDown"), platform, empty)).toEqual({ send: "\x1b[B" });
    expect(routeKey(key("Enter", "Enter"), platform, empty)).toEqual({ send: "\r" });
    const cursor = { ...empty, appCursor: true };
    expect(routeKey(key("ArrowUp", "ArrowUp"), platform, cursor)).toEqual({ send: "\x1bOA" });
    // Esc still leaves the bar, and Shift+Enter or a digit stay with it.
    expect(routeKey(key("Escape", "Escape"), platform, empty)).toBe("clear");
    expect(routeKey(key("Enter", "Enter", shift), platform, empty)).toBeNull();
    expect(routeKey(key("1", "Digit1"), platform, empty)).toBeNull();
    expect(routeKey(key("ArrowUp", "ArrowUp", alt), platform, empty)).toBeNull();
  }
});

test("Odyn's keys give their actions", () => {
  expect(odynKey(key("3", "Digit3", { metaKey: true }), "mac", "pane")).toEqual({ project: 2 });
  expect(odynKey(key("9", "Digit9", ctrl), "linux", "wall")).toEqual({ project: 8 });
  expect(odynKey(key("Tab", "Tab", ctrl), "mac", "talk")).toEqual({ cycle: 1 });
  expect(odynKey(key("Tab", "Tab", { ...ctrl, ...shift }), "windows", "pane")).toEqual({
    cycle: -1,
  });
  expect(odynKey(key("†", "KeyT", alt), "mac", "wall")).toBe("new-agent");
  expect(odynKey(key("∑", "KeyW", alt), "mac", "pane")).toBe("close-agent");
  expect(odynKey(key("w", "KeyW", alt), "windows", "pane")).toBe("close-agent");
  expect(odynKey(key("j", "KeyJ", { metaKey: true }), "mac", "talk")).toBe("next-waiting");
  expect(odynKey(key("j", "KeyJ", ctrl), "linux", "wall")).toBe("next-waiting");
  expect(odynKey(key("t", "KeyT", { metaKey: true }), "mac", "pane")).toBe("new-agent");
  expect(odynKey(key("t", "KeyT", ctrl), "windows", "talk")).toBe("new-agent");
  expect(odynKey(key("o", "KeyO", { metaKey: true }), "mac", "wall")).toBe("add-project");
  expect(odynKey(key("o", "KeyO", ctrl), "linux", "pane")).toBe("add-project");
  expect(odynKey(key("t", "KeyT", ctrl), "mac", "pane")).toBeNull();
  expect(odynKey(key("O", "KeyO", { metaKey: true, ...shift }), "mac", "pane")).toBeNull();
});

test("the project keys are ⌘ on macOS only, and Ctrl elsewhere only", () => {
  const pane = PLACES[0];
  expect(routeKey(key("1", "Digit1", ctrl), "mac", pane)).toBeNull();
  expect(routeKey(key("1", "Digit1", { metaKey: true }), "windows", pane)).toBeNull();
  expect(routeKey(key("1", "Digit1", { metaKey: true }), "linux", pane)).toBeNull();
  expect(routeKey(key("¡", "Digit1", alt), "mac", pane)).toBeNull();
  expect(routeKey(key("0", "Digit0", { metaKey: true }), "mac", pane)).toBeNull();
  expect(routeKey(key("1", "Numpad1", { metaKey: true }), "mac", pane)).toBeNull();
  expect(routeKey(key("j", "KeyJ", ctrl), "mac", pane)).toBeNull();
  expect(routeKey(key("j", "KeyJ", { metaKey: true }), "windows", pane)).toBeNull();
  expect(routeKey(key("J", "KeyJ", { metaKey: true, ...shift }), "mac", pane)).toBeNull();
  expect(routeKey(key("∆", "KeyJ", { metaKey: true, ...alt }), "mac", pane)).toBeNull();
  // ⌘⇧3 and ⌘⇧4 take screenshots on macOS.
  expect(routeKey(key("3", "Digit3", { metaKey: true, ...shift }), "mac", pane)).toBeNull();
});

test("keyboard layouts: the digit row and the letter decide, not the sign", () => {
  // AZERTY types "&" on the 1 key. Its Ctrl+Alt (AltGr) signs are not shortcuts.
  expect(odynKey(key("&", "Digit1", { metaKey: true }), "mac", "pane")).toEqual({ project: 0 });
  expect(odynKey(key("&", "Digit1", ctrl), "windows", "pane")).toEqual({ project: 0 });
  expect(odynKey(key("{", "Digit4", { ...ctrl, ...alt }), "windows", "pane")).toBeNull();
  expect(odynKey(key("t", "KeyT", { ...ctrl, ...alt }), "windows", "pane")).toBeNull();
  // Outside macOS the letter stays with Alt, so a layout that moves W still closes with W.
  expect(odynKey(key("w", "Comma", alt), "linux", "pane")).toBe("close-agent");
  expect(odynKey(key("z", "KeyW", alt), "linux", "pane")).toBeNull();
  // A dead key, or a letter of another script, has no Latin letter: the code decides.
  expect(odynKey(key("Dead", "KeyT", alt), "mac", "pane")).toBe("new-agent");
  expect(odynKey(key("ц", "KeyW", alt), "windows", "pane")).toBe("close-agent");
  expect(odynKey(key("о", "KeyJ", ctrl), "windows", "pane")).toBe("next-waiting");
});

test("near misses are not shortcuts", () => {
  const pane = PLACES[0];
  for (const mods of [{ ...alt, ...shift }, { ...alt, metaKey: true }, { ...alt, ...ctrl }, {}]) {
    expect(odynKey(key("w", "KeyW", mods), "linux", "pane")).toBeNull();
    expect(odynKey(key("t", "KeyT", mods), "linux", "pane")).toBeNull();
  }
  expect(routeKey(key("Tab", "Tab", { ...ctrl, ...alt }), "windows", pane)).toBeNull();
  expect(routeKey(key("Tab", "Tab", { ...ctrl, metaKey: true }), "mac", pane)).toBeNull();
  // While an input method composes, every key belongs to it.
  const composing = { ...key("Tab", "Tab", ctrl), isComposing: true };
  expect(routeKey(composing, "mac", PLACES[1])).toBeNull();
});

test("on the wall no key goes to a session, and Odyn's keys never do", () => {
  const keys = ["Enter", "Escape", "ArrowUp", "ArrowDown", "Tab", " ", "/"];
  const names = [...keys, "c", "v", "t", "w", "j"];
  const sets: Mods[] = [{}, ctrl, alt, shift, { metaKey: true }, { ...ctrl, ...shift }];
  for (const platform of PLATFORMS) {
    for (const mods of sets) {
      for (const name of [...names, ...digits]) {
        const code = /^\d$/.test(name) ? `Digit${name}` : `Key${name.toUpperCase()}`;
        const pressed = key(name, name.length > 1 ? name : code, mods);
        expect(goes(routeKey(pressed, platform, { at: "wall" }))).not.toBe("session");
        if (odynKey(pressed, platform, "pane") === null) continue;
        for (const place of PLACES) {
          expect(goes(routeKey(pressed, platform, place))).not.toBe("session");
        }
      }
    }
  }
});

test("Space is no talk key: nothing with an agent open, a space in the talk bar", () => {
  const [pane, talk, wall] = PLACES;
  for (const platform of PLATFORMS) {
    // Null leaves the key to the text field, or to nobody.
    for (const place of [pane, talk, wall]) {
      expect(routeKey(key(" ", "Space"), platform, place)).toBeNull();
    }
  }
});

test("Option held alone is the talk key, and not with another modifier", () => {
  // Only the right key talks: the left one jumps words, as ⌥← and ⌥→.
  expect(isTalkKey(key("Alt", "AltLeft", alt))).toBe(false);
  expect(isTalkKey(key("Alt", "AltRight", alt))).toBe(true);
  expect(isTalkKey(key("AltGraph", "AltRight", { ...alt, ctrlKey: true }))).toBe(true);
  for (const mods of [ctrl, shift, { metaKey: true }]) {
    expect(isTalkKey(key("Alt", "AltRight", { ...alt, ...mods }))).toBe(false);
  }
  expect(isTalkKey(key("†", "KeyT", alt))).toBe(false);
  expect(isTalkKey(key(" ", "Space"))).toBe(false);
  expect(talkKeyName("mac")).toBe("right Option");
  expect(talkKeyName("windows")).toBe("right Alt");
});
