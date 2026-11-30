<script lang="ts">
  import { onDestroy, onMount } from "svelte"
  import { appWindow } from "../lib/desktop"

  const win = appWindow()
  let maximized = $state(false)
  let unlisten: (() => void) | undefined

  onMount(async () => {
    maximized = await win.isMaximized()
    unlisten = await win.onResized(async () => {
      maximized = await win.isMaximized()
    })
  })

  onDestroy(() => unlisten?.())
</script>

<div class="controls" role="group" aria-label="Fenster">
  <button type="button" aria-label="Minimieren" onclick={() => win.minimize()}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6.5h8" /></svg>
  </button>
  <button type="button" aria-label={maximized ? "Wiederherstellen" : "Maximieren"} onclick={() => win.toggleMaximize()}>
    {#if maximized}
      <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3.5 4.5h5v5h-5z M5 4.5V3h4.5v4.5H8.5" /></svg>
    {:else}
      <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 2.5h7v7h-7z" /></svg>
    {/if}
  </button>
  <button type="button" class="close" aria-label="Schließen" onclick={() => win.close()}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" /></svg>
  </button>
</div>

<style>
  .controls {
    display: flex;
    align-self: stretch;
    margin-inline-start: 1.25rem;
  }
  button {
    all: unset;
    width: 46px;
    display: grid;
    place-items: center;
    color: var(--ink);
    transition: background-color var(--t-fast, 140ms) ease-out, color var(--t-fast, 140ms) ease-out;
  }
  button:hover {
    background: rgb(20 20 20 / 0.1);
  }
  button:active {
    background: rgb(20 20 20 / 0.18);
  }
  button:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: -4px;
  }
  .close:hover {
    background: var(--alert);
    color: #fff;
  }
  svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: square;
  }
</style>
