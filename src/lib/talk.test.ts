// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import type { Named } from "./route";
import { command, EMPTY, plan, type Act, type Around, type Draft } from "./talk";

const SAID = "rerun the failing tests";
/** The owner changes the text of the bar, as the text field does. */
const typed = (draft: Draft, text: string): Draft => ({ ...draft, text });
/** The owner types `text` into the empty bar. */
const bar = (text: string): Draft => ({ text });

test("Enter sends nothing when the bar has no text", () => {
  expect(command(EMPTY)).toBeNull();
  expect(command(typed(EMPTY, "  \n"))).toBeNull();
  expect(command(bar(SAID))).toBe(SAID);
});

const AGENTS: Named[] = [
  { id: "1", name: "ash", status: "running" },
  { id: "2", name: "birch", status: "running" },
  { id: "3", name: "birth", status: "running" },
  { id: "4", name: "cedar", status: "stopped" },
];

test("a text with a name shows its agent, and Enter sends the rest there", () => {
  const draft = bar("Burch, run the tests");
  expect(plan(draft, AGENTS)).toEqual({
    to: "birch",
    held: false,
    hint: "",
    send: { text: "run the tests", id: "2" },
  });
});

test("the agent follows the text when the owner edits the name", () => {
  const draft = bar("ash, run the tests");
  expect(plan(draft, AGENTS).send).toEqual({ text: "run the tests", id: "1" });
  expect(plan(typed(draft, "birch, run the tests"), AGENTS).send?.id).toBe("2");
  const none = typed(draft, "run the tests");
  expect(plan(none, AGENTS)).toMatchObject({ to: null, send: { text: none.text, id: null } });
});

test("a text with no name is for the open agent, as it is", () => {
  const send = { text: SAID, id: null };
  const hint = "";
  expect(plan(bar(SAID), AGENTS)).toEqual({ to: null, held: false, hint, send });
  expect(plan(EMPTY, AGENTS)).toEqual({ to: null, held: false, hint: "", send: null });
});

test("a name that fits two agents sends nothing, to either or to the open agent", () => {
  const unclear = plan(bar("Birsh, drop the branch"), AGENTS);
  expect(unclear).toMatchObject({ to: "birch or birth?", held: true, send: null });
  expect(unclear.hint).toBe("Two agents fit this name. Change it.");
});

test("a command for a stopped agent sends nothing", () => {
  const stopped = plan(bar("cedar, drop the branch"), AGENTS);
  expect(stopped).toMatchObject({ to: "cedar", held: true, send: null });
  expect(stopped.hint).toBe("cedar does not run. Start it, or change the name.");
});

test("the owner can give a text with a name to the open agent, whole", () => {
  for (const said of ["ash, run the tests", "Birsh, go on", "cedar, go on"]) {
    const direct = plan(bar(said), AGENTS, true);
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
const does = (said: string, around = AROUND) => plan(bar(said), AGENTS, false, around);

test("a command for Odyn shows what Odyn does, and Enter sends nothing to an agent", () => {
  expect(does("Odin, stop birch.")).toEqual({
    to: "stop birch",
    held: false,
    hint: "Enter closes birch.",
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

test("the keys and a typed command name the same actions", () => {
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
  const draft = bar("stop birch");
  expect(plan(draft, AGENTS, false, AROUND).act).toEqual({ close: "2" });
  const edited = plan(typed(draft, "stop birch from logging"), AGENTS, false, AROUND);
  expect(edited).toMatchObject({ to: null, send: { text: "stop birch from logging", id: null } });
  expect(edited.odyn).toBeUndefined();
  expect(plan(typed(draft, "birch, stop"), AGENTS, false, AROUND).send).toEqual({
    text: "stop",
    id: "2",
  });
});

test("the owner can give a command for Odyn to the open agent, whole", () => {
  for (const said of ["stop birch", "new session", "open cedar", "switch to odyn"]) {
    const direct = plan(bar(said), AGENTS, true, AROUND);
    expect(direct).toMatchObject({ to: null, send: { text: said, id: null } });
    expect(direct.act).toBeUndefined();
  }
});
