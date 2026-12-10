// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { columns, drawsWithWebgl, tileSize, view, WEBGL_PANES } from "./wall";

const ash = { id: "ash", project: "odyn" };

test("on the wall, every agent of the open project is a tile", () => {
  expect(view(ash, "odyn", null)).toBe("tile");
  expect(view(ash, "tablo", null)).toBe("hidden");
  expect(view(ash, null, null)).toBe("hidden");
});

test("an open agent shows large, and the others do not show", () => {
  expect(view(ash, "odyn", "ash")).toBe("large");
  expect(view(ash, "odyn", "birch")).toBe("hidden");
});

test("the grid fills a row with tiles of at least 300px, 12px apart", () => {
  expect(columns(0)).toBe(1);
  expect(columns(299)).toBe(1);
  expect(columns(611)).toBe(1);
  expect(columns(612)).toBe(2);
  expect(columns(984)).toBe(3);
  expect(columns(1236)).toBe(4);
});

test("the open pane always draws with WebGL", () => {
  expect(drawsWithWebgl("large", true, 1)).toBe(true);
  expect(drawsWithWebgl("large", true, 40)).toBe(true);
});

test("tiles draw with WebGL only while all of them fit in the budget", () => {
  expect(drawsWithWebgl("tile", true, WEBGL_PANES)).toBe(true);
  expect(drawsWithWebgl("tile", true, WEBGL_PANES + 1)).toBe(false);
});

test("a tile keeps its context while another agent of the project is open", () => {
  expect(drawsWithWebgl("hidden", true, 3)).toBe(true);
  expect(drawsWithWebgl("hidden", true, WEBGL_PANES + 1)).toBe(false);
});

test("an agent of another project holds no context", () => {
  expect(drawsWithWebgl("hidden", false, 3)).toBe(false);
});

test("the contexts in use never pass the budget", () => {
  for (let tiles = 1; tiles <= 40; tiles++) {
    for (const open of [null, 0]) {
      const shown = (i: number) => (open === null ? "tile" : i === open ? "large" : "hidden");
      const used = Array.from({ length: tiles }, (_, i) => drawsWithWebgl(shown(i), true, tiles));
      expect(used.filter(Boolean).length).toBeLessThanOrEqual(WEBGL_PANES);
    }
  }
});

test("a new agent on the wall starts with the size of a tile", () => {
  // Three tiles of 320px in a row: the size that the terminal measures there.
  expect(tileSize(984)).toEqual({ cols: 40, rows: 10 });
  expect(tileSize(300)).toEqual({ cols: 37, rows: 10 });
  // A wall narrower than one tile still gives a tile of 300px.
  expect(tileSize(0)).toEqual({ cols: 37, rows: 10 });
});
