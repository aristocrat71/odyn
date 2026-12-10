<script lang="ts">
  import AgentMeta from "$lib/AgentMeta.svelte";
  import { closedLine, glyph, oneLine, statusLabel, type Agent } from "$lib/agents";
  import { matches, MOST_FOUND, type Conversation } from "$lib/search";
  import type { ClosedInfo } from "$lib/terminal/pty";
  import { localMoment } from "$lib/time";

  type Props = {
    agents: Agent[];
    /** The closed agents of the open project that can be resumed, newest first. */
    closed: ClosedInfo[];
    /** The agent that is open full screen. Null on the wall. */
    openId: string | null;
    onwall: () => void;
    oncreate: () => void;
    onopen: (id: string) => void;
    /** The owner asks to resume a closed agent. */
    onreopen: (id: string) => void;
    /** The owner closes a stopped agent with its ×. */
    onclose: (id: string) => void;
    /** The owner asks to rename an agent, with a right click. */
    onedit: (id: string, entry: HTMLElement) => void;
    /** Claude Code's saved conversations of the project. Loaded when the search starts. */
    conversations: Conversation[];
    onsearch: () => void;
    /** The owner picked a saved conversation: a new agent continues it. */
    onresume: (conversation: string) => void;
  };
  let {
    agents,
    closed,
    openId,
    onwall,
    oncreate,
    onopen,
    onreopen,
    onclose,
    onedit,
    conversations,
    onsearch,
    onresume,
  }: Props = $props();
  let query = $state("");
  const searching = $derived(query.trim() !== "");
  const named = <T extends { name: string }>(list: T[]) =>
    searching ? list.filter((one) => matches(query, one.name)) : list;
  const running = $derived(named(agents.filter((agent) => agent.status !== "stopped")));
  const stopped = $derived(named(agents.filter((agent) => agent.status === "stopped")));
  const shownClosed = $derived(named(closed));
  const found = $derived(
    searching
      ? conversations.filter((one) => matches(query, one.title, one.prompt)).slice(0, MOST_FOUND)
      : [],
  );

  function searchKey(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    query = "";
    (event.currentTarget as HTMLInputElement).blur();
  }

  function edit(event: MouseEvent, id: string) {
    event.preventDefault();
    onedit(id, event.currentTarget as HTMLElement);
  }
</script>

<!-- The left bar of the mock. `agents` are those of the open project. Stopped agents
     have their own section, as closed ones do. -->
<nav id="rail" aria-label="Agents in the open project">
  <div class="brand">odyn</div>
  <button class="rall" aria-current={openId === null} onclick={onwall}>
    <span>All agents</span><span>{agents.length}</span>
  </button>
  <input
    class="rsearch"
    type="search"
    placeholder="Search agents and conversations"
    aria-label="Search agents and saved conversations"
    spellcheck="false"
    bind:value={query}
    onfocus={onsearch}
    onkeydown={searchKey}
  />
  <button class="rnew" onclick={oncreate}>
    <span aria-hidden="true">+</span>Start a new agent
  </button>
  <div class="rlist">
    {#each running as agent (agent.id)}
      {@render entry(agent)}
    {:else}
      {#if !searching}
        <p class="rnone">{agents.length ? "No agent runs." : "No agents yet."}</p>
      {/if}
    {/each}
  </div>
  {#if stopped.length}
    <div class="rlist">
      <div class="rhead"><span>Stopped</span></div>
      {#each stopped as agent (agent.id)}
        <div class="rrow">
          {@render entry(agent)}
          <button class="rx" aria-label="Close {agent.name}" onclick={() => onclose(agent.id)}
            >×</button
          >
        </div>
      {/each}
    </div>
  {/if}
  {#if shownClosed.length}
    <div class="rlist">
      <div class="rhead"><span>Closed</span></div>
      {#each shownClosed as agent (agent.id)}
        <button class="rs" aria-label="Resume {agent.name}" onclick={() => onreopen(agent.id)}>
          <span class="st stopped" aria-hidden="true"></span>
          <b>{agent.name}</b>
          <small>{closedLine(agent.closed_at)}</small>
        </button>
      {/each}
    </div>
  {/if}
  {#if searching}
    <div class="rlist">
      <div class="rhead"><span>Saved conversations</span></div>
      {#each found as one (one.id)}
        <button class="rs" title={one.prompt} onclick={() => onresume(one.id)}>
          <span class="st stopped" aria-hidden="true"></span>
          <b>{one.title || one.prompt}</b>
          <small>{localMoment(one.changed)}{one.title ? ` · ${one.prompt}` : ""}</small>
        </button>
      {:else}
        <p class="rnone">No saved conversation has these words.</p>
      {/each}
    </div>
  {/if}
</nav>

{#snippet entry(agent: Agent)}
  {@const name = agent.name}
  {@const line = oneLine(agent)}
  <button
    class="rs {glyph(agent)}"
    class:on={agent.id === openId}
    aria-label="{name}, {statusLabel(agent)}. Open large."
    onclick={() => onopen(agent.id)}
    oncontextmenu={(event) => edit(event, agent.id)}
  >
    <span class="st {glyph(agent)}" aria-hidden="true"></span>
    <b>{name}</b>
    {#if line}<small title={line}>{line}</small>{/if}
    <AgentMeta {agent} />
  </button>
{/snippet}

<style>
  #rail {
    grid-row: 1 / 4;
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
  .rsearch {
    width: 100%;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    outline: 0;
    background: var(--bg);
    color: inherit;
    font: inherit;
  }
  .rsearch:focus {
    border-color: var(--accent);
  }
  .rsearch::placeholder {
    color: var(--dim);
  }
  .rs b {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .rlist {
    display: grid;
    gap: 2px;
  }
  .rhead {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 8px;
    color: var(--dim);
    font-size: 12px;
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
  .rrow {
    position: relative;
  }
  .rrow .rs {
    padding-right: 28px;
  }
  .rx {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    color: var(--dim);
    font-size: 15px;
    line-height: 1;
  }
  .rx:hover {
    background: var(--line);
    color: var(--ink);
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
  .rs.waiting small {
    color: var(--wait);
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
