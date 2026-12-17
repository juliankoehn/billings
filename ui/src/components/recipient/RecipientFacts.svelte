<script lang="ts">
  import type { Customer } from "../../lib/api/generated/Customer"
  import { countries, taxModeLabels } from "../../lib/countries"
  import { isBillable } from "../../lib/people"

  interface Props {
    record: Customer
  }

  const { record }: Props = $props()
  const country = $derived(countries.find((c) => c.value === record.country)?.label ?? record.country)
  const hasAddress = $derived(Boolean(record.street || record.postalCode || record.city))
</script>

{#if hasAddress && isBillable(record)}
  <p class="address">
    {record.street}{record.street ? ", " : ""}{record.postalCode} {record.city}{#if record.country !== "DE"}, {country}{/if}
  </p>
{/if}
<dl class="facts">
  {#if isBillable(record)}
    <div><dt>Umsatzsteuer</dt><dd>{taxModeLabels[record.taxMode]}</dd></div>
    {#if record.vatId}<div><dt>USt-IdNr.</dt><dd>{record.vatId}</dd></div>{/if}
    {#if record.customerNumber}<div><dt>Kundennr.</dt><dd>{record.customerNumber}</dd></div>{/if}
    <div><dt>Zahlungsziel</dt><dd>{record.paymentDays === null ? "Standard" : `${record.paymentDays} Tage`}</dd></div>
  {/if}
  {#if record.email}<div><dt>E-Mail</dt><dd><a href={`mailto:${record.email}`}>{record.email}</a></dd></div>{/if}
  {#if record.phone}<div><dt>Telefon</dt><dd><a href={`tel:${record.phone}`}>{record.phone}</a></dd></div>{/if}
  {#if record.mobile}<div><dt>Mobil</dt><dd><a href={`tel:${record.mobile}`}>{record.mobile}</a></dd></div>{/if}
</dl>

<style>
  .address {
    margin: 0.35rem 0 0.9rem;
    font-size: 1.05rem;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 2rem;
    margin: 0;
  }
  .facts div {
    display: flex;
    flex-direction: column;
  }
  dt {
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--quiet);
  }
  dd {
    margin: 0;
    font-weight: 500;
  }
</style>
