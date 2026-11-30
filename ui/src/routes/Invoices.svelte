<script lang="ts">
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { onMount } from "svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import { useApi } from "../lib/api/client"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import { todayIso } from "../lib/format"
  import { count, overview } from "../lib/invoices"

  type Filter = "all" | "draft" | "issued" | "paid"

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
  const visible = $derived(filter === "all" ? invoices : invoices.filter((i) => i.status === filter))
</script>

<header class="page-header">
  <h1>Rechnungen</h1>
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
  <SegmentedControl aria-label="Rechnungen filtern" bind:value={filter as string | null}>
    <SegmentedControlIndicator />
    <SegmentedControlItem value="all">Alle</SegmentedControlItem>
    <SegmentedControlItem value="draft">Entwürfe</SegmentedControlItem>
    <SegmentedControlItem value="issued">Offen</SegmentedControlItem>
    <SegmentedControlItem value="paid">Bezahlt</SegmentedControlItem>
  </SegmentedControl>
</div>

<InvoiceTable
  invoices={visible}
  {loaded}
  onchanged={reload}
  empty={filter === "all" ? "Noch keine Rechnungen. Lege oben rechts mit „Neue Rechnung“ die erste an." : "Keine Rechnungen in diesem Filter."}
/>

<style>
  .toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
  }
</style>
