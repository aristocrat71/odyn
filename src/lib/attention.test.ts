// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { agentOf, type Agent, type Report } from "./agents";
import { nextWaiting, waitingList } from "./attention";

const at = (minute: number) => `2026-12-04T10:${String(minute).padStart(2, "0")}:00Z`;
const report = (status: Report["status"], minute: number): Report => ({
  status,
  tool: status === "waiting" ? "Bash" : null,
  reason: status === "waiting" ? "permission" : null,
  since: at(minute),
});

/** A running agent. `minute` is when it began to wait. Without it, the agent works. */
function agent(id: string, project: string, minute?: number): Agent {
  const info = {
    id,
    project,
    name: id,
    folder: "/code",
    created_at: at(0),
    resumable: false,
    spawned_by: null,
  };
  const made = agentOf({ ...info, kind: "agent", state: { type: "running" } });
  made.report = minute === undefined ? report("working", 0) : report("waiting", minute);
  return made;
}
const ids = (agents: Agent[]) => waitingList(agents).map((agent) => agent.id);

test("the list has the waiting agents of all projects, newest wait first", () => {
  const agents = [
    agent("ash", "odyn", 5),
    agent("birch", "odyn"),
    agent("cedar", "tablo", 9),
    agent("elm", "wel", 7),
    agent("fir", "tablo"),
  ];
  expect(ids(agents)).toEqual(["cedar", "elm", "ash"]);
  expect(ids([agent("birch", "odyn")])).toEqual([]);
  // Waits that began at the same moment keep the order of the agents.
  expect(ids([agent("ash", "odyn", 5), agent("oak", "wel", 5)])).toEqual(["ash", "oak"]);
});

test("an entry clears when its agent stops waiting", () => {
  const agents = [agent("ash", "odyn", 5), agent("cedar", "tablo", 9)];
  for (const status of ["working", "started", "done", "ended"] as const) {
    agents[1].report = report(status, 10);
    expect(ids(agents)).toEqual(["ash"]);
  }
  // The program started again: the status is cleared.
  agents[1].report = null;
  expect(ids(agents)).toEqual(["ash"]);
});

test("an agent that waits again after its entry cleared is the newest entry", () => {
  const agents = [agent("ash", "odyn", 5), agent("cedar", "tablo", 9), agent("elm", "wel", 7)];
  agents[0].report = report("working", 10);
  expect(ids(agents)).toEqual(["cedar", "elm"]);
  agents[0].report = report("waiting", 11);
  expect(ids(agents)).toEqual(["ash", "cedar", "elm"]);
});

test("an agent that is closed or stopped while it waits leaves the list", () => {
  const agents = [agent("ash", "odyn", 5), agent("cedar", "tablo", 9), agent("elm", "wel", 7)];
  const closed = agents.filter((agent) => agent.id !== "cedar");
  expect(ids(closed)).toEqual(["elm", "ash"]);
  // The program ended, and the last report still says "waiting".
  closed[0].status = "stopped";
  expect(ids(closed)).toEqual(["elm"]);
});

test("the next waiting agent is the newest one, then each older one, then the newest again", () => {
  const agents = [agent("ash", "odyn", 5), agent("cedar", "tablo", 9), agent("elm", "wel", 7)];
  const waiting = waitingList(agents);
  const visited: (string | null)[] = [];
  let open: string | null = null;
  for (let press = 0; press < 4; press++) visited.push((open = nextWaiting(waiting, open)));
  expect(visited).toEqual(["cedar", "elm", "ash", "cedar"]);
});

test("the next waiting agent from an agent that does not wait is the newest one", () => {
  const agents = [agent("ash", "odyn", 5), agent("birch", "odyn"), agent("cedar", "tablo", 9)];
  expect(nextWaiting(waitingList(agents), "birch")).toBe("cedar");
  // The open agent was answered and left the list: the walk starts again at the newest.
  agents[2].report = report("working", 10);
  expect(nextWaiting(waitingList(agents), "cedar")).toBe("ash");
  expect(nextWaiting(waitingList(agents), "ash")).toBe("ash");
  expect(nextWaiting([], "ash")).toBeNull();
  expect(nextWaiting([], null)).toBeNull();
});
