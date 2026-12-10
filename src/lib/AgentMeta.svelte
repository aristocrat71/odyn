<script lang="ts">
  import { meta, type Agent } from "$lib/agents";

  let { agent }: { agent: Agent } = $props();
  let shown = $derived(meta(agent));
</script>

<!-- The git branch, the model and the context use. Nothing before the first status line. -->
{#if shown.branch || shown.model || shown.context}
  <span class="meta">
    {#if shown.branch}<span class="p" title={shown.fullBranch}>{shown.branch}</span>{/if}
    {#if shown.model}<span>{shown.model}</span>{/if}
    {#if shown.context}<span class:hi={shown.high}>{shown.context}</span>{/if}
  </span>
{/if}
