<script lang="ts">
  import { onDestroy } from "svelte";
  import TalkBar from "$lib/TalkBar.svelte";
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { paneKey, platformOf } from "$lib/terminal/keys";
  import { startShell, type Session } from "$lib/terminal/pty";

  const platform = platformOf(navigator.platform);

  let pane: Terminal | undefined;
  let talk: TalkBar | undefined;
  let session: Session | undefined;
  let status = $state("starting");

  async function start() {
    if (!pane) return;
    const onExit = (code: number | null) =>
      (status = code === null ? "stopped" : `exited with code ${code}`);
    try {
      session = await startShell(pane.size(), (bytes) => pane?.write(bytes), onExit);
      status = "running";
      // The window can change size while the shell starts.
      const { cols, rows } = pane.size();
      session.resize(cols, rows);
    } catch (error) {
      status = `could not start the shell: ${error}`;
    }
  }

  function sendKeys(bytes: string) {
    session?.write(bytes);
    pane?.scrollToBottom();
  }

  function sendCommand(text: string) {
    session?.send(text);
    pane?.scrollToBottom();
  }

  // Keys pressed outside the talk bar. The talk bar handles its own keys.
  function onkeydown(event: KeyboardEvent) {
    if (event.target instanceof HTMLTextAreaElement || !pane) return;
    const action = paneKey(event, platform, pane.appCursor());
    if (action === null) return;
    event.preventDefault();
    if (action === "focus-talk") talk?.focus();
    else if (action === "copy") pane.copySelection();
    else sendKeys(action.send);
  }

  onDestroy(() => session?.stop());
</script>

<svelte:window {onkeydown} />

<!-- The open agent from the mock: a header, a pane with no frame, and the talk bar. -->
<div class="app">
  <main class="stage">
    <header>
      <span class="tnm">shell</span>
      <span class="tst">{status}</span>
    </header>
    <Terminal
      bind:this={pane}
      onready={start}
      onresize={(cols, rows) => session?.resize(cols, rows)}
      onreply={(data) => session?.write(data)}
    />
  </main>
  <div id="dock">
    <TalkBar bind:this={talk} {platform} onsend={sendCommand} onkey={sendKeys} />
  </div>
</div>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .stage {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    background: var(--well);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 8px 20px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  .tnm {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .tst {
    margin-right: auto;
    color: var(--dim);
    font-size: 12px;
  }
  #dock {
    padding: 10px 16px;
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
</style>
