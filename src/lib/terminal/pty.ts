// The frontend side of the commands in src-tauri/src/pty.rs.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Details, Report } from "$lib/agents";

/** What the core knows about a session. `created_at` is UTC, as RFC 3339 text. */
export type SessionInfo = {
  id: string;
  project: string;
  /** A shell is a terminal of the project's panel. It never shows as an agent. */
  kind: "agent" | "shell";
  /** Unique among the project's sessions of the same kind. */
  name: string;
  folder: string;
  created_at: string;
  /** `stopped`: no program runs, and none has ended by itself. A saved session starts so. */
  state: { type: "running" } | { type: "stopped" } | { type: "exited"; code: number | null };
  /** True when the core knows the session's conversation of Claude Code. */
  resumable: boolean;
  /** The master agent that started this one. Null for one that the owner started. */
  spawned_by: string | null;
};

export type Session = {
  info: SessionInfo;
  /** Sends key bytes. */
  write(data: string): void;
  /** Sends a talk bar command: one bracketed paste, then Enter. */
  send(text: string): void;
  /** Gives text as one paste, with no Enter. Settles once the session has it. */
  paste(text: string): Promise<void>;
  /** Types the paths of dropped files, with no Enter. */
  drop(paths: string[]): void;
  resize(cols: number, rows: number): void;
};

type Size = { cols: number; rows: number };
type OnOutput = (bytes: Uint8Array) => void;
type OnExit = (ended: Ended) => void;

// A call can fail after the program has ended. That is not worth more than a log line.
function call(command: string, args: Record<string, unknown>) {
  invoke(command, args).catch((error) => console.warn(command, error));
}

/** How a session ended. `code` is null after a signal. `failure`: Claude Code never started. */
export type Ended = {
  code: number | null;
  failure: "not-found" | "not-runnable" | null;
  /** Claude Code was asked to continue a conversation, and refused it. */
  resume_failed: boolean;
};

/** Opens the system folder picker. Gives null when the owner cancels. */
export function pickFolder(start?: string): Promise<string | null> {
  return invoke<string | null>("pick_folder", { start });
}

async function start(command: string, args: object, onOutput: OnOutput, onExit: OnExit) {
  const output = new Channel<ArrayBuffer>((bytes) => onOutput(new Uint8Array(bytes)));
  const exit = new Channel<Ended>(onExit);
  const info = await invoke<SessionInfo>(command, { ...args, onOutput: output, onExit: exit });
  const id = info.id;
  const session: Session = {
    info,
    write: (data) => call("pty_write", { id, data }),
    send: (text) => call("pty_send", { id, text }),
    paste: (text) => invoke<void>("pty_paste", { id, text }).catch((e) => console.warn(e)),
    drop: (paths) => call("pty_drop", { id, paths }),
    resize: (cols, rows) => call("pty_resize", { id, cols, rows }),
  };
  return session;
}

/** A first prompt, the master agent that asked for it, and the model and effort it picked. */
export type Task = {
  task: string;
  spawnedBy: string | null;
  model?: string | null;
  effort?: string | null;
};

/** Starts Claude Code as a new session of a project. A rejection carries a sentence for the owner. */
export function startClaude(
  project: string,
  size: Size,
  onOutput: OnOutput,
  onExit: OnExit,
  conversation: string | null = null,
  task: Task | null = null,
) {
  const { task: prompt, spawnedBy, model, effort } = task ?? {};
  const args = { project, conversation, task: prompt, spawnedBy, model, effort, ...size };
  return start("pty_start", args, onOutput, onExit);
}

/** Starts the login shell as a new terminal of a project, in the project's folder. */
export function startShell(project: string, size: Size, onOutput: OnOutput, onExit: OnExit) {
  return start("shell_start", { project, ...size }, onOutput, onExit);
}

/** Starts Claude Code in a session with no running program, in the same folder. */
export function restartClaude(id: string, size: Size, onOutput: OnOutput, onExit: OnExit) {
  return start("pty_restart", { id, ...size }, onOutput, onExit);
}

/** Starts Claude Code in a stopped session, with the session's saved conversation continued. */
export function resumeClaude(id: string, size: Size, onOutput: OnOutput, onExit: OnExit) {
  return start("pty_resume", { id, ...size }, onOutput, onExit);
}

/** Stops the master's program and starts it with a new conversation and the current
 * instructions. A handoff of the old master is the new one's first prompt. */
export function relaunchMaster(
  id: string,
  size: Size,
  onOutput: OnOutput,
  onExit: OnExit,
  handoff: string | null,
) {
  return start("pty_relaunch_master", { id, handoff, ...size }, onOutput, onExit);
}

/** Asks the running master for a handoff. A rejection is a sentence: busy, or no answer in time. */
export function askHandoff(): Promise<string> {
  return invoke<string>("master_handoff");
}

/** Renames a session. A rejection carries a sentence, for example that the name is in use. */
export function renameSession(id: string, name: string): Promise<SessionInfo> {
  return invoke<SessionInfo>("pty_rename", { id, name });
}

/** Every session the core holds, oldest first. */
export function listSessions(): Promise<SessionInfo[]> {
  return invoke<SessionInfo[]>("pty_list");
}

/** Stops every program. Gives every session, also the saved ones, all stopped. */
export function stopAll(): Promise<SessionInfo[]> {
  return invoke<SessionInfo[]>("pty_stop_all");
}

/** Stops a running agent's program and keeps the agent, stopped. */
export function closeAgent(id: string): Promise<void> {
  return invoke("pty_close_agent", { id });
}

/** Stops the session's program and removes the session. */
export function closeSession(id: string): Promise<void> {
  return invoke("pty_stop", { id });
}

/** A new status of a session. `status` is null when its program started again. */
export type StatusChange = { id: string; status: Report | null };

/** Calls `on` with each change of a session's status. Gives the unlisten. */
export function onStatus(on: (change: StatusChange) => void) {
  return listen<StatusChange>("session-status", (event) => on(event.payload));
}

/** The details of a session. `details` is null when its program started again. */
export type DetailsChange = { id: string; details: Details | null };

/** Calls `on` with each change of a session's folder, model or context use. Gives the unlisten. */
export function onDetails(on: (change: DetailsChange) => void) {
  return listen<DetailsChange>("session-details", (event) => on(event.payload));
}

/** Calls `on` with the id of a session that became resumable. Gives the unlisten. */
export function onResumable(on: (id: string) => void) {
  return listen<{ id: string }>("session-resumable", (event) => on(event.payload.id));
}

/** A request of `odyn-cli agent new`: start an agent in `project` with `task`. */
export type Birth = {
  request: number;
  project: string;
  task: string;
  spawned_by: string | null;
  model?: string | null;
  effort?: string | null;
};

/** Calls `on` with each request to start an agent. Gives the unlisten. */
export function onBirth(on: (birth: Birth) => void) {
  return listen<Birth>("agent-new", (event) => on(event.payload));
}

/** Answers a request to start an agent: the new agent's id, or why it did not start. */
export function answerBirth(request: number, id: string | null, error: string | null) {
  call("agent_born", { request, id, error });
}

/** Calls `on` with each agent that `odyn-cli agent close` closed. Gives the unlisten. */
export function onClosed(on: (id: string) => void) {
  return listen<{ id: string }>("agent-closed", (event) => on(event.payload.id));
}

/** Calls `on` with each line for the master agent: news of one of its children. */
export function onNote(on: (line: string) => void) {
  return listen<{ line: string }>("master-note", (event) => on(event.payload.line));
}
