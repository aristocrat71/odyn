// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { kept, nextNumber, pieces, send, taken, type Picture } from "./pictures";

const one: Picture = { n: 1, path: "/c/1.png", url: "" };
const two: Picture = { n: 2, path: "/c/2.png", url: "" };

test("the text is cut at each picture, in order", () => {
  expect(pieces("hey there ! [image 1] and [image 2] end", [one, two])).toEqual([
    { text: "hey there ! " },
    { picture: "/c/1.png" },
    { text: " and " },
    { picture: "/c/2.png" },
    { text: " end" },
  ]);
});

test("a tag of no picture stays text, and no text piece is empty", () => {
  expect(pieces("[image 1][image 3]", [one])).toEqual([
    { picture: "/c/1.png" },
    { text: "[image 3]" },
  ]);
  expect(pieces("plain", [])).toEqual([{ text: "plain" }]);
});

test("a picture whose tag was deleted is dropped", () => {
  expect(kept("only [image 2] here", [one, two])).toEqual([two]);
});

test("numbers start again at 1 when no picture is left", () => {
  expect(nextNumber([])).toBe(1);
  expect(nextNumber([two])).toBe(3);
});

test("counts the pictures Claude Code shows, also when the box wraps a tag", () => {
  expect(taken("hey [Image #1] and [Image  #2] end")).toBe(2);
  expect(taken("[image 1] is ours, not Claude Code's")).toBe(0);
});

test("each picture waits until Claude Code shows it, and Enter comes last", async () => {
  const sent: string[] = [];
  let box = "";
  const to = {
    paste: (text: string) => {
      sent.push(`paste ${text}`);
      if (text.endsWith(".png")) setTimeout(() => (box += "[Image #1]"), 5);
    },
    send: (text: string) => sent.push(`send ${text}`),
    write: (keys: string) => sent.push(`write ${JSON.stringify(keys)}`),
  };
  await send(to, pieces("see [image 1]", [one]), () => box, 1);
  expect(sent).toEqual(["paste see ", "paste /c/1.png", 'write "\\r"']);
  expect(box).toBe("[Image #1]");
});
