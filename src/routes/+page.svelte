<script lang="ts">
  import { onMount, tick } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import AgentMeta from "$lib/AgentMeta.svelte";
  import Rail from "$lib/Rail.svelte";
  import Tabs from "$lib/Tabs.svelte";
  import TalkBar from "$lib/TalkBar.svelte";
  import Wall from "$lib/Wall.svelte";
  import { agentOf, glyph, statusLabel, type Agent } from "$lib/agents";
  import * as store from "$lib/projects";
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { isCloseKey, paneKey, platformOf } from "$lib/terminal/keys";
  import * as pty from "$lib/terminal/pty";

  const platform = platformOf(navigator.platform);
  const FAILURES = {
    "not-found":
      "Claude Code did not start: your login shell found no claude command. Install Claude Code, or add it to the PATH that your shell sets.",
    "not-runnable":
      "Claude Code did not start: your login shell found a claude command, but could not run it.",
  };

  /** The page's side of an agent. Output waits in `queue` until the pane can take it. */
  type Live = { session: pty.Session; ready: boolean; queue: Uint8Array[] };

  let talk: TalkBar | undefined;
  let projects = $state<store.Project[]>([]);
  /** The project whose agents show in the left bar and on the wall. */
  let projectId = $state<string | null>(null);
  /** Every agent of every project. */
  let agents = $state<Agent[]>([]);
  /** The agent that is open full screen. Null shows the wall. */
  let openId = $state<string | null>(null);
  /** A sentence about something that failed, and the project to start an agent in again. */
  let problem = $state<{ sentence: string; retry?: string } | null>(null);
  const panes: Record<string, Terminal | undefined> = $state({});
  const live = new Map<string, Live>();
  // The size of the pane that showed last. A new agent starts with it.
  const paneSize = { cols: 80, rows: 24 };

  const project = $derived(projects.find((project) => project.id === projectId));
  const here = $derived(agents.filter((agent) => agent.project === projectId));
  const open = $derived(agents.find((agent) => agent.id === openId));
  const running = $derived(open?.status === "running");

  /** Opens a project on its wall, as in the mock. */
  function show(id: string) {
    if (id === projectId) return;
    projectId = id;
    openId = null;
  }

  /** Asks for a folder and opens it as a project. False when no project was added. */
  async function addProject() {
    const picked = await pty.pickFolder(project?.folder);
    if (!picked) return false;
    try {
      const added = await store.addProject(picked);
      if (!projects.some((known) => known.id === added.id)) projects.push(added);
      show(added.id);
      return true;
    } catch (error) {
      problem = { sentence: String(error) };
      return false;
    }
  }

  // With no project yet, "Start a new agent" asks for the project's folder first.
  async function newAgent() {
    if (projectId || (await addProject())) await create(projectId!);
  }

  async function create(inProject: string) {
    problem = null;
    const queue: Uint8Array[] = [];
    let id = "";
    let early: pty.Ended | undefined;
    const onOutput = (bytes: Uint8Array) => (id ? write(id, bytes) : queue.push(bytes));
    const onExit = (ended: pty.Ended) => (id ? exited(id, ended) : (early = ended));
    try {
      const session = await pty.startClaude(inProject, paneSize, onOutput, onExit);
      id = session.info.id;
      live.set(id, { session, ready: false, queue });
      agents.push(agentOf(session.info));
      // As in the mock: a new agent shows large only when another one is open large.
      if (openId && inProject === projectId) openId = id;
      if (early) exited(id, early);
    } catch (error) {
      fail(String(error), inProject);
    }
  }

  /** Shows why a start failed. The sentence is on the wall of the agent's project. */
  function fail(sentence: string, inProject: string) {
    problem = { sentence, retry: inProject };
    if (inProject === projectId) openId = null;
  }

  function write(id: string, bytes: Uint8Array) {
    const agent = live.get(id);
    if (agent?.ready) panes[id]?.write(bytes);
    else agent?.queue.push(bytes);
  }

  async function paneReady(id: string) {
    await tick();
    const agent = live.get(id);
    if (!agent) return;
    for (const bytes of agent.queue.splice(0)) panes[id]?.write(bytes);
    agent.ready = true;
  }

  function exited(id: string, ended: pty.Ended) {
    const agent = agents.find((agent) => agent.id === id);
    if (!agent) return;
    agent.status = "stopped";
    agent.exitCode = ended.code;
    if (!ended.failure) return;
    // Claude Code never ran, so the agent has nothing to keep.
    close(id);
    fail(FAILURES[ended.failure], agent.project);
  }

  async function restart(agent: Agent) {
    const { id } = agent;
    agent.status = "running";
    // The talk bar appears now, and the pane must have its final size before the start.
    await tick();
    const pane = panes[id];
    const mine = live.get(id);
    if (!pane || !mine) return;
    pane.clear();
    const onOutput = (bytes: Uint8Array) => write(id, bytes);
    const onExit = (ended: pty.Ended) => exited(id, ended);
    try {
      mine.session = await pty.restartClaude(id, pane.size(), onOutput, onExit);
      // The window can change size while Claude Code starts.
      resized(id, pane.size());
    } catch (error) {
      agent.status = "stopped";
      fail(String(error), agent.project);
    }
  }

  /** Stops the agent's program and removes the agent. The others are not touched. */
  function close(id: string) {
    pty.closeSession(id);
    live.delete(id);
    agents = agents.filter((agent) => agent.id !== id);
    if (openId === id) openId = null;
  }

  function resized(id: string, size: { cols: number; rows: number }) {
    Object.assign(paneSize, size);
    live.get(id)?.session.resize(size.cols, size.rows);
  }

  function sendKeys(bytes: string) {
    if (!open || !running) return;
    live.get(open.id)?.session.write(bytes);
    panes[open.id]?.scrollToBottom();
  }

  function sendCommand(text: string) {
    if (!open || !running) return;
    live.get(open.id)?.session.send(text);
    panes[open.id]?.scrollToBottom();
  }

  // Keys pressed outside the talk bar. On the wall no agent is open, so no key goes to one.
  function onkeydown(event: KeyboardEvent) {
    if (event.target instanceof HTMLTextAreaElement || !open) return;
    if (isCloseKey(event)) {
      event.preventDefault();
      close(open.id);
      return;
    }
    const pane = panes[open.id];
    if (!pane || !running) return;
    const action = paneKey(event, platform, pane.appCursor());
    if (action === null) return;
    event.preventDefault();
    if (action === "focus-talk") talk?.focus();
    else if (action === "copy") pane.copySelection();
    else sendKeys(action.send);
  }

  // A click must not leave the focus on a button: Enter or Space would press it again.
  function onmousedown(event: MouseEvent) {
    if (event.target instanceof Element && event.target.closest("button")) event.preventDefault();
  }

  onMount(() => {
    // After a reload of the page, the core can hold sessions that no pane shows. Close them.
    void pty.listSessions().then((left) => left.forEach((info) => pty.closeSession(info.id)));
    // The core holds the projects for as long as the app runs.
    void store.listProjects().then((known) => {
      projects = known;
      projectId ??= known[0]?.id ?? null;
    });
    // Files dropped anywhere on the window are typed into the open agent as paths.
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type !== "drop" || !open || !running) return;
      live.get(open.id)?.session.drop(payload.paths);
      panes[open.id]?.scrollToBottom();
    });
    return () => void listening.then((unlisten) => unlisten());
  });
</script>

<svelte:window {onkeydown} {onmousedown} />

<!-- The layout of the mock. -->
<div class="app">
  <Rail
    agents={here}
    {openId}
    onwall={() => (openId = null)}
    oncreate={newAgent}
    onopen={(id) => (openId = id)}
  />
  <Tabs {projects} openId={projectId} onopen={show} onadd={addProject} onedit={() => {}} />
  <main id="main" class:staged={open !== undefined}>
    {#if open}
      {@const agent = open}
      <header>
        <span class="tnm">{agent.name}</span>
        <span class="tst">
          <span class="st {glyph(agent)}" aria-hidden="true"></span>{statusLabel(agent)}
        </span>
        {#if !running}
          <button class="btn" onclick={() => restart(agent)}>Start again</button>
        {/if}
        <button class="btn" onclick={() => (openId = null)}>Back</button>
        <AgentMeta {agent} />
      </header>
    {:else}
      {#if problem && (problem.retry ?? projectId) === projectId}
        {@const retry = problem.retry}
        <div class="empty" role="alert">
          <p>{problem.sentence}</p>
          {#if retry}
            <button class="btn" onclick={() => create(retry)}>Try again</button>
          {/if}
        </div>
      {/if}
      <Wall agents={here} onopen={(id) => (openId = id)}>
        {#snippet empty()}
          {#if problem?.retry !== projectId}
            <div class="empty" role="status">
              {#if project}
                <p>No agents are running in {project.name}.</p>
                <button class="btn" onclick={newAgent}>New agent</button>
              {:else}
                <p>No projects yet. Add a project folder to start Claude Code in it.</p>
                <button class="btn" onclick={addProject}>Add project</button>
              {/if}
            </div>
          {/if}
        {/snippet}
      </Wall>
    {/if}
    <!-- Every agent keeps its own pane, so a hidden agent keeps its text. Only the open one shows. -->
    {#each agents as agent (agent.id)}
      <Terminal
        bind:this={panes[agent.id]}
        active={agent.id === openId}
        cols={paneSize.cols}
        rows={paneSize.rows}
        onready={() => paneReady(agent.id)}
        onresize={(cols, rows) => resized(agent.id, { cols, rows })}
        onreply={(data) => live.get(agent.id)?.session.write(data)}
        onlink={(url) => openUrl(url).catch((error) => console.warn("open link", error))}
      />
    {/each}
  </main>
  <div id="dock" hidden={!running}>
    <TalkBar bind:this={talk} {platform} onsend={sendCommand} onkey={sendKeys} />
  </div>
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    height: 100%;
  }
  #main {
    grid-column: 2;
    min-height: 0;
    overflow: auto;
    padding: 16px;
  }
  #main.staged {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 0;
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
  header :global(.meta) {
    flex-basis: 100%;
    margin: -3px 0 2px;
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 10px;
    max-width: 60ch;
    margin-bottom: 16px;
    color: var(--dim);
  }
  .empty p {
    margin: 0;
  }
  #dock {
    grid-column: 2;
    padding: 10px 16px;
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  #dock[hidden] {
    display: none;
  }
  @media (max-width: 760px) {
    .app {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto minmax(0, 1fr) auto;
    }
    #main,
    #dock {
      grid-column: 1;
    }
  }
</style>
