<script lang="ts">
  import { tick } from "svelte";
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { shellKey, type OdynAction, type Platform } from "$lib/terminal/keys";
  import * as pty from "$lib/terminal/pty";
  import { afterClose, stepped } from "$lib/shells";

  type Props = {
    projectId: string | null;
    /** The ids of every project. The shells of a removed project go with it. */
    projects: string[];
    platform: Platform;
    /** The panel shows. Closed, its shells keep running. */
    shown: boolean;
    onodyn: (action: OdynAction) => void;
    onlink: (url: string) => void;
    /** The keys left the panel. */
    onleave: () => void;
  };
  let {
    projectId,
    projects,
    platform,
    shown = $bindable(),
    onodyn,
    onlink,
    onleave,
  }: Props = $props();

  type Shell = { id: string; project: string; name: string; title: string };
  type Live = { id: string; session?: pty.Session; ready: boolean; queue: Uint8Array[] };

  const START = { cols: 120, rows: 12 };

  let panel: HTMLElement;
  let shells: Shell[] = $state([]);
  /** The tab in front, per project. */
  const fronts: Record<string, string> = $state({});
  const panes: Record<string, Terminal | undefined> = $state({});
  const live = new Map<string, Live>();
  const resizing = new Map<string, ReturnType<typeof setTimeout>>();
  let problem: string | null = $state(null);

  const here = $derived(shells.filter((shell) => shell.project === projectId));
  const front = $derived(here.find((shell) => shell.id === fronts[projectId ?? ""]) ?? here[0]);

  $effect(() => {
    const gone = shells.filter((shell) => !projects.includes(shell.project));
    for (const shell of gone) forget(shell.id);
  });

  function hasKeys() {
    return panel?.contains(document.activeElement) ?? false;
  }

  async function focusFront() {
    await tick();
    if (front) panes[front.id]?.focus();
  }

  function leave() {
    if (hasKeys() && document.activeElement instanceof HTMLElement) document.activeElement.blur();
    onleave();
  }

  /** ⌃`: opens the panel with the keys, gives them back, or closes it when it has them. */
  export function toggle() {
    if (shown && hasKeys()) {
      shown = false;
      return leave();
    }
    shown = true;
    if (here.length) void focusFront();
    else void create();
  }

  /** The button: shows the panel with the keys, or hides it. */
  export function flip() {
    if (!shown) return toggle();
    const keys = hasKeys();
    shown = false;
    if (keys) leave();
  }

  /** Starts a shell in the open project, in front, with the keys. */
  export async function create() {
    const project = projectId;
    if (!project) return;
    shown = true;
    const entry: Live = { id: "", ready: false, queue: [] };
    const onOutput = (bytes: Uint8Array) => {
      if (entry.ready) panes[entry.id]?.write(bytes);
      else entry.queue.push(bytes);
    };
    let early = false;
    const onExit = () => {
      if (entry.id) ended(entry.id);
      else early = true;
    };
    const size = front ? (panes[front.id]?.size() ?? START) : START;
    try {
      entry.session = await pty.startShell(project, size, onOutput, onExit);
    } catch (error) {
      problem = String(error);
      return;
    }
    const { id, name } = entry.session.info;
    entry.id = id;
    live.set(id, entry);
    shells.push({ id, project, name, title: "" });
    fronts[project] = id;
    problem = null;
    if (early) ended(id);
    else void focusFront();
  }

  /** ⌘⇧W: stops the shell in front and closes its tab. */
  export function closeFront() {
    if (shown && front) close(front.id);
  }

  function close(id: string) {
    void pty.closeSession(id);
    ended(id);
  }

  /** ⌘⇧[ and ⌘⇧]: brings the previous or the next tab to the front. */
  export function cycle(step: 1 | -1) {
    if (!shown || !front || !projectId) return;
    const next = stepped(ids(), front.id, step);
    if (next) pick(next);
  }

  function pick(id: string) {
    if (projectId) fronts[projectId] = id;
    void focusFront();
  }

  // A shell that ends closes its tab. The core still lists it until it is closed there.
  function ended(id: string) {
    if (!live.has(id)) return;
    const keys = hasKeys();
    forget(id);
    void pty.closeSession(id);
    if (here.length && keys) void focusFront();
    else if (keys) leave();
  }

  function ids() {
    return here.map((shell) => shell.id);
  }

  function forget(id: string) {
    const project = shells.find((shell) => shell.id === id)?.project;
    const mine = shells.filter((shell) => shell.project === project).map((shell) => shell.id);
    const next = project && afterClose(mine, id, fronts[project]);
    if (project && next) fronts[project] = next;
    live.delete(id);
    clearTimeout(resizing.get(id));
    shells = shells.filter((shell) => shell.id !== id);
  }

  function ready(id: string) {
    const entry = live.get(id);
    if (!entry) return;
    entry.ready = true;
    for (const bytes of entry.queue.splice(0)) panes[id]?.write(bytes);
  }

  function resized(id: string, cols: number, rows: number) {
    clearTimeout(resizing.get(id));
    const tell = () => live.get(id)?.session?.resize(cols, rows);
    resizing.set(id, setTimeout(tell, 40));
  }

  function onkey(event: KeyboardEvent, id: string) {
    if (event.type !== "keydown") return true;
    const action = shellKey(event, platform);
    if (action === null) return true;
    if (action === "skip") return false;
    event.preventDefault();
    const pane = panes[id];
    if (typeof action === "object" && "send" in action) live.get(id)?.session?.write(action.send);
    else if (typeof action === "object") onodyn(action.odyn);
    else if (action === "copy") pane?.copySelection();
    else if (action === "clear") pane?.clearScrollback();
    else void navigator.clipboard?.readText().then((text) => pane?.paste(text), console.warn);
    return false;
  }
</script>

<section class="shells" hidden={!shown} bind:this={panel} aria-label="Terminals">
  <div class="strip" role="tablist">
    {#each here as shell (shell.id)}
      <div class="tab" class:on={shell.id === front?.id} role="presentation">
        <button
          role="tab"
          aria-selected={shell.id === front?.id}
          title={shell.title || shell.name}
          onclick={() => pick(shell.id)}>{shell.name}</button
        >
        <button
          class="x"
          tabindex="-1"
          title="Close {shell.name} and stop its shell"
          aria-label="Close {shell.name}"
          onclick={() => close(shell.id)}>×</button
        >
      </div>
    {/each}
    <button class="add" title="New terminal" aria-label="New terminal" onclick={create}>+</button>
  </div>
  {#if problem}
    <p class="problem" role="alert">{problem}</p>
  {:else if !here.length}
    <div class="empty"><button class="btn" onclick={create}>New terminal</button></div>
  {/if}
  {#each shells as shell (shell.id)}
    {@const visible = shown && shell.id === front?.id}
    <Terminal
      bind:this={panes[shell.id]}
      raw
      active={visible}
      gpu={visible}
      cols={START.cols}
      rows={START.rows}
      onready={() => ready(shell.id)}
      onresize={(cols, rows) => resized(shell.id, cols, rows)}
      onreply={(data) => live.get(shell.id)?.session?.write(data)}
      ontitle={(title) => (shell.title = title)}
      onkey={(event) => onkey(event, shell.id)}
      {onlink}
    />
  {/each}
</section>

<style>
  .shells {
    grid-column: 2;
    display: flex;
    flex-direction: column;
    height: 35vh;
    min-height: 0;
    background: var(--well);
    border-top: 1px solid var(--line);
  }
  .shells[hidden] {
    display: none;
  }
  .strip {
    display: flex;
    gap: 2px;
    padding: 4px 8px 0;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
    overflow-x: auto;
  }
  .tab {
    display: flex;
    align-items: center;
    color: var(--dim);
    border-radius: var(--radius) var(--radius) 0 0;
  }
  .tab.on {
    color: var(--ink);
    background: var(--well);
  }
  .tab [role="tab"] {
    max-width: 24ch;
    padding: 4px 4px 4px 12px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: inherit;
  }
  .tab .x {
    width: 20px;
    height: 20px;
    margin-right: 4px;
    border-radius: var(--radius);
    color: var(--dim);
    line-height: 1;
  }
  .tab .x:hover {
    color: var(--ink);
    background: var(--bg);
  }
  .strip .add {
    padding: 4px 10px;
  }
  .empty,
  .problem {
    margin: 0;
    padding: 16px 20px;
    color: var(--dim);
  }
  @media (max-width: 760px) {
    .shells {
      grid-column: 1;
    }
  }
</style>
