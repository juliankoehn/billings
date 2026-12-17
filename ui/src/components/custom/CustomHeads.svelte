<script lang="ts">
  import { ArrowDown, ArrowUp } from "@lucide/svelte"
  import type { CustomList } from "../../lib/customList.svelte"

  const { custom }: { custom: CustomList } = $props()
</script>

{#each custom.columns as f (f.id)}
  <th aria-sort={custom.ariaSort(f)}>
    <button type="button" class="sort" onclick={() => custom.toggleSort(f)}>
      {f.label}
      {#if custom.ariaSort(f) === "ascending"}<ArrowUp size={12} aria-hidden="true" />
      {:else if custom.ariaSort(f) === "descending"}<ArrowDown size={12} aria-hidden="true" />{/if}
    </button>
  </th>
{/each}

<style>
  .sort {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0;
    border: 0;
    background: transparent;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
</style>
