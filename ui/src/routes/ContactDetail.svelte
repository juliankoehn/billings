<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import AddressBookLink from "../components/AddressBookLink.svelte"
  import CrmHeader from "../components/crm/CrmHeader.svelte"
  import Timeline from "../components/crm/Timeline.svelte"
  import CustomFieldsSection from "../components/custom/CustomFieldsSection.svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import OfferList from "../components/offer/OfferList.svelte"
  import PersonDialog from "../components/PersonDialog.svelte"
  import ProjectCards from "../components/project/ProjectCards.svelte"
  import InvoiceActions from "../components/recipient/InvoiceActions.svelte"
  import RecipientFacts from "../components/recipient/RecipientFacts.svelte"
  import RecipientMoney from "../components/recipient/RecipientMoney.svelte"
  import { useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import type { LinkInfo } from "../lib/api/generated/LinkInfo"
  import { contactSource } from "../lib/contacts"
  import { isBillable } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let person = $state<Customer | null>(null)
  let company = $state<Customer | null>(null)
  let invoices = $state<InvoiceSummary[]>([])
  let loaded = $state(false)
  let editOpen = $state(false)
  let link = $state<LinkInfo | null>(null)
  let source = $state<ContactSourceInfo | null>(null)
  let fields = $state<CustomField[]>([])
  let values = $state<CustomValues>({})
  let version = $state(0)

  async function loadCustom() {
    const [f, v] = await Promise.all([api.customFields("person"), api.customValues("person", id)])
    fields = f
    values = v
  }

  async function reload() {
    const [p, all, l, src] = await Promise.all([
      api.customersGet(id),
      api.invoicesList(),
      api.contactsLinkOf(id),
      contactSource(api),
    ])
    company = p.companyId ? await api.customersGet(p.companyId) : null
    if (person) version++
    person = p
    void loadCustom()
    link = l
    source = src
    invoices = all.filter((i) => i.customerId === id)
    loaded = true
  }

  onMount(reload)

  const billable = $derived(person !== null && isBillable(person))

  function changed(c: Customer) {
    person = c
    version++
  }
</script>

{#if person}
  <nav class="crumbs" aria-label="Pfad"><a href="#/contacts">Kontakte</a> / <span>{person.contactName}</span></nav>
  <header class="page-header head">
    <div>
      <h1>{person.contactName}</h1>
      {#if company || person.position}
        <p class="role">
          {person.position}{#if company && person.position}{" · "}{/if}{#if company}<a href={`#/companies/${company.id}`}>{company.companyName}</a>{/if}
        </p>
      {/if}
      <CrmHeader record={person} onchanged={changed} />
      {#if link}<p class="linked"><span class="label-caps">Mit Adressbuch verknüpft</span></p>{/if}
    </div>
    <div class="actions">
      <Button onclick={() => (editOpen = true)}>Bearbeiten</Button>
      <AddressBookLink {id} {link} {source} onchanged={reload} />
      {#if billable}<InvoiceActions recipientId={id} {invoices} />{/if}
    </div>
  </header>

  <div class="columns">
    <div class="master">
      <RecipientFacts record={person} />
      {#if person.note}<p class="note"><span class="label-caps">Notiz</span> {person.note}</p>{/if}
      <CustomFieldsSection model="person" {fields} {values} readonly errors={{}} existing />
    </div>
    <Timeline customerId={id} includeContacts={false} {version} />
  </div>

  {#if billable}
    <RecipientMoney {invoices} />
    <ProjectCards customerId={id} />
    <OfferList customerId={id} />
    <h2 class="section">Rechnungen</h2>
    <InvoiceTable {invoices} {loaded} hideCustomer label={`Rechnungen von ${person.contactName}`} empty="Für diesen Kontakt gibt es noch keine Rechnungen." onchanged={reload} />
  {/if}

  <PersonDialog bind:open={editOpen} {id} onsaved={reload} ondeleted={() => router.navigate("#/contacts")} />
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
  .role {
    margin: 0.35rem 0 0.6rem;
    font-size: 1.05rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .note {
    margin: 0;
    max-width: 70ch;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
    gap: 2.5rem;
    align-items: start;
    margin-bottom: 2.5rem;
  }
  @media (max-width: 900px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }
  .master {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    min-width: 0;
  }
  .section {
    font-size: 1.15rem;
    margin: 0 0 0.75rem;
  }
</style>
