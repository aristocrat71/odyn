// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
// @ts-expect-error bun gives a file as text, and TypeScript does not know this file type
import core from "../../crates/odyn-core/src/name.rs" with { type: "text" };
import { allowed, distance, route, SOUNDS, type Named } from "./route";

const agent = (name: string, status: Named["status"] = "running"): Named => ({
  id: `id-${name}`,
  name,
  status,
});
/** The agents of the open project. Birch and birth are near each other on purpose. */
const AGENTS = ["ash", "birch", "cedar", "fir", "yew", "pine", "willow", "birth", "API server"].map(
  (name) => agent(name),
);

/** What was said, the agent it is for, and the command that agent gets. */
const NAMED: [string, string, string][] = [
  // The name as it is.
  ["birch, run the tests", "birch", "run the tests"],
  ["Birch, run the tests.", "birch", "run the tests."],
  ["BIRCH! Stop.", "birch", "Stop."],
  ["birch run the tests", "birch", "run the tests"],
  ["Ash. Commit this.", "ash", "Commit this."],
  ["cedar: show the diff", "cedar", "show the diff"],
  ["cedar - show the diff", "cedar", "show the diff"],
  ["Pine… what is left?", "pine", "what is left?"],
  ["API server, restart", "API server", "restart"],
  ["api server restart", "API server", "restart"],
  ["willow,\nrun it\nagain", "willow", "run it\nagain"],
  // Words before the name.
  ["Hey birch, run the tests", "birch", "run the tests"],
  ["Okay, so, cedar, go on", "cedar", "go on"],
  ["um ash, yes", "ash", "yes"],
  ["Agent birch, rerun the tests", "birch", "rerun the tests"],
  // Plurals and possessives, before a pause.
  ["Ashes, stop", "ash", "stop"],
  ["Birch's, go on", "birch", "go on"],
  ["Pines, go on", "pine", "go on"],
  // Near misses of a speech model, before a pause.
  ["Burch, run the tests", "birch", "run the tests"],
  ["Berch. Run the tests", "birch", "Run the tests"],
  ["Seeder, show the diff", "cedar", "show the diff"],
  ["See der, show the diff", "cedar", "show the diff"],
  ["Cider, show the diff", "cedar", "show the diff"],
  ["Ceder, show the diff", "cedar", "show the diff"],
  ["Fur, try again", "fir", "try again"],
  ["You, try again", "yew", "try again"],
  ["Willo, try again", "willow", "try again"],
  ["Will oh, try again", "willow", "try again"],
  ["Pyne, try again", "pine", "try again"],
  ["Hey Burch, try again", "birch", "try again"],
];

/** Sentences for the open agent. They go there whole. */
const OPEN = [
  "run the tests",
  "Rerun the failing tests, then commit.",
  // A name with nothing after it, or not at the start.
  "birch",
  "Birch.",
  "ask birch, then run the tests",
  "run the tests in cedar",
  // A name as the subject of a sentence.
  "birch is stuck, look at its branch",
  "Ash and cedar are both done",
  "pine's tests fail",
  // A near miss with no pause after it.
  "burch run the tests",
  "pin the version of svelte",
  "for the tests, use bun",
  "you can stop now",
  "as the tests show, it works",
  // Words that are near a name, but not near enough, before a pause.
  "Fine, do it",
  "Yes, go on",
  "First, run the tests",
  "Also, run the tests",
  "Well, try again",
  "Ok, try again",
  "So, what is left?",
  "Bench, then profile",
  // A name that no agent of the project has.
  "oak, run the tests",
  "",
  "   ",
];

/** First words that fit two agents equally well. Odyn does not choose. */
const UNCLEAR: [string, string[]][] = [
  ["Birsh, run the tests", ["birch", "birth"]],
  ["hey birdh: stop", ["birch", "birth"]],
];

test("a command that starts with a name is for that agent, without the name", () => {
  for (const [said, name, text] of NAMED) {
    expect([said, route(said, AGENTS)]).toEqual([said, { to: "named", agent: agent(name), text }]);
  }
  expect(NAMED.length + OPEN.length + UNCLEAR.length).toBeGreaterThanOrEqual(30);
});

test("an ordinary sentence is for the open agent, whole", () => {
  for (const said of OPEN) {
    expect([said, route(said, AGENTS)]).toEqual([said, { to: "open", text: said }]);
  }
});

test("a name that fits two agents is for neither", () => {
  for (const [said, names] of UNCLEAR) {
    expect([said, route(said, AGENTS)]).toEqual([said, { to: "unclear", names, text: said }]);
  }
});

test("the exact name wins over a near one, and the longer name over the shorter", () => {
  expect(route("birth, go", AGENTS)).toMatchObject({ agent: { name: "birth" } });
  const two = [agent("api"), agent("api server"), agent("pine"), agent("pines")];
  expect(route("api server, go", two)).toMatchObject({ agent: { name: "api server" }, text: "go" });
  expect(route("api, go", two)).toMatchObject({ agent: { name: "api" } });
  expect(route("pines, go", two)).toMatchObject({ agent: { name: "pines" } });
});

test("a name can start with a word that is also a filler", () => {
  const two = [agent("agent 2"), agent("birch")];
  expect(route("agent 2, go", two)).toMatchObject({ agent: { name: "agent 2" }, text: "go" });
});

test("two names that are spelled the same without their signs are unclear", () => {
  const two = [agent("ash-2"), agent("ash 2")];
  expect(route("ash 2, go", two)).toMatchObject({ to: "unclear", names: ["ash-2", "ash 2"] });
});

test("a stopped agent is still named: the command is not for the open one", () => {
  const stopped = agent("cedar", "stopped");
  expect(route("cedar, go", [stopped])).toEqual({ to: "named", agent: stopped, text: "go" });
});

test("a longer name may have more wrong letters", () => {
  expect(["ash", "pine", "willow", "sequoia"].map(allowed)).toEqual([0, 1, 1, 2]);
  expect(distance("burch", "birch")).toBe(1);
  expect(distance("seeder", "cedar")).toBe(3);
  expect(distance("", "ash")).toBe(3);
});

test("the sound-alikes are for the tree names of the core only", () => {
  const trees = core.slice(core.indexOf("TREE_NAMES"), core.indexOf("];"));
  for (const name of Object.keys(SOUNDS)) expect(trees).toContain(`"${name}"`);
});
