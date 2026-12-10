<script lang="ts">
  import { tally, type Agent } from "$lib/agents";
  import { shortcut, type Project } from "$lib/projects";
  import type { Platform } from "$lib/terminal/keys";

  type Props = {
    projects: Project[];
    /** The agents of every project, for the counts on the tabs. */
    agents: Agent[];
    platform: Platform;
    /** True while the help panel shows. */
    help: boolean;
    onhelp: () => void;
    /** How many agents wait on the owner, in all projects. */
    waiting: number;
    /** True while the list of waiting agents shows. */
    listed: boolean;
    onlist: () => void;
    /** The project whose agents show. */
    openId: string | null;
    onopen: (id: string) => void;
    onadd: () => void;
    /** The owner asks to rename or remove a project: a double click or a right click. */
    onedit: (id: string, tab: HTMLElement) => void;
  };
  let { projects, agents, platform, help, openId, onopen, onadd, onhelp, onedit, ...list }: Props =
    $props();

  /** The tab whose hover text shows, and where the text goes. */
  let tip = $state<{ id: string; left: number; top: number } | null>(null);
  const tipped = $derived(tip && tally(agents, tip.id));

  function edit(event: MouseEvent, id: string) {
    event.preventDefault();
    onedit(id, event.currentTarget as HTMLElement);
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
  {#each projects as project, index (project.id)}
    {@const keys = shortcut(index, platform)}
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
      aria-label="Keyboard shortcuts"
      aria-controls="help"
      aria-expanded={help}
      onclick={onhelp}>?</button
    >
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
    align-items: flex-end;
    gap: 4px;
    min-height: 45px;
    padding: 8px 16px 0;
    overflow-x: auto;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  .ptab {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    margin-bottom: -1px;
    padding: 0 12px 0 14px;
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: 8px 8px 0 0;
    color: var(--dim);
    font-size: 14px;
    font-weight: 600;
  }
  .ptab:hover {
    color: var(--ink);
  }
  .ptab[aria-selected="true"] {
    background: var(--bg);
    border-color: var(--line);
    color: var(--ink);
  }
  .num {
    min-width: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--wait);
    color: var(--well);
    font-weight: 700;
    font-size: 12px;
    line-height: 18px;
    text-align: center;
  }
  #tip {
    position: fixed;
    z-index: 6;
    display: grid;
    gap: 4px;
    padding: 8px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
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
    flex: none;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 6px;
    font-size: 15px;
  }
  #tabs > .ib {
    margin-bottom: 3px;
  }
  .tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    padding: 0 0 6px 16px;
  }
  .wb {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 9px;
    border-radius: 6px;
    color: var(--wait);
    font-weight: 700;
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
