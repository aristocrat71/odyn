// The notes that wake the master agent: one line for each child that began to wait,
// finished its turn or ended. Lines that come close together go as one note.

/** How long a note gathers lines, in milliseconds. */
export const GATHER = 3000;

/** Why the master cannot take a note now. */
export type Hold = {
  /** No program runs: the note is dropped, and the master asks with `list` after a resume. */
  stopped: boolean;
  /** At a permission prompt, Enter would answer it. */
  asking: boolean;
  /** Claude Code's box holds text of the owner's, which the note would break. */
  typed: boolean;
};

export class Notes {
  private lines: string[] = [];
  private first = 0;

  add(line: string, now: number) {
    if (!this.lines.length) this.first = now;
    this.lines.push(line);
  }

  /** The note to send now. Null while it gathers or is held. */
  take(now: number, hold: Hold): string | null {
    if (hold.stopped) this.lines = [];
    if (!this.lines.length || now - this.first < GATHER || hold.asking || hold.typed) return null;
    return this.lines.splice(0).join("\n");
  }
}
