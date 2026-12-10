// What the interface shows for a session. The interface says "agent".
import type { SessionInfo } from "$lib/terminal/pty";
import { localTime } from "$lib/time";

/** What the hooks of an agent add up to, from the core. `since` is UTC, as RFC 3339 text. */
export type Report = {
  status: "started" | "working" | "waiting" | "done" | "ended";
  /** The name of the tool that runs, or that needs a permission. */
  tool: string | null;
  /** Why the agent waits. */
  reason: "permission" | "input" | "finished" | "failed" | null;
  since: string;
};

/** What Claude Code's status line data says about an agent. A value it lacks is null. */
export type Details = {
  /** The folder inside the project, or a full path outside it. */
  folder: string | null;
  /** The git branch of that folder, or its short commit. Null outside git. */
  branch: string | null;
  model: string | null;
  /** How full the context is, in percent. Null before the first answer. */
  context: number | null;
};

/** A running agent has no finer status until its hooks report one: `report` is null. */
export type Agent = {
  id: string;
  /** The id of the agent's project. */
  project: string;
  name: string;
  folder: string;
  /** UTC, as RFC 3339 text. */
  createdAt: string;
  status: "running" | "stopped";
  /** True when the program ended by itself, and Odyn did not stop it. */
  ended: boolean;
  exitCode: number | null;
  /** True when Odyn knows the agent's conversation, so a new start can continue it. */
  resumable: boolean;
  report: Report | null;
  /** Null until the status line of the agent's Claude Code has run. */
  details: Details | null;
};

export function agentOf(info: SessionInfo): Agent {
  const exited = info.state.type === "exited" ? info.state : null;
  const running = info.state.type === "running";
  return {
    id: info.id,
    project: info.project,
    name: info.name,
    folder: info.folder,
    createdAt: info.created_at,
    status: running ? "running" : "stopped",
    ended: exited !== null,
    exitCode: exited ? exited.code : null,
    resumable: info.resumable,
    report: null,
    details: null,
  };
}

/** The context use from which the mock shows it in the waiting colour. */
const HIGH = 75;

/** The line of small values under an agent. An agent starts in the folder of its project. */
export function meta(agent: Agent) {
  const details = agent.details;
  if (!details) return { folder: "./", branch: null, model: null, context: null, high: false };
  const used = details.context ?? 0;
  const context = `${used}% context`;
  const { branch, model } = details;
  return { folder: details.folder ?? "./", branch, model, context, high: used >= HIGH };
}

/** The status glyphs of the mock. A ring is an agent that runs with no turn in progress. */
export type Glyph = "working" | "waiting" | "done" | "idle" | "stopped";

export function glyph(agent: Agent): Glyph {
  if (agent.status !== "running") return "stopped";
  const status = agent.report?.status;
  if (status === "working" || status === "waiting" || status === "done") return status;
  return status === "ended" ? "stopped" : "idle";
}

const LABEL = {
  started: "ready",
  working: "working",
  waiting: "waiting on you",
  done: "finished",
  ended: "ended",
};

/** The status next to an agent's name. */
export function statusLabel(agent: Agent): string {
  if (agent.status === "running") return agent.report ? LABEL[agent.report.status] : "running";
  const word = agent.ended ? "ended" : "stopped";
  return agent.exitCode ? `${word}, exit code ${agent.exitCode}` : word;
}

/** The button of an agent whose program does not run. "Start again" is a new conversation. */
export function startLabel(agent: Agent): "Resume" | "Start again" {
  return agent.resumable ? "Resume" : "Start again";
}

/** The line under a closed agent. The mock shows the last command: Odyn does not read it. */
export function closedLine(closedAt: string, clock = localTime): string {
  return `Closed at ${clock(closedAt)}`;
}

function waitingLine({ reason, tool }: Report): string {
  if (reason === "failed") return "Stopped on an error";
  if (reason !== "permission") return "Needs an answer";
  return tool ? `Needs permission for ${tool}` : "Needs permission";
}

/** The line under an agent's name in the left bar. It never holds text of the conversation. */
export function oneLine(agent: Agent, clock = localTime): string {
  if (agent.status !== "running") {
    const next = agent.resumable ? "resume" : "start again";
    return `${agent.ended ? "Ended" : "Stopped"}. Open it to ${next}.`;
  }
  const report = agent.report;
  // The pulsing glyph already says that it runs.
  if (!report) return "";
  if (report.status === "working") return report.tool ? `Using ${report.tool}` : "Working";
  if (report.status === "waiting") return waitingLine(report);
  if (report.status === "done") return `Finished at ${clock(report.since)}`;
  return report.status === "ended" ? "Ended" : "Ready";
}

/** What a project tab shows about its agents. */
export type Tally = { waiting: number; finished: number; working: boolean };

export function tally(agents: Agent[], project: string): Tally {
  const glyphs = agents.filter((agent) => agent.project === project).map(glyph);
  const count = (wanted: Glyph) => glyphs.filter((glyph) => glyph === wanted).length;
  return { waiting: count("waiting"), finished: count("done"), working: count("working") > 0 };
}
