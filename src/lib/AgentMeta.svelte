<script lang="ts">
  import { meta, type Agent } from "$lib/agents";

  let { agent }: { agent: Agent } = $props();
  let shown = $derived(meta(agent));
</script>

<!-- The git branch, the model and the context use. Nothing before the first status line. -->
{#if shown.branch || shown.model || shown.context}
  <span class="meta">
    {#if shown.branch}
      <span class="p br" title={shown.fullBranch}>
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="4.5" cy="3.5" r="1.5" /><circle cx="4.5" cy="12.5" r="1.5" />
          <circle cx="11.5" cy="5" r="1.5" /><path d="M4.5 5v6M11.5 6.5c0 3-7 2-7 4.5" />
        </svg>{shown.branch}
      </span>
    {/if}
    {#if shown.model}<span>{shown.model}</span>{/if}
    {#if shown.context}<span class:hi={shown.high}>{shown.context}</span>{/if}
  </span>
{/if}

<style>
  .br {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .br svg {
    flex: none;
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }
</style>
