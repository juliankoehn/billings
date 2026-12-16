<script lang="ts">
  import type { ReportGroup } from "../../lib/api/generated/ReportGroup"
  import { formatMoney, formatNumber } from "../../lib/format"

  interface Props {
    groups: ReportGroup[]
  }

  const { groups }: Props = $props()
</script>

<table class="data" aria-label="Gruppen">
  <thead>
    <tr><th>Name</th><th class="num">Netto</th><th class="num">Stunden</th><th class="num">Anteil</th><th class="num">Anzahl</th></tr>
  </thead>
  <tbody>
    {#each groups as g (g.key)}
      <tr>
        <td>{g.label}</td>
        <td class="num">{formatMoney(g.net)}</td>
        <td class="num">{formatNumber(g.hours)}</td>
        <td class="num">{formatNumber(g.share)} %</td>
        <td class="num">{g.invoices}</td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 0.45rem 0.75rem 0.45rem 0;
    border-bottom: 1px solid var(--rule-soft);
  }
  th {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--quiet);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
