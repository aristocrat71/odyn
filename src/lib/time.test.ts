// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { localTime } from "./time";

test("a UTC time shows as the time of day in the given zone", () => {
  expect(localTime("2026-12-04T10:15:00Z", "en-GB", "Asia/Kolkata")).toBe("15:45");
  expect(localTime("2026-12-04T23:30:00Z", "en-GB", "Europe/Berlin")).toBe("00:30");
  expect(localTime("2026-12-04T10:15:00Z", "en-GB", "UTC")).toBe("10:15");
});

test("text that is not a time shows as nothing", () => {
  expect(localTime("yesterday")).toBe("");
});
