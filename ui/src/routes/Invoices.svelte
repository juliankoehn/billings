<script lang="ts">
  import DocumentsSwitch from "../components/DocumentsSwitch.svelte"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { onMount } from "svelte"
  import { generateDue } from "../lib/recurring"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import { useApi } from "../lib/api/client"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import { CustomList } from "../lib/customList.svelte"
  import { todayIso } from "../lib/format"
  import { count, overview, isClaim } from "../lib/invoices"

  type Filter = "all" | "draft" | "issued" | "paid" | "cancellation"

  const api = useApi()
  let invoices = $state<InvoiceSummary[]>([])
  let filter = $state<Filter>("all")
  let loaded = $state(false)
  const today = todayIso()
  const monthName = new Intl.DateTimeFormat("de-DE", { month: "long" }).format(new Date())

  const custom = new CustomList(api, "invoices")

  async function reload() {
    // Erst fällige Entwürfe anlegen, damit sie in der Liste stehen.
    await generateDue(api)
    invoices = await api.invoicesList()
    loaded = true
  }

  onMount(() => {
    void custom.load()
    void reload()
  })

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
  <a class="recurring" href="#/recurring">Wiederkehrend</a>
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

{#if custom.active.length}
  <div class="list-tools"><ColumnPicker {custom} /><CustomFilters {custom} /></div>
{/if}

<InvoiceTable
  invoices={visible}
  {loaded}
  {custom}
  onchanged={reload}
  empty={filter === "all" ? "Noch keine Vorgänge. Lege oben rechts mit „Neue Rechnung“ die erste Rechnung an." : "Keine Vorgänge in diesem Filter."}
/>

<style>
  .recurring {
    color: inherit;
    font-weight: 600;
  }
  .toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
  }
</style>
