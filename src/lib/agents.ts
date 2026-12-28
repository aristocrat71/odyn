// What the interface shows for a session. The interface says "agent".
import type { SessionInfo } from "$lib/terminal/pty";
import { topicOf } from "$lib/title";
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
  /** The tokens in the context, and the window that Claude Code reports. Null when unknown. */
  tokens?: number | null;
  window?: number | null;
};

/** A running agent has no finer status until its hooks report one: `report` is null. */
export type Agent = {
  id: string;
  /** The id of the agent's project. */
  project: string;
  name: string;
  /** Claude Code's whole topic, of which the name is the start. Null when not known. */
  topic: string | null;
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
  /** The master agent that started this one. Null for one that the owner started. */
  spawnedBy: string | null;
};

export function agentOf(info: SessionInfo): Agent {
  const exited = info.state.type === "exited" ? info.state : null;
  const running = info.state.type === "running";
  return {
    id: info.id,
    project: info.project,
    name: info.name,
    topic: topicOf(info.id),
    folder: info.folder,
    createdAt: info.created_at,
    status: running ? "running" : "stopped",
    ended: exited !== null,
    exitCode: exited ? exited.code : null,
    resumable: info.resumable,
    report: null,
    details: null,
    spawnedBy: info.spawned_by,
  };
}

/** Marks an agent that Odyn stopped. It reads as a saved agent, not as one that ended by itself. */
export function markStopped(agent: Agent) {
  agent.status = "stopped";
  agent.ended = false;
  agent.exitCode = null;
  agent.report = null;
}

/** The context use from which the mock shows it in the waiting colour. */
const HIGH = 75;

/** The full name of an agent, for the tooltip of its short name. */
export const fullName = (agent: Agent) => agent.topic ?? agent.name;

const BRANCH_WORDS = 4;
const BRANCH_CHARS = 28;

/** A branch name cut to 4 words and 28 characters. Its words end at "/", "-" and "_". */
export function shortBranch(branch: string): string {
  const words = branch.split(/(?<=[/_-])/).slice(0, BRANCH_WORDS);
  const short = words.join("").slice(0, BRANCH_CHARS).replace(/[/_-]+$/, "");
  return short === branch ? branch : `${short}…`;
}

/** A token count in short: 950, 286k, 1M, 1.5M. */
export function shortCount(n: number): string {
  if (n < 1000) return String(n);
  if (n < 999_500) return `${Math.round(n / 1000)}k`;
  return `${Number((n / 1_000_000).toFixed(1))}M`;
}

/** The context use. With the tokens and the window, the percent is theirs: Claude Code can
 * measure its own against a smaller window, the one at which it compacts. */
function contextUse({ context, tokens, window }: Details) {
  if (tokens == null || !window) return { used: context ?? 0, count: "" };
  const used = Math.min(100, Math.round((tokens * 100) / window));
  return { used, count: ` (${shortCount(tokens)}/${shortCount(window)})` };
}

/** The line of small values under an agent. The folder is not shown. */
export function meta(agent: Agent) {
  const details = agent.details;
  if (!details) return { branch: null, fullBranch: null, model: null, context: null, high: false };
  const { used, count } = contextUse(details);
  const { branch: fullBranch, model } = details;
  const branch = fullBranch && shortBranch(fullBranch);
  const context = `${used}%${count} context`;
  return { branch, fullBranch, model, context, high: used >= HIGH };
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

/** True when the master can start again with a new conversation: it runs, or has one saved. */
export function startsFresh(agent: Agent): boolean {
  return agent.status === "running" || agent.resumable;
}

/** The line before a relaunch about the master's children. Empty when it has none. */
export function freshWarning(children: number): string {
  if (!children) return "";
  if (children === 1) {
    return "The agent that it started keeps running, and the new master still sees it.";
  }
  return `The ${children} agents that it started keep running, and the new master still sees them.`;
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
