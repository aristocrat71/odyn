<script lang="ts">
  import { fullName, oneLine, type Agent } from "$lib/agents";
  import type { Project } from "$lib/projects";
  import { localTime } from "$lib/time";

  type Props = {
    /** The agents of every project that wait on the owner, newest first. */
    waiting: Agent[];
    projects: Project[];
    /** The agent that is open full screen. */
    openId: string | null;
    /** The "next waiting" key, as the owner reads it. */
    keys: string;
    onopen: (id: string) => void;
    onclose: () => void;
  };
  let { waiting, projects, openId, keys, onopen, onclose }: Props = $props();

  let panel: HTMLElement;
  const projectName = (id: string) => projects.find((project) => project.id === id)?.name ?? "";

  // A press outside the panel closes it, as with the help panel. Its button closes it itself.
  function onmousedown(event: MouseEvent) {
    const target = event.target as Element;
    if (!panel.contains(target) && !target.closest("[aria-controls='waiting']")) onclose();
  }
</script>

<svelte:window {onmousedown} />

<!-- Not in the mock: the one list of everything that waits on the owner (FR-U11). -->
<div id="waiting" class="panel" bind:this={panel}>
  <h2>Waiting on you</h2>
  <ul>
    {#each waiting as agent (agent.id)}
      <li>
        <button aria-current={agent.id === openId} onclick={() => onopen(agent.id)}>
          <span class="st waiting" aria-hidden="true"></span>
          <b title={fullName(agent)}>{agent.name}</b>
          <span class="in">{projectName(agent.project)}</span>
          <time>{localTime(agent.report?.since ?? "")}</time>
          <small>{oneLine(agent)}</small>
        </button>
      </li>
    {/each}
  </ul>
  <p>{keys} opens the next one.</p>
</div>

<style>
  .panel {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 5;
    right: 16px;
    top: 56px;
    width: min(360px, calc(100% - 24px));
    max-height: calc(100% - 96px);
    overflow: auto;
    padding: 14px 8px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.3);
  }
  h2 {
    margin: 0 8px 8px;
    font-size: 13px;
  }
  ul {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  button {
    border-radius: var(--radius);
    display: grid;
    grid-template-columns: 12px auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 0 9px;
    width: 100%;
    padding: 6px 8px;
    text-align: left;
  }
  button:hover,
  button[aria-current="true"] {
    background: var(--bg);
  }
  b {
    font-size: 14px;
    font-weight: 600;
  }
  .in,
  time,
  p {
    color: var(--dim);
    font-size: 12px;
  }
  .in {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  small {
    grid-column: 2 / 5;
    color: var(--wait);
    font-size: 12px;
  }
  p {
    margin: 8px 8px 0;
  }
</style>
