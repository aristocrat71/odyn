// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import type { Named } from "./route";
import { command, EMPTY, hear, plan, type Act, type Around, type Draft } from "./talk";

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

const AGENTS: Named[] = [
  { id: "1", name: "ash", status: "running" },
  { id: "2", name: "birch", status: "running" },
  { id: "3", name: "birth", status: "running" },
  { id: "4", name: "cedar", status: "stopped" },
];

test("a transcript with a name shows its agent, and Enter sends the rest there", () => {
  const draft = hear(EMPTY, "Burch, run the tests");
  expect(plan(draft, AGENTS)).toEqual({
    to: "birch",
    held: false,
    hint: "Enter sends to birch. Esc cancels.",
    send: { text: "run the tests", id: "2" },
  });
});

test("the agent follows the text when the owner edits the name", () => {
  const heard = hear(EMPTY, "ash, run the tests");
  expect(plan(heard, AGENTS).send).toEqual({ text: "run the tests", id: "1" });
  expect(plan(typed(heard, "birch, run the tests"), AGENTS).send?.id).toBe("2");
  const none = typed(heard, "run the tests");
  expect(plan(none, AGENTS)).toMatchObject({ to: null, send: { text: none.text, id: null } });
});

test("a text with no name is for the open agent, as it is", () => {
  const send = { text: SAID, id: null };
  const hint = "Enter sends. Esc cancels.";
  expect(plan(hear(EMPTY, SAID), AGENTS)).toEqual({ to: null, held: false, hint, send });
  expect(plan(EMPTY, AGENTS)).toEqual({ to: null, held: false, hint: "", send: null });
});

test("a name that fits two agents sends nothing, to either or to the open agent", () => {
  const unclear = plan(hear(EMPTY, "Birsh, drop the branch"), AGENTS);
  expect(unclear).toMatchObject({ to: "birch or birth?", held: true, send: null });
  expect(unclear.hint).toBe("Two agents fit this name. Change it.");
});

test("a command for a stopped agent sends nothing", () => {
  const stopped = plan(hear(EMPTY, "cedar, drop the branch"), AGENTS);
  expect(stopped).toMatchObject({ to: "cedar", held: true, send: null });
  expect(stopped.hint).toBe("cedar does not run. Start it, or change the name.");
});

test("the owner can give a text with a name to the open agent, whole", () => {
  for (const said of ["ash, run the tests", "Birsh, go on", "cedar, go on"]) {
    const direct = plan(hear(EMPTY, said), AGENTS, true);
    expect(direct).toMatchObject({ to: null, held: false, send: { text: said, id: null } });
  }
});

const AROUND: Around = {
  projects: [
    { id: "p1", name: "website" },
    { id: "p2", name: "odyn" },
  ],
  open: { id: "1", name: "ash" },
};
const does = (said: string, around = AROUND) => plan(hear(EMPTY, said), AGENTS, false, around);

test("a command for Odyn shows what Odyn does, and Enter sends nothing to an agent", () => {
  expect(does("Odin, stop birch.")).toEqual({
    to: "stop birch",
    held: false,
    hint: "Enter closes birch. Esc cancels.",
    send: null,
    odyn: true,
    act: { close: "2" },
  });
  const acts: [string, string, Act][] = [
    ["new session", "new agent", "new-agent"],
    ["next waiting", "next waiting", "next-waiting"],
    ["stop session", "stop ash", "close-agent"],
    ["open cedar", "open cedar", { open: "4" }],
    ["switch to odyn", "project odyn", { project: 1 }],
  ];
  for (const [said, to, act] of acts) {
    expect([said, does(said)]).toEqual([said, expect.objectContaining({ to, act, send: null })]);
  }
});

test("the keys and a spoken command name the same actions", () => {
  expect(does("new agent").act).toBe("new-agent");
  expect(does("stop this agent").act).toBe("close-agent");
  expect(does("go to the next waiting one").act).toBe("next-waiting");
});

test("a command for Odyn that fits two names does nothing", () => {
  const unclear = does("stop birsh");
  expect(unclear).toMatchObject({ to: "birch or birth?", held: true, send: null, odyn: true });
  expect(unclear.act).toBeUndefined();
  expect(does("stop session", { ...AROUND, open: null })).toMatchObject({ held: true });
});

test("the command follows the text when the owner edits it", () => {
  const heard = hear(EMPTY, "stop birch");
  expect(plan(heard, AGENTS, false, AROUND).act).toEqual({ close: "2" });
  const edited = plan(typed(heard, "stop birch from logging"), AGENTS, false, AROUND);
  expect(edited).toMatchObject({ to: null, send: { text: "stop birch from logging", id: null } });
  expect(edited.odyn).toBeUndefined();
  expect(plan(typed(heard, "birch, stop"), AGENTS, false, AROUND).send).toEqual({
    text: "stop",
    id: "2",
  });
});

test("the owner can give a command for Odyn to the open agent, whole", () => {
  for (const said of ["stop birch", "new session", "open cedar", "switch to odyn"]) {
    const direct = plan(hear(EMPTY, said), AGENTS, true, AROUND);
    expect(direct).toMatchObject({ to: null, send: { text: said, id: null } });
    expect(direct.act).toBeUndefined();
  }
});
