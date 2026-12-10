// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { nameChoices, titleName } from "./title";

test("the status sign goes, and the topic stays", () => {
  expect(titleName("✳ Fix login bug")).toBe("Fix login bug");
  expect(titleName("⠐ Fix login bug")).toBe("Fix login bug");
  expect(titleName("Fix login bug")).toBe("Fix login bug");
});

test("a long topic keeps its first words, within 3 words and 24 characters", () => {
  expect(titleName("✳ Hide the input box of Claude Code")).toBe("Hide the input");
  expect(titleName("✳ Investigate intermittent websocket failures")).toBe("Investigate intermittent");
  expect(titleName("✳ Supercalifragilisticexpialidocious")).toBe("Supercalifragilisticexpi");
});

test("signs a name cannot hold become spaces", () => {
  expect(titleName("✳ Fix: login/logout (v2)")).toBe("Fix login logout");
});

test("Claude Code's own name and an empty title give no name", () => {
  expect(titleName("✳ Claude Code")).toBeNull();
  expect(titleName("Claude Code")).toBeNull();
  expect(titleName("✳ ")).toBeNull();
});

test("a name in use is tried again with a number", () => {
  expect(nameChoices("Fix login bug")).toEqual(["Fix login bug", "Fix login bug 2", "Fix login bug 3"]);
  expect(nameChoices("Investigate intermittent")[1]).toBe("Investigate intermitte 2");
});
