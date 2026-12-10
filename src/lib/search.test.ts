// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { matches } from "./search";

test("each word of the query must be found, in any order and case", () => {
  expect(matches("login bug", "Fix the Login Bug")).toBe(true);
  expect(matches("bug login", "Fix the login bug")).toBe(true);
  expect(matches("login crash", "Fix the login bug")).toBe(false);
});

test("the words can be in the title or in the prompt", () => {
  expect(matches("tests auth", "Auth work", "run the tests")).toBe(true);
  expect(matches("  ", "anything")).toBe(true);
});
