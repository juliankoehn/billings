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
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { toApiError, useApi } from "../lib/api/client"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import type { CustomList } from "../lib/customList.svelte"
  import { formatDate, formatMoney, todayIso } from "../lib/format"
  import { isOverdue, invoiceKindLabel, isClaim } from "../lib/invoices"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"
  import CustomCells from "./custom/CustomCells.svelte"
  import CustomHeads from "./custom/CustomHeads.svelte"
  import PaidDialog from "./PaidDialog.svelte"
  import RLabel from "./RLabel.svelte"
  import StatusBadge from "./StatusBadge.svelte"

  interface Props {
    invoices: InvoiceSummary[]
    loaded: boolean
    label?: string
    empty?: string
    hideCustomer?: boolean
    unassignable?: boolean
    /** Eigene Spalten, Sortierung und Filter der Vorgangsliste. */
    custom?: CustomList
    onchanged: () => void
  }

  const { invoices, loaded, label = "Vorgänge", empty = "Noch keine Vorgänge.", hideCustomer = false, unassignable = false, custom, onchanged }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const today = todayIso()
  let cancelTarget = $state<InvoiceSummary | null>(null)
  let paidTarget = $state<InvoiceSummary | null>(null)
  let paidOpen = $state(false)

  const rank = (i: InvoiceSummary) => (i.status === "draft" ? 0 : isOverdue(i, today) ? 1 : i.status === "issued" ? 2 : 3)
  const ranked = $derived(
    invoices
      .slice()
      .sort((a, b) => rank(a) - rank(b) || (rank(a) === 2 ? a.dueDate.localeCompare(b.dueDate) : b.invoiceDate.localeCompare(a.invoiceDate))),
  )
  // Eine eigene Sortierspalte geht vor; bei gleichen Werten bleibt die Rangfolge.
  const sorted = $derived(custom ? custom.apply(ranked, (i) => i.id) : ranked)
  const rowLabel = (i: InvoiceSummary) => `${i.number ?? "Entwurf"} ${i.customerName}`

  async function act(inv: InvoiceSummary, action: unknown) {
    try {
      switch (action) {
        case "open":
          router.navigate(`#/invoices/${inv.id}`)
          break
        case "duplicate": {
          const copy = await api.invoicesDuplicate(inv.id)
          toast("Duplikat angelegt", { description: "Leistungszeitraum um einen Monat weitergesetzt." })
          router.navigate(`#/invoices/${copy.id}`)
          break
        }
        case "pdf":
          await api.invoicesOpenPdf(inv.id).catch((e) => toast("PDF konnte nicht geöffnet werden", { description: toApiError(e).message }))
          break
        case "save": {
          const target = await api.invoicesSavePdfAs(inv.id)
          if (target) toast("PDF gespeichert", { description: target })
          break
        }
        case "related":
          if (inv.relatedId) router.navigate(`#/invoices/${inv.relatedId}`)
          break
        case "unassign":
          await api.invoicesSetProject(inv.id, null)
          toast("Zuordnung gelöst")
          onchanged()
          break
        case "paid":
          paidTarget = inv
          paidOpen = true
          break
        case "cancel":
          cancelTarget = inv
          break
      }
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function confirmCancel(isOpen: boolean, returnValue: unknown) {
    if (isOpen) return
    const target = cancelTarget
    cancelTarget = null
    if (returnValue !== "confirm" || !target) return
    try {
      const storno = await api.invoicesCancel(target.id)
      toast(`Stornorechnung ${storno.number} erstellt`)
      onchanged()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<table class="data" aria-label={label}>
  <thead>
    <tr>
      <th>Nummer</th>
      {#if !hideCustomer}<th>Empfänger</th>{/if}
      <th>Datum</th>
      <th>Fällig</th>
      <th class="num">Betrag</th>
      <th>Status</th>
      {#if custom}<CustomHeads {custom} />{/if}
      <th><span class="sr-only">Aktionen</span></th>
    </tr>
  </thead>
  <tbody>
    {#each sorted as inv (inv.id)}
      <tr data-overdue={isOverdue(inv, today) ? "" : undefined}>
        <td>
          <a href={`#/invoices/${inv.id}`} class="label-link" aria-label={`${invoiceKindLabel[inv.kind]} ${inv.number ?? "Entwurf"} öffnen`}>
            <RLabel number={inv.number} overdue={isOverdue(inv, today)} cancelled={inv.status === "cancelled"} />
          </a>
        </td>
        {#if !hideCustomer}
          <td>
            {inv.customerName}
            {#if inv.kind === "cancellation" && inv.relatedNumber}<span class="muted">{` · Storno zu ${inv.relatedNumber}`}</span>
            {:else if inv.status === "cancelled" && inv.relatedNumber}<span class="muted">{` · storniert durch ${inv.relatedNumber}`}</span>{/if}
          </td>
        {/if}
        <td>{formatDate(inv.invoiceDate)}</td>
        <td>{inv.status === "paid" && inv.paidOn ? `bez. ${formatDate(inv.paidOn)}` : inv.status === "draft" ? "—" : formatDate(inv.dueDate)}</td>
        <td class="num amount-cell">{formatMoney(inv.grossTotal)}</td>
        <td>
          <StatusBadge status={inv.status} overdue={isOverdue(inv, today)} />
          {#if inv.dueRecurring}<span class="due">Fällig</span>{/if}
        </td>
        {#if custom}<CustomCells {custom} id={inv.id} />{/if}
        <td class="num">
          <Menu onAction={(value) => act(inv, value)}>
            <MenuTrigger aria-label={`Aktionen für ${rowLabel(inv)}`} class="row-menu"><MoreHorizontal aria-hidden="true" size={18} /></MenuTrigger>
            <MenuContent>
              <MenuItem value="open">Öffnen</MenuItem>
              {#if inv.kind === "invoice"}<MenuItem value="duplicate">Duplizieren</MenuItem>{/if}
              {#if inv.status !== "draft"}<MenuItem value="pdf">PDF öffnen</MenuItem>{/if}
              {#if inv.status !== "draft"}<MenuItem value="save">PDF speichern unter…</MenuItem>{/if}
              {#if inv.relatedId}<MenuItem value="related">{inv.kind === "cancellation" ? "Zur Originalrechnung" : "Zur Stornorechnung"}</MenuItem>{/if}
              {#if isClaim(inv.kind) && inv.status === "issued"}<MenuItem value="paid">Als bezahlt markieren</MenuItem>{/if}
              {#if isClaim(inv.kind) && (inv.status === "issued" || inv.status === "paid")}<MenuItem value="cancel">Stornieren</MenuItem>{/if}
              {#if unassignable && inv.projectId}<MenuItem value="unassign">Zuordnung lösen</MenuItem>{/if}
            </MenuContent>
          </Menu>
        </td>
      </tr>
    {:else}
      {#if loaded}
        <tr>
          <td colspan={(hideCustomer ? 6 : 7) + (custom?.columns.length ?? 0)} class="empty">
            {custom?.filters.length ? "Keine Vorgänge in diesem Filter." : empty}
          </td>
        </tr>
      {/if}
    {/each}
  </tbody>
</table>

<AlertDialog open={cancelTarget !== null} onOpenChange={(o, d) => confirmCancel(o, d.returnValue)}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>Rechnung {cancelTarget?.number} stornieren?</AlertDialogTitle>
    <AlertDialogDescription>Es wird eine Stornorechnung mit eigener Nummer erstellt und archiviert.</AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Erstellt eine Stornorechnung">Stornieren</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

{#if paidTarget}
  <PaidDialog
    bind:open={paidOpen}
    number={paidTarget.number}
    invoiceDate={paidTarget.invoiceDate}
    onconfirm={async (paidOn) => {
      await api.invoicesMarkPaid(paidTarget!.id, paidOn)
      toast(`${paidTarget!.number} als bezahlt markiert`)
      onchanged()
    }}
  />
{/if}

<style>
  .due {
    margin-left: 0.35rem;
    color: var(--alert);
    font-size: 0.85rem;
    font-weight: 600;
  }
  .label-link {
    display: inline-block;
  }
  .amount-cell {
    font-weight: 600;
  }
  tr[data-overdue] td {
    color: var(--alert);
    background: var(--alert-tint);
  }
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
  :global(.row-menu) {
    border-color: transparent;
    background: transparent;
  }
</style>
