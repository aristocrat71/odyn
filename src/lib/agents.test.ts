// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { agentOf, glyph, oneLine, statusLabel, tally, type Agent, type Report } from "./agents";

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
    ended: false,
    exitCode: null,
    report: null,
  });
  expect(statusLabel(agent)).toBe("running");
  expect(oneLine(agent)).toBe("Running");
  expect(glyph(agent)).toBe("idle");
});

test("a saved session that has not started is a stopped agent", () => {
  const agent = agentOf({ ...info, state: { type: "stopped" } });
  expect(agent.status).toBe("stopped");
  expect(agent.exitCode).toBeNull();
  expect(statusLabel(agent)).toBe("stopped");
  expect(oneLine(agent)).toBe("Stopped. Open it to start again.");
  expect(glyph(agent)).toBe("stopped");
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
