// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { begin, step, target, touch, type Cycle } from "./mru";

const ids = ["ash", "birch", "cedar", "elm"];

/** Holds ⌃ and presses Tab (1) or ⇧Tab (-1) for each step. Gives the agent after each press. */
function hold(recent: string[], open: string | null, steps: (1 | -1)[], now = ids) {
  let cycle = begin(now, recent, open);
  return steps.map((by) => target((cycle = step(cycle, by, now))));
}

/** Releases ⌃ on `id`: only then does the order change. */
const release = (recent: string[], id: string) => touch(recent, id);

test("touch puts an agent first and keeps it once", () => {
  expect(touch([], "ash")).toEqual(["ash"]);
  expect(touch(["ash", "birch", "cedar"], "cedar")).toEqual(["cedar", "ash", "birch"]);
  expect(touch(["ash", "birch"], "ash")).toEqual(["ash", "birch"]);
});

test("the order is the open agent, then by last use, then the list order", () => {
  expect(begin(ids, ["cedar", "ash"], "cedar")).toEqual({
    order: ["cedar", "ash", "birch", "elm"],
    at: 0,
  });
  // Agents of other projects and closed agents are not in `ids`.
  expect(begin(ids, ["pine", "elm"], "ash").order).toEqual(["ash", "elm", "birch", "cedar"]);
});

test("one ⌃Tab goes to the agent used before, and the next one goes back", () => {
  let recent = ["ash", "birch", "cedar"];
  expect(hold(recent, "ash", [1])).toEqual(["birch"]);
  recent = release(recent, "birch");
  expect(hold(recent, "birch", [1])).toEqual(["ash"]);
  recent = release(recent, "ash");
  expect(recent).toEqual(["ash", "birch", "cedar"]);
});

test("holding ⌃ and pressing Tab again goes further back", () => {
  const recent = ["ash", "birch", "cedar", "elm"];
  expect(hold(recent, "ash", [1, 1, 1])).toEqual(["birch", "cedar", "elm"]);
  // The order changes only at the release: the agents passed on the way keep their place.
  expect(release(recent, "elm")).toEqual(["elm", "ash", "birch", "cedar"]);
});

test("the walk goes around the ends", () => {
  const recent = ["ash", "birch", "cedar", "elm"];
  expect(hold(recent, "ash", [1, 1, 1, 1, 1])).toEqual(["birch", "cedar", "elm", "ash", "birch"]);
  expect(hold(recent, "ash", [-1, -1])).toEqual(["elm", "cedar"]);
});

test("⌃⇧Tab goes the other way in the same hold", () => {
  const recent = ["ash", "birch", "cedar", "elm"];
  expect(hold(recent, "ash", [1, 1, -1])).toEqual(["birch", "cedar", "birch"]);
  expect(hold(recent, "ash", [1, -1])).toEqual(["birch", "ash"]);
});

test("on the wall ⌃Tab opens the agent used last, and ⌃⇧Tab the one used longest ago", () => {
  expect(begin(ids, ["cedar"], null).at).toBe(-1);
  expect(hold(["cedar", "ash"], null, [1, 1])).toEqual(["cedar", "ash"]);
  expect(hold(["cedar", "ash"], null, [-1])).toEqual(["elm"]);
  expect(hold([], null, [1])).toEqual(["ash"]);
});

test("an agent closed during the hold is left out", () => {
  const recent = ["ash", "birch", "cedar", "elm"];
  let cycle = step(begin(ids, recent, "ash"), 1, ids);
  expect(target(cycle)).toBe("birch");
  // Another agent closes: the walk stays on its agent and passes over the closed one.
  const noCedar = ["ash", "birch", "elm"];
  cycle = step(cycle, 1, noCedar);
  expect(target(cycle)).toBe("elm");
  expect(target(step(cycle, -1, noCedar))).toBe("birch");
});

test("when the agent of the walk closes, Tab goes to the one after it and ⇧Tab to the one before", () => {
  const recent = ["ash", "birch", "cedar", "elm"];
  const onBirch = step(begin(ids, recent, "ash"), 1, ids);
  const noBirch = ["ash", "cedar", "elm"];
  expect(target(step(onBirch, 1, noBirch))).toBe("cedar");
  expect(target(step(onBirch, -1, noBirch))).toBe("ash");
  const onElm = step(step(onBirch, 1, ids), 1, ids);
  expect(target(step(onElm, 1, ["ash", "birch", "cedar"]))).toBe("ash");
});

test("an agent that starts during the hold comes last", () => {
  const cycle = step(begin(["ash", "birch"], ["ash", "birch"], "ash"), 1, ["ash", "birch"]);
  const more = ["ash", "birch", "fir"];
  expect(target(step(cycle, 1, more))).toBe("fir");
  expect(target(step(step(cycle, 1, more), 1, more))).toBe("ash");
});

test("with no agents the walk is on none", () => {
  const empty: Cycle = begin([], ["ash"], null);
  expect(target(step(empty, 1, []))).toBeNull();
  expect(target(step(begin(["ash"], [], "ash"), 1, []))).toBeNull();
  expect(hold([], "ash", [1, 1], ["ash"])).toEqual(["ash", "ash"]);
});
