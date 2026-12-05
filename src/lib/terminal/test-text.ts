// Fixed text for Step 1.2: colours, bold, a frame and wide characters.
const sgr = (codes: string, text: string) => `\x1b[${codes}m${text}\x1b[0m`;

const NAMES = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
const normal = NAMES.map((name, i) => sgr(`${30 + i}`, name)).join(" ");
const bright = NAMES.map((name, i) => sgr(`${90 + i}`, name)).join(" ");
const blocks = NAMES.map((_, i) => sgr(`${40 + i}`, "    ")).join("");

let gradient = "";
for (let i = 0; i < 48; i++) {
  gradient += `\x1b[48;2;${51 + i * 4};70;${200 - i * 3}m `;
}
gradient += "\x1b[0m";

const WIDTH = 34;
// `cells` is the width of `text` on screen, where a wide character counts as 2.
const row = (text: string, cells: number) => `│ ${text}${" ".repeat(WIDTH - 2 - cells)} │`;

const lines = [
  `${sgr("1", "Odyn terminal pane")}  ${sgr("2", "fixed test text, Step 1.2")}`,
  "",
  `normal  ${normal}`,
  `bright  ${bright}`,
  `fill    ${blocks}`,
  `24-bit  ${gradient}`,
  "",
  `${sgr("1", "bold")}  ${sgr("1;32", "bold green")}  ${sgr("2", "dim")}  ${sgr("4", "underline")}  ${sgr("7", "inverse")}`,
  "",
  `┌${"─".repeat(WIDTH)}┐`,
  row(sgr("1;34", "Box-drawing frame"), 17),
  `├${"─".repeat(WIDTH)}┤`,
  row("CJK    日本語 中文 한국어", 25),
  row("Emoji  🚀 ✅ 🔥 🎉", 18),
  row("Mixed  a日b中c한d🚀e", 20),
  `└${"─".repeat(WIDTH)}┘`,
  "",
  "This long line wraps at the right edge, and it reflows when the window gets wider or narrower: " +
    "0123456789 ".repeat(12),
  // xterm does not reflow the line that holds the cursor, so the cursor gets its own line.
  "",
];

// The first sequence hides the cursor.
export const TEST_TEXT = "\x1b[?25l" + lines.join("\r\n");
