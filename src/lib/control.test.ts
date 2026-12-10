// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { control, type Control } from "./control";
import { route, type Named } from "./route";

const agent = (name: string): Named => ({ id: `id-${name}`, name, status: "running" });
const AGENTS = ["ash", "birch", "cedar", "yew", "birth", "agent 2", "tools"].map(agent);
const PROJECTS = ["odyn", "api-server", "Website", "tools"].map((name) => ({
  id: `p-${name}`,
  name,
}));
const said = (text: string) => control(text, AGENTS, PROJECTS);

/** Each phrase of `yes` is the command `is`. Each phrase of `no` is for an agent. */
function table(yes: string[], is: Control, no: string[]) {
  for (const text of yes) expect([text, said(text)]).toEqual([text, is]);
  for (const text of no) expect([text, said(text)]).toEqual([text, null]);
  expect(no.length).toBeGreaterThanOrEqual(5);
}

test("new session", () => {
  const yes = [
    "new session",
    "New session.",
    "new agent",
    "Start a new session",
    "start an agent",
    "open another session",
    "create a new agent",
    "another agent",
    "Odyn, new session",
    "Hey Odin, start a new agent, please.",
    "ok new session now",
  ];
  const no = [
    "create a new session store",
    "new session token for the tests",
    "start a new session in the test",
    "add a new agent to the list",
    "new",
    "start the agent",
    "the new session fails",
    "New. Session",
    "make a new session class",
    "session",
  ];
  table(yes, { do: "new" }, no);
});

test("next waiting", () => {
  const yes = [
    "next waiting",
    "Next waiting.",
    "next waiting agent",
    "the next waiting session",
    "go to the next waiting one",
    "show next waiting",
    "next one waiting",
    "Next weighting",
    "Oden, next waiting please",
  ];
  const no = [
    "next, run the tests",
    "next",
    "next waiting test should use a mock",
    "what is next",
    "wait for the next build",
    "next step",
    "next, waiting",
    "the next waiting room example",
    "who is waiting",
  ];
  table(yes, { do: "next" }, no);
});

test("stop session", () => {
  const open = ["stop session", "Stop the session.", "close this agent", "end session"];
  const no = [
    "stop",
    "Stop.",
    "stop using mocks",
    "stop the server",
    "stop birch from writing logs",
    "close the file",
    "kill the process",
    "end the session after the tests pass",
    "stop it",
    "stop oak",
    "stop for now",
    "Stop. Birch",
    "stop, birch",
    "stop the session store from leaking",
    "don't stop birch",
  ];
  table(open, { do: "stop", agent: null }, no);
  const birch = ["stop birch", "Stop Birch.", "close birch", "kill agent birch", "end the birch"];
  const near = ["Odin, stop perch", "stop burch please"];
  table([...birch, ...near], { do: "stop", agent: agent("birch") }, no);
  expect(said("close agent 2")).toEqual({ do: "stop", agent: agent("agent 2") });
  expect(said("stop cedar's")).toEqual({ do: "stop", agent: agent("cedar") });
});

test("focus session", () => {
  const yes = [
    "focus cedar",
    "open cedar",
    "Open Cedar.",
    "focus on cedar",
    "show agent cedar",
    "go to cedar",
    "switch to the session cedar",
    "open seeder",
    "Odyn, bring up cider",
    "select cedar now",
  ];
  const no = [
    "open the config file",
    "focus on the failing test",
    "show the diff",
    "go to the definition",
    "open cedar's log",
    "open cedar and run the tests",
    "focus",
    "cedar",
    "open oak",
    "open, cedar",
    "open agent odyn",
    "switch cedar",
  ];
  table(yes, { do: "focus", agent: agent("cedar") }, no);
  expect(said("open you")).toEqual({ do: "focus", agent: agent("yew") });
  expect(said("open agent 2")).toEqual({ do: "focus", agent: agent("agent 2") });
});

test("switch project", () => {
  const yes = [
    "switch to odyn",
    "Switch to Odin.",
    "switch to project odyn",
    "switch to the odyn project",
    "switch project odyn",
    "go to odyn",
    "open project oden",
    "project odyn",
    "open odyn",
    "Odyn, switch to odyn",
    "change to odyn please",
  ];
  const no = [
    "switch to the other project folder in the tests",
    "switch to the main branch",
    "go to the next project step",
    "switch project",
    "change to tabs",
    "project odyn needs a readme",
    "odyn",
    "switch odyn",
    "switch to project cedar",
    "switch to, odyn",
    "open the project",
    "move odyn to the top",
  ];
  table(yes, { do: "project", project: PROJECTS[0] }, no);
  expect(said("switch to api server")).toEqual({ do: "project", project: PROJECTS[1] });
  expect(said("open the website project")).toEqual({ do: "project", project: PROJECTS[2] });
});

test("a name that fits two is unclear, and Odyn does not choose", () => {
  expect(said("stop birsh")).toEqual({ do: "unclear", names: ["birch", "birth"] });
  expect(said("open birsh")).toEqual({ do: "unclear", names: ["birch", "birth"] });
  // An agent and a project with one name: the word "agent" or "project" decides.
  expect(said("open tools")).toEqual({ do: "unclear", names: ["tools", "project tools"] });
  expect(said("open agent tools")).toEqual({ do: "focus", agent: agent("tools") });
  expect(said("open project tools")).toEqual({ do: "project", project: PROJECTS[3] });
  expect(said("stop tools")).toEqual({ do: "stop", agent: agent("tools") });
});

/** With a name first, the text is for that agent. With the command first, it is for Odyn. */
test("a command for Odyn and a command for a named agent do not mix", () => {
  const named: [string, string, string][] = [
    ["birch, stop", "birch", "stop"],
    ["birch stop", "birch", "stop"],
    ["birch, stop the server", "birch", "stop the server"],
    ["birch, new session", "birch", "new session"],
    ["cedar, open birch", "cedar", "open birch"],
    ["Hey birch, next waiting", "birch", "next waiting"],
  ];
  for (const [text, name, rest] of named) {
    expect([text, said(text)]).toEqual([text, null]);
    expect(route(text, AGENTS)).toEqual({ to: "named", agent: agent(name), text: rest });
  }
  for (const text of ["stop birch", "open cedar", "new session", "next waiting", "go to odyn"]) {
    expect([text, said(text)?.do]).not.toEqual([text, undefined]);
    expect(route(text, AGENTS)).toEqual({ to: "open", text });
  }
});
