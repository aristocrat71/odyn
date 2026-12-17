// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { backgroundTasks, coverEnd, holdsText, inputBox, queueHint } from "./inputbox";
import { suggestionOf } from "./inputbox";

const COLS = 100;
const RULE = "─".repeat(COLS);
// The first screen of Claude Code 2.1.341 in a terminal of 100 columns.
const START = [
  " ▐▛███▛█   Claude Code v2.1.341",
  "▝▜█████▛▘  Opus 5.5 with high effort · Claude Max",
  "  ▝▝ ▝▝    ~/Projects/odyn",
  "",
  "",
  RULE,
  '❯ Try "how does brain.rs work?"',
  RULE,
  "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
  "╭─  ~/Projects/odyn   day-0  Opus 5.5",
  "",
];

test("finds the box of Claude Code's first screen, and leaves the lines under it", () => {
  expect(inputBox(START, COLS)).toEqual({ from: 5, to: 7 });
});

test("a long command fills more lines of the box", () => {
  const lines = ["● Done.", "", RULE, "❯ first line of a long", "  command that wraps", RULE, ""];
  expect(inputBox(lines, COLS)).toEqual({ from: 2, to: 5 });
});

test("shell mode has its own prompt", () => {
  expect(inputBox([RULE, "! ls -la", RULE], COLS)).toEqual({ from: 0, to: 2 });
});

test("a question of Claude Code is not the input box", () => {
  const ask = [RULE, " Bash command", "   rm -rf build", " Do you want to proceed?"];
  expect(inputBox([...ask, " ❯ 1. Yes", "   2. No", RULE], COLS)).toBeNull();
  // A choice right under a rule still needs the closing rule.
  expect(inputBox([RULE, "❯ 1. Yes", "  2. No", "", "Esc to cancel"], COLS)).toBeNull();
});

test("a short rule in the output is not the box", () => {
  const short = "─".repeat(40);
  expect(inputBox([short, "❯ hello", short], COLS)).toBeNull();
  expect(inputBox(["", "no box here", ""], COLS)).toBeNull();
});

test("with two boxes on the screen, the lower one is the live one", () => {
  const lines = [RULE, "❯ old", RULE, "output", RULE, "❯ ", RULE];
  expect(inputBox(lines, COLS)).toEqual({ from: 4, to: 6 });
});

test("the cover runs to the bottom over the mode row, but leaves the command menu", () => {
  expect(coverEnd(START, { from: 5, to: 7 })).toBe(START.length - 1);
  const menu = [RULE, "❯ /mo", RULE, "  ❯ /model     Set the AI model", "    /mode      Pick a mode"];
  expect(coverEnd(menu, { from: 0, to: 2 })).toBe(2);
  expect(coverEnd([RULE, "❯ ", RULE], { from: 0, to: 2 })).toBe(2);
  // After Tab, the menu offers the arguments, which have no "/".
  const options = [RULE, "❯ /model  [model]", RULE, "    default   Opus 5.5", "    opus"];
  expect(coverEnd(options, { from: 0, to: 2 })).toBe(2);
  expect(coverEnd([RULE, "❯ ", RULE, "  ❯ Yes", "    No"], { from: 0, to: 2 })).toBe(4);
  const files = [RULE, "❯ look at @REA", RULE, "    + README.md", "    + src/"];
  expect(coverEnd(files, { from: 0, to: 2 })).toBe(2);
});

// A row of the box: "❯", a no-break space, then the text, dim or not.
const row = (text: string, dim: boolean) => [
  { char: "❯", dim: false },
  { char: "\u00a0", dim: false },
  ...[...text].map((char) => ({ char, dim })),
];

test("the suggested prompt is the dim text in Claude Code's box", () => {
  expect(suggestionOf([row("run the tests", true)])).toBe("run the tests");
  // A suggestion over two rows reads as one line.
  const next = [{ char: " ", dim: false }, ...row("and push", true).slice(2)];
  expect(suggestionOf([row("commit the fix", true), next])).toBe("commit the fix and push");
});

test("only text that is not dim is text of the owner's in the box", () => {
  expect(holdsText([row("run the tests", true)])).toBe(false);
  expect(holdsText([row("", false), row("  ", false)])).toBe(false);
  expect(holdsText([row("", false), row("half typed", false)])).toBe(true);
});

test("plain spaces between the dim words stay in the suggestion", () => {
  const cells = [...row("Start", true), { char: " ", dim: false }, ...row("the app", true).slice(2)];
  expect(suggestionOf([cells])).toBe("Start the app");
});

test("the owner's own text and the placeholder of a new session are no suggestion", () => {
  expect(suggestionOf([row("fix the bug", false)])).toBe("");
  expect(suggestionOf([row('Try "edit pty.ts to…"', true)])).toBe("");
  expect(suggestionOf([row("", true)])).toBe("");
});

test("Claude Code's hint for queued messages is found near its box, not in the conversation", () => {
  const old = "  Press ctrl+x ctrl+s to send queued messages now";
  const lines = [old, "● Working…", "  > fix the tests", "  ctrl+x ctrl+s to send now", RULE, "❯ ", RULE];
  expect(queueHint(lines, { from: 4, to: 6 })).toBe(3);
  // Far above the box, the same words are part of the conversation.
  const far = [old, ...Array(9).fill(""), RULE, "❯ ", RULE];
  expect(queueHint(far, { from: 10, to: 12 })).toBe(-1);
  expect(queueHint(["● Done.", RULE, "❯ ", RULE], { from: 1, to: 3 })).toBe(-1);
});

test("Claude Code's count of its background work comes from the row under its box", () => {
  const box = { from: 0, to: 2 };
  const status = "  ╭─ ~/Projects/odyn   main  Opus 5.5";
  const one = [RULE, "❯ ", RULE, status, "  ⏵⏵ auto mode on · 1 shell · ↓ to manage"];
  expect(backgroundTasks(one, box)).toEqual(["1 shell"]);
  const two = [RULE, "❯ ", RULE, "  2 shells · 1 agent · enter to view tasks"];
  expect(backgroundTasks(two, box)).toEqual(["2 shells", "1 agent"]);
  expect(backgroundTasks([RULE, "❯ ", RULE, "  ⏵⏵ auto mode on"], box)).toEqual([]);
});
