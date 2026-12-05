// The frontend side of the commands in src-tauri/src/pty.rs.
import { Channel, invoke } from "@tauri-apps/api/core";

export type Session = {
  /** Sends key bytes. */
  write(data: string): void;
  /** Sends a talk bar command: one bracketed paste, then Enter. */
  send(text: string): void;
  /** Types the paths of dropped files, with no Enter. */
  drop(paths: string[]): void;
  resize(cols: number, rows: number): void;
  stop(): void;
};

// A call can fail after the program has ended. That is not worth more than a log line.
function call(command: string, args: Record<string, unknown>) {
  invoke(command, args).catch((error) => console.warn(command, error));
}

/** How a session ended. `code` is null after a signal. `failure`: Claude Code never started. */
export type Ended = { code: number | null; failure: "not-found" | "not-runnable" | null };

/** Opens the system folder picker. Gives null when the owner cancels. */
export function pickFolder(start?: string): Promise<string | null> {
  return invoke<string | null>("pick_folder", { start });
}

/** Starts Claude Code in `folder`. A rejection carries a sentence for the owner. */
export async function startClaude(
  folder: string,
  size: { cols: number; rows: number },
  onOutput: (bytes: Uint8Array) => void,
  onExit: (ended: Ended) => void,
): Promise<Session> {
  const output = new Channel<ArrayBuffer>((bytes) => onOutput(new Uint8Array(bytes)));
  const exit = new Channel<Ended>(onExit);
  const args = { folder, ...size, onOutput: output, onExit: exit };
  const id = await invoke<string>("pty_start", args);
  return {
    write: (data) => call("pty_write", { id, data }),
    send: (text) => call("pty_send", { id, text }),
    drop: (paths) => call("pty_drop", { id, paths }),
    resize: (cols, rows) => call("pty_resize", { id, cols, rows }),
    stop: () => call("pty_stop", { id }),
  };
}
