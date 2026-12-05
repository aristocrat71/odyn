<script lang="ts">
  import { meta, type Agent } from "$lib/agents";

  let { agent }: { agent: Agent } = $props();
  let shown = $derived(meta(agent));
</script>

<!-- The folder in the project, the model and the context use, as in the mock. -->
<span class="meta">
  <span class="p">{shown.folder}</span>
  {#if shown.model}<span>{shown.model}</span>{/if}
  {#if shown.context}<span class:hi={shown.high}>{shown.context}</span>{/if}
</span>
