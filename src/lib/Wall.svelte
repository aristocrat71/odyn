<script lang="ts">
  import type { Snippet } from "svelte";
  import AgentMeta from "$lib/AgentMeta.svelte";
  import { fullName, glyph, startLabel, statusLabel, type Agent } from "$lib/agents";
  import { view, type View } from "$lib/wall";

  type Props = {
    /** The agents of every project. Each keeps its terminal, also while it does not show. */
    agents: Agent[];
    projectId: string | null;
    /** The agent that shows large, alone and with no frame. Null shows the tiles. */
    openId: string | null;
    onopen: (id: string) => void;
    /** The owner asks to resume a stopped agent, or to start it again. */
    onstart: (agent: Agent) => void;
    /** The owner removes a stopped agent with its ×. */
    onclose: (id: string) => void;
    /** The agent's terminal. It stays the same one in a tile and large. */
    terminal: Snippet<[Agent, View]>;
    /** What shows when the project has no agent. */
    empty: Snippet;
  };
  let { agents, projectId, openId, onopen, onstart, onclose, terminal, empty }: Props =
    $props();

  const FOLDS = "odyn.wall.folded";
  let grid: HTMLDivElement;
  const mine = $derived(agents.filter((agent) => agent.project === projectId));
  const active = $derived(mine.filter((agent) => agent.status === "running").length);
  /** With a stopped agent, the wall has two sections: the active agents, then the stopped. */
  const split = $derived(openId === null && active < mine.length);
  type Section = "active" | "stopped";
  /** The sections that the owner folded. Odyn keeps them folded the next time. */
  let folded = $state<Record<Section, boolean>>(savedFolds());

  function savedFolds(): Record<Section, boolean> {
    try {
      const saved = JSON.parse(localStorage.getItem(FOLDS) ?? "{}");
      return { active: saved?.active === true, stopped: saved?.stopped === true };
    } catch {
      return { active: false, stopped: false };
    }
  }

  function fold(section: Section) {
    folded[section] = !folded[section];
    localStorage.setItem(FOLDS, JSON.stringify(folded));
  }

  const sectionOf = (agent: Agent): Section => (agent.status === "running" ? "active" : "stopped");
  let last: string | null = null;

  function start(event: MouseEvent, agent: Agent) {
    event.stopPropagation();
    onstart(agent);
  }

  // Back from an agent: the wall shows that agent's tile again, also far down a long wall.
  $effect(() => {
    if (openId) return void (last = openId);
    const tile = [...grid.children].find((tile) => (tile as HTMLElement).dataset.id === last);
    tile?.scrollIntoView({ block: "nearest" });
    last = null;
  });
</script>

<!-- The wall of the mock. An open agent is its own tile, made as large as the main area.
     The sections only reorder the tiles: a tile that moves keeps its terminal. -->
<div class="grid" class:staged={openId !== null} bind:this={grid}>
  {#if split}
    {@render heading("active", "Active", active, 0)}
    {#if !active && !folded.active}<p class="none" style:order="1">No active agents.</p>{/if}
    {@render heading("stopped", "Stopped", mine.length - active, 2)}
  {/if}
  {#each agents as agent (agent.id)}
    {@const name = agent.name}
    {@const shown = view(agent, projectId, openId)}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <article
      class="tile {glyph(agent)}"
      class:large={shown === "large"}
      hidden={shown === "hidden" || (split && folded[sectionOf(agent)])}
      data-id={agent.id}
      style:order={sectionOf(agent) === "active" ? 1 : 3}
      aria-label="Agent {name}"
      onclick={() => shown === "tile" && onopen(agent.id)}
    >
      {#if shown !== "large"}
        <header>
          <div class="row">
            <button class="tnm" title={fullName(agent)}>{name}</button>
            {#if agent.spawnedBy}<span class="by">by master</span>{/if}
            <span class="tst">
              <span class="st {glyph(agent)}" aria-hidden="true"></span>{statusLabel(agent)}
            </span>
            {#if agent.status !== "running"}
              <button
                class="btn sync"
                aria-label={startLabel(agent)}
                title={startLabel(agent)}
                onclick={(event) => start(event, agent)}
              >
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M13.5 8a5.5 5.5 0 0 1-9.6 3.7M2.5 8a5.5 5.5 0 0 1 9.6-3.7" />
                  <path d="M12.4 1.8v2.6H9.8M3.6 14.2v-2.6h2.6" />
                </svg>
              </button>
              <button
                class="tx"
                aria-label="Remove {name}"
                title="Remove"
                onclick={(event) => (event.stopPropagation(), onclose(agent.id))}>×</button
              >
            {/if}
          </div>
          <AgentMeta {agent} />
        </header>
      {/if}
      {@render terminal(agent, shown)}
    </article>
  {/each}
</div>
{#snippet heading(section: Section, label: string, count: number, order: number)}
  <button
    class="sec {section}"
    style:order
    aria-expanded={!folded[section]}
    title={folded[section] ? "Show" : "Hide"}
    onclick={() => fold(section)}
  >
    <svg class:folded={folded[section]} viewBox="0 0 16 16" aria-hidden="true">
      <path d="M4 6l4 4 4-4" />
    </svg>
    {label} <span class="count">{count}</span>
  </button>
{/snippet}
{#if openId === null && !mine.length}
  {@render empty()}
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 10px;
  }
  .grid.staged {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  /* A section's heading takes a whole row of the grid. A click folds the section. */
  .sec,
  .none {
    grid-column: 1 / -1;
    margin: 0;
    color: var(--dim);
    font-size: 12px;
  }
  .sec {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 6px 2px 2px;
    border-radius: var(--radius);
  }
  .sec:hover {
    color: var(--ink);
  }
  .sec .count {
    opacity: 0.7;
  }
  .sec svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 0.15s;
  }
  .sec svg.folded {
    transform: rotate(-90deg);
  }
  .sec.stopped {
    margin-top: 14px;
  }
  .tile {
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    min-width: 0;
    height: 262px;
    overflow: hidden;
    background: var(--well);
    border: 1px solid var(--line);
    cursor: pointer;
  }
  .tile[hidden] {
    display: none;
  }
  .tile.large {
    border-radius: 0;
    flex: 1;
    height: auto;
    border: 0;
    cursor: auto;
  }
  .tile:hover {
    border-color: var(--dim);
  }
  .tile.waiting {
    border-color: var(--wait);
  }
  .waiting .tst {
    color: var(--wait);
  }
  .tx {
    width: 24px;
    height: 24px;
    border-radius: var(--radius);
    color: var(--dim);
    font-size: 17px;
    line-height: 1;
  }
  .tx:hover {
    background: var(--line);
    color: var(--ink);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 8px 10px 6px 12px;
    border-bottom: 1px solid var(--line);
  }
  /* The name, its status and the buttons keep one line. A long name ends in "…". */
  .row {
    display: flex;
    flex-basis: 100%;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  header .tnm {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  header .tst {
    flex: none;
    white-space: nowrap;
  }
  header .by {
    flex: none;
    color: var(--dim);
    font-size: 11px;
  }
  header button:not(.tnm) {
    flex: none;
  }
  .sync {
    justify-content: center;
    width: 30px;
    padding: 0;
  }
  .sync svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  header :global(.meta) {
    flex-basis: 100%;
    margin: -3px 0 2px;
  }
  /* The mock shows the text of a stopped tile in the dim colour. */
  .tile.stopped:not(.large) :global(.term) {
    opacity: 0.6;
  }
</style>
