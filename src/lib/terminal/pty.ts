// The frontend side of the commands in src-tauri/src/pty.rs.
import { Channel, invoke } from "@tauri-apps/api/core";

export type Session = {
  /** Sends key bytes. */
  write(data: string): void;
  /** Sends a talk bar command: one bracketed paste, then Enter. */
  send(text: string): void;
  resize(cols: number, rows: number): void;
  stop(): void;
};

// A call can fail after the program has ended. That is not worth more than a log line.
function call(command: string, args: Record<string, unknown>) {
  invoke(command, args).catch((error) => console.warn(command, error));
}

/** Starts the default shell. `onExit` gets the exit code, or null after a signal. */
export async function startShell(
  size: { cols: number; rows: number },
  onOutput: (bytes: Uint8Array) => void,
  onExit: (code: number | null) => void,
): Promise<Session> {
  const output = new Channel<ArrayBuffer>((bytes) => onOutput(new Uint8Array(bytes)));
  const exit = new Channel<number | null>(onExit);
  const id = await invoke<string>("pty_start", { ...size, onOutput: output, onExit: exit });
  return {
    write: (data) => call("pty_write", { id, data }),
    send: (text) => call("pty_send", { id, text }),
    resize: (cols, rows) => call("pty_resize", { id, cols, rows }),
    stop: () => call("pty_stop", { id }),
  };
}
