// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { masterShortcut, neighbour, removeWarning, shortcut, type Project } from "./projects";

const project = (id: string): Project => ({
  id,
  name: id,
  folder: `/code/${id}`,
  created_at: "2026-12-04T10:15:00Z",
});

test("the first nine tabs show a shortcut", () => {
  expect(shortcut(0, "mac")).toBe("⌘1");
  expect(shortcut(8, "mac")).toBe("⌘9");
  expect(shortcut(9, "mac")).toBeNull();
  expect(shortcut(0, "windows")).toBe("Ctrl+1");
  expect(shortcut(8, "linux")).toBe("Ctrl+9");
  expect(shortcut(9, "linux")).toBeNull();
  expect(masterShortcut("mac")).toBe("⌘0");
  expect(masterShortcut("windows")).toBe("Ctrl+0");
});

test("removing a project opens the next tab, else the one before", () => {
  const projects = ["a", "b", "c"].map(project);
  expect(neighbour(projects, "a")).toBe("b");
  expect(neighbour(projects, "b")).toBe("c");
  expect(neighbour(projects, "c")).toBe("b");
  expect(neighbour([project("a")], "a")).toBeNull();
});

test("the warning counts the agents that would close", () => {
  expect(removeWarning("odyn", 1)).toStartWith("odyn has 1 agent. ");
  expect(removeWarning("odyn", 3)).toStartWith("odyn has 3 agents. ");
});
