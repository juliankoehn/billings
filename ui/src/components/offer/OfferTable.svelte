<script lang="ts">
  import type { OfferSummary } from "../../lib/api/generated/OfferSummary"
  import type { CustomList } from "../../lib/customList.svelte"
  import { formatDate, formatMoney } from "../../lib/format"
  import CustomCells from "../custom/CustomCells.svelte"
  import CustomHeads from "../custom/CustomHeads.svelte"
  import { offerStateLabel } from "../../lib/offers"

  interface Props {
    offers: OfferSummary[]
    loaded: boolean
    label: string
    empty: string
    hideCustomer?: boolean
    /** Eigene Spalten, Sortierung und Filter der Angebotsliste. */
    custom?: CustomList
  }

  const { offers, loaded, label, empty, hideCustomer = false, custom }: Props = $props()
  const rows = $derived(custom ? custom.apply(offers, (o) => o.id) : offers)
</script>

<table class="data" aria-label={label}>
  <thead>
    <tr>
      <th>Nummer</th>
      {#if !hideCustomer}<th>Empfänger</th>{/if}
      <th>Titel</th>
      <th>Datum</th>
      <th>Gültig bis</th>
      <th class="num">Netto</th>
      <th>Status</th>
      {#if custom}<CustomHeads {custom} />{/if}
    </tr>
  </thead>
  <tbody>
    {#each rows as o (o.id)}
      <tr>
        <td><a href={`#/offers/${o.id}`}>{o.number ?? "Entwurf"}</a></td>
        {#if !hideCustomer}<td>{o.customerName}</td>{/if}
        <td>{o.title || "–"}</td>
        <td>{formatDate(o.offerDate)}</td>
        <td>{formatDate(o.validUntil)}</td>
        <td class="num">{formatMoney(o.netTotal)}</td>
        <td><span class="state" data-state={o.state}>{offerStateLabel[o.state]}</span></td>
        {#if custom}<CustomCells {custom} id={o.id} />{/if}
      </tr>
    {:else}
      {#if loaded}<tr><td colspan={(hideCustomer ? 6 : 7) + (custom?.columns.length ?? 0)} class="empty">{custom?.filters.length ? "Keine Angebote in diesem Filter." : empty}</td></tr>{/if}
    {/each}
  </tbody>
</table>

<style>
  .state {
    display: inline-block;
    padding: 0.1rem 0.45rem;
    border: 1px solid var(--rule);
    font-size: 0.78rem;
    font-weight: 600;
  }
  .state[data-state="accepted"],
  .state[data-state="billed"],
  .state[data-state="inBilling"],
  .state[data-state="partiallyBilled"] {
    border-color: var(--ink);
  }
  .state[data-state="expired"],
  .state[data-state="rejected"] {
    color: var(--alert);
    border-color: var(--alert);
  }
  .state[data-state="draft"] {
    color: var(--quiet);
  }
</style>
