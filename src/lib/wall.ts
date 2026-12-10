// The rules of the wall that need no page: its grid, a tile's size, and who draws with WebGL.

/** The grid of the mock: tiles at least 300px wide, 262px high, 12px apart. */
export const TILE = { minWidth: 300, height: 262, gap: 12 };

/** How an agent shows: as a tile on the wall, large with no frame, or not at all. */
export type View = "tile" | "large" | "hidden";

/** The wall shows the open project's agents. An open agent shows alone. */
export function view(
  agent: { id: string; project: string },
  projectId: string | null,
  openId: string | null,
): View {
  if (agent.id === openId) return "large";
  return openId === null && agent.project === projectId ? "tile" : "hidden";
}

/** How many tiles the grid puts in one row of this width (CSS `auto-fill`). */
export function columns(width: number): number {
  return Math.max(1, Math.floor((width + TILE.gap) / (TILE.minWidth + TILE.gap)));
}

/** A webview drops its oldest WebGL context after about 16. Half of that stays unused. */
export const WEBGL_PANES = 8;

/** True when an agent's pane may hold a WebGL context. `tiles` counts the open project's agents.
 * The open pane always may. Up to 8 tiles all may, and keep it while one of them is open. */
export function drawsWithWebgl(shown: View, inProject: boolean, tiles: number): boolean {
  return shown === "large" || (inProject && tiles <= WEBGL_PANES);
}

export type Size = { cols: number; rows: number };

// What a tile takes from its box: border, padding, xterm's scroll bar, and the header on top.
const FRAME = { width: 40, height: 78 };
// One character of the tile's 12px font, as xterm lays it out.
const CELL = { width: 7, height: 17 };

/** The terminal size of a tile on a wall of this width, before any tile was measured. */
export function tileSize(wallWidth: number): Size {
  const count = columns(wallWidth);
  const width = Math.max(TILE.minWidth, (wallWidth - TILE.gap * (count - 1)) / count);
  return {
    cols: Math.floor((width - FRAME.width) / CELL.width),
    rows: Math.floor((TILE.height - FRAME.height) / CELL.height),
  };
}
