<script lang="ts">
  import type { CustomList } from "../../lib/customList.svelte"

  const { custom, id }: { custom: CustomList; id: string } = $props()
</script>

{#each custom.columns as f (f.id)}
  <td class={f.fieldType === "number" || f.fieldType === "amount" ? "num" : undefined}>{custom.cell(f, id)}</td>
{/each}
