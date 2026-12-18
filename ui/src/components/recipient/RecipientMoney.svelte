<script lang="ts">
  import type { InvoiceSummary } from "../../lib/api/generated/InvoiceSummary"
  import { todayIso } from "../../lib/format"
  import { count, overview } from "../../lib/invoices"
  import MoneyStrip from "../MoneyStrip.svelte"

  interface Props {
    invoices: InvoiceSummary[]
  }

  const { invoices }: Props = $props()
  const today = todayIso()
  const year = today.slice(0, 4)
  const o = $derived(overview(invoices, today))
  const billed = $derived(o.billedIn(year))
</script>

<MoneyStrip
  label="Kennzahlen"
  cells={[
    { label: "Offen", value: o.open.total, hint: count(o.open.count, "Rechnung", "Rechnungen") },
    {
      label: "Überfällig",
      value: o.overdue.total,
      alert: o.overdue.count > 0,
      hint: o.overdue.count ? `bis ${o.overdue.days} Tage` : "nichts überfällig",
    },
    { label: `Umsatz ${year}`, value: billed.total, hint: `${count(billed.count, "Rechnung", "Rechnungen")} brutto` },
    { label: "Entwürfe", value: String(o.drafts), money: false, hint: "noch ohne Nummer" },
  ]}
/>
