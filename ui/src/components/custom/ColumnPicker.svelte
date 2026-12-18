<script lang="ts">
  import { Check } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import type { CustomList } from "../../lib/customList.svelte"

  interface Props {
    custom: CustomList
  }

  const { custom }: Props = $props()
  let open = $state(false)
  const shown = $derived(new Set(custom.columns.map((f) => f.id)))
</script>

<Button onclick={() => (open = true)}>Spalten</Button>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent>
    <DialogTitle>Spalten</DialogTitle>
    <DialogDescription>Eigene Felder als Spalten dieser Liste zeigen.</DialogDescription>
    <ul class="columns">
      {#each custom.active as f (f.id)}
        <li>
          <label>
            <Checkbox checked={shown.has(f.id)} onCheckedChange={(on) => custom.setColumn(f.id, on === true)}>
              <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
            </Checkbox>
            {f.label}
          </label>
        </li>
      {/each}
    </ul>
    <div class="dialog-actions">
      <DialogClose>Fertig</DialogClose>
    </div>
  </DialogContent>
</Dialog>

<style>
  .columns {
    list-style: none;
    margin: 0 0 1rem;
    padding: 0;
    display: grid;
    gap: 0.5rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
</style>
