<script lang="ts">
  import { freshWarning } from "$lib/agents";
  import { LATER } from "$lib/models";

  type Props = {
    /** Where the panel shows: under this element. */
    anchor: HTMLElement;
    /** The running agents that the master started. */
    children: number;
    /** False when no master runs: there is nobody to write a handoff. */
    canAsk: boolean;
    /** What Odyn does now, while the owner waits. */
    status: string | null;
    /** After a save of the models: the owner may also relaunch later. */
    later: boolean;
    onconfirm: (handoff: boolean) => void;
    onclose: () => void;
  };
  let { anchor, children, canAsk, status, later, onconfirm, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  let prepare = $state(canAsk);
  let panel: HTMLElement;
  const box = $derived(anchor.getBoundingClientRect());
  const left = $derived(Math.max(12, Math.min(box.left, innerWidth - 332)));

  // A press outside the panel cancels. Its button closes it itself.
  function onmousedown(event: MouseEvent) {
    const target = event.target as Element;
    const opener = target.closest("[aria-haspopup='dialog'], [aria-controls='models']");
    if (!panel.contains(target) && !opener) onclose();
  }
</script>

<svelte:window {onmousedown} />

<div
  class="panel"
  role="dialog"
  aria-label="Relaunch master"
  bind:this={panel}
  style:left="{left}px"
  style:top="{box.bottom + 6}px"
>
  <h2>Relaunch master</h2>
  {#if children}<p>{freshWarning(children)}</p>{/if}
  <label>
    <input type="checkbox" bind:checked={prepare} disabled={!canAsk || status !== null} />
    Prepare handoff
  </label>
  {#if later}<p>{LATER}</p>{/if}
  {#if status}<p role="status">{status}</p>{/if}
  <div class="row">
    <button class="btn" disabled={status !== null} onclick={() => onconfirm(prepare && canAsk)}
      >Confirm</button
    >
    <button class="btn" onclick={onclose}>{later ? "Later" : "Cancel"}</button>
  </div>
</div>

<style>
  .panel {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 5;
    display: grid;
    gap: 8px;
    width: 320px;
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
  p {
    margin: 0;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .btn:disabled {
    opacity: 0.5;
  }
</style>
