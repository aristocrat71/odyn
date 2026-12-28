// @ts-expect-error bun has the test runner built in, and its types are not installed
import { describe, expect, it } from "bun:test";
import { addPicture, clear, Drafts, prune } from "./drafts";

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
