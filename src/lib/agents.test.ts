// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { agentOf, fullName, glyph, meta, oneLine, shortBranch } from "./agents";
import { shortCount, startLabel, statusLabel, tally } from "./agents";
import { freshWarning, markStopped, startsFresh } from "./agents";
import type { Agent, Details, Report } from "./agents";

const info = {
  id: "a",
  project: "p",
  kind: "agent" as const,
  name: "ash",
  folder: "/Users/owner/code/odyn",
  created_at: "2026-12-04T10:15:00Z",
  resumable: false,
  spawned_by: null,
};

test("a running session becomes a running agent", () => {
  const agent = agentOf({ ...info, state: { type: "running" } });
  expect(agent).toEqual({
    id: "a",
    project: "p",
    name: "ash",
    topic: null,
    folder: "/Users/owner/code/odyn",
    createdAt: "2026-12-04T10:15:00Z",
    status: "running",
    ended: false,
    exitCode: null,
    resumable: false,
    report: null,
    details: null,
    spawnedBy: null,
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
});

test("a closed agent is a stopped agent with its name and Resume, also after its exit came", () => {
  for (const state of [{ type: "running" }, { type: "exited", code: 1 }] as const) {
    const agent = agentOf({ ...info, resumable: true, state });
    agent.report = { status: "waiting", tool: "Bash", reason: "permission", since: "" };
    markStopped(agent);
    expect(agent).toEqual(agentOf({ ...info, resumable: true, state: { type: "stopped" } }));
    expect(oneLine(agent)).toBe("Stopped. Open it to resume.");
  }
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

test("the branch, the model and the context use show under an agent, and no folder", () => {
  const detailed = (details: Details | null) => meta({ ...running(null), details });
  // Before the first status line there is nothing to show.
  const none = { branch: null, fullBranch: null, model: null, context: null, high: false };
  expect(detailed(null)).toEqual(none);
  const details = { folder: "crates/odyn-core", branch: "day-0", model: "Opus 5.5", context: 41 };
  const want = { model: "Opus 5.5", context: "41% context", high: false };
  expect(detailed(details)).toEqual({ ...want, branch: "day-0", fullBranch: "day-0" });
  const long = { ...details, branch: "main/feature/add-search-to-rail" };
  const cut = "main/feature/add-search…";
  expect(detailed(long)).toMatchObject({ branch: cut, fullBranch: long.branch });
  // Before the first answer there is no context use: the mock then shows 0.
  const fresh = detailed({ ...details, model: "Sonnet 5.5", context: null });
  expect(fresh).toMatchObject({ model: "Sonnet 5.5", context: "0% context" });
  expect(detailed({ ...details, context: 74 }).high).toBe(false);
  expect(detailed({ ...details, context: 75 })).toMatchObject({ context: "75% context", high: true });
  // With the tokens and the window, the percent is theirs, not Claude Code's.
  const counted = { ...details, context: 71, tokens: 285_942, window: 1_000_000 };
  expect(detailed(counted)).toMatchObject({ context: "29% (286k/1M) context", high: false });
  expect(detailed({ ...counted, window: null }).context).toBe("71% context");
  expect(detailed({ ...counted, tokens: 800_000 }).high).toBe(true);
  // Outside git there is no branch.
  expect(detailed({ ...details, branch: null }).branch).toBeNull();
});

test("a long branch name keeps 4 words and 28 characters, and the tooltip has it whole", () => {
  expect(shortBranch("main")).toBe("main");
  expect(shortBranch("main/new-ui")).toBe("main/new-ui");
  expect(shortBranch("main/fix/login-bug")).toBe("main/fix/login-bug");
  expect(shortBranch("main/feature/add-search-to-rail")).toBe("main/feature/add-search…");
  expect(shortBranch("main/some_very_long_name")).toBe("main/some_very_long…");
  expect(shortBranch("averyveryverylongbranchnameindeed")).toBe("averyveryverylongbranchnamei…");
});

test("the tooltip of a name is Claude Code's whole topic, when Odyn knows it", () => {
  const agent = agentOf({ ...info, state: { type: "running" } });
  expect(fullName(agent)).toBe("ash");
  expect(fullName({ ...agent, topic: "Hide the input box of Claude Code" })).toBe(
    "Hide the input box of Claude Code",
  );
});

test("a token count is short", () => {
  const counts = [950, 1_000, 285_942, 999_499, 999_500, 1_000_000, 1_500_000].map(shortCount);
  expect(counts).toEqual(["950", "1k", "286k", "999k", "1M", "1M", "1.5M"]);
});

test("the master starts with a new conversation only when it runs or has one saved", () => {
  const running = agentOf({ ...info, state: { type: "running" } });
  const never = agentOf({ ...info, state: { type: "stopped" } });
  const saved = agentOf({ ...info, resumable: true, state: { type: "stopped" } });
  expect([running, never, saved].map(startsFresh)).toEqual([true, false, true]);
});

test("the question before a new conversation names the children that keep running", () => {
  expect(freshWarning(0)).toBe("");
  expect(freshWarning(1)).toBe(
    "The agent that it started keeps running, and the new master still sees it.",
  );
  expect(freshWarning(3)).toBe(
    "The 3 agents that it started keep running, and the new master still sees them.",
  );
});
