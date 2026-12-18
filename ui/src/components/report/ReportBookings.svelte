<script lang="ts">
  const UNIT_SHORT: Record<string, string> = { HUR: "h", DAY: "Tag", MON: "Mon.", H87: "Stk.", LS: "pausch." }
  import type { Booking } from "../../lib/api/generated/Booking"
  import { formatDate, formatMoney, formatNumber } from "../../lib/format"

  interface Props {
    bookings: Booking[]
  }

  const { bookings }: Props = $props()
  let sort = $state<{ by: "date" | "net"; dir: 1 | -1 }>({ by: "date", dir: 1 })

  const sorted = $derived(
    [...bookings].sort((a, b) =>
      sort.by === "date"
        ? sort.dir * (a.date.localeCompare(b.date) || a.invoiceNumber.localeCompare(b.invoiceNumber))
        : sort.dir * (Number(a.net) - Number(b.net)),
    ),
  )
  const toggle = (by: "date" | "net") => (sort = { by, dir: sort.by === by ? (sort.dir === 1 ? -1 : 1) : 1 })
  const ariaSort = (by: "date" | "net") => (sort.by === by ? (sort.dir === 1 ? "ascending" : "descending") : "none")
</script>

<table class="data" aria-label="Buchungen">
  <thead>
    <tr>
      <th aria-sort={ariaSort("date")}><button type="button" class="sort" onclick={() => toggle("date")}>Datum</button></th>
      <th>Rechnung</th>
      <th>Kunde</th>
      <th>Projekt</th>
      <th>Leistung</th>
      <th>Bezeichnung</th>
      <th class="num">Menge</th>
      <th class="num" aria-sort={ariaSort("net")}><button type="button" class="sort" onclick={() => toggle("net")}>Netto</button></th>
    </tr>
  </thead>
  <tbody>
    {#each sorted as b, i (`${b.invoiceId}-${b.kind}-${i}`)}
      <tr>
        <td class="nowrap">{formatDate(b.date)}</td>
        <td class="nowrap"><a href={`#/invoices/${b.invoiceId}`}>{b.invoiceNumber}</a>{#if b.kind === "deduction"} <span class="tag">Abzug</span>{/if}</td>
        <td>{b.customerName}</td>
        <td>{b.projectName ?? ""}</td>
        <td>{b.service}</td>
        <td class="title">{b.title}</td>
        <td class="num">{formatNumber(b.quantity)} {UNIT_SHORT[b.unitCode] ?? ""}</td>
        <td class="num">{formatMoney(b.net)}</td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }
  th,
  td {
    text-align: left;
    padding: 0.4rem 0.75rem 0.4rem 0;
    border-bottom: 1px solid var(--rule-soft);
    vertical-align: top;
  }
  th {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--quiet);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .title {
    white-space: pre-line;
  }
  .nowrap {
    white-space: nowrap;
  }
  .sort {
    all: unset;
    cursor: pointer;
  }
  .sort:focus-visible {
    outline: 2px solid var(--ink);
  }
  .tag {
    font-size: 0.75rem;
    color: var(--quiet);
  }
</style>
