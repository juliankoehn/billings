<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import type { Revision } from "../../lib/api/generated/Revision"
  import { describeRevision, formatTimestamp, modelLabel } from "./labels"

  interface Props {
    revisions: Revision[]
    busy?: boolean
    onundo: (nr: number) => void
  }

  let { revisions, busy = false, onundo }: Props = $props()
</script>

{#if revisions.length}
  <ol class="revisions" aria-label="Verlauf">
    {#each revisions as r (r.nr)}
      <li>
        <time datetime={r.at}>{formatTimestamp(r.at)}</time>
        <span class="model">{modelLabel(r.model)}</span>
        <span class="text">
          {describeRevision(r)}
          {#if r.model === "customer"}<span class="muted shared">gemeinsames Kundenmodell (vor der Trennung)</span>{/if}
          {#if r.backup}<span class="muted backup">Sicherung: {r.backup}</span>{/if}
        </span>
        {#if r.undoable}
          <Button type="button" class="quiet-button" disabled={busy} onclick={() => onundo(r.nr)}>Zurücknehmen</Button>
        {/if}
      </li>
    {/each}
  </ol>
{:else}
  <p class="muted empty">Noch keine Änderungen am Datenmodell.</p>
{/if}

<style>
  .revisions {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 9.5rem 6rem minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.75rem;
    min-height: 2.5rem;
    padding: 0.25rem 0.6rem;
    border-bottom: 1px solid var(--rule-soft);
  }
  time {
    font-variant-numeric: tabular-nums;
    color: var(--quiet);
  }
  .model {
    color: var(--quiet);
  }
  .backup,
  .shared {
    display: block;
    font-size: 0.85rem;
  }
  .empty {
    margin: 0;
    padding: 0.5rem 0.6rem;
  }
</style>
