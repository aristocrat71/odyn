// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { route, type Open } from "./hotkey";

const ash: Open = { name: "ash", running: true };
const stopped: Open = { name: "ash", running: false };

test("with Odyn in front and an agent open, the hotkey records as Space does", () => {
  expect(route(true, ash)).toEqual({ raise: false, record: true, say: null });
});

test("with another app in front, Odyn comes to the front and records for the open agent", () => {
  expect(route(false, ash)).toEqual({ raise: true, record: true, say: null });
});

test("on the wall nothing is recorded, and Odyn says why", () => {
  for (const front of [true, false]) {
    const to = route(front, null);
    expect(to.record).toBe(false);
    expect(to.raise).toBe(!front);
    expect(to.say).toContain("No agent is open");
  }
});

test("a stopped agent is not recorded for, and Odyn names it", () => {
  for (const front of [true, false]) {
    const to = route(front, stopped);
    expect(to.record).toBe(false);
    expect(to.raise).toBe(!front);
    expect(to.say).toContain("ash is stopped");
  }
});

test("Odyn says something exactly when it does not record", () => {
  for (const front of [true, false]) {
    for (const open of [ash, stopped, null]) {
      const to = route(front, open);
      expect(to.say === null).toBe(to.record);
    }
  }
});
