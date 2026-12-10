// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { localMoment, localTime } from "./time";

test("a UTC time shows as the time of day in the given zone", () => {
  expect(localTime("2026-12-04T10:15:00Z", "en-GB", "Asia/Kolkata")).toBe("15:45");
  expect(localTime("2026-12-04T23:30:00Z", "en-GB", "Europe/Berlin")).toBe("00:30");
  expect(localTime("2026-12-04T10:15:00Z", "en-GB", "UTC")).toBe("10:15");
});

test("text that is not a time shows as nothing", () => {
  expect(localTime("yesterday")).toBe("");
});

test("a time of another day shows its date too", () => {
  const now = new Date("2026-12-10T12:00:00Z");
  expect(localMoment("2026-12-10T09:05:00Z", now, "en-GB", "UTC")).toBe("09:05");
  expect(localMoment("2026-12-08T09:05:00Z", now, "en-GB", "UTC")).toBe("8 Dec, 09:05");
  expect(localMoment("2026-12-09T23:30:00Z", now, "en-GB", "Asia/Kolkata")).toBe("05:00");
});
