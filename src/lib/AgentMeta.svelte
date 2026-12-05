<script lang="ts">
  import type { Agent } from "$lib/agents";
  import { localTime } from "$lib/time";

  let { agent }: { agent: Agent } = $props();
</script>

<!-- The mock shows the folder in the project, the model and the context here. Those come in Step 2.8. -->
<span class="meta">
  <span class="p">{agent.folder}</span>
  <span>started {localTime(agent.createdAt)}</span>
</span>
