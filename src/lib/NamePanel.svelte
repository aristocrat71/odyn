<script lang="ts">
  import type { Snippet } from "svelte";

  type Props = {
    label: string;
    name: string;
    /** Where the panel shows: under this element. */
    anchor: HTMLElement;
    /** Renames. A rejection is a sentence for the owner, and the panel stays open. */
    onrename: (name: string) => Promise<unknown>;
    onclose: () => void;
    /** More about the named thing, under the name. */
    children?: Snippet<[(sentence: string) => void]>;
  };
  let { label, name, anchor, onrename, onclose, children }: Props = $props();

  // svelte-ignore state_referenced_locally
  let value = $state(name);
  let problem = $state("");
  let form: HTMLFormElement;
  let input: HTMLInputElement;

  const box = $derived(anchor.getBoundingClientRect());
  const left = $derived(Math.max(12, Math.min(box.left, innerWidth - 312)));

  $effect(() => {
    input.focus();
    input.select();
  });

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault();
    try {
      if (value.trim() !== name) await onrename(value);
      onclose();
    } catch (error) {
      problem = String(error);
    }
  }

  // A press outside the panel closes it, as in the mock.
  function onmousedown(event: MouseEvent) {
    if (!form.contains(event.target as Node)) onclose();
  }
</script>

<svelte:window {onmousedown} />

<!-- A panel in the style of the mock's "Add project" panel. The mock has no rename. -->
<form class="panel" bind:this={form} style:left="{left}px" style:top="{box.bottom + 6}px" {onsubmit}>
  <label for="newname">{label}</label>
  <input id="newname" type="text" autocomplete="off" spellcheck="false" bind:this={input} bind:value />
  {#if problem}<p role="alert">{problem}</p>{/if}
  <button class="btn" type="submit">Rename</button>
  {@render children?.((sentence) => (problem = sentence))}
</form>

<style>
  .panel {
    border-radius: var(--radius-lg);
    position: fixed;
    z-index: 5;
    display: grid;
    gap: 8px;
    width: 300px;
    padding: 14px 16px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.3);
  }
  label {
    font-weight: 600;
  }
  input {
    border-radius: var(--radius);
    height: 32px;
    padding: 0 10px;
    background: var(--well);
    border: 1px solid var(--line);
    font-size: 13px;
  }
  .panel :global(p) {
    margin: 0;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
</style>
