// What the interface shows for a session. The interface says "agent".
import type { SessionInfo } from "$lib/terminal/pty";

/** `running` has no finer status until the hooks of M2 report one. */
export type Agent = {
  id: string;
  /** The id of the agent's project. */
  project: string;
  name: string;
  folder: string;
  /** UTC, as RFC 3339 text. */
  createdAt: string;
  status: "running" | "stopped";
  exitCode: number | null;
};

export function agentOf(info: SessionInfo): Agent {
  const exited = info.state.type === "exited" ? info.state : null;
  return {
    id: info.id,
    project: info.project,
    name: info.name,
    folder: info.folder,
    createdAt: info.created_at,
    status: exited ? "stopped" : "running",
    exitCode: exited ? exited.code : null,
  };
}

/** The last part of a folder path. */
export function folderName(folder: string): string {
  return folder.split(/[/\\]/).filter(Boolean).pop() ?? folder;
}

/** The status next to an agent's name. */
export function statusLabel(agent: Agent): string {
  if (agent.status === "running") return "running";
  return agent.exitCode ? `stopped, exit code ${agent.exitCode}` : "stopped";
}

/** The line under an agent's name in the left bar. */
export function oneLine(agent: Agent): string {
  return agent.status === "running" ? "Running" : "Stopped. Open it to start again.";
}

/** The status glyph of the mock. A ring is the mock's glyph for an agent with no finer status. */
export function glyph(agent: Agent): "idle" | "stopped" {
  return agent.status === "running" ? "idle" : "stopped";
}
