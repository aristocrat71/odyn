<script lang="ts">
  import { tick, untrack } from "svelte";
  import type { Named } from "$lib/route";
  import { hear as heardInto, plan, type Act, type Around } from "$lib/talk";
  import { isImagePaste, routeKey } from "$lib/terminal/keys";
  import * as pictureFiles from "$lib/pictures";
  import { kept, nextNumber, pieces, tag, thumbnail, type Piece, type Picture } from "$lib/pictures";
  import { SEND_QUEUED, type OdynAction, type Platform } from "$lib/terminal/keys";
  import { completed, completedMention, isMention, isSlash, retype, upMention } from "$lib/slash";
  import { keepHistory, remembered, savedHistory, step, type Browse } from "$lib/history";

  type Props = {
    platform: Platform;
    /** The agents of the open project. A command can name one of them. */
    agents: Named[];
    /** The projects and the open agent. A command for Odyn can name them. */
    around: Around;
    /** The owner pressed Enter on a command for Odyn itself. */
    ondo: (act: Act) => void;
    /** The owner pressed Enter: send the command, with its pictures. `id` null: to the open agent. */
    onsend: (parts: Piece[], id: string | null) => void;
    /** A key that goes to the session even from here, as bytes. */
    onkey: (bytes: string) => void;
    /** A shortcut of Odyn that also works from here, such as ⌃Tab. */
    onodyn: (action: OdynAction) => void;
    /** The name of the key that records while it is held. */
    talkKey: string;
    /** The open program's cursor key mode, for the arrows that go to it from an empty bar. */
    appCursor: () => boolean;
    /** The text of Claude Code's input box, or "" when the screen shows none. */
    boxText: () => string;
    /** The open agent, whose box takes a "/" command while it is typed. */
    target: string | null;
    /** True while messages wait in the open agent's queue. Ctrl+Enter sends them now. */
    queued: boolean;
    /** The open agent's background shells and agents, such as ["1 shell", "2 agents"]. */
    background: string[];
    /** The prompt Claude Code suggests. → takes it into the empty bar. */
    suggestion: string;
    /** The open project, whose history ↑ and ↓ go through. */
    project: string | null;
    /** Types into the box of the agent `id`, which need not be open any more. */
    ontype: (id: string, bytes: string) => void;
    /** True while the microphone records. */
    live: boolean;
    /** True while a recording becomes text, when that takes time to notice. */
    busy: boolean;
    /** The talk button is pressed, or let go. */
    ontalk: (on: boolean) => void;
  };
  let {
    platform,
    agents,
    around,
    ondo,
    onsend,
    onkey,
    onodyn,
    appCursor,
    talkKey,
    boxText,
    target,
    project,
    suggestion,
    queued,
    background,
    ontype,
    live,
    busy,
    ontalk,
  }: Props = $props();

  /** How long Claude Code gets to pick its count of background work before Enter opens it. */
  const TASKS_WAIT = 120;
  /** How long Claude Code gets to queue a text before Ctrl+Enter sends its queue. */
  const QUEUE_WAIT = 150;
  /** How long Claude Code gets to complete a command after Tab. */
  const COMPLETE_WAIT = 120;
  let text = $state("");
  /** The last transcript, to know whether the owner has changed it. */
  let heard: string | null = null;
  let input: HTMLTextAreaElement;
  /** True after the owner chose the open agent for a text that names another one. */
  let direct = $state(false);
  const next = $derived(plan({ text, heard: null }, agents, direct, around));
  let pictures = $state<Picture[]>([]);
  let pictureProblem = $state<string | null>(null);
  // A picture goes when its tag leaves the text, and its thumbnail leaves memory.
  $effect(() => {
    const left = kept(text, pictures);
    if (left.length === pictures.length) return;
    for (const picture of pictures) if (!left.includes(picture)) URL.revokeObjectURL(picture.url);
    pictures = left;
  });
  // That choice is for one text only.
  $effect(() => {
    if (!text.trim()) direct = false;
  });

  let history: string[] = [];
  let browse: Browse = null;
  $effect(() => {
    history = project ? savedHistory(project) : [];
    browse = null;
  });

  function remember(sent: string) {
    if (!project || pictures.length) return;
    history = remembered(history, sent);
    keepHistory(project, history);
    browse = null;
  }

  /** ↑ on the first line and ↓ on the last go through the history while Claude Code's box
   * shows. A menu or a question of Claude Code keeps the arrows. */
  function historyKey(event: KeyboardEvent): boolean {
    const up = event.key === "ArrowUp";
    if (!up && event.key !== "ArrowDown") return false;
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing)
      return false;
    if (!browse && (mirrored || !boxText())) return false;
    const [from, to] = [input.selectionStart, input.selectionEnd];
    if (from !== to || (up ? text.slice(0, from) : text.slice(to)).includes("\n")) return false;
    event.preventDefault();
    const moved = step(history, browse, text, up ? -1 : 1);
    if (!moved) return true;
    ({ browse, text } = moved);
    void tick().then(() => input.setSelectionRange(text.length, text.length));
    return true;
  }

  /** What the bar typed into Claude Code's box for a "/" command, so its menu shows. */
  let mirrored = "";
  let mirroredIn: string | null = null;
  $effect(() => {
    const wanted = (isSlash(text) && !pictures.length) || isMention(text) ? text : "";
    const id = target;
    untrack(() => mirror(wanted, id));
  });

  function mirror(wanted: string, id: string | null) {
    if (mirrored && mirroredIn !== id) {
      ontype(mirroredIn!, retype(mirrored, ""));
      mirrored = "";
    }
    // With no box on the screen, as while Claude Code asks a question, nothing is typed.
    if (wanted === mirrored || !id || (!mirrored && !boxText())) return;
    ontype(id, retype(mirrored, wanted));
    [mirrored, mirroredIn] = [wanted, id];
  }

  /** A key for Claude Code's menu while a "/" command or an "@" mention is in its box. */
  function menuKey(event: KeyboardEvent): boolean {
    const plain = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
    if (!mirrored || event.isComposing || !plain) return false;
    const arrow = appCursor() ? "\x1bO" : "\x1b[";
    if (event.key === "ArrowUp") onkey(arrow + "A");
    else if (event.key === "ArrowDown") onkey(arrow + "B");
    else if (event.key === "Tab" && (!isSlash(text) || !text.includes(" "))) void complete();
    else if (!isSlash(mirrored) && ["Enter", "ArrowRight", "ArrowLeft"].includes(event.key)) {
      // In the file menu Enter and → take the pick, and ← goes up a folder. Claude Code's own
      // Enter would send the box at once.
      const atEnd = input.selectionStart === text.length && input.selectionEnd === text.length;
      if (event.key !== "Enter" && !atEnd) return false;
      if (event.key === "ArrowLeft") text = upMention(text) ?? text;
      else void complete();
    } else if (event.key === "Enter") {
      // Claude Code runs the command in its box, or the one picked in its menu.
      remember(text);
      onkey("\r");
      mirrored = text = "";
    } else return false;
    event.preventDefault();
    return true;
  }

  /** Tab: Claude Code completes the command or mention in its box, and the bar takes it over. */
  async function complete() {
    onkey("\t");
    await new Promise((done) => setTimeout(done, COMPLETE_WAIT));
    const box = boxText();
    const done = isSlash(mirrored) ? completed(box) : completedMention(mirrored, box);
    if (!done || !mirrored) return;
    onkey(done.keys);
    mirrored = text = done.text;
  }

  export function focus() {
    input.focus();
  }

  /** Shows a transcript in the bar, ready to edit. Only the owner's Enter sends it. */
  export async function hear(transcript: string) {
    ({ text, heard } = heardInto({ text, heard }, transcript));
    direct = false;
    // The field is hidden while Odyn listens, and takes the cursor only when it shows.
    await tick();
    input.focus();
    input.setSelectionRange(text.length, text.length);
  }

  // The field grows with its text. The style sheet stops it at eight lines.
  $effect(() => {
    void text;
    input.style.height = "auto";
    // A hidden bar measures as nothing. Its one row then keeps the right height.
    if (input.scrollHeight) input.style.height = `${input.scrollHeight}px`;
  });

  /** Opens Claude Code's view of its background work: ↓ picks the count, Enter opens it. The
   * view takes the screen, and its keys come from the empty bar. */
  function viewTasks() {
    onkey(appCursor() ? "\x1bOB" : "\x1b[B");
    setTimeout(() => onkey("\r"), TASKS_WAIT);
  }

  /** → in the empty bar takes Claude Code's suggested prompt. */
  function suggestionKey(event: KeyboardEvent): boolean {
    const plain = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
    if (event.key !== "ArrowRight" || !plain || text || !suggestion) return false;
    event.preventDefault();
    text = suggestion;
    void tick().then(() => input.setSelectionRange(text.length, text.length));
    return true;
  }

  function onkeydown(event: KeyboardEvent) {
    if (suggestionKey(event) || historyKey(event) || menuKey(event)) return;
    const hasSelection = input.selectionStart !== input.selectionEnd;
    const place = { at: "talk" as const, hasSelection, empty: !text, appCursor: appCursor() };
    const action = routeKey(event, platform, place);
    if (action === null) return;
    event.preventDefault();
    if (typeof action === "object" && "odyn" in action) {
      onodyn(action.odyn);
    } else if (action === "submit") {
      submit();
    } else if (action === "submit-now") {
      // Ctrl+Enter: Claude Code sends its queued messages now, with the bar's text last.
      if (!text) onkey(SEND_QUEUED);
      else if (submit() === "open") setTimeout(() => onkey(SEND_QUEUED), QUEUE_WAIT);
    } else if (action === "clear") {
      text = "";
      browse = null;
      input.blur();
    } else if (typeof action === "object") {
      onkey(action.send);
    }
  }

  /** Enter: Odyn does the command, or the text goes to its agent. "open": to the open one. */
  function submit(): "open" | "other" | null {
    if (next.act === undefined && !next.send) return null;
    remember(text);
    let to: "open" | "other" | null = null;
    if (next.act !== undefined) ondo(next.act);
    else if (next.send) {
      onsend(pieces(next.send.text, pictures), next.send.id);
      to = next.send.id === null ? "open" : "other";
    }
    text = "";
    return to;
  }

  // A text field cannot hold a picture. It goes to a file, and its tag into the text.
  async function onpaste(event: ClipboardEvent) {
    const items = [...(event.clipboardData?.items ?? [])];
    if (!isImagePaste(items)) return;
    event.preventDefault();
    pictureProblem = null;
    const images = items.filter((item) => item.kind === "file").map((item) => item.getAsFile());
    for (const image of images) if (image?.type.startsWith("image/")) await addPicture(image);
  }

  async function addPicture(image: File) {
    try {
      const [path, url] = await Promise.all([pictureFiles.save(image), thumbnail(image)]);
      const n = nextNumber(pictures);
      pictures = [...pictures, { n, path, url }];
      insert(tag(n));
    } catch (error) {
      pictureProblem = String(error);
    }
  }

  /** Puts words at the cursor, with a space on each side. */
  function insert(words: string) {
    const before = text.slice(0, input.selectionStart);
    const space = before && !/\s$/.test(before) ? " " : "";
    const at = before.length + space.length + words.length + 1;
    text = `${before}${space}${words} ${text.slice(input.selectionEnd)}`;
    void tick().then(() => input.setSelectionRange(at, at));
  }

  function removePicture(n: number) {
    text = text.includes(`${tag(n)} `) ? text.replace(`${tag(n)} `, "") : text.replace(tag(n), "");
    input.focus();
  }
</script>

{#if queued || background.length}
  <div id="above">
    {#if background.length}
      <button
        type="button"
        class="tasks"
        tabindex="-1"
        onmousedown={(event) => event.preventDefault()}
        onclick={viewTasks}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M8 2.5 14 5.5 8 8.5 2 5.5Z" />
          <path d="M2 8.5l6 3 6-3M2 11.5l6 3 6-3" />
        </svg>
        View background tasks ({background.join(", ")})
      </button>
    {/if}
    {#if queued}
      <span class="queued">Hit <kbd>Ctrl + Enter</kbd> to send the message now</span>
    {/if}
  </div>
{/if}
<!-- The talk bar of the mock. While the microphone records, it shows the mock's live state. -->
<div id="talk" class:live class:busy={busy && !live}>
  {#if pictures.length || pictureProblem}
    <div class="pics">
      {#each pictures as picture (picture.n)}
        <figure>
          <img src={picture.url} alt={tag(picture.n)} />
          <button
            type="button"
            tabindex="-1"
            aria-label="Remove {tag(picture.n)}"
            onclick={() => removePicture(picture.n)}>×</button
          >
          <figcaption>{tag(picture.n)}</figcaption>
        </figure>
      {/each}
      {#if pictureProblem}<span class="problem">{pictureProblem}</span>{/if}
    </div>
  {/if}
  {#if next.to}
    <!-- The "To" label of the mock's style sheet, also for what Odyn does itself. A press
         gives the text to the open agent. -->
    <button
      id="to"
      type="button"
      tabindex="-1"
      class:held={next.held}
      title="Send it to the open agent instead"
      onclick={() => ((direct = true), input.focus())}
    >
      <span class="lbl">{next.odyn ? "Odyn" : "To"}</span><b>{next.to}</b>
    </button>
  {/if}
  <textarea
    id="cmd"
    rows="1"
    autocomplete="off"
    spellcheck="false"
    aria-label="Command for the open agent"
    placeholder={suggestion || "click clack click"}
    bind:this={input}
    bind:value={text}
    {onkeydown}
    {onpaste}
    oninput={() => (browse = null)}
  ></textarea>
  <div id="wave" aria-hidden="true">
    <span class="bars"><i></i><i></i><i></i><i></i><i></i></span>
    <span>{live ? "Listening. Release to finish." : "Transcribing."}</span>
  </div>
  <span id="hint" class:held={next.held}>{next.hint}</span>
  <button
    id="mic"
    class:bare={Boolean(text)}
    type="button"
    title="Hold {talkKey} to talk"
    tabindex="-1"
    aria-label="Hold {talkKey} to talk"
    onmousedown={(event) => event.preventDefault()}
    onpointerdown={() => ontalk(true)}
    onpointerup={() => ontalk(false)}
    onpointerleave={() => ontalk(false)}
  >
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <rect x="6" y="1.5" width="4" height="8" rx="2" />
      <path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5" />
    </svg>
    <span>Hold [{talkKey}]</span>
  </button>
</div>

<style>
  /* Above the bar, one centred row: the agent's background work on the left, and the key
     for its queued messages on the right. It lies over the pane's covered input box, so the
     pane keeps its size: a resize makes Claude Code draw its whole screen again. */
  #above {
    position: absolute;
    right: 20px;
    bottom: calc(100% + 10px);
    left: 20px;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 30px;
    color: var(--dim);
    font-size: 12px;
  }
  .tasks {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 12px;
    background: var(--well);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    color: var(--ink);
    font-weight: 500;
  }
  .tasks:hover {
    border-color: var(--ink);
  }
  .tasks svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .queued {
    margin-left: auto;
  }
  kbd {
    padding: 2px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    color: var(--ink);
    font: inherit;
  }
  /* One line of text gives the mock's bar: 48px high, with everything centred. */
  #talk {
    border-radius: var(--radius-lg);
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
    min-height: 48px;
    padding: 0 6px 0 16px;
    background: var(--well);
    border: 1px solid var(--line);
  }
  /* Pasted pictures sit above the text, each with its tag under it. */
  .pics {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
    padding: 12px 0 2px;
  }
  .pics figure {
    position: relative;
    margin: 0;
  }
  .pics img {
    border-radius: var(--radius);
    display: block;
    height: 64px;
    border: 1px solid var(--line);
  }
  .pics figcaption {
    margin-top: 4px;
    color: var(--dim);
    font-size: 12px;
    text-align: center;
  }
  .pics button {
    position: absolute;
    top: -6px;
    right: -6px;
    width: 18px;
    height: 18px;
    border-radius: 9px;
    background: var(--ink);
    color: var(--bg);
    font-size: 12px;
    line-height: 18px;
  }
  .pics .problem {
    color: var(--wait);
    font-size: 12px;
  }
  #talk:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  #talk.live {
    border-color: var(--live);
    box-shadow: 0 0 0 1px var(--live);
  }
  #wave {
    display: none;
    flex: 1;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    color: var(--live);
  }
  .live #wave,
  .busy #wave {
    display: flex;
  }
  /* Not in the mock: its live state without the red, while the model works. */
  .busy #wave {
    color: var(--dim);
  }
  .busy .bars i {
    background: var(--dim);
  }
  .live #cmd,
  .live #hint,
  .live #to,
  .busy #cmd,
  .busy #hint,
  .busy #to {
    display: none;
  }
  #to {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 46px;
    white-space: nowrap;
  }
  #to .lbl {
    color: var(--dim);
    font-size: 12px;
  }
  #to b {
    font-size: 16px;
    font-weight: 700;
  }
  .held b,
  #hint.held {
    color: var(--wait);
  }
  .bars {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 18px;
  }
  .bars i {
    width: 3px;
    height: 4px;
    border-radius: 2px;
    background: var(--live);
    animation: bar 0.6s ease-in-out infinite alternate;
  }
  .bars i:nth-child(2) {
    animation-delay: 0.15s;
  }
  .bars i:nth-child(3) {
    animation-delay: 0.3s;
  }
  .bars i:nth-child(4) {
    animation-delay: 0.1s;
  }
  .bars i:nth-child(5) {
    animation-delay: 0.25s;
  }
  @keyframes bar {
    to {
      height: 18px;
    }
  }
  #cmd {
    flex: 1;
    min-width: 0;
    max-height: 193px;
    padding: 12.5px 0;
    border: 0;
    outline: 0;
    background: none;
    resize: none;
    color: inherit;
    font: inherit;
    font-size: 14px;
    line-height: 21px;
  }
  #cmd::placeholder {
    color: var(--dim);
  }
  #hint {
    flex: none;
    color: var(--dim);
    font-size: 12px;
    line-height: 46px;
    white-space: nowrap;
  }
  #mic {
    border-radius: var(--radius);
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    align-self: center;
    height: 36px;
    padding: 0 14px;
    background: var(--ink);
    color: var(--bg);
    font-weight: 600;
  }
  /* With text in the bar, the button is only its icon, and the text gets the width. */
  #mic.bare {
    width: 36px;
    padding: 0;
    justify-content: center;
  }
  #mic.bare span {
    display: none;
  }
  .live #mic {
    background: var(--live);
    color: var(--bg);
  }
  #mic svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  @media (max-width: 760px) {
    #hint,
    #mic span {
      display: none;
    }
  }
</style>
