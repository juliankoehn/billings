<script lang="ts">
  import DocumentsSwitch from "../components/DocumentsSwitch.svelte"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { onMount } from "svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import { useApi } from "../lib/api/client"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import { todayIso } from "../lib/format"
  import { count, overview, isClaim } from "../lib/invoices"

  type Filter = "all" | "draft" | "issued" | "paid" | "cancellation"

  const api = useApi()
  let invoices = $state<InvoiceSummary[]>([])
  let filter = $state<Filter>("all")
  let loaded = $state(false)
  const today = todayIso()
  const monthName = new Intl.DateTimeFormat("de-DE", { month: "long" }).format(new Date())

  async function reload() {
    invoices = await api.invoicesList()
    loaded = true
  }

  onMount(reload)

  const o = $derived(overview(invoices, today))
  const paid = $derived(o.paidIn(today.slice(0, 7)))
  const visible = $derived(
    filter === "all"
      ? invoices
      : filter === "cancellation"
        ? invoices.filter((i) => i.kind === "cancellation")
        : invoices.filter((i) => i.status === filter && isClaim(i.kind)),
  )
</script>

<header class="page-header">
  <h1>Vorgänge</h1>
</header>

<MoneyStrip
  label="Übersicht"
  cells={[
    { label: "Offen", value: o.open.total, hint: count(o.open.count, "Rechnung", "Rechnungen") },
    {
      label: "Überfällig",
      value: o.overdue.total,
      alert: o.overdue.count > 0,
      hint: o.overdue.count ? `${count(o.overdue.count, "Rechnung", "Rechnungen")} · bis ${o.overdue.days} Tage` : "nichts überfällig",
    },
    { label: `Bezahlt im ${monthName}`, value: paid.total, hint: count(paid.count, "Rechnung", "Rechnungen") },
    { label: "Entwürfe", value: String(o.drafts), money: false, hint: "noch ohne Nummer" },
  ]}
/>

<div class="toolbar">
  <DocumentsSwitch current="invoices" />
  <SegmentedControl aria-label="Vorgänge filtern" bind:value={filter as string | null}>
    <SegmentedControlIndicator />
    <SegmentedControlItem value="all">Alle</SegmentedControlItem>
    <SegmentedControlItem value="draft">Entwürfe</SegmentedControlItem>
    <SegmentedControlItem value="issued">Offen</SegmentedControlItem>
    <SegmentedControlItem value="paid">Bezahlt</SegmentedControlItem>
    <SegmentedControlItem value="cancellation">Stornos</SegmentedControlItem>
  </SegmentedControl>
</div>

<InvoiceTable
  invoices={visible}
  {loaded}
  onchanged={reload}
  empty={filter === "all" ? "Noch keine Vorgänge. Lege oben rechts mit „Neue Rechnung“ die erste Rechnung an." : "Keine Vorgänge in diesem Filter."}
/>

<style>
  .toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
  }
</style>
