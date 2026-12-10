<script lang="ts">
  import { meta, type Agent } from "$lib/agents";

  let { agent }: { agent: Agent } = $props();
  let shown = $derived(meta(agent));
</script>

<!-- The folder in the project, its git branch, the model and the context use. -->
<span class="meta">
  <span class="p">{shown.folder}</span>
  {#if shown.branch}<span class="p">{shown.branch}</span>{/if}
  {#if shown.model}<span>{shown.model}</span>{/if}
  {#if shown.context}<span class:hi={shown.high}>{shown.context}</span>{/if}
</span>
