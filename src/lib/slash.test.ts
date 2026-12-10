// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { completed, completedMention, isMention, isSlash, retype, upMention } from "./slash";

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

test("only a last word that starts with @ is a mention", () => {
  expect(isMention("@")).toBe(true);
  expect(isMention("look at @REA")).toBe(true);
  expect(isMention("look at @README.md and")).toBe(false);
  expect(isMention("mail me@example.com")).toBe(false);
  expect(isMention("a\n@b")).toBe(false);
});

test("a completed mention takes the place of the typed one", () => {
  const done = completedMention("look at @REA", "❯ look at @README.md");
  expect(done).toEqual({ text: "look at @README.md ", keys: "\x7f".repeat(19) + "look at @README.md " });
  expect(completedMention("@sr", "❯ @src/lib/")).toEqual({ text: "@src/lib/", keys: "\x7f".repeat(10) + "@src/lib/" });
  expect(completedMention("@x", "❯ @x")?.text).toBe("@x ");
  expect(completedMention("no mention", "❯ no mention")).toBeNull();
});

test("left goes up one folder of the mention", () => {
  expect(upMention("see @src/lib/")).toBe("see @src/");
  expect(upMention("@src/li")).toBe("@src/");
  expect(upMention("@src/")).toBe("@");
  expect(upMention("@REA")).toBe("@");
  expect(upMention("no mention")).toBeNull();
});

test("a path with a space is a quoted mention, open in a folder", () => {
  expect(isMention('@"spec docs/')).toBe(true);
  expect(isMention('see @"spec docs/Tre')).toBe(true);
  const folder = completedMention("@spec", '❯ @"spec docs/"');
  expect(folder).toEqual({ text: '@"spec docs/', keys: "\x7f".repeat(14) + '@"spec docs/' });
  const file = completedMention('@"spec docs/Tre', '❯ @"spec docs/Trellis Plan.html"');
  expect(file?.text).toBe('@"spec docs/Trellis Plan.html" ');
  const resource = completedMention("@x", '❯ @"claude.ai Figma:file://figma/docs/');
  expect(resource?.text).toBe('@"claude.ai Figma:file://figma/docs/');
  expect(upMention('@"spec docs/sub/')).toBe('@"spec docs/');
  expect(upMention('@"spec docs/Tre')).toBe('@"spec docs/');
  expect(upMention('@"spec docs/')).toBe("@");
});
