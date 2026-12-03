<script lang="ts">
  import type { Offer } from "../../lib/api/generated/Offer"
  import { formatDate, formatMoney, formatNumber } from "../../lib/format"
  import { invoiceKindLabel } from "../../lib/invoices"
  import StatusBadge from "../StatusBadge.svelte"

  interface Props {
    offer: Offer
  }

  let { offer }: Props = $props()
</script>

<section class="billing" aria-labelledby="billing-title">
  <h2 id="billing-title">Abrechnung</h2>
  {#if offer.billingMode === "positions"}
    <table aria-label="Abrechnungsstand">
      <thead>
        <tr><th>Position</th><th class="num">Angeboten</th><th class="num">Abgerechnet</th><th class="num">Offen</th></tr>
      </thead>
      <tbody>
        {#each offer.billing as b (b.offerLineId)}
          <tr data-over={b.over || undefined}>
            <td>{b.title}</td>
            <td class="num">{formatNumber(b.offered)}</td>
            <td class="num">{formatNumber(b.billed)}</td>
            <td class="num">{formatNumber(b.open)}{#if b.over}<span class="over"> Mehrmenge</span>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if offer.remainingNet !== null}
    <p class="remaining">Noch nicht in Abschlägen: {formatMoney(offer.remainingNet)}</p>
  {/if}
  <ul>
    {#each offer.invoices as inv (inv.id)}
      <li data-status={inv.status}>
        <a href={`#/invoices/${inv.id}`}>{inv.number ? `${invoiceKindLabel[inv.kind]} ${inv.number}` : `${invoiceKindLabel[inv.kind]}sentwurf`}</a>
        <span>{formatDate(inv.invoiceDate)}</span>
        <span class="num">{formatMoney(inv.netTotal)} netto</span>
        <StatusBadge status={inv.status} />
      </li>
    {/each}
  </ul>
</section>

<style>
  .billing {
    margin-bottom: 1.25rem;
  }
  h2 {
    font-size: 1rem;
    margin: 0 0 0.4rem;
  }
  table {
    border-collapse: collapse;
    margin-bottom: 0.75rem;
    min-width: 28rem;
  }
  th,
  td {
    text-align: left;
    padding: 0.3rem 0.75rem 0.3rem 0;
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
  .over {
    color: var(--alert);
    font-weight: 600;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.35rem;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
  .remaining {
    margin: 0 0 0.5rem;
    font-weight: 600;
  }
  li[data-status="cancelled"] a {
    text-decoration: line-through;
  }
</style>
