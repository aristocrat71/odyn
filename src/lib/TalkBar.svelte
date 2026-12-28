<script lang="ts">
  import { tick, untrack } from "svelte";
  import { isImagePaste, routeKey } from "$lib/terminal/keys";
  import * as pictureFiles from "$lib/pictures";
  import { pieces, tag, thumbnail, type Piece } from "$lib/pictures";
  import { SEND_QUEUED, type OdynAction, type Platform } from "$lib/terminal/keys";
  import { isSlash, upMention } from "$lib/slash";
  import { keepHistory, remembered, savedHistory, step } from "$lib/history";
  import { addPicture, clear, Drafts, finish, mirror, prune, release, wanted } from "$lib/drafts";
  import type { Draft } from "$lib/drafts";

  type Props = {
    platform: Platform;
    /** The owner pressed Enter: send the text, with its pictures, to the open agent. */
    onsend: (parts: Piece[]) => void;
    /** A key that goes to the session even from here, as bytes. */
    onkey: (bytes: string) => void;
    /** A shortcut of Odyn that also works from here, such as ⌃Tab. */
    onodyn: (action: OdynAction) => void;
    /** The open program's cursor key mode, for the arrows that go to it from an empty bar. */
    appCursor: () => boolean;
    /** The text of the input box of the agent `id`, or "" when its screen shows none. */
    boxText: (id: string) => string;
    /** The open agent, whose draft shows. */
    agent: string | null;
    /** The open agent while it runs. Its box takes a "/" command while it is typed. */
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
    /** The terminal panel shows. */
    shells: boolean;
    ontoggleshells: () => void;
  };
  let {
    platform,
    onsend,
    onkey,
    onodyn,
    appCursor,
    boxText,
    agent,
    target,
    project,
    suggestion,
    queued,
    background,
    ontype,
    shells,
    ontoggleshells,
  }: Props = $props();

  /** How long Claude Code gets to pick its count of background work before Enter opens it. */
  const TASKS_WAIT = 120;
  /** How long Claude Code gets to queue a text before Ctrl+Enter sends its queue. */
  const QUEUE_WAIT = 150;
  /** How long Claude Code gets to complete a command after Tab. */
  const COMPLETE_WAIT = 120;
  const drafts = new Drafts((blank) => {
    const draft = $state(blank);
    return draft;
  });
  const draft = $derived(drafts.of(agent ?? ""));
  let input: HTMLTextAreaElement;
  $effect(() => prune(draft));

  /** Forgets the draft of an agent that closed. */
  export function drop(id: string) {
    drafts.drop(id);
  }

  let history: string[] = [];
  $effect(() => {
    history = project ? savedHistory(project) : [];
  });

  function remember(sent: string) {
    if (!project || draft.pictures.length) return;
    history = remembered(history, sent);
    keepHistory(project, history);
  }

  /** ↑ on the first line and ↓ on the last go through the history while Claude Code's box
   * shows. A menu or a question of Claude Code keeps the arrows. */
  function historyKey(event: KeyboardEvent): boolean {
    const up = event.key === "ArrowUp";
    if (!up && event.key !== "ArrowDown") return false;
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing)
      return false;
    const { text, browse } = draft;
    if (!browse && (draft.mirrored || !target || !boxText(target))) return false;
    const [from, to] = [input.selectionStart, input.selectionEnd];
    if (from !== to || (up ? text.slice(0, from) : text.slice(to)).includes("\n")) return false;
    event.preventDefault();
    if (!browse) draft.walked = history;
    const moved = step(draft.walked, browse, text, up ? -1 : 1);
    if (!moved) return true;
    Object.assign(draft, moved);
    cursorAt(moved.text.length);
    return true;
  }

  /** The draft of the agent that was open last, which may be in that agent's box. */
  let boxed: Draft | null = null;
  $effect(() => {
    const [now, text, id] = [draft, wanted(draft), target];
    untrack(() => {
      if (boxed && boxed.id !== id) release(boxed, ontype);
      boxed = id ? now : null;
      // With no box on the screen, as while Claude Code asks a question, nothing is typed.
      if (id && (now.mirrored || boxText(id))) mirror(now, text, ontype);
    });
  });

  /** A key for Claude Code's menu while a "/" command or an "@" mention is in its box. */
  function menuKey(event: KeyboardEvent): boolean {
    const plain = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
    const { text, mirrored } = draft;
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
      if (event.key === "ArrowLeft") draft.text = upMention(text) ?? text;
      else void complete();
    } else if (event.key === "Enter") {
      // Claude Code runs the command in its box, or the one picked in its menu.
      remember(text);
      onkey("\r");
      draft.mirrored = "";
      clear(draft);
    } else return false;
    event.preventDefault();
    return true;
  }

  /** Tab: Claude Code completes the command or mention in its box, and the bar takes it over. */
  async function complete() {
    const from = draft;
    from.completing++;
    ontype(from.id, "\t");
    await new Promise((done) => setTimeout(done, COMPLETE_WAIT));
    finish(from, boxText(from.id), from.id === target, ontype);
  }

  function cursorAt(at: number) {
    void tick().then(() => input.setSelectionRange(at, at));
  }

  export function focus() {
    input.focus();
  }

  /** A key pressed on the pane: its sign goes in at the cursor, and the bar takes the keys. */
  export function type(sign: string) {
    const at = input.selectionStart + sign.length;
    const { text } = draft;
    draft.text = text.slice(0, input.selectionStart) + sign + text.slice(input.selectionEnd);
    draft.browse = null;
    input.focus();
    cursorAt(at);
  }

  // The field grows with its text. The style sheet stops it at eight lines.
  $effect(() => {
    void [draft.text, target];
    input.style.height = "auto";
    // A hidden bar measures as nothing. Its one row then keeps the right height.
    if (input.scrollHeight) input.style.height = `${input.scrollHeight}px`;
  });

  /** Opens Claude Code's view of its background work: ↓ picks the count, Enter opens it. The
   * view takes the screen, and its keys come from the empty bar. */
  function viewTasks() {
    const id = target;
    onkey(appCursor() ? "\x1bOB" : "\x1b[B");
    if (id) setTimeout(() => ontype(id, "\r"), TASKS_WAIT);
  }

  /** → in the empty bar takes Claude Code's suggested prompt. */
  function suggestionKey(event: KeyboardEvent): boolean {
    const plain = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
    if (event.key !== "ArrowRight" || !plain || draft.text || !suggestion) return false;
    event.preventDefault();
    draft.text = suggestion;
    cursorAt(suggestion.length);
    return true;
  }

  function onkeydown(event: KeyboardEvent) {
    if (suggestionKey(event) || historyKey(event) || menuKey(event)) return;
    const hasSelection = input.selectionStart !== input.selectionEnd;
    const place = { at: "talk" as const, hasSelection, empty: !draft.text, appCursor: appCursor() };
    const action = routeKey(event, platform, place);
    if (action === null) return;
    event.preventDefault();
    if (typeof action === "object" && "odyn" in action) {
      onodyn(action.odyn);
    } else if (action === "submit") {
      submit();
    } else if (action === "submit-now") {
      // Ctrl+Enter: Claude Code sends its queued messages now, with the bar's text last.
      const id = target;
      if (!draft.text) onkey(SEND_QUEUED);
      else if (submit() && id) setTimeout(() => ontype(id, SEND_QUEUED), QUEUE_WAIT);
    } else if (action === "clear") {
      clear(draft);
      input.blur();
    } else if (typeof action === "object" && "send" in action) {
      onkey(action.send);
    }
  }

  /** Enter: the text goes to the open agent. False when the bar has no text. */
  function submit(): boolean {
    if (!draft.text.trim()) return false;
    remember(draft.text);
    onsend(pieces(draft.text, draft.pictures));
    clear(draft);
    return true;
  }

  // A text field cannot hold a picture. It goes to a file, and its tag into the text.
  async function onpaste(event: ClipboardEvent) {
    const items = [...(event.clipboardData?.items ?? [])];
    if (!isImagePaste(items)) return;
    event.preventDefault();
    const into = draft;
    into.problem = null;
    const images = items.filter((item) => item.kind === "file").map((item) => item.getAsFile());
    for (const image of images) if (image?.type.startsWith("image/")) await paste(image, into);
  }

  /** The owner can open another agent while the picture is saved. It stays with `into`. */
  async function paste(image: File, into: Draft) {
    try {
      const [path, url] = await Promise.all([pictureFiles.save(image), thumbnail(image)]);
      if (!drafts.holds(into)) URL.revokeObjectURL(url);
      else if (into !== draft) addPicture(into, { path, url });
      else cursorAt(addPicture(into, { path, url }, input.selectionStart, input.selectionEnd));
    } catch (error) {
      into.problem = String(error);
    }
  }

  function removePicture(n: number) {
    const { text } = draft;
    const spaced = `${tag(n)} `;
    draft.text = text.replace(text.includes(spaced) ? spaced : tag(n), "");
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
<!-- The talk bar of the mock. -->
<div id="talk">
  {#if draft.pictures.length || draft.problem}
    <div class="pics">
      {#each draft.pictures as picture (picture.n)}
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
      {#if draft.problem}<span class="problem">{draft.problem}</span>{/if}
    </div>
  {/if}
  <textarea
    id="cmd"
    rows="1"
    autocomplete="off"
    spellcheck="false"
    aria-label="Command for the open agent"
    placeholder={suggestion || "click clack click"}
    bind:this={input}
    bind:value={draft.text}
    {onkeydown}
    {onpaste}
    oninput={() => (draft.browse = null)}
  ></textarea>
  <button
    type="button"
    class="term"
    tabindex="-1"
    aria-label="Terminal"
    aria-pressed={shells}
    title="{shells ? 'Hide' : 'Show'} the terminal ({platform === 'mac' ? '⌃`' : 'Ctrl+`'})"
    onmousedown={(event) => event.preventDefault()}
    onclick={ontoggleshells}
  >
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
      <path d="M4.5 6l2 2-2 2M8.5 10.5h3" />
    </svg>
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
    padding: 0 16px;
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
  .term {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    margin-bottom: 9px;
    border-radius: var(--radius);
    color: var(--dim);
  }
  .term:hover,
  .term[aria-pressed="true"] {
    color: var(--ink);
    background: var(--bg);
  }
  .term svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  #cmd::placeholder {
    color: var(--dim);
  }
</style>
