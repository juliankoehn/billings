<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import {
    Dialog,
    DialogBackdrop,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogTitle,
    DialogTrigger,
  } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import { useRouter } from "../lib/router.svelte"

  const api = useApi()
  const router = useRouter()
  let open = $state(false)
  let customers = $state<Customer[]>([])
  let customerId = $state<string | null>(null)

  async function onOpenChange(next: boolean) {
    open = next
    if (next) {
      customers = await api.customersList()
      customerId = customers.length === 1 ? customers[0].id : null
    }
  }

  async function create() {
    if (!customerId) return
    const draft = await api.invoicesCreateDraft(customerId)
    open = false
    router.navigate(`#/invoices/${draft.id}`)
  }
</script>

<Dialog {open} {onOpenChange}>
  <DialogTrigger class="new-invoice">Neue Rechnung</DialogTrigger>
  <DialogBackdrop />
  <DialogContent>
    <DialogTitle>Neue Rechnung</DialogTitle>
    {#if customers.length}
      <DialogDescription>Für welchen Kunden? Das Datum ist heute, der Leistungszeitraum der Vormonat.</DialogDescription>
      <Field>
        <FieldLabel>Kunde</FieldLabel>
        <Select bind:value={customerId} placeholder="Kunde wählen" items={customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName }))}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each customers as c (c.id)}<SelectItem value={c.id}>{c.companyName || c.contactName}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <div class="dialog-actions">
        <DialogClose>Abbrechen</DialogClose>
        <Button data-variant="solid" disabled={!customerId} onclick={create}>Entwurf anlegen</Button>
      </div>
    {:else}
      <DialogDescription>Lege zuerst einen Kunden an.</DialogDescription>
      <div class="dialog-actions">
        <DialogClose>Schließen</DialogClose>
        <a class="button-link" href="#/customers/new" onclick={() => (open = false)}>Neuer Kunde</a>
      </div>
    {/if}
  </DialogContent>
</Dialog>
