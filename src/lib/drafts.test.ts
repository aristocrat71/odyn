// @ts-expect-error bun has the test runner built in, and its types are not installed
import { describe, expect, it } from "bun:test";
import { addPicture, clear, Drafts, finish, mirror, prune, release, wanted } from "./drafts";

/** The input boxes of the agents, which take the typed keys as Claude Code does. */
function boxes() {
  const held: Record<string, string> = {};
  const type = (id: string, keys: string) => {
    for (const key of keys) {
      const box = held[id] ?? "";
      held[id] = key === "\x7f" ? box.slice(0, -1) : box + key;
    }
  };
  return { held, type };
}

const picture = (path: string) => ({ path, url: `blob:${path}` });

describe("Drafts", () => {
  it("keeps the text, pictures, problem and history position of each agent", () => {
    const drafts = new Drafts();
    const a = drafts.of("a");
    addPicture(a, picture("/1.png"));
    a.problem = "Too large";
    a.browse = { at: 2, draft: "x" };
    expect(drafts.of("b")).toMatchObject({ text: "", pictures: [], problem: null, browse: null });
    expect(drafts.of("a")).toBe(a);
    expect(a).toMatchObject({ text: "[image 1] ", problem: "Too large", browse: { at: 2 } });
  });

  it("drops the draft of a closed agent", () => {
    const drafts = new Drafts();
    const a = drafts.of("a");
    a.text = "hello";
    drafts.drop("a");
    expect(drafts.holds(a)).toBe(false);
    expect(drafts.of("a").text).toBe("");
  });
});

describe("clear", () => {
  it("empties one draft and leaves the others", () => {
    const drafts = new Drafts();
    const [a, b] = [drafts.of("a"), drafts.of("b")];
    addPicture(a, picture("/1.png"));
    a.problem = "Too large";
    a.browse = { at: 0, draft: "" };
    b.text = "stays";
    clear(a);
    expect(a).toMatchObject({ text: "", pictures: [], problem: null, browse: null });
    expect(b.text).toBe("stays");
  });
});

describe("addPicture", () => {
  it("puts the tag at the cursor, or at the end", () => {
    const a = new Drafts().of("a");
    a.text = "see this";
    expect(addPicture(a, picture("/1.png"), 3, 4)).toBe(14);
    expect(a.text).toBe("see [image 1] this");
    addPicture(a, picture("/2.png"));
    expect(a.text).toBe("see [image 1] this [image 2] ");
  });

  it("loses a picture when its tag goes", () => {
    const a = new Drafts().of("a");
    addPicture(a, picture("/1.png"));
    addPicture(a, picture("/2.png"));
    a.text = "[image 2]";
    prune(a);
    expect(a.pictures.map((one) => one.path)).toEqual(["/2.png"]);
  });
});

describe("the box of Claude Code", () => {
  it("gives up an unsent command on a switch and takes it again on the return", () => {
    const { held, type } = boxes();
    const a = new Drafts().of("a");
    a.text = "/mod";
    mirror(a, wanted(a), type);
    expect(held).toEqual({ a: "/mod" });
    release(a, type);
    expect(held).toEqual({ a: "" });
    expect(a.text).toBe("/mod");
    mirror(a, wanted(a), type);
    expect(held).toEqual({ a: "/mod" });
  });

  for (const [text, box, result] of [
    ["/mod", "/model ", "/model "],
    ["see @src/ap", "see @src/app.ts ", "see @src/app.ts "],
  ]) {
    it(`completes "${text}" in its own agent after a switch`, () => {
      const { held, type } = boxes();
      const a = new Drafts().of("a");
      a.text = text;
      mirror(a, wanted(a), type);
      a.completing++;
      release(a, type);
      expect(held.a).toBe(text);
      held.a = box;
      finish(a, `❯ ${box}`, false, type);
      expect(a.text).toBe(result);
      expect(held).toEqual({ a: "" });
    });
  }

  it("keeps the completed command in the box of the open agent", () => {
    const { held, type } = boxes();
    const a = new Drafts().of("a");
    a.text = "/mod";
    mirror(a, wanted(a), type);
    a.completing++;
    held.a = "/model ";
    finish(a, "❯ /model ", true, type);
    expect([a.text, held.a]).toEqual(["/model ", "/model "]);
  });
});
