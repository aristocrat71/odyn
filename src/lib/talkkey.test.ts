// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { isModifier, isTalkKey, talkKeyOf, DEFAULT_TALK_KEY } from "./talkkey";
import type { CodedKey } from "./terminal/keys";

const key = (name: string, code: string, mods: Partial<CodedKey> = {}): CodedKey => ({
  key: name,
  code,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  shiftKey: false,
  ...mods,
});

test("the default talk key is \\ held alone, and Shift+\\ still types |", () => {
  expect(isTalkKey(key("\\", "Backslash"), DEFAULT_TALK_KEY)).toBe(true);
  expect(isTalkKey(key("|", "Backslash", { shiftKey: true }), DEFAULT_TALK_KEY)).toBe(false);
  expect(isTalkKey(key("a", "KeyA"), DEFAULT_TALK_KEY)).toBe(false);
  expect(isModifier(DEFAULT_TALK_KEY)).toBe(false);
});

test("a modifier talks alone, and not with another modifier", () => {
  const right = talkKeyOf(key("Alt", "AltRight", { altKey: true }), "mac")!;
  expect(right).toEqual({ code: "AltRight", label: "right ⌥" });
  expect(isModifier(right)).toBe(true);
  expect(isTalkKey(key("Alt", "AltRight", { altKey: true }), right)).toBe(true);
  expect(isTalkKey(key("Alt", "AltLeft", { altKey: true }), right)).toBe(false);
  expect(isTalkKey(key("Alt", "AltRight", { altKey: true, metaKey: true }), right)).toBe(false);
  expect(talkKeyOf(key("Control", "ControlLeft", { ctrlKey: true }), "windows")?.label).toBe("left Ctrl");
});

test("keys with a job of their own, or with a modifier, cannot be the talk key", () => {
  for (const [name, code] of [["Escape", "Escape"], ["Enter", "Enter"], ["Tab", "Tab"], ["ArrowUp", "ArrowUp"]]) {
    expect(talkKeyOf(key(name, code), "mac")).toBeNull();
  }
  expect(talkKeyOf(key("|", "Backslash", { shiftKey: true }), "mac")).toBeNull();
  expect(talkKeyOf(key(" ", "Space"), "mac")).toEqual({ code: "Space", label: "Space" });
  expect(talkKeyOf(key("`", "Backquote"), "mac")).toEqual({ code: "Backquote", label: "`" });
  expect(talkKeyOf(key("F5", "F5"), "mac")?.label).toBe("F5");
});
