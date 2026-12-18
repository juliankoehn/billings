<script lang="ts">
  import { useApi } from "../../lib/api/client"
  import type { CustomerSummary } from "../../lib/api/generated/CustomerSummary"
  import { formatDate, formatMoney } from "../../lib/format"
  import DetailCard from "./DetailCard.svelte"

  interface Props {
    customerId: string
    version: number
  }

  const { customerId, version }: Props = $props()
  const api = useApi()
  let summary = $state<CustomerSummary | null>(null)

  $effect(() => {
    void version
    void api.customersSummary(customerId).then((s) => (summary = s))
  })
</script>

<DetailCard card="overview" title="Übersicht">
  {#if summary}
    <dl class="figures">
      <div><dt>Umsatz dieses Jahr</dt><dd>{formatMoney(summary.revenueYear)}</dd><small>netto</small></div>
      <div data-alert={Number(summary.openAmount) > 0 ? "" : undefined}><dt>Offen</dt><dd>{formatMoney(summary.openAmount)}</dd><small>unbezahlte Rechnungen</small></div>
      <div>
        <dt>Letzte Rechnung</dt>
        {#if summary.lastInvoice}
          <dd><a href={`#/invoices/${summary.lastInvoice.id}`}>{summary.lastInvoice.number ?? "Rechnung"}</a></dd>
          <small>{formatDate(summary.lastInvoice.invoiceDate)} · {formatMoney(summary.lastInvoice.gross)}</small>
        {:else}
          <dd>–</dd>
        {/if}
      </div>
      <div><dt>Offene Angebote</dt><dd>{summary.openOffers}</dd>{#if summary.openOffers}<small>{formatMoney(summary.openOffersAmount)}</small>{/if}</div>
    </dl>
  {/if}
</DetailCard>

<style>
  .figures {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.9rem 1rem;
    margin: 0;
  }
  .figures div {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  dt {
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--quiet);
  }
  dd {
    margin: 0.1rem 0 0;
    font-size: 1.1rem;
    font-weight: 700;
  }
  [data-alert] dd {
    color: var(--alert);
  }
  small {
    color: var(--quiet);
    font-size: 0.78rem;
  }
</style>
