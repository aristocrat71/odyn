// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { odynKey, shellKey, type CodedKey, type Platform } from "./keys";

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
const main = (p: Platform): Mods => (p === "mac" ? { metaKey: true } : ctrl);
const mainShift = (p: Platform): Mods => ({ ...main(p), shiftKey: true });

test("plain keys, Ctrl, Alt and the arrows go to the shell", () => {
  for (const p of ["mac", "windows", "linux"] as Platform[]) {
    const keys = [
      key("a", "KeyA"),
      key("Enter", "Enter"),
      key("ArrowUp", "ArrowUp"),
      key("Tab", "Tab"),
      key("c", "KeyC", ctrl),
      key("r", "KeyR", ctrl),
      key("b", "KeyB", { altKey: true }),
      key("Tab", "Tab", ctrl),
      key("t", "KeyT", { altKey: true }),
    ];
    for (const k of keys) expect(shellKey(k, p)).toBeNull();
  }
});

test("outside macOS Ctrl with a letter or a digit is the shell's, and Odyn's keys add Shift", () => {
  for (const p of ["windows", "linux"] as Platform[]) {
    expect(shellKey(key("t", "KeyT", ctrl), p)).toBeNull();
    expect(shellKey(key("1", "Digit1", ctrl), p)).toBeNull();
    expect(shellKey(key("!", "Digit1", mainShift(p)), p)).toEqual({
      odyn: { project: 0 },
    });
    expect(shellKey(key("J", "KeyJ", mainShift(p)), p)).toEqual({
      odyn: "next-waiting",
    });
    expect(shellKey(key("C", "KeyC", mainShift(p)), p)).toBe("copy");
    expect(shellKey(key("V", "KeyV", mainShift(p)), p)).toBe("paste");
  }
});

test("on macOS ⌘ keys are Odyn's or the webview's, and ⌘K clears", () => {
  const mac = { metaKey: true };
  expect(shellKey(key("1", "Digit1", mac), "mac")).toEqual({
    odyn: { project: 0 },
  });
  expect(shellKey(key("t", "KeyT", mac), "mac")).toEqual({ odyn: "new-agent" });
  expect(shellKey(key("k", "KeyK", mac), "mac")).toBe("clear");
  expect(shellKey(key("v", "KeyV", mac), "mac")).toBe("skip");
  expect(shellKey(key("c", "KeyC", mac), "mac")).toBe("skip");
});

test("the panel keys work in every place", () => {
  for (const p of ["mac", "windows", "linux"] as Platform[]) {
    for (const at of ["pane", "talk", "wall", "shell"] as const) {
      expect(odynKey(key("`", "Backquote", ctrl), p, at)).toBe("toggle-shells");
      expect(odynKey(key("T", "KeyT", mainShift(p)), p, at)).toBe("new-shell");
      expect(odynKey(key("W", "KeyW", mainShift(p)), p, at)).toBe("close-shell");
      expect(odynKey(key("{", "BracketLeft", mainShift(p)), p, at)).toEqual({
        shell: -1,
      });
      expect(odynKey(key("}", "BracketRight", mainShift(p)), p, at)).toEqual({
        shell: 1,
      });
    }
  }
});

test("an input method's composition is never a shortcut", () => {
  const composing = { ...key("`", "Backquote", ctrl), isComposing: true };
  expect(shellKey(composing, "mac")).toBeNull();
});

test("on macOS ⌘⌫, ⌘← and ⌘→ send Ctrl+U, Ctrl+A and Ctrl+E, and Option stays with xterm", () => {
  const sent = { Backspace: "\x15", ArrowLeft: "\x01", ArrowRight: "\x05" };
  for (const [name, bytes] of Object.entries(sent)) {
    const press = (mods: Mods) => key(name, name, mods);
    expect(shellKey(press({ metaKey: true }), "mac")).toEqual({ send: bytes });
    expect(shellKey(press({ altKey: true }), "mac")).toBeNull();
    expect(shellKey(press({ metaKey: true, shiftKey: true }), "mac")).toBe("skip");
    expect(shellKey(press({ metaKey: true, altKey: true }), "mac")).toBe("skip");
    for (const p of ["windows", "linux"] as Platform[]) {
      expect(shellKey(press(ctrl), p)).toBeNull();
    }
  }
});
