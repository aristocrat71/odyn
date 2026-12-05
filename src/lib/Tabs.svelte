<script lang="ts">
  import { shortcut, type Project } from "$lib/projects";
  import type { Platform } from "$lib/terminal/keys";

  type Props = {
    projects: Project[];
    platform: Platform;
    /** True while the help panel shows. */
    help: boolean;
    onhelp: () => void;
    /** The project whose agents show. */
    openId: string | null;
    onopen: (id: string) => void;
    onadd: () => void;
    /** The owner asks to rename or remove a project: a double click or a right click. */
    onedit: (id: string, tab: HTMLElement) => void;
  };
  let { projects, platform, help, openId, onopen, onadd, onhelp, onedit }: Props = $props();

  function edit(event: MouseEvent, id: string) {
    event.preventDefault();
    onedit(id, event.currentTarget as HTMLElement);
  }
</script>

<!-- The project tabs of the mock. The counts, the spinner and the hover text come in Step 2.7. -->
<div id="tabs" role="tablist" aria-label="Projects">
  {#each projects as project, index (project.id)}
    {@const keys = shortcut(index, platform)}
    <button
      class="ptab"
      role="tab"
      aria-selected={project.id === openId}
      onclick={() => onopen(project.id)}
      ondblclick={(event) => edit(event, project.id)}
      oncontextmenu={(event) => edit(event, project.id)}
    >
      <span>{project.name}</span>
      {#if keys}<kbd>{keys}</kbd>{/if}
    </button>
  {/each}
  <button class="ib" aria-label="Add project" title="Add project" onclick={onadd}>+</button>
  <div class="tools">
    <button
      class="ib"
      aria-label="Keyboard shortcuts"
      aria-controls="help"
      aria-expanded={help}
      onclick={onhelp}>?</button
    >
  </div>
</div>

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
  .ib:hover {
    background: var(--bg);
  }
  @media (max-width: 760px) {
    #tabs {
      grid-column: 1;
    }
  }
</style>
