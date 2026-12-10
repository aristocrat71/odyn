import type { ITheme } from "@xterm/xterm";

const token = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim();

export const fontFamily = () => token("--mono");

// Read from app.css at run time, so light and dark are defined in one place.
export function readTheme(): ITheme {
  const colours = {
    black: token("--term-black"),
    red: token("--live"),
    green: token("--ok"),
    yellow: token("--wait"),
    blue: token("--accent"),
    magenta: token("--term-magenta"),
    cyan: token("--term-cyan"),
    white: token("--term-white"),
  };
  return {
    ...colours,
    brightBlack: token("--term-bright-black"),
    brightRed: colours.red,
    brightGreen: colours.green,
    brightYellow: colours.yellow,
    brightBlue: colours.blue,
    brightMagenta: colours.magenta,
    brightCyan: colours.cyan,
    brightWhite: token("--term-bright-white"),
    background: token("--well"),
    foreground: token("--ink"),
    cursor: token("--ink"),
    cursorAccent: token("--well"),
    // The accent colour at 30% opacity.
    selectionBackground: token("--accent") + "4d",
  };
}
