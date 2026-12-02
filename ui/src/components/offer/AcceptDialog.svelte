<script lang="ts">
  import { Check } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import type { Offer } from "../../lib/api/generated/Offer"
  import { formatMoney } from "../../lib/format"

  interface Props {
    open: boolean
    offer: Offer
    onaccept: (acceptedOptional: string[]) => void
  }

  let { open = $bindable(), offer, onaccept }: Props = $props()
  const optional = $derived(offer.lines.filter((l) => l.kind === "item" && l.optional))
  let chosen = $state<string[]>([])

  $effect(() => {
    if (open) chosen = []
  })
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Angebot angenommen</DialogTitle>
    <DialogDescription>
      {optional.length ? "Welche optionalen Positionen wurden beauftragt?" : "Der Inhalt wird jetzt eingefroren und ist Grundlage für Auftragsbestätigung und Rechnung."}
    </DialogDescription>
    {#if optional.length}
      <ul class="options">
        {#each optional as l (l.id)}
          <li>
            <label>
              <Checkbox checked={chosen.includes(l.id)} onCheckedChange={(on) => (chosen = on === true ? [...chosen, l.id] : chosen.filter((c) => c !== l.id))}>
                <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
              </Checkbox>
              <span>{l.title}</span>
              <span class="num">{formatMoney(l.net)}</span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" onclick={() => onaccept(chosen.filter((c) => optional.some((l) => l.id === c)))}>Als angenommen markieren</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  .options {
    list-style: none;
    margin: 0 0 1rem;
    padding: 0;
  }
  label {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 0.75rem;
    align-items: center;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--rule-soft);
    cursor: pointer;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
</style>
