<script lang="ts">
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { TEST_TEXT } from "$lib/terminal/test-text";

  let pane: Terminal | undefined;
</script>

<!-- The open agent from the mock: a header and a pane with no frame. -->
<main class="stage">
  <header>
    <span class="tnm">test pane</span>
    <span class="tst">display only</span>
  </header>
  <Terminal bind:this={pane} onready={() => pane?.write(TEST_TEXT)} />
</main>

<style>
  .stage {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    overflow: hidden;
    background: var(--well);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 8px 20px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  .tnm {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .tst {
    margin-right: auto;
    color: var(--dim);
    font-size: 12px;
  }
</style>
