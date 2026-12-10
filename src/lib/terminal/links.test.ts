// @ts-expect-error bun has the test runner built in, and its types are not installed
import { expect, test } from "bun:test";
import { webUrl } from "./links";

test("http and https links open", () => {
  expect(webUrl("https://claude.ai/code?x=1#top")).toBe("https://claude.ai/code?x=1#top");
  expect(webUrl("http://localhost:1420/")).toBe("http://localhost:1420/");
  expect(webUrl("HTTPS://Example.com")).toBe("https://example.com/");
});

test("every other kind of link stays closed", () => {
  for (const link of [
    "file:///etc/passwd",
    "javascript:alert(1)",
    "mailto:owner@example.com",
    "vscode://file/tmp/a.ts",
    "ssh://host",
    "/Users/owner/notes.txt",
    "example.com",
    "",
  ]) {
    expect(webUrl(link)).toBeNull();
  }
});
