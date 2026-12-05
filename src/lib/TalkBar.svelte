<script lang="ts">
  import { imagePasteKey, isImagePaste, routeKey } from "$lib/terminal/keys";
  import type { OdynAction, Platform } from "$lib/terminal/keys";

  type Props = {
    platform: Platform;
    /** The owner pressed Enter: send the text as one command. */
    onsend: (text: string) => void;
    /** A key that goes to the session even from here, as bytes. */
    onkey: (bytes: string) => void;
    /** A shortcut of Odyn that also works from here, such as ⌃Tab. */
    onodyn: (action: OdynAction) => void;
  };
  let { platform, onsend, onkey, onodyn }: Props = $props();

  let text = $state("");
  let input: HTMLTextAreaElement;

  export function focus() {
    input.focus();
  }

  // The field grows with its text. The style sheet stops it at eight lines.
  $effect(() => {
    void text;
    input.style.height = "auto";
    // A hidden bar measures as nothing. Its one row then keeps the right height.
    if (input.scrollHeight) input.style.height = `${input.scrollHeight}px`;
  });

  function onkeydown(event: KeyboardEvent) {
    const hasSelection = input.selectionStart !== input.selectionEnd;
    const action = routeKey(event, platform, { at: "talk", hasSelection });
    if (action === null) return;
    event.preventDefault();
    if (typeof action === "object" && "odyn" in action) {
      onodyn(action.odyn);
    } else if (action === "submit") {
      if (!text.trim()) return;
      onsend(text);
      text = "";
    } else if (action === "clear") {
      text = "";
      input.blur();
    } else if (typeof action === "object") {
      onkey(action.send);
    }
  }

  // A text field cannot hold an image. Claude Code reads it from the clipboard itself.
  function onpaste(event: ClipboardEvent) {
    if (!isImagePaste([...(event.clipboardData?.items ?? [])])) return;
    event.preventDefault();
    onkey(imagePasteKey(platform));
  }
</script>

<!-- The talk bar of the mock, for typing only. Voice comes in M3. -->
<div id="talk">
  <textarea
    id="cmd"
    rows="1"
    autocomplete="off"
    spellcheck="false"
    aria-label="Command for the open agent"
    placeholder="Hold Space and talk, or type."
    bind:this={input}
    bind:value={text}
    {onkeydown}
    {onpaste}
  ></textarea>
  <span id="hint">{text.trim() ? "Enter sends. Esc cancels." : ""}</span>
  <button
    id="mic"
    type="button"
    tabindex="-1"
    aria-label="Hold to talk"
    aria-disabled="true"
    onmousedown={(event) => event.preventDefault()}
  >
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <rect x="6" y="1.5" width="4" height="8" rx="2" />
      <path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5" />
    </svg>
    <span>Hold to talk</span>
  </button>
</div>

<style>
  /* One line of text gives the mock's bar: 48px high, with everything centred. */
  #talk {
    display: flex;
    align-items: flex-end;
    gap: 12px;
    min-height: 48px;
    padding: 0 6px 0 16px;
    background: var(--well);
    border: 1px solid var(--line);
    border-radius: 24px;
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
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    margin-bottom: 5px;
    padding: 0 14px;
    border-radius: 18px;
    background: var(--ink);
    color: var(--bg);
    font-weight: 600;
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
