<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import TalkBar from "$lib/TalkBar.svelte";
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { paneKey, platformOf } from "$lib/terminal/keys";
  import { closeSession, pickFolder, startClaude, type Ended, type Session } from "$lib/terminal/pty";

  const platform = platformOf(navigator.platform);
  // Storing projects comes with M2. Until then the app remembers one folder.
  const FOLDER_KEY = "odyn.folder";
  const FAILURES = {
    "not-found":
      "Claude Code did not start: your login shell found no claude command. Install Claude Code, or add it to the PATH that your shell sets.",
    "not-runnable":
      "Claude Code did not start: your login shell found a claude command, but could not run it.",
  };

  let pane: Terminal | undefined;
  let talk: TalkBar | undefined;
  let session: Session | undefined;
  let folder = $state(localStorage.getItem(FOLDER_KEY) ?? "");
  let status = $state<"idle" | "running" | "stopped">("idle");
  let exitCode = $state<number | null>(null);
  let problem = $state("");
  let starts = 0;

  const name = $derived(folder.split(/[/\\]/).filter(Boolean).pop() ?? folder);

  async function choose() {
    const picked = await pickFolder(folder || undefined);
    if (!picked) return;
    folder = picked;
    localStorage.setItem(FOLDER_KEY, folder);
    await start();
  }

  async function start() {
    if (!pane || !folder || status === "running") return;
    const mine = ++starts;
    let over = false;
    const onExit = (ended: Ended) => {
      over = true;
      if (mine === starts) finish(ended);
    };
    problem = "";
    status = "running";
    // The talk bar appears now, and the pane must have its final size before the start.
    await tick();
    pane.clear();
    try {
      const started = await startClaude(folder, pane.size(), (bytes) => pane?.write(bytes), onExit);
      if (over) return;
      session = started;
      // The window can change size while Claude Code starts.
      const { cols, rows } = pane.size();
      session.resize(cols, rows);
    } catch (error) {
      status = "idle";
      problem = String(error);
    }
  }

  function finish(ended: Ended) {
    // Until the left bar lists it, a session that has ended is closed at once.
    if (session) closeSession(session.info.id);
    session = undefined;
    exitCode = ended.code;
    status = ended.failure ? "idle" : "stopped";
    problem = ended.failure ? FAILURES[ended.failure] : "";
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
    if (event.target instanceof HTMLTextAreaElement || !pane || !session) return;
    const action = paneKey(event, platform, pane.appCursor());
    if (action === null) return;
    event.preventDefault();
    if (action === "focus-talk") talk?.focus();
    else if (action === "copy") pane.copySelection();
    else sendKeys(action.send);
  }

  // Files dropped anywhere on the window are typed into the session as paths.
  onMount(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type !== "drop" || !session) return;
      session.drop(payload.paths);
      pane?.scrollToBottom();
    });
    return () => void listening.then((unlisten) => unlisten());
  });

  onDestroy(() => session && closeSession(session.info.id));
</script>

<svelte:window {onkeydown} />

<!-- The mock's open agent: a header, a pane with no frame, and the talk bar. -->
<div class="app">
  <main class="stage">
    {#if status !== "idle"}
      <header>
        <span class="tnm">{name}</span>
        <span class="tst">
          {#if status === "stopped"}
            <span class="st stopped" aria-hidden="true"></span>stopped{exitCode ? `, exit code ${exitCode}` : ""}
          {:else}
            running
          {/if}
        </span>
        {#if status === "stopped"}
          <button class="btn" onclick={start}>Start again</button>
          <button class="btn" onclick={choose}>Choose folder</button>
        {/if}
        <span class="meta"><span class="p">{folder}</span></span>
      </header>
    {/if}
    <Terminal
      bind:this={pane}
      onresize={(cols, rows) => session?.resize(cols, rows)}
      onreply={(data) => session?.write(data)}
      onlink={(url) => openUrl(url).catch((error) => console.warn("open link", error))}
    />
    {#if status === "idle"}
      <!-- The mock's empty project. It covers the pane until an agent runs. -->
      <div class="cover">
        <div class="empty" role="status">
          {#if problem}
            <p>{problem}</p>
          {:else if folder}
            <p>No agents are running in {name}.</p>
          {:else}
            <p>No agents are running. Choose a folder to start Claude Code in it.</p>
          {/if}
          <div class="acts">
            {#if folder}
              <button class="btn" onclick={start}>{problem ? "Try again" : "New agent"}</button>
            {/if}
            <button class="btn" onclick={choose}>Choose folder</button>
          </div>
        </div>
      </div>
    {/if}
  </main>
  <div id="dock" hidden={status !== "running"}>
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
    position: relative;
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
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin-right: auto;
    color: var(--dim);
    font-size: 12px;
  }
  .st.stopped {
    flex: none;
    width: 9px;
    height: 10px;
    border: solid var(--dim);
    border-width: 0 3px;
  }
  .meta {
    flex-basis: 100%;
    margin: -3px 0 2px;
    color: var(--dim);
    font: 11px var(--mono);
  }
  .cover {
    position: absolute;
    inset: 0;
    padding: 16px;
    background: var(--bg);
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 10px;
    max-width: 60ch;
    color: var(--dim);
  }
  .empty p {
    margin: 0;
  }
  .acts {
    display: flex;
    gap: 8px;
  }
  #dock {
    padding: 10px 16px;
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  #dock[hidden] {
    display: none;
  }
</style>
