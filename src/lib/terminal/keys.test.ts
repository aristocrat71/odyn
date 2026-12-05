// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import {
  imagePasteKey,
  isCloseKey,
  isImagePaste,
  paneKey,
  platformOf,
  talkKey,
  type Key,
} from "./keys";

const key = (name: string, mods: Partial<Key> = {}): Key => ({
  key: name,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  shiftKey: false,
  ...mods,
});
const ctrl = { ctrlKey: true };
const shift = { shiftKey: true };
const pane = (name: string, mods: Partial<Key> = {}) => paneKey(key(name, mods), "mac", false);

test("the passed keys become the bytes a terminal sends", () => {
  expect(pane("Enter")).toEqual({ send: "\r" });
  expect(pane("Escape")).toEqual({ send: "\x1b" });
  expect(pane("ArrowUp")).toEqual({ send: "\x1b[A" });
  expect(pane("ArrowDown")).toEqual({ send: "\x1b[B" });
  expect(pane("Tab")).toEqual({ send: "\t" });
  expect(pane("Tab", shift)).toEqual({ send: "\x1b[Z" });
  expect(pane("c", ctrl)).toEqual({ send: "\x03" });
  expect(pane("v", ctrl)).toEqual({ send: "\x16" });
  for (const digit of "123456789") expect(pane(digit)).toEqual({ send: digit });
});

test("arrows follow the program's application cursor mode", () => {
  expect(paneKey(key("ArrowUp"), "mac", true)).toEqual({ send: "\x1bOA" });
  expect(paneKey(key("ArrowDown"), "mac", true)).toEqual({ send: "\x1bOB" });
});

test("other keys do nothing", () => {
  const others = ["a", "0", " ", "Backspace", "ArrowLeft", "ArrowRight", "F1", "Shift", "Control"];
  for (const name of others) expect(pane(name)).toBeNull();
  expect(pane("Enter", shift)).toBeNull();
  expect(pane("Escape", shift)).toBeNull();
  expect(pane("ArrowUp", shift)).toBeNull();
  expect(pane("!", shift)).toBeNull();
  expect(pane("d", ctrl)).toBeNull();
  expect(pane("C", { ...ctrl, ...shift })).toBeNull();
  expect(pane("c", { ctrlKey: true, altKey: true })).toBeNull();
  expect(pane("1", { metaKey: true })).toBeNull();
  expect(pane("v", { metaKey: true })).toBeNull();
  expect(pane("Tab", ctrl)).toBeNull();
  expect(pane("√", { altKey: true })).toBeNull();
});

test("the image paste key is Alt+V on Windows and Ctrl+V elsewhere", () => {
  expect(paneKey(key("v", { altKey: true }), "windows", false)).toEqual({ send: "\x1bv" });
  expect(paneKey(key("v", ctrl), "windows", false)).toBeNull();
  expect(paneKey(key("v", ctrl), "linux", false)).toEqual({ send: "\x16" });
  expect(paneKey(key("v", { altKey: true }), "linux", false)).toBeNull();
});

test("slash focuses the talk bar, with or without Shift", () => {
  expect(pane("/")).toBe("focus-talk");
  expect(pane("/", shift)).toBe("focus-talk");
});

test("copy is ⌘C on macOS and Ctrl+Shift+C elsewhere", () => {
  expect(pane("c", { metaKey: true })).toBe("copy");
  expect(paneKey(key("C", { ...ctrl, ...shift }), "linux", false)).toBe("copy");
  expect(paneKey(key("C", { ...ctrl, ...shift }), "windows", false)).toBe("copy");
  expect(paneKey(key("c", ctrl), "linux", false)).toEqual({ send: "\x03" });
});

test("in the talk bar Enter sends, Shift+Enter is a new line and Esc clears", () => {
  expect(talkKey(key("Enter"), "mac", false)).toBe("submit");
  expect(talkKey(key("Enter", shift), "mac", false)).toBeNull();
  expect(talkKey(key("Escape"), "mac", false)).toBe("clear");
  expect(talkKey({ ...key("Enter"), isComposing: true }, "mac", false)).toBeNull();
});

test("the talk bar keeps the keys that edit its text", () => {
  for (const name of ["a", "1", "/", " ", "Tab", "ArrowUp", "ArrowDown", "Backspace"]) {
    expect(talkKey(key(name), "mac", false)).toBeNull();
  }
  expect(talkKey(key("v", ctrl), "linux", false)).toBeNull();
  expect(talkKey(key("c", { metaKey: true }), "mac", true)).toBeNull();
});

test("Ctrl+C in the talk bar stops the program, unless it copies a selection", () => {
  expect(talkKey(key("c", ctrl), "mac", false)).toEqual({ send: "\x03" });
  expect(talkKey(key("c", ctrl), "mac", true)).toEqual({ send: "\x03" });
  expect(talkKey(key("c", ctrl), "linux", false)).toEqual({ send: "\x03" });
  expect(talkKey(key("c", ctrl), "linux", true)).toBeNull();
});

test("the image paste key goes from the talk bar to the session", () => {
  expect(talkKey(key("v", ctrl), "mac", false)).toEqual({ send: "\x16" });
  expect(talkKey(key("v", { altKey: true }), "windows", false)).toEqual({ send: "\x1bv" });
  // These are the keys that paste text into the bar.
  expect(talkKey(key("v", { metaKey: true }), "mac", false)).toBeNull();
  expect(talkKey(key("v", ctrl), "windows", false)).toBeNull();
  expect(talkKey(key("v", ctrl), "linux", false)).toBeNull();
  expect(talkKey(key("v", { ctrlKey: true, altKey: true }), "windows", false)).toBeNull();
});

test("a paste with an image and no text is an image paste", () => {
  const file = (type: string) => ({ kind: "file", type });
  const text = (type: string) => ({ kind: "string", type });
  expect(isImagePaste([file("image/png")])).toBe(true);
  expect(isImagePaste([text("text/html"), file("image/png")])).toBe(true);
  expect(isImagePaste([text("text/plain"), file("image/png")])).toBe(false);
  expect(isImagePaste([text("text/plain")])).toBe(false);
  expect(isImagePaste([file("application/pdf")])).toBe(false);
  expect(isImagePaste([])).toBe(false);
  expect(imagePasteKey("mac")).toBe("\x16");
  expect(imagePasteKey("linux")).toBe("\x16");
  expect(imagePasteKey("windows")).toBe("\x1bv");
});

test("the platform comes from the browser's platform name", () => {
  expect(platformOf("MacIntel")).toBe("mac");
  expect(platformOf("Win32")).toBe("windows");
  expect(platformOf("Linux x86_64")).toBe("linux");
});

test("only Alt+W closes the open agent", () => {
  const w = (mods: Partial<Key> = {}) => isCloseKey({ ...key("∑", mods), code: "KeyW" });
  expect(w({ altKey: true })).toBe(true);
  expect(w()).toBe(false);
  expect(w({ altKey: true, ctrlKey: true })).toBe(false);
  expect(w({ altKey: true, metaKey: true })).toBe(false);
  expect(w({ altKey: true, shiftKey: true })).toBe(false);
  expect(isCloseKey({ ...key("†", { altKey: true }), code: "KeyT" })).toBe(false);
});
