<script lang="ts">
  import { tally, type Agent } from "$lib/agents";
  import { masterShortcut, shortcut, type Project } from "$lib/projects";
  import type { Platform } from "$lib/terminal/keys";

  type Props = {
    projects: Project[];
    /** The agents of every project, for the counts on the tabs. */
    agents: Agent[];
    platform: Platform;
    /** How many agents wait on the owner, in all projects. */
    waiting: number;
    /** True while the list of waiting agents shows. */
    listed: boolean;
    onlist: () => void;
    /** The project whose agents show. */
    openId: string | null;
    /** The Master project: it has ⌘0, and keeps its name and its place. */
    masterId: string | null;
    onopen: (id: string) => void;
    onadd: () => void;
    /** The owner asks to rename or remove a project: a double click or a right click. */
    onedit: (id: string, tab: HTMLElement) => void;
    /** True while the models panel shows. */
    models: boolean;
    onmodels: (button: HTMLElement) => void;
  };
  let { projects, agents, platform, openId, masterId, onopen, onadd, onedit, ...list }: Props =
    $props();
  /** The projects that ⌘1 to ⌘9 open, in order. */
  const numbered = $derived(projects.filter((project) => project.id !== masterId));

  /** The tab whose hover text shows, and where the text goes. */
  let tip = $state<{ id: string; left: number; top: number } | null>(null);
  const tipped = $derived(tip && tally(agents, tip.id));

  function edit(event: MouseEvent, id: string) {
    event.preventDefault();
    if (id !== masterId) onedit(id, event.currentTarget as HTMLElement);
  }

  function keysOf(project: Project) {
    if (project.id === masterId) return masterShortcut(platform);
    return shortcut(numbered.indexOf(project), platform);
  }

  function place(tab: HTMLElement) {
    const box = tab.getBoundingClientRect();
    return { id: tab.dataset.id ?? "", left: box.left, top: box.bottom + 6 };
  }

  function tabOf(target: EventTarget | null) {
    return target instanceof Element ? target.closest<HTMLElement>(".ptab") : null;
  }

  function hover(event: MouseEvent) {
    const tab = tabOf(event.target);
    tip = tab && place(tab);
  }

  // A tab that got the focus from the keyboard shows the text too, as in the mock.
  function focus(event: FocusEvent) {
    const tab = tabOf(event.target);
    if (tab?.matches(":focus-visible")) tip = place(tab);
  }
</script>

<!-- The project tabs of the mock: a count of waiting agents, or a spinner, and a hover text. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_mouse_events_have_key_events, a11y_interactive_supports_focus -->
<div
  id="tabs"
  role="tablist"
  aria-label="Projects"
  onmouseover={hover}
  onmouseleave={() => (tip = null)}
  onfocusin={focus}
  onfocusout={() => (tip = null)}
  onclick={() => (tip = null)}
>
  {#each projects as project (project.id)}
    {@const keys = keysOf(project)}
    {@const { waiting, finished, working } = tally(agents, project.id)}
    <button
      class="ptab"
      role="tab"
      data-id={project.id}
      aria-selected={project.id === openId}
      aria-label="{project.name}, {finished} finished, {waiting} waiting on input"
      onclick={() => onopen(project.id)}
      ondblclick={(event) => edit(event, project.id)}
      oncontextmenu={(event) => edit(event, project.id)}
    >
      <span>{project.name}</span>
      {#if waiting}
        <span class="num">{waiting}</span>
      {:else if working}
        <span class="st working" aria-hidden="true"></span>
      {/if}
      {#if keys}<kbd>{keys}</kbd>{/if}
    </button>
  {/each}
  <button class="ib" aria-label="Add project" title="Add project" onclick={onadd}>+</button>
  <div class="tools">
    <!-- Not in the mock: it shows only while an agent waits, and opens the list of them. -->
    {#if list.waiting}
      <button
        class="wb"
        aria-label="{list.waiting} waiting on you, in all projects"
        title="Waiting on you"
        aria-controls="waiting"
        aria-expanded={list.listed}
        onclick={list.onlist}
      >
        <span class="st waiting" aria-hidden="true"></span>{list.waiting}
      </button>
    {/if}
    <button
      class="ib"
      aria-label="Models"
      title="Models"
      aria-controls="models"
      aria-expanded={list.models}
      onclick={(event) => list.onmodels(event.currentTarget)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path
          d="M10.5 1.8a3.5 3.5 0 0 0-3.3 4.6L2 11.6a1.4 1.4 0 0 0 2 2l5.2-5.2a3.5 3.5 0 0 0 4.6-3.3l-2 2-2-.6-.6-2z"
        />
      </svg>
    </button>
  </div>
</div>
{#if tip && tipped}
  <div id="tip" role="tooltip" style:left="{tip.left}px" style:top="{tip.top}px">
    <div class="ok"><span class="st done" aria-hidden="true"></span>{tipped.finished} finished</div>
    <div class="wt">
      <span class="st waiting" aria-hidden="true"></span>{tipped.waiting} waiting on input
    </div>
  </div>
{/if}

<style>
  #tabs {
    grid-column: 2;
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 45px;
    padding: 6px 16px;
    overflow-x: auto;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
  }
  .ptab {
    border-radius: var(--radius);
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-width: 120px;
    height: 32px;
    padding: 0 16px;
    color: var(--dim);
    font-size: 14px;
    font-weight: 600;
  }
  .ptab:hover {
    color: var(--ink);
  }
  /* The open tab is a mauve block with dark text, as kitty's active tab. */
  .ptab[aria-selected="true"] {
    background: var(--tab);
    color: var(--bg);
  }
  .ptab[aria-selected="true"] :is(.num, kbd) {
    color: inherit;
  }
  .num {
    color: var(--wait);
    font-weight: 700;
    font-size: 13px;
  }
  .num::before {
    content: "(";
  }
  .num::after {
    content: ")";
  }
  #tip {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 6;
    display: grid;
    gap: 4px;
    padding: 8px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.3);
    font-size: 12px;
    font-weight: 600;
    pointer-events: none;
  }
  #tip div {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  #tip .ok {
    color: var(--ok);
  }
  #tip .wt {
    color: var(--wait);
  }
  kbd {
    color: var(--dim);
    font: 500 11px var(--mono);
  }
  .ib {
    border-radius: var(--radius);
    flex: none;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    font-size: 15px;
  }
  .tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    padding-left: 16px;
  }
  .wb {
    border-radius: var(--radius);
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 9px;
    color: var(--wait);
    font-weight: 700;
  }
  .ib svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linejoin: round;
  }
  .ib:hover,
  .wb:hover {
    background: var(--bg);
  }
  @media (max-width: 760px) {
    #tabs {
      grid-column: 1;
    }
  }
</style>
