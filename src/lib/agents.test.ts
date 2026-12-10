// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { agentOf, closedLine, glyph, meta, oneLine } from "./agents";
import { startLabel, statusLabel, tally } from "./agents";
import type { Agent, Details, Report } from "./agents";

const info = {
  id: "a",
  project: "p",
  name: "ash",
  folder: "/Users/owner/code/odyn",
  created_at: "2026-12-04T10:15:00Z",
  resumable: false,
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
    ended: false,
    exitCode: null,
    resumable: false,
    report: null,
    details: null,
  });
  expect(statusLabel(agent)).toBe("running");
  expect(oneLine(agent)).toBe("");
  expect(glyph(agent)).toBe("idle");
});

test("a saved session that has not started is a stopped agent", () => {
  const agent = agentOf({ ...info, state: { type: "stopped" } });
  expect(agent.status).toBe("stopped");
  expect(agent.exitCode).toBeNull();
  expect(statusLabel(agent)).toBe("stopped");
  expect(oneLine(agent)).toBe("Stopped. Open it to start again.");
  expect(glyph(agent)).toBe("stopped");
  expect(startLabel(agent)).toBe("Start again");
});

test("an agent with a known conversation offers Resume, as in the mock", () => {
  const saved = agentOf({ ...info, resumable: true, state: { type: "stopped" } });
  expect(startLabel(saved)).toBe("Resume");
  expect(oneLine(saved)).toBe("Stopped. Open it to resume.");
  const ended = agentOf({ ...info, resumable: true, state: { type: "exited", code: 0 } });
  expect(startLabel(ended)).toBe("Resume");
  expect(oneLine(ended)).toBe("Ended. Open it to resume.");
  expect(closedLine("2026-12-04T10:15:00Z", (utc) => `<${utc}>`)).toBe(
    "Closed at <2026-12-04T10:15:00Z>",
  );
});

test("a session whose program ended is an ended agent with its exit code", () => {
  const failed = agentOf({ ...info, state: { type: "exited", code: 2 } });
  expect(statusLabel(failed)).toBe("ended, exit code 2");
  expect(glyph(failed)).toBe("stopped");
  for (const code of [0, null]) {
    const agent = agentOf({ ...info, state: { type: "exited", code } });
    expect(agent.status).toBe("stopped");
    expect(statusLabel(agent)).toBe("ended");
    expect(oneLine(agent)).toBe("Ended. Open it to start again.");
  }
});

const since = "2026-12-04T10:15:00Z";
const running = (report: Partial<Report> | null, project = "p"): Agent => ({
  ...agentOf({ ...info, project, state: { type: "running" } }),
  report: report && { status: "working", tool: null, reason: null, since, ...report },
});
const shown = (report: Partial<Report>) => {
  const agent = running(report);
  return [glyph(agent), statusLabel(agent), oneLine(agent, (utc) => `<${utc}>`)];
};

test("each reported status has its glyph, its label and its one line", () => {
  expect(shown({ status: "started" })).toEqual(["idle", "ready", "Ready"]);
  expect(shown({ status: "working" })).toEqual(["working", "working", "Working"]);
  expect(shown({ status: "working", tool: "Bash" })[2]).toBe("Using Bash");
  const asks = { status: "waiting", reason: "permission" } as const;
  expect(shown(asks)).toEqual(["waiting", "waiting on you", "Needs permission"]);
  expect(shown({ ...asks, tool: "Bash" })[2]).toBe("Needs permission for Bash");
  expect(shown({ status: "waiting", reason: "failed" })[2]).toBe("Stopped on an error");
  expect(shown({ status: "waiting", reason: "input" })[2]).toBe("Needs an answer");
  expect(shown({ status: "done" })).toEqual(["done", "finished", `Finished at <${since}>`]);
  expect(shown({ status: "ended" })).toEqual(["stopped", "ended", "Ended"]);
});

test("a report says nothing about an agent whose program does not run", () => {
  const agent: Agent = { ...running({ status: "working" }), status: "stopped" };
  expect(glyph(agent)).toBe("stopped");
  expect(statusLabel(agent)).toBe("stopped");
});

test("a project tab counts the waiting and finished agents of its project only", () => {
  const agents = [
    running({ status: "waiting" }),
    running({ status: "waiting" }),
    running({ status: "done" }),
    running({ status: "working" }),
    running(null),
    running({ status: "started" }),
    running({ status: "done" }, "q"),
  ];
  expect(tally(agents, "p")).toEqual({ waiting: 2, finished: 1, working: true });
  expect(tally(agents, "q")).toEqual({ waiting: 0, finished: 1, working: false });
  expect(tally(agents, "none")).toEqual({ waiting: 0, finished: 0, working: false });
});

test("the folder, the model and the context use show under an agent, as in the mock", () => {
  const detailed = (details: Details | null) => meta({ ...running(null), details });
  // Before the first status line, an agent is in the folder of its project.
  const none = { folder: "./", branch: null, model: null, context: null, high: false };
  expect(detailed(null)).toEqual(none);
  const details = { folder: "crates/odyn-core", branch: "day-0", model: "Opus 5.5", context: 41 };
  const want = { ...details, context: "41% context", high: false };
  expect(detailed(details)).toEqual(want);
  // Before the first answer there is no context use: the mock then shows 0.
  const fresh = detailed({ ...details, folder: "./", model: "Sonnet 5.5", context: null });
  expect(fresh).toMatchObject({ folder: "./", model: "Sonnet 5.5", context: "0% context" });
  expect(detailed({ ...details, context: 74 }).high).toBe(false);
  expect(detailed({ ...details, context: 75 })).toMatchObject({ context: "75% context", high: true });
  const outside = detailed({ folder: "/code/tablo", branch: null, model: null, context: null });
  expect(outside).toMatchObject({ folder: "/code/tablo", branch: null, model: null });
  expect(detailed({ folder: null, branch: null, model: null, context: 3 }).folder).toBe("./");
});
