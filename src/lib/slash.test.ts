// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { completed, isSlash, retype } from "./slash";

test("only one line that starts with / goes into Claude Code's box", () => {
  expect(isSlash("/")).toBe(true);
  expect(isSlash("/model opus")).toBe(true);
  expect(isSlash("fix the /login page")).toBe(false);
  expect(isSlash("/model\nmore")).toBe(false);
  expect(isSlash("")).toBe(false);
});

test("the box is changed with backspaces from the first change on", () => {
  expect(retype("", "/")).toBe("/");
  expect(retype("/", "/mo")).toBe("mo");
  expect(retype("/mod", "/mo")).toBe("\x7f");
  expect(retype("/model", "/memory")).toBe("\x7f\x7f\x7f\x7femory");
  expect(retype("/mo", "")).toBe("\x7f\x7f\x7f");
  expect(retype("/é", "/e")).toBe("\x7fe");
});

test("a completed command is read from the box and typed again with one space", () => {
  expect(completed("❯ /model")).toEqual({ text: "/model ", keys: "\x7f".repeat(7) + "/model " });
  expect(completed("> /compact")?.text).toBe("/compact ");
  expect(completed("❯ /model  [model]")?.text).toBe("/model ");
  expect(completed("/model  [model]")?.text).toBe("/model ");
  expect(completed("❯")).toBeNull();
  expect(completed("")).toBeNull();
  expect(completed("❯ hello")).toBeNull();
});
