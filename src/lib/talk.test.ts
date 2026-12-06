// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { command, EMPTY, hear, type Draft } from "./talk";

const SAID = "rerun the failing tests";
/** The owner changes the text of the bar, as the text field does. */
const typed = (draft: Draft, text: string): Draft => ({ ...draft, text });

test("a transcript appears in an empty bar, and is not sent by itself", () => {
  const draft = hear(EMPTY, ` ${SAID}\n`);
  expect(draft).toEqual({ text: SAID, heard: SAID });
  expect(command(draft)).toBe(SAID);
});

test("Enter sends nothing when the bar has no text", () => {
  expect(command(EMPTY)).toBeNull();
  expect(command(typed(EMPTY, "  \n"))).toBeNull();
});

test("Esc drops a transcript: the empty bar has nothing to send", () => {
  const heard = hear(EMPTY, SAID);
  expect(command(heard)).toBe(SAID);
  const cleared: Draft = EMPTY;
  expect(command(cleared)).toBeNull();
  expect(hear(cleared, "next waiting")).toEqual({ text: "next waiting", heard: "next waiting" });
});

test("a transcript can be edited before it is sent", () => {
  const edited = typed(hear(EMPTY, "run bun run czech"), "run bun run check");
  expect(command(edited)).toBe("run bun run check");
});

test("saying it again replaces a transcript that was not touched", () => {
  const again = hear(hear(EMPTY, "the good diff"), "the git diff");
  expect(again).toEqual({ text: "the git diff", heard: "the git diff" });
});

test("a transcript is added after typed text, with one space", () => {
  expect(hear(typed(EMPTY, "In src/lib:"), SAID).text).toBe(`In src/lib: ${SAID}`);
  expect(hear(typed(EMPTY, "In src/lib: "), SAID).text).toBe(`In src/lib: ${SAID}`);
  expect(hear(typed(EMPTY, "First line\n"), SAID).text).toBe(`First line\n${SAID}`);
});

test("an edited transcript counts as typed text and is kept", () => {
  const edited = typed(hear(EMPTY, "open main"), "open main.rs");
  expect(hear(edited, "and run it").text).toBe("open main.rs and run it");
});

test("after typed text, a second transcript is added too", () => {
  const first = hear(typed(EMPTY, "ash,"), "run the tests");
  expect(hear(first, "then commit").text).toBe("ash, run the tests then commit");
});

test("a transcript with no words changes nothing", () => {
  const draft = typed(EMPTY, "my draft");
  expect(hear(draft, "  ")).toBe(draft);
  expect(hear(EMPTY, "")).toBe(EMPTY);
});
