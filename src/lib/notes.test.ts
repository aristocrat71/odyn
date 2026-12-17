// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { GATHER, Notes } from "./notes";

const free = { stopped: false, asking: false, typed: false };

test("lines that come close together go as one note once the moment is over", () => {
  const notes = new Notes();
  notes.add("one", 0);
  notes.add("two", GATHER - 1);
  expect(notes.take(GATHER - 1, free)).toBeNull();
  expect(notes.take(GATHER, free)).toBe("one\ntwo");
  expect(notes.take(GATHER * 2, free)).toBeNull();
  notes.add("three", GATHER * 2);
  expect(notes.take(GATHER * 3, free)).toBe("three");
});

test("a prompt or typed text holds the note, and a stopped master drops it", () => {
  const notes = new Notes();
  notes.add("one", 0);
  expect(notes.take(GATHER, { ...free, asking: true })).toBeNull();
  expect(notes.take(GATHER, { ...free, typed: true })).toBeNull();
  notes.add("two", GATHER);
  expect(notes.take(GATHER * 5, free)).toBe("one\ntwo");

  notes.add("three", 0);
  expect(notes.take(GATHER, { ...free, stopped: true })).toBeNull();
  expect(notes.take(GATHER, free)).toBeNull();
});
