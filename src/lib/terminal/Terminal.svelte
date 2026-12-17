<script lang="ts">
  import { onMount } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { Unicode11Addon } from "@xterm/addon-unicode11";
  import { WebLinksAddon } from "@xterm/addon-web-links";
  import { WebglAddon } from "@xterm/addon-webgl";
  import "@xterm/xterm/css/xterm.css";
  import { backgroundTasks, coverEnd, holdsText, inputBox, queueHint } from "./inputbox";
  import { suggestionOf } from "./inputbox";
  import { webUrl } from "./links";
  import { fontFamily, readTheme } from "./theme";

  type Props = {
    /** False hides the pane. It keeps its text, and it is not drawn or measured. */
    active?: boolean;
    /** True for the open agent. False is a tile of the wall: smaller, and only to look at. */
    large?: boolean;
    /** The pane may hold a WebGL context. The page keeps the count under the webview's limit. */
    gpu?: boolean;
    /** Keeps the rows when the pane gets shorter, and shows the bottom ones. A resize makes
     * Claude Code draw its whole screen again, and the old one stays in the scrollback. */
    holdRows?: boolean;
    /** A plain shell: xterm takes the keys itself, and nothing of Claude Code's screen is read. */
    raw?: boolean;
    /** In a raw pane, each key before xterm sees it. False keeps the key from xterm. */
    onkey?: (event: KeyboardEvent) => boolean;
    /** The size until the pane is first shown. */
    cols?: number;
    rows?: number;
    /** The pane can take output now. */
    onready?: () => void;
    onresize?: (cols: number, rows: number) => void;
    /** What the terminal sends to the program: its own answers, such as a cursor position
     * report, and in a raw pane the typed keys too. */
    onreply?: (data: string) => void;
    /** The owner clicked an http or https link in the output. */
    onlink?: (url: string) => void;
    /** The program set the terminal's title. */
    ontitle?: (title: string) => void;
    /** The prompt that Claude Code suggests in its box changed. "" when there is none. */
    onsuggest?: (text: string) => void;
    /** Claude Code shows, or no longer shows, that messages wait in its queue. */
    onqueue?: (queued: boolean) => void;
    /** Claude Code's count of its background shells and agents changed. */
    onbackground?: (tasks: string[]) => void;
  };
  let {
    active = true,
    large = true,
    gpu = true,
    raw = false,
    holdRows = false,
    onkey,
    cols,
    rows,
    onready,
    onresize,
    onreply,
    onlink,
    ontitle,
    onsuggest,
    onqueue,
    onbackground,
  }: Props = $props();

  // A build prints much more than Claude Code keeps on screen.
  const SHELL_SCROLLBACK = 10_000;
  // The mock's sizes: 13px for the open agent, 12px in a tile.
  const FONT_SIZE = 13;
  const TILE_FONT_SIZE = 12;
  const BOLD = 600;
  // xterm multiplies the font's own line height (1.3). This gives the mock's 20px rows.
  const LINE_HEIGHT = 1.19;

  let host: HTMLDivElement;
  let term: Terminal | undefined;
  let fitter: FitAddon | undefined;
  let webgl: WebglAddon | undefined;
  let fontsLoaded = $state(false);
  let opened = false;
  /** What covers Claude Code's own input box, and its hint for queued messages. */
  let cover: HTMLDivElement | undefined;
  let queueCover: HTMLDivElement | undefined;
  /** True while Claude Code's hint for its queued messages shows. */
  let queueShown = false;
  /** Claude Code's count of its background work, such as ["1 shell"]. */
  let tasks: string[] = [];

  export function write(data: string | Uint8Array) {
    term?.write(data);
  }

  export function size() {
    return { cols: term?.cols ?? 80, rows: term?.rows ?? 24 };
  }

  /** Empties the pane for a new program, and measures it again now. */
  export function clear() {
    term?.reset();
    if (active && opened) refit();
  }

  /** True when the program asked for the other arrow key codes (DECCKM). */
  export function appCursor() {
    return term?.modes.applicationCursorKeysMode ?? false;
  }

  /** The text inside Claude Code's own input box, or "" when the screen shows none. */
  export function boxText() {
    if (!term) return "";
    const buffer = term.buffer.active;
    const line = (row: number) => buffer.getLine(buffer.baseY + row)?.translateToString(true) ?? "";
    const lines = Array.from({ length: term.rows }, (_, row) => line(row));
    const box = inputBox(lines, term.cols);
    return box ? lines.slice(box.from + 1, box.to).join("") : "";
  }

  /** True when Claude Code's box holds text of its own: typed or pasted, not suggested. */
  export function typed() {
    return holdsText(boxCells());
  }

  /** The prompt Claude Code suggests: dim text in its box, other than its "Try …" placeholder.
   * "" when there is none, or when the box holds text of its own. */
  export function suggestion() {
    if (!term) return "";
    const buffer = term.buffer.active;
    const cells = boxCells();
    return cells.length ? suggestionOf(cells) : "";
  }

  /** The cells inside Claude Code's box, row by row. None when the screen shows no box. */
  function boxCells() {
    if (!term) return [];
    const buffer = term.buffer.active;
    const rows = Array.from({ length: term.rows }, (_, row) => buffer.getLine(buffer.baseY + row));
    const box = inputBox(rows.map((row) => row?.translateToString(true) ?? ""), term.cols);
    if (!box) return [];
    return rows.slice(box.from + 1, box.to).map((row) =>
      Array.from({ length: row?.length ?? 0 }, (_, x) => {
        const cell = row?.getCell(x);
        // The second cell of a wide sign is no space.
        const char = cell?.getWidth() === 0 ? "" : cell?.getChars() || " ";
        return { char, dim: Boolean(cell?.isDim()) };
      }),
    );
  }

  // The pane never has keyboard focus, so it reports focus itself: the open agent has it while
  // Odyn's window does. Claude Code writes its recap when the owner comes back.
  let focused = true;
  function reportFocus() {
    // A raw pane has real focus, and xterm reports it itself.
    if (raw) return;
    const now = active && large && document.hasFocus();
    if (now === focused) return;
    focused = now;
    if (term?.modes.sendFocusMode) onreply?.(now ? "\x1b[I" : "\x1b[O");
  }
  $effect(() => {
    void [active, large];
    reportFocus();
  });

  /** Gives the keys to a raw pane. */
  export function focus() {
    term?.focus();
  }

  /** Types text as one paste, bracketed when the program asked for that. */
  export function paste(text: string) {
    term?.paste(text);
  }

  /** Empties the scrollback and leaves the line of the prompt. */
  export function clearScrollback() {
    term?.clear();
  }

  export function scrollToBottom() {
    term?.scrollToBottom();
  }

  export function copySelection() {
    if (term?.hasSelection()) navigator.clipboard?.writeText(term.getSelection()).catch(() => {});
  }

  function pageHasSelection() {
    const el = document.activeElement;
    if (el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement) {
      return el.selectionStart !== el.selectionEnd;
    }
    return Boolean(getSelection()?.toString());
  }

  // xterm copies only when it has keyboard focus, and this pane never has it.
  function oncopy(event: ClipboardEvent) {
    if (raw || !active || !large || !term?.hasSelection() || pageHasSelection()) return;
    if (!event.clipboardData) return;
    event.clipboardData.setData("text/plain", term.getSelection());
    event.preventDefault();
  }

  // A drag that ends on a link is a selection, not a click.
  function openLink(_event: MouseEvent, link: string) {
    const url = webUrl(link);
    if (url && !term?.hasSelection()) onlink?.(url);
  }

  // xterm focuses its hidden textarea on every click. A disabled one cannot take focus.
  function lockInput(t: Terminal) {
    if (!t.textarea) return;
    t.textarea.disabled = true;
    t.textarea.tabIndex = -1;
  }

  function refit() {
    const want = term && fitter?.proposeDimensions();
    if (!term || !want || !(want.cols > 0 && want.rows > 0)) return;
    const rows = holdRows ? Math.max(want.rows, term.rows) : want.rows;
    if (want.cols !== term.cols || rows !== term.rows) term.resize(want.cols, rows);
  }

  // If WebGL is missing or its context is lost, xterm's default renderer draws instead.
  function useWebgl(t: Terminal) {
    try {
      const addon = new WebglAddon();
      // The two renderers differ in the width of a character, so the pane measures again.
      addon.onContextLoss(() => (dropWebgl(), refit()));
      t.loadAddon(addon);
      webgl = addon;
    } catch (error) {
      console.warn("WebGL renderer not available, using the default renderer", error);
    }
  }

  // xterm leaves a disposed context to the garbage collector. This gives it back at once.
  function dropWebgl() {
    if (!webgl) return;
    const canvases = [...host.querySelectorAll("canvas")];
    const contexts = canvases.map((canvas) => canvas.getContext("webgl2"));
    webgl.dispose();
    webgl = undefined;
    for (const gl of contexts) gl?.getExtension("WEBGL_lose_context")?.loseContext();
  }

  // xterm calls this in the frame it paints, so the cover moves with the box and never lags.
  /** True while messages wait in Claude Code's queue. */
  export function queued() {
    return queueShown;
  }

  export function background() {
    return tasks;
  }

  function coverInputBox(t: Terminal) {
    const screen = t.element?.querySelector<HTMLElement>(".xterm-screen");
    if (!screen) return;
    if (!cover || !queueCover) {
      [cover, queueCover] = [document.createElement("div"), document.createElement("div")];
      cover.className = queueCover.className = "cover";
      screen.append(cover, queueCover);
    }
    const buffer = t.buffer.active;
    const line = (row: number) => buffer.getLine(buffer.viewportY + row)?.translateToString(true);
    const lines = Array.from({ length: t.rows }, (_, row) => line(row) ?? "");
    const box = inputBox(lines, t.cols);
    const hint = box ? queueHint(lines, box) : -1;
    cover.hidden = !box;
    queueCover.hidden = hint < 0;
    if (queueShown !== hint >= 0 && large) onqueue?.(hint >= 0);
    queueShown = hint >= 0;
    // While its task view shows, Claude Code draws no box, and nothing is counted.
    const now = box ? backgroundTasks(lines, box) : [];
    if (now.join() !== tasks.join() && large) onbackground?.(now);
    tasks = now;
    if (!box) return;
    // xterm sets this height itself, so reading it costs no layout.
    const rowHeight = (parseFloat(screen.style.height) || screen.clientHeight) / t.rows;
    cover.style.top = `${box.from * rowHeight}px`;
    cover.style.height = `${(coverEnd(lines, box) - box.from + 1) * rowHeight}px`;
    // The bar says which key sends the queue in Odyn, so Claude Code's own hint goes.
    queueCover.style.top = `${hint * rowHeight}px`;
    queueCover.style.height = `${rowHeight}px`;
  }

  // A tile and the open pane differ in size, so every change of place measures again.
  $effect(() => {
    if (!fontsLoaded || !term || !fitter) return;
    // A webview has few WebGL contexts, and each new one counts until it is collected.
    if (!gpu) dropWebgl();
    if (!active) return;
    if (!opened) {
      // xterm measures the font once at open, so this waits for the fonts and a visible host.
      term.open(host);
      if (!raw) lockInput(term);
      opened = true;
    }
    if (gpu && !webgl) useWebgl(term);
    term.options.fontSize = large ? FONT_SIZE : TILE_FONT_SIZE;
    refit();
    // A tile cannot be scrolled, so it shows the newest lines.
    if (!large) term.scrollToBottom();
  });

  onMount(() => {
    const t = new Terminal({
      cols,
      rows,
      fontFamily: fontFamily(),
      fontSize: large ? FONT_SIZE : TILE_FONT_SIZE,
      fontWeightBold: BOLD,
      lineHeight: LINE_HEIGHT,
      theme: readTheme(),
      // An agent's pane never has focus, and without this the cursor would be an outline.
      cursorInactiveStyle: raw ? "outline" : "block",
      ...(raw && { scrollback: SHELL_SCROLLBACK }),
      // Links that the program marks itself (OSC 8). Without this, xterm asks and opens a window.
      linkHandler: { activate: openLink },
      allowProposedApi: true,
    });
    term = t;
    const fit = new FitAddon();
    fitter = fit;
    t.loadAddon(fit);
    // Unicode 11 widths make emoji two cells wide, as other terminals do.
    t.loadAddon(new Unicode11Addon());
    t.unicode.activeVersion = "11";
    // Finds plain web addresses in the output.
    t.loadAddon(new WebLinksAddon(openLink));
    t.attachCustomKeyEventHandler((event) => raw && (onkey?.(event) ?? true));
    t.onData((data) => onreply?.(data));
    t.onResize(({ cols, rows }) => onresize?.(cols, rows));
    t.onRender(() => {
      if (raw) return;
      coverInputBox(t);
      if (large) onsuggest?.(suggestion());
    });
    t.onTitleChange((title) => ontitle?.(title));
    document.addEventListener("copy", oncopy);
    addEventListener("focus", reportFocus);
    addEventListener("blur", reportFocus);

    // xterm draws no cursor until its first focus. Leaving the other screen also starts it.
    t.write("\x1b[?47l");
    // A hidden pane has no size. Fitting it would shrink the program to nothing.
    const resize = new ResizeObserver(() => active && opened && refit());
    resize.observe(host);
    const scheme = matchMedia("(prefers-color-scheme: dark)");
    const retheme = () => (t.options.theme = readTheme());
    scheme.addEventListener("change", retheme);

    const fonts = [400, BOLD].map((weight) =>
      document.fonts.load(`${weight} ${FONT_SIZE}px ${fontFamily()}`),
    );
    let disposed = false;
    Promise.allSettled(fonts).then(() => {
      if (!disposed) fontsLoaded = true;
    });
    onready?.();

    return () => {
      disposed = true;
      resize.disconnect();
      document.removeEventListener("copy", oncopy);
      removeEventListener("focus", reportFocus);
      removeEventListener("blur", reportFocus);
      scheme.removeEventListener("change", retheme);
      dropWebgl();
      t.dispose();
      term = undefined;
    };
  });
</script>

<!-- The fit addon reads the host's size, so the padding sits on the outer element. -->
<div class="term" class:small={!large} hidden={!active}>
  <div class="host" class:held={holdRows} bind:this={host}></div>
</div>

<style>
  .term {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    padding: 16px 20px 24px;
    background: var(--well);
    /* xterm stacks its layers with z-index. This keeps them under anything laid over the pane. */
    isolation: isolate;
  }
  .term.small {
    padding: 8px 12px 10px;
    /* A click on a tile opens the agent. Selecting and links are for the open pane. */
    pointer-events: none;
  }
  .term[hidden] {
    display: none;
  }
  .host {
    height: 100%;
  }
  /* Rows that no longer fit spill over the top and are cut off there. */
  .host.held {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    overflow: hidden;
  }
  /* Above xterm's canvases and its cursor, which sit at z-index 7 at most. */
  .host :global(.cover) {
    position: absolute;
    left: 0;
    right: 0;
    z-index: 8;
    background: var(--well);
    pointer-events: none;
  }
  .host :global(.xterm-helper-textarea) {
    pointer-events: none;
  }
</style>
