// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { changed, problem, ROWS, type Models } from "./models";

const saved: Models = {
  master: { model: "opus", effort: "medium" },
  quick: { model: "haiku", effort: "medium" },
  analysis: { model: "opus", effort: "medium" },
  major: { model: "opus", effort: "high" },
  critical: { model: "opus", effort: "high" },
};

test("the panel has the five rows in order", () => {
  expect(ROWS.map((row) => row.label)).toEqual([
    "Master",
    "Quick analysis tasks",
    "Major analysis and small code changes",
    "Major code changes",
    "Critical code changes",
  ]);
});

test("a change shows only when a value differs", () => {
  const same = structuredClone(saved);
  expect(changed(saved, same)).toBe(false);
  same.major.effort = "max";
  expect(changed(saved, same)).toBe(true);
});

test("an unknown value names its row", () => {
  expect(problem(saved)).toBeNull();
  expect(problem({ ...saved, quick: { model: "gpt", effort: "low" } })).toBe(
    "Quick analysis tasks: pick a model.",
  );
  expect(problem({ ...saved, master: { model: "opus", effort: "" } })).toBe(
    "Master: pick an effort.",
  );
});
