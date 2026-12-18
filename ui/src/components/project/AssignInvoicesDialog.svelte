<script lang="ts">
  import { Check } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { InvoiceSummary } from "../../lib/api/generated/InvoiceSummary"
  import type { Project } from "../../lib/api/generated/Project"
  import { formatDate, formatMoney } from "../../lib/format"
  import { toast } from "../../lib/toast"

  interface Props {
    open: boolean
    project: Project
    onassigned: () => void
  }

  let { open = $bindable(), project, onassigned }: Props = $props()
  const api = useApi()
  let candidates = $state<InvoiceSummary[]>([])
  let chosen = $state<string[]>([])
  let busy = $state(false)

  $effect(() => {
    if (!open) return
    chosen = []
    void api.invoicesList().then((all) => {
      candidates = all.filter((i) => i.customerId === project.customerId && !i.projectId && i.kind === "invoice")
    })
  })

  function toggle(id: string, on: boolean) {
    chosen = on ? [...chosen, id] : chosen.filter((c) => c !== id)
  }

  async function assign() {
    busy = true
    try {
      for (const id of chosen) await api.invoicesSetProject(id, project.id)
      toast(chosen.length === 1 ? "Rechnung zugeordnet" : `${chosen.length} Rechnungen zugeordnet`)
      open = false
      onassigned()
    } catch (e) {
      toast("Zuordnen fehlgeschlagen", { description: toApiError(e).message })
    } finally {
      busy = false
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Rechnungen zuordnen</DialogTitle>
    <DialogDescription>Rechnungen von {project.customerName} ohne Projekt. PDF und E-Rechnung bleiben unverändert.</DialogDescription>
    {#if candidates.length}
      <ul class="list">
        {#each candidates as inv (inv.id)}
          <li>
            <label>
              <Checkbox checked={chosen.includes(inv.id)} onCheckedChange={(on) => toggle(inv.id, on === true)}>
                <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
              </Checkbox>
              <span class="num-id">{inv.number ?? "Entwurf"}</span>
              <span>{formatDate(inv.invoiceDate)}</span>
              <span class="amount">{formatMoney(inv.grossTotal)}</span>
            </label>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">Keine Rechnungen ohne Projekt für diesen Empfänger.</p>
    {/if}
    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" disabled={busy || !chosen.length} onclick={assign}>Zuordnen</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  .list {
    list-style: none;
    margin: 0 0 1rem;
    padding: 0;
    max-height: 50vh;
    overflow-y: auto;
  }
  label {
    display: grid;
    grid-template-columns: auto 7rem 6rem 1fr;
    align-items: center;
    gap: 0.75rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--rule-soft);
    cursor: pointer;
  }
  .num-id {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .amount {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .empty {
    color: var(--quiet);
  }
</style>
