<script lang="ts">
  import { onMount } from "svelte";
  import * as models from "$lib/models";
  import type { Models } from "$lib/models";

  type Props = {
    /** Where the panel shows: under this element, at its right edge. */
    anchor: HTMLElement;
    onsaved: (saved: Models) => void;
    onclose: () => void;
  };
  let { anchor, onsaved, onclose }: Props = $props();

  const WIDTH = 440;
  let saved = $state<Models | null>(null);
  let edited = $state<Models | null>(null);
  let failed = $state("");
  let panel: HTMLElement;
  const box = $derived(anchor.getBoundingClientRect());
  const left = $derived(Math.max(12, Math.min(box.right - WIDTH, innerWidth - WIDTH - 12)));
  const wrong = $derived(edited && models.problem(edited));
  const dirty = $derived(saved && edited && models.changed(saved, edited));

  onMount(() => {
    models
      .loadModels()
      .then((loaded) => ((saved = loaded), (edited = structuredClone(loaded))))
      .catch((error) => (failed = String(error)));
  });

  async function save() {
    if (!edited || wrong) return;
    try {
      onsaved(await models.saveModels($state.snapshot(edited)));
    } catch (error) {
      failed = String(error);
    }
  }

  // A press outside the panel closes it. Its button closes it itself.
  function onmousedown(event: MouseEvent) {
    const target = event.target as Element;
    if (!panel.contains(target) && !target.closest("[aria-controls='models']")) onclose();
  }
</script>

<svelte:window {onmousedown} />

<div
  id="models"
  class="panel"
  role="dialog"
  aria-label="Models"
  bind:this={panel}
  style:left="{left}px"
  style:top="{box.bottom + 6}px"
  style:width="{WIDTH}px"
>
  <h2>Models</h2>
  {#if edited}
    <div class="rows">
      {#each models.ROWS as { key, label } (key)}
        <span>{label}</span>
        <select aria-label="{label} model" bind:value={edited[key].model}>
          {#each models.MODELS as model (model)}<option>{model}</option>{/each}
        </select>
        <select aria-label="{label} effort" bind:value={edited[key].effort}>
          {#each models.EFFORTS as effort (effort)}<option>{effort}</option>{/each}
        </select>
      {/each}
    </div>
  {/if}
  {#if wrong}<p role="alert">{wrong}</p>{/if}
  {#if failed}<p role="alert">{failed}</p>{/if}
  {#if dirty && !wrong}
    <div class="row"><button class="btn" onclick={save}>Save</button></div>
  {/if}
</div>

<style>
  .panel {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 5;
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.3);
  }
  h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .rows {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: 6px 8px;
  }
  select {
    border-radius: var(--radius);
    height: 28px;
    padding: 0 6px;
    background: var(--well);
    border: 1px solid var(--line);
    font-size: 13px;
  }
  p {
    margin: 0;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    gap: 8px;
  }
</style>
