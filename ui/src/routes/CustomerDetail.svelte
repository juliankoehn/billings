<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import CustomerDialog from "../components/CustomerDialog.svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import ProjectCards from "../components/project/ProjectCards.svelte"
  import OfferList from "../components/offer/OfferList.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import { countries, taxModeLabels } from "../lib/countries"
  import { todayIso } from "../lib/format"
  import { count, overview } from "../lib/invoices"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const today = todayIso()
  const year = today.slice(0, 4)
  let customer = $state<Customer | null>(null)
  let invoices = $state<InvoiceSummary[]>([])
  let loaded = $state(false)
  let editOpen = $state(false)

  async function reload() {
    const [c, all] = await Promise.all([api.customersGet(id), api.invoicesList()])
    customer = c
    invoices = all.filter((i) => i.customerId === id)
    loaded = true
  }

  onMount(reload)

  const name = $derived(customer ? customer.companyName || customer.contactName : "")
  const o = $derived(overview(invoices, today))
  const billed = $derived(o.billedIn(year))
  const country = $derived(countries.find((c) => c.value === customer?.country)?.label ?? customer?.country)
  const lastInvoice = $derived(invoices.filter((i) => i.status !== "draft").sort((a, b) => b.invoiceDate.localeCompare(a.invoiceDate))[0])

  async function newInvoice() {
    try {
      const draft = await api.invoicesCreateDraft(id)
      router.navigate(`#/invoices/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function duplicateLast() {
    if (!lastInvoice) return
    const copy = await api.invoicesDuplicate(lastInvoice.id)
    toast("Duplikat angelegt", { description: "Leistungszeitraum um einen Monat weitergesetzt." })
    router.navigate(`#/invoices/${copy.id}`)
  }
</script>

{#if customer}
  <nav class="crumbs" aria-label="Pfad"><a href="#/customers">Kunden</a> / <span>{name}</span></nav>
  <header class="page-header head">
    <div>
      <h1>{name}</h1>
      <p class="address">
        {#if customer.companyName && customer.contactName}{customer.contactName}{" · "}{/if}{customer.street}, {customer.postalCode} {customer.city}{#if customer.country !== "DE"}, {country}{/if}
      </p>
      <dl class="facts">
        <div><dt>Umsatzsteuer</dt><dd>{taxModeLabels[customer.taxMode]}</dd></div>
        {#if customer.vatId}<div><dt>USt-IdNr.</dt><dd>{customer.vatId}</dd></div>{/if}
        {#if customer.customerNumber}<div><dt>Kundennr.</dt><dd>{customer.customerNumber}</dd></div>{/if}
        <div><dt>Zahlungsziel</dt><dd>{customer.paymentDays === null ? "Standard" : `${customer.paymentDays} Tage`}</dd></div>
        {#if customer.email}<div><dt>E-Mail</dt><dd><a href={`mailto:${customer.email}`}>{customer.email}</a></dd></div>{/if}
      </dl>
    </div>
    <div class="actions">
      <Button onclick={() => (editOpen = true)}>Bearbeiten</Button>
      {#if lastInvoice}<Button onclick={duplicateLast}>Letzte duplizieren</Button>{/if}
      <Button data-variant="solid" onclick={newInvoice}>Neue Rechnung</Button>
    </div>
  </header>

  <MoneyStrip
    label="Kundenübersicht"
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

  {#if customer.note}<p class="note"><span class="label-caps">Notiz</span> {customer.note}</p>{/if}

  <ProjectCards customerId={id} />
  <OfferList customerId={id} />

  <h2 class="section">Vorgänge</h2>
  <InvoiceTable {invoices} {loaded} hideCustomer label={`Vorgänge von ${name}`} empty="Für diesen Kunden gibt es noch keine Vorgänge." onchanged={reload} />

  <CustomerDialog bind:open={editOpen} {id} onsaved={reload} ondeleted={() => router.navigate("#/customers")} />
{/if}

<style>
  .crumbs {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-bottom: 0.6rem;
  }
  .crumbs a {
    color: var(--quiet);
  }
  .head {
    align-items: flex-start;
    margin-bottom: 1.75rem;
  }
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
  .note {
    margin: -1rem 0 2rem;
    max-width: 70ch;
  }
  .section {
    font-size: 1.15rem;
    margin: 0 0 0.75rem;
  }
</style>
