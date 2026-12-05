// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { agentOf, folderName, glyph, oneLine, statusLabel } from "./agents";

const info = {
  id: "a",
  project: "p",
  name: "ash",
  folder: "/Users/owner/code/odyn",
  created_at: "2026-12-04T10:15:00Z",
};

test("a running session becomes a running agent", () => {
  const agent = agentOf({ ...info, state: { type: "running" } });
  expect(agent).toEqual({
    id: "a",
    project: "p",
    name: "ash",
    folder: "/Users/owner/code/odyn",
    createdAt: "2026-12-04T10:15:00Z",
    status: "running",
    exitCode: null,
  });
  expect(statusLabel(agent)).toBe("running");
  expect(oneLine(agent)).toBe("Running");
  expect(glyph(agent)).toBe("idle");
});

test("an ended session becomes a stopped agent with its exit code", () => {
  const failed = agentOf({ ...info, state: { type: "exited", code: 2 } });
  expect(statusLabel(failed)).toBe("stopped, exit code 2");
  expect(glyph(failed)).toBe("stopped");
  for (const code of [0, null]) {
    const agent = agentOf({ ...info, state: { type: "exited", code } });
    expect(agent.status).toBe("stopped");
    expect(statusLabel(agent)).toBe("stopped");
  }
});

test("a folder is shown by its last part", () => {
  expect(folderName("/Users/owner/code/odyn")).toBe("odyn");
  expect(folderName("/Users/owner/code/odyn/")).toBe("odyn");
  expect(folderName("C:\\code\\tablo")).toBe("tablo");
  expect(folderName("/")).toBe("/");
});
