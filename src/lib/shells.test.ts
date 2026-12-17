// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { afterClose, stepped } from "./shells";

const tabs = ["a", "b", "c"];

test("the next and the previous tab go round the ends", () => {
  expect(stepped(tabs, "a", 1)).toBe("b");
  expect(stepped(tabs, "c", 1)).toBe("a");
  expect(stepped(tabs, "a", -1)).toBe("c");
  expect(stepped(tabs, "gone", 1)).toBe("a");
  expect(stepped([], "a", 1)).toBeUndefined();
});

test("closing the front tab brings the one after it, or the last one", () => {
  expect(afterClose(tabs, "b", "b")).toBe("c");
  expect(afterClose(tabs, "c", "c")).toBe("b");
  expect(afterClose(tabs, "a", "a")).toBe("b");
  expect(afterClose(["a"], "a", "a")).toBeUndefined();
});

test("closing a tab behind the front one leaves the front alone", () => {
  expect(afterClose(tabs, "a", "c")).toBe("c");
});
