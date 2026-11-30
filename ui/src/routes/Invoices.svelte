<script lang="ts">
  import { MoreHorizontal } from "@lucide/svelte"
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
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
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import StatusBadge from "../components/StatusBadge.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import { formatDate, formatMoney, todayIso } from "../lib/format"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  type Filter = "all" | "draft" | "issued" | "paid"

  const api = useApi()
  const router = useRouter()
  let invoices = $state<InvoiceSummary[]>([])
  let customers = $state<Customer[]>([])
  let filter = $state<Filter>("all")
  let newCustomer = $state<string | null>(null)
  let cancelTarget = $state<InvoiceSummary | null>(null)
  let loaded = $state(false)
  const today = todayIso()

  async function reload() {
    invoices = await api.invoicesList()
    loaded = true
  }

  onMount(async () => {
    customers = await api.customersList()
    await reload()
  })

  const visible = $derived(filter === "all" ? invoices : invoices.filter((i) => i.status === filter))
  const label = (i: InvoiceSummary) => `${i.number ?? "Entwurf"} ${i.customerName}`

  async function createDraft() {
    if (!newCustomer) return
    const draft = await api.invoicesCreateDraft(newCustomer)
    router.navigate(`#/invoices/${draft.id}`)
  }

  async function act(inv: InvoiceSummary, action: unknown) {
    try {
      switch (action) {
        case "open":
          router.navigate(`#/invoices/${inv.id}`)
          break
        case "duplicate": {
          const copy = await api.invoicesDuplicate(inv.id)
          toast("Duplikat angelegt")
          router.navigate(`#/invoices/${copy.id}`)
          break
        }
        case "pdf":
          await api.invoicesOpenPdf(inv.id)
          break
        case "paid":
          await api.invoicesMarkPaid(inv.id, today)
          toast(`${inv.number} als bezahlt markiert`)
          await reload()
          break
        case "cancel":
          cancelTarget = inv
          break
      }
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function confirmCancel(open: boolean, returnValue: unknown) {
    if (open) return
    const target = cancelTarget
    cancelTarget = null
    if (returnValue !== "confirm" || !target) return
    try {
      const storno = await api.invoicesCancel(target.id)
      toast(`Stornorechnung ${storno.number} erstellt`)
      await reload()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<header class="page-header">
  <h1>Rechnungen</h1>
  <Dialog>
    <DialogTrigger data-variant="solid">Neue Rechnung</DialogTrigger>
    <DialogBackdrop />
    <DialogContent>
      <DialogTitle>Neue Rechnung</DialogTitle>
      {#if customers.length}
        <DialogDescription>Für welchen Kunden?</DialogDescription>
        <Field>
          <FieldLabel>Kunde</FieldLabel>
          <Select bind:value={newCustomer} placeholder="Kunde wählen" items={customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName }))}>
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              {#each customers as c (c.id)}<SelectItem value={c.id}>{c.companyName || c.contactName}</SelectItem>{/each}
            </SelectContent>
          </Select>
        </Field>
        <div class="dialog-actions">
          <DialogClose>Abbrechen</DialogClose>
          <Button data-variant="solid" disabled={!newCustomer} onclick={createDraft}>Entwurf anlegen</Button>
        </div>
      {:else}
        <DialogDescription>Lege zuerst einen Kunden an.</DialogDescription>
        <div class="dialog-actions">
          <DialogClose>Schließen</DialogClose>
          <a class="button-link" href="#/customers/new">Neuer Kunde</a>
        </div>
      {/if}
    </DialogContent>
  </Dialog>
</header>

<SegmentedControl aria-label="Rechnungen filtern" bind:value={filter as string | null} class="filter">
  <SegmentedControlIndicator />
  <SegmentedControlItem value="all">Alle</SegmentedControlItem>
  <SegmentedControlItem value="draft">Entwürfe</SegmentedControlItem>
  <SegmentedControlItem value="issued">Offen</SegmentedControlItem>
  <SegmentedControlItem value="paid">Bezahlt</SegmentedControlItem>
</SegmentedControl>

<table class="data" aria-label="Rechnungen">
  <thead>
    <tr>
      <th>Nr.</th>
      <th>Kunde</th>
      <th>Datum</th>
      <th class="num">Betrag</th>
      <th>Status</th>
      <th><span class="sr-only">Aktionen</span></th>
    </tr>
  </thead>
  <tbody>
    {#each visible as inv (inv.id)}
      <tr>
        <td><a href={`#/invoices/${inv.id}`}>{inv.number ?? "Entwurf"}</a></td>
        <td>{inv.customerName}</td>
        <td>{formatDate(inv.invoiceDate)}</td>
        <td class="num">{formatMoney(inv.grossTotal)}</td>
        <td><StatusBadge status={inv.status} overdue={inv.dueDate < today} /></td>
        <td class="num">
          <Menu onAction={(value) => act(inv, value)}>
            <MenuTrigger aria-label={`Aktionen für ${label(inv)}`}><MoreHorizontal aria-hidden="true" size={16} /></MenuTrigger>
            <MenuContent>
              <MenuItem value="open">Öffnen</MenuItem>
              {#if inv.kind === "invoice"}<MenuItem value="duplicate">Duplizieren</MenuItem>{/if}
              {#if inv.status !== "draft"}<MenuItem value="pdf">PDF öffnen</MenuItem>{/if}
              {#if inv.status === "issued"}<MenuItem value="paid">Als bezahlt markieren</MenuItem>{/if}
              {#if inv.kind === "invoice" && (inv.status === "issued" || inv.status === "paid")}<MenuItem value="cancel">Stornieren</MenuItem>{/if}
            </MenuContent>
          </Menu>
        </td>
      </tr>
    {:else}
      {#if loaded}<tr><td colspan="6" class="muted">Noch keine Rechnungen.</td></tr>{/if}
    {/each}
  </tbody>
</table>

<AlertDialog open={cancelTarget !== null} onOpenChange={(open, d) => confirmCancel(open, d.returnValue)}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>Rechnung {cancelTarget?.number} stornieren?</AlertDialogTitle>
    <AlertDialogDescription>Es wird eine Stornorechnung mit eigener Nummer erstellt und archiviert.</AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-agent-confirm="Erstellt eine Stornorechnung">Stornieren</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  :global(.filter) {
    margin-bottom: 1rem;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
