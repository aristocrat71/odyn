<script lang="ts">
  import { onMount } from "svelte";
  import { Terminal, type IDecoration, type IMarker } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { Unicode11Addon } from "@xterm/addon-unicode11";
  import { WebLinksAddon } from "@xterm/addon-web-links";
  import { WebglAddon } from "@xterm/addon-webgl";
  import "@xterm/xterm/css/xterm.css";
  import { inputBox } from "./inputbox";
  import { webUrl } from "./links";
  import { fontFamily, readTheme } from "./theme";

  type Props = {
    /** False hides the pane. It keeps its text, and it is not drawn or measured. */
    active?: boolean;
    /** True for the open agent. False is a tile of the wall: smaller, and only to look at. */
    large?: boolean;
    /** The pane may hold a WebGL context. The page keeps the count under the webview's limit. */
    gpu?: boolean;
    /** The size until the pane is first shown. */
    cols?: number;
    rows?: number;
    /** The pane can take output now. */
    onready?: () => void;
    onresize?: (cols: number, rows: number) => void;
    /** What the terminal itself answers to the program, such as a cursor position report. */
    onreply?: (data: string) => void;
    /** The owner clicked an http or https link in the output. */
    onlink?: (url: string) => void;
  };
  let {
    active = true,
    large = true,
    gpu = true,
    cols,
    rows,
    onready,
    onresize,
    onreply,
    onlink,
  }: Props = $props();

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
  /** What covers Claude Code's own input box, and the line it hangs on. */
  let cover: { marker?: IMarker; decoration?: IDecoration } = {};
  let covering = 0;

  export function write(data: string | Uint8Array) {
    term?.write(data);
  }

  export function size() {
    return { cols: term?.cols ?? 80, rows: term?.rows ?? 24 };
  }

  /** Empties the pane for a new program, and measures it again now. */
  export function clear() {
    term?.reset();
    if (active && opened) fitter?.fit();
  }

  /** True when the program asked for the other arrow key codes (DECCKM). */
  export function appCursor() {
    return term?.modes.applicationCursorKeysMode ?? false;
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
    if (!active || !large || !term?.hasSelection() || pageHasSelection()) return;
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

  // If WebGL is missing or its context is lost, xterm's default renderer draws instead.
  function useWebgl(t: Terminal) {
    try {
      const addon = new WebglAddon();
      // The two renderers differ in the width of a character, so the pane measures again.
      addon.onContextLoss(() => (dropWebgl(), fitter?.fit()));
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

  // Claude Code draws the box again at each change, so the cover follows every write.
  function coverInputBox(t: Terminal) {
    covering = 0;
    cover.decoration?.dispose();
    cover.marker?.dispose();
    cover = {};
    const buffer = t.buffer.active;
    const line = (row: number) => buffer.getLine(buffer.baseY + row)?.translateToString(true);
    const box = inputBox(Array.from({ length: t.rows }, (_, row) => line(row) ?? ""), t.cols);
    if (!box) return;
    // A marker counts from the cursor's line. The other screen has none.
    const marker = t.registerMarker(box.from - buffer.cursorY) as IMarker | undefined;
    if (!marker) return;
    const height = box.to - box.from + 1;
    const decoration = t.registerDecoration({ marker, width: t.cols, height, layer: "top" });
    decoration?.onRender((element) => (element.style.background = "var(--well)"));
    cover = { marker, decoration };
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
      lockInput(term);
      opened = true;
    }
    if (gpu && !webgl) useWebgl(term);
    term.options.fontSize = large ? FONT_SIZE : TILE_FONT_SIZE;
    fitter.fit();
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
      // The pane never has focus, and without this the cursor would be an outline.
      cursorInactiveStyle: "block",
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
    t.attachCustomKeyEventHandler(() => false);
    // No key reaches xterm, so this data is only what xterm answers by itself.
    t.onData((data) => onreply?.(data));
    t.onResize(({ cols, rows }) => onresize?.(cols, rows));
    t.onWriteParsed(() => (covering ||= requestAnimationFrame(() => coverInputBox(t))));
    document.addEventListener("copy", oncopy);

    // xterm draws no cursor until its first focus. Leaving the other screen also starts it.
    t.write("\x1b[?47l");
    // A hidden pane has no size. Fitting it would shrink the program to nothing.
    const resize = new ResizeObserver(() => active && opened && fit.fit());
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
      cancelAnimationFrame(covering);
      resize.disconnect();
      document.removeEventListener("copy", oncopy);
      scheme.removeEventListener("change", retheme);
      dropWebgl();
      t.dispose();
      term = undefined;
    };
  });
</script>

<!-- The fit addon reads the host's size, so the padding sits on the outer element. -->
<div class="term" class:small={!large} hidden={!active}>
  <div class="host" bind:this={host}></div>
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
  .host :global(.xterm-helper-textarea) {
    pointer-events: none;
  }
</style>
