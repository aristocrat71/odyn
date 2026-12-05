<script lang="ts">
  import AgentMeta from "$lib/AgentMeta.svelte";
  import { folderName, glyph, oneLine, statusLabel, type Agent } from "$lib/agents";

  type Props = {
    agents: Agent[];
    /** The agent that is open full screen. Null on the wall. */
    openId: string | null;
    onwall: () => void;
    oncreate: () => void;
    onopen: (id: string) => void;
  };
  let { agents, openId, onwall, oncreate, onopen }: Props = $props();
</script>

<!-- The left bar of the mock. It lists every agent until projects come in Step 2.2. -->
<nav id="rail" aria-label="Agents">
  <div class="brand">odyn</div>
  <button class="rall" aria-current={openId === null} onclick={onwall}>
    <span>All agents</span><span>{agents.length}</span>
  </button>
  <button class="rnew" onclick={oncreate}>
    <span aria-hidden="true">+</span>Start a new agent
  </button>
  <div class="rlist">
    {#each agents as agent (agent.id)}
      {@const name = folderName(agent.folder)}
      <button
        class="rs"
        class:on={agent.id === openId}
        aria-label="{name}, {statusLabel(agent)}. Open large."
        onclick={() => onopen(agent.id)}
      >
        <span class="st {glyph(agent)}" aria-hidden="true"></span>
        <b>{name}</b>
        <small>{oneLine(agent)}</small>
        <AgentMeta {agent} />
      </button>
    {:else}
      <p class="rnone">No agents yet.</p>
    {/each}
  </div>
</nav>

<style>
  #rail {
    grid-row: 1 / 3;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow: auto;
    padding: 14px 10px 12px;
    background: var(--surface);
    border-right: 1px solid var(--line);
  }
  .brand {
    padding: 0 8px 4px;
    font-size: 20px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .rall {
    display: flex;
    justify-content: space-between;
    width: 100%;
    padding: 7px 8px;
    border-radius: 6px;
    text-align: left;
  }
  .rall:hover,
  .rall[aria-current="true"],
  .rnew:hover,
  .rs:hover {
    background: var(--bg);
  }
  .rall[aria-current="true"] {
    font-weight: 600;
  }
  .rnew {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 7px 8px;
    border-radius: 6px;
    font-weight: 500;
    text-align: left;
  }
  .rlist {
    display: grid;
    gap: 2px;
  }
  .rs {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr);
    align-items: center;
    gap: 0 9px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 6px;
    text-align: left;
  }
  .rs.on {
    background: var(--bg);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .rs b {
    font-size: 14px;
    font-weight: 600;
  }
  .rs small {
    grid-column: 2;
    overflow: hidden;
    color: var(--dim);
    font-size: 12px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .rs :global(.meta) {
    grid-column: 2;
    margin-top: 2px;
  }
  .rnone {
    margin: 0;
    padding: 0 8px;
    color: var(--dim);
  }
  @media (max-width: 760px) {
    #rail {
      grid-row: auto;
      max-height: 32vh;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }
  }
</style>
