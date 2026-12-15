<script lang="ts">
  import type { Platform } from "$lib/terminal/keys";
  import { talkKeyOf, type TalkKey } from "$lib/talkkey";

  type Props = {
    platform: Platform;
    talkKeys: string | null;
    /** The key that records while it is held alone, and its change. */
    talkKey: TalkKey;
    ontalkkey: (key: TalkKey) => void;
    onclose: () => void;
  };
  let { platform, talkKeys, talkKey, ontalkkey, onclose }: Props = $props();

  /** True while the next key press becomes the talk key. */
  let picking = $state(false);
  let refused = $state(false);

  function onkeydowncapture(event: KeyboardEvent) {
    if (!picking) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return (picking = false);
    const key = talkKeyOf(event, platform);
    refused = !key;
    if (key) [picking, refused] = [false, false];
    if (key) ontalkkey(key);
  }

  let panel: HTMLElement;
  const mac = $derived(platform === "mac");
  const rows = $derived([
    [`Hold ${talkKey.label}`, "Talk to the open agent. A short press types the key"],
    // Not in the mock: the talk hotkey, when Odyn holds one.
    ...(talkKeys ? [[`Hold ${talkKeys}`, "Talk to the open agent, from any app"]] : []),
    ["/", "Type a command"],
    ["@", "Mention a file. Enter or → picks, ← goes up a folder"],
    [mac ? "⌘1 to ⌘9" : "Ctrl+1 to Ctrl+9", "Switch project"],
    [mac ? "⌃Tab, ⌃⇧Tab" : "Ctrl+Tab, Ctrl+Shift+Tab", "Cycle agents, most recent first"],
    [mac ? "⌘J" : "Ctrl+J", "Go to the next agent that waits on you"],
    ["Esc", "Goes to the open agent: interrupt, close a menu"],
    [mac ? "⌃Enter" : "Ctrl+Enter", "Send the open agent's queued messages now, with the bar's text"],
    [mac ? "⌥T, ⌥W" : "Alt+T, Alt+W", "New agent, close agent"],
    [mac ? "⌘T" : "Ctrl+T", "New agent"],
    [mac ? "⌘O" : "Ctrl+O", "Add a project"],
    ["↑, ↓", "Go through the texts sent from the bar in this project"],
    ["→", "Take the prompt that Claude Code suggests, shown dim in the empty bar"],
    ["↑, ↓, Enter", "Go to the open agent's menu, such as /resume, when the bar is empty"],
    [mac ? "⌘V" : "Ctrl+V", "Paste a picture into the bar. Its tag, such as [image 1], marks its place"],
  ]);
  // Not in the mock. A command for Odyn is the whole text: one more word, and it is for the agent.
  const say = [
    ["fix login bug, run the tests", "Send a command to another agent of the project"],
    ["new session", "Start a new agent"],
    ["stop session, stop fix login bug", "Close the open agent, or the one you name"],
    ["open cedar", "Open an agent of the project"],
    ["switch to odyn", "Switch to the project you name"],
    ["next waiting", "Go to the next agent that waits on you"],
  ];

  // A press outside the panel closes it, as in the mock. The "?" button closes it itself.
  function onmousedown(event: MouseEvent) {
    const target = event.target as Element;
    if (!panel.contains(target) && !target.closest("[aria-controls='help']")) onclose();
  }
</script>

<svelte:window {onmousedown} {onkeydowncapture} />

<!-- The help panel of the mock. -->
<div id="help" class="panel" bind:this={panel}>
  <h2>Settings</h2>
  <div class="set">
    <span>Talk key</span>
    <button class="btn" type="button" onclick={() => ((picking = true), (refused = false))}>
      {picking ? "Press a key…" : talkKey.label}
    </button>
    {#if refused}<small>That key has a job of its own. Press another, or Esc.</small>{/if}
  </div>
  <h2>Keyboard</h2>
  <dl>
    {#each rows as [keys, does] (keys)}
      <dt>{keys}</dt>
      <dd>{does}</dd>
    {/each}
  </dl>
  <h2>Say or type</h2>
  <dl>
    {#each say as [words, does] (words)}
      <dt>{words}</dt>
      <dd>{does}</dd>
    {/each}
  </dl>
  <p>The bar shows what Odyn will do. Enter does it. A click on the label sends the text instead.</p>
</div>

<style>
  .panel {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 5;
    right: 16px;
    top: 56px;
    width: min(440px, calc(100% - 24px));
    max-height: calc(100% - 96px);
    overflow: auto;
    padding: 14px 16px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.3);
  }
  h2 {
    margin: 0 0 8px;
    font-size: 13px;
  }
  .set {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    margin-bottom: 14px;
  }
  .set span {
    font-weight: 600;
  }
  .set button {
    min-width: 64px;
    font-family: var(--mono);
  }
  .set small {
    flex-basis: 100%;
    color: var(--wait);
  }
  dl + h2 {
    margin-top: 14px;
  }
  p {
    margin: 10px 0 0;
    color: var(--dim);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 14px;
    margin: 0;
  }
  dt {
    font-weight: 600;
    white-space: nowrap;
  }
  dd {
    margin: 0;
    color: var(--dim);
  }
</style>
