<script lang="ts">
  import AgentMeta from "$lib/AgentMeta.svelte";
  import { fullName, glyph, oneLine, statusLabel, type Agent } from "$lib/agents";
  import { matches, MOST_FOUND, type Conversation } from "$lib/search";
  import { localMoment } from "$lib/time";

  type Props = {
    agents: Agent[];
    /** The agent that is open full screen. Null on the wall. */
    openId: string | null;
    onwall: () => void;
    oncreate: () => void;
    onopen: (id: string) => void;
    /** The owner removes a stopped agent with its ×. */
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
    openId,
    onwall,
    oncreate,
    onopen,
    onclose,
    onedit,
    conversations,
    onsearch,
    onresume,
  }: Props = $props();
  let query = $state("");
  let searchOpen = $state(false);
  let searchBox = $state<HTMLInputElement>();
  $effect(() => {
    if (searchOpen) searchBox?.focus();
  });

  function toggleSearch() {
    searchOpen = !searchOpen;
    if (!searchOpen) query = "";
  }
  const searching = $derived(query.trim() !== "");
  const named = <T extends { name: string }>(list: T[]) =>
    searching ? list.filter((one) => matches(query, one.name)) : list;
  const running = $derived(named(agents.filter((agent) => agent.status !== "stopped")));
  const stopped = $derived(named(agents.filter((agent) => agent.status === "stopped")));
  const found = $derived(
    searching
      ? conversations.filter((one) => matches(query, one.title, one.prompt)).slice(0, MOST_FOUND)
      : [],
  );

  function searchKey(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    query = "";
    searchOpen = false;
  }

  function edit(event: MouseEvent, id: string) {
    event.preventDefault();
    onedit(id, event.currentTarget as HTMLElement);
  }
</script>

<!-- The left bar of the mock. `agents` are those of the open project. Stopped agents
     have their own section. A removed agent's conversation is found by the search. -->
<nav id="rail" aria-label="Agents in the open project">
  <div class="brand">odyn</div>
  <div class="rtools">
    <button
      class="rib"
      aria-label="Search agents and saved conversations"
      aria-expanded={searchOpen}
      title="Search"
      onclick={toggleSearch}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5 14 14" /></svg>
    </button>
    <button
      class="rib rall"
      aria-current={openId === null}
      aria-label="All agents, {agents.length}"
      title="All agents"
      onclick={onwall}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <rect x="2" y="2" width="5" height="5" /><rect x="9" y="2" width="5" height="5" />
        <rect x="2" y="9" width="5" height="5" /><rect x="9" y="9" width="5" height="5" />
      </svg>
      <span>{agents.length}</span>
    </button>
    <button class="rib" aria-label="Start a new agent" title="Start a new agent" onclick={oncreate}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v11M2.5 8h11" /></svg>
    </button>
  </div>
  {#if searchOpen}
    <input
      bind:this={searchBox}
      class="rsearch"
      type="search"
      placeholder="Search agents and conversations"
      aria-label="Search agents and saved conversations"
      spellcheck="false"
      bind:value={query}
      onfocus={onsearch}
      onkeydown={searchKey}
    />
  {/if}
  <div class="rlist">
    {#each running as agent (agent.id)}
      {@render entry(agent)}
    {:else}
      {#if !searching}
        <p class="rnone">{agents.length ? "No active agents." : "No agents yet."}</p>
      {/if}
    {/each}
  </div>
  {#if stopped.length}
    <div class="rlist">
      <div class="rhead"><span>Stopped</span></div>
      {#each stopped as agent (agent.id)}
        <div class="rrow">
          {@render entry(agent)}
          <button class="rx" aria-label="Remove {agent.name}" title="Remove" onclick={() => onclose(agent.id)}
            >×</button
          >
        </div>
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
    <b title={fullName(agent)}>
      <span class="nm">{name}</span>
      {#if agent.spawnedBy}<span class="by">by master</span>{/if}
    </b>
    {#if line}<small title={line}>{line}</small>{/if}
    <AgentMeta {agent} />
  </button>
{/snippet}

<style>
  #rail {
    grid-row: 1 / 5;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow: auto;
    padding: 14px 10px 12px;
    background: var(--bg);
    border-right: 1px solid var(--line);
  }
  .brand {
    padding: 0 8px 4px;
    font-size: 20px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .rtools {
    display: flex;
    gap: 4px;
  }
  /* The three buttons share the row's width. */
  .rib {
    border-radius: var(--radius);
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 40px;
    border: 1px solid var(--line);
    color: var(--dim);
    font-size: 14px;
  }
  .rib svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
  }
  .rib:hover,
  .rs:hover {
    background: var(--surface);
  }
  .rib:hover,
  .rib[aria-expanded="true"],
  .rall[aria-current="true"] {
    color: var(--ink);
  }
  .rall[aria-current="true"] {
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    font-weight: 600;
  }
  .rsearch {
    border-radius: var(--radius);
    width: 100%;
    padding: 6px 8px;
    border: 1px solid var(--line);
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
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
  .rs .nm {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .by {
    flex: none;
    color: var(--dim);
    font-size: 11px;
    font-weight: 500;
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
    border-radius: var(--radius);
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr);
    align-items: center;
    gap: 0 9px;
    width: 100%;
    padding: 6px 8px;
    text-align: left;
  }
  .rrow {
    position: relative;
  }
  .rrow .rs {
    padding-right: 28px;
  }
  .rx {
    border-radius: var(--radius);
    position: absolute;
    top: 4px;
    right: 4px;
    width: 20px;
    height: 20px;
    color: var(--dim);
    font-size: 15px;
    line-height: 1;
  }
  .rx:hover {
    background: var(--line);
    color: var(--ink);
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
    margin: 0 0 12px;
    padding: 0 8px;
    color: var(--dim);
  }
  /* The open agent has the open project tab's mauve block with dark text. */
  .rs.on {
    background: var(--tab);
    color: var(--bg);
  }
  .rs.on small,
  .rs.on :global(.meta) {
    color: inherit;
    opacity: 0.8;
  }
  .rs.on :global(.meta .hi) {
    color: inherit;
  }
  .rrow:has(.rs.on) .rx {
    color: var(--bg);
  }
  .rrow:has(.rs.on) .rx:hover {
    background: color-mix(in srgb, var(--bg) 18%, transparent);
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
