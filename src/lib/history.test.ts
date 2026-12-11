// @ts-expect-error bun has the test runner built in, and its types are not installed
import { describe, expect, it } from "bun:test";
import { remembered, step } from "./history";

describe("remembered", () => {
  it("adds the text as the newest entry, once", () => {
    expect(remembered(["a", "b"], " c ")).toEqual(["a", "b", "c"]);
    expect(remembered(["a", "b", "c"], "a")).toEqual(["b", "c", "a"]);
  });

  it("skips an empty text and keeps the newest 200", () => {
    expect(remembered(["a"], "  ")).toEqual(["a"]);
    const full = Array.from({ length: 200 }, (_, n) => String(n));
    const kept = remembered(full, "new");
    expect(kept).toHaveLength(200);
    expect([kept[0], kept.at(-1)]).toEqual(["1", "new"]);
  });
});

describe("step", () => {
  const list = ["first", "second"];

  it("goes back from the newest entry and keeps the draft", () => {
    const back = step(list, null, "draft", -1);
    expect(back).toEqual({ browse: { at: 1, draft: "draft" }, text: "second" });
    expect(step(list, back!.browse, back!.text, -1)?.text).toBe("first");
  });

  it("stops at the oldest entry", () => {
    expect(step(list, { at: 0, draft: "" }, "first", -1)).toBeNull();
    expect(step([], null, "", -1)).toBeNull();
  });

  it("gives the draft back past the newest entry", () => {
    expect(step(list, { at: 1, draft: "draft" }, "second", 1)).toEqual({
      browse: null,
      text: "draft",
    });
    expect(step(list, null, "draft", 1)).toBeNull();
  });
});
