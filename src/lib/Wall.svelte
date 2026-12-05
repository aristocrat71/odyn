<script lang="ts">
  import type { Snippet } from "svelte";
  import AgentMeta from "$lib/AgentMeta.svelte";
  import { glyph, startLabel, statusLabel, type Agent } from "$lib/agents";

  type Props = {
    agents: Agent[];
    onopen: (id: string) => void;
    /** The owner asks to resume a stopped agent, or to start it again. */
    onstart: (agent: Agent) => void;
    /** What shows when there is no agent. */
    empty: Snippet;
  };
  let { agents, onopen, onstart, empty }: Props = $props();

  function start(event: MouseEvent, agent: Agent) {
    event.stopPropagation();
    onstart(agent);
  }
</script>

<!-- The wall of the mock, with its tiles. The live terminals in the tiles come in Step 2.11. -->
{#if agents.length}
  <div class="grid">
    {#each agents as agent (agent.id)}
      {@const name = agent.name}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <article class="tile {glyph(agent)}" aria-label="Agent {name}" onclick={() => onopen(agent.id)}>
        <header>
          <button class="tnm" title="Open {name}">{name}</button>
          <span class="tst">
            <span class="st {glyph(agent)}" aria-hidden="true"></span>{statusLabel(agent)}
          </span>
          {#if agent.status !== "running"}
            <button class="btn" onclick={(event) => start(event, agent)}>{startLabel(agent)}</button>
          {/if}
          <AgentMeta {agent} />
        </header>
        <div class="term"><div class="embed">Open the agent to see its terminal.</div></div>
      </article>
    {/each}
  </div>
{:else}
  {@render empty()}
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 12px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    min-width: 0;
    height: 262px;
    overflow: hidden;
    background: var(--well);
    border: 1px solid var(--line);
    border-radius: 6px;
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--dim);
  }
  .tile.waiting {
    border-color: var(--wait);
  }
  .waiting > header {
    background: color-mix(in srgb, var(--wait) 14%, var(--surface));
  }
  .waiting .tst {
    color: var(--wait);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 5px 6px 5px 12px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  header :global(.meta) {
    flex-basis: 100%;
    margin: -3px 0 2px;
  }
  .term {
    flex: 1;
    min-height: 0;
    display: flex;
    padding: 8px 12px 10px;
  }
  .embed {
    margin: auto;
    color: var(--dim);
    font: 13px var(--mono);
  }
</style>
