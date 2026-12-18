<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/svelte/tabs"
  import { onMount } from "svelte"
  import AddressBookLink from "../components/AddressBookLink.svelte"
  import CrmHeader from "../components/crm/CrmHeader.svelte"
  import Timeline from "../components/crm/Timeline.svelte"
  import CustomFieldsSection from "../components/custom/CustomFieldsSection.svelte"
  import CompanyDialog from "../components/CompanyDialog.svelte"
  import ContactPickerDialog from "../components/ContactPickerDialog.svelte"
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
  import { nameOf } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let company = $state<Customer | null>(null)
  let contacts = $state<Customer[]>([])
  let invoices = $state<InvoiceSummary[]>([])
  let loaded = $state(false)
  let editOpen = $state(false)
  let personOpen = $state(false)
  let pickerOpen = $state(false)
  let link = $state<LinkInfo | null>(null)
  let source = $state<ContactSourceInfo | null>(null)
  let tab = $state("overview")
  let fields = $state<CustomField[]>([])
  let values = $state<CustomValues>({})
  let version = $state(0)

  async function loadCustom() {
    const [f, v] = await Promise.all([api.customFields("company"), api.customValues("company", id)])
    fields = f
    values = v
  }

  async function reload() {
    const [c, people, all, l, src] = await Promise.all([
      api.customersGet(id),
      api.customersContactsOf(id),
      api.invoicesList(),
      api.contactsLinkOf(id),
      contactSource(api),
    ])
    if (company) version++
    company = c
    void loadCustom()
    contacts = people
    link = l
    source = src
    invoices = all.filter((i) => i.customerId === id)
    loaded = true
  }

  onMount(reload)

  const people = $derived(new Map(contacts.map((p) => [p.id, { name: nameOf(p), href: `#/contacts/${p.id}` }])))

  function changed(c: Customer) {
    company = c
    version++
  }
</script>

{#if company}
  <nav class="crumbs" aria-label="Pfad"><a href="#/companies">Firmen</a> / <span>{company.companyName}</span></nav>
  <header class="page-header head">
    <div>
      <h1>{company.companyName}</h1>
      <CrmHeader record={company} onchanged={changed} />
      {#if link}<p class="linked"><span class="label-caps">Mit Adressbuch verknüpft</span></p>{/if}
    </div>
    <div class="actions">
      <Button onclick={() => (editOpen = true)}>Bearbeiten</Button>
      <AddressBookLink {id} {link} {source} onchanged={reload} />
      <InvoiceActions recipientId={id} {invoices} />
    </div>
  </header>

  <div class="columns">
    <div class="master">
      <RecipientFacts record={company} />
      <CustomFieldsSection model="company" {fields} {values} readonly errors={{}} existing />
    </div>
    <Timeline customerId={id} includeContacts {people} {version} />
  </div>

  <div class="sections">
  <Tabs bind:value={tab}>
    <TabsList aria-label="Bereiche der Firma">
      <TabsTab value="overview">Übersicht</TabsTab>
      <TabsTab value="contacts">Kontakte</TabsTab>
      <TabsTab value="invoices">Rechnungen</TabsTab>
      <TabsTab value="offers">Angebote</TabsTab>
      <TabsTab value="projects">Projekte</TabsTab>
    </TabsList>

    <TabsPanel value="overview">
      <RecipientMoney {invoices} />
      {#if company.note}<p class="note"><span class="label-caps">Notiz</span> {company.note}</p>{/if}
    </TabsPanel>

    <TabsPanel value="contacts">
      <div class="tab-actions">
        <Button data-variant="solid" onclick={() => (personOpen = true)}>Kontakt hinzufügen</Button>
        {#if source}<Button onclick={() => (pickerOpen = true)}>Aus Adressbuch übernehmen</Button>{/if}
      </div>
      <table class="data" aria-label={`Kontakte von ${company.companyName}`}>
        <thead>
          <tr><th>Name</th><th>Position</th><th>E-Mail</th><th>Telefon</th></tr>
        </thead>
        <tbody>
          {#each contacts as p (p.id)}
            <tr>
              <td><a href={`#/contacts/${p.id}`}>{p.contactName}</a></td>
              <td>{p.position}</td>
              <td>{#if p.email}<a class="plain" href={`mailto:${p.email}`}>{p.email}</a>{/if}</td>
              <td>{p.phone || p.mobile}</td>
            </tr>
          {:else}
            <tr><td colspan="4" class="empty">Noch keine Kontakte bei dieser Firma.</td></tr>
          {/each}
        </tbody>
      </table>
    </TabsPanel>

    <TabsPanel value="invoices">
      <InvoiceTable {invoices} {loaded} hideCustomer label={`Rechnungen von ${company.companyName}`} empty="Für diese Firma gibt es noch keine Rechnungen." onchanged={reload} />
    </TabsPanel>

    <TabsPanel value="offers">
      <OfferList customerId={id} />
    </TabsPanel>

    <TabsPanel value="projects">
      <ProjectCards customerId={id} />
    </TabsPanel>
  </Tabs>
  </div>

  <PersonDialog bind:open={personOpen} id={null} companyId={id} onsaved={reload} />
  {#if source}<ContactPickerDialog bind:open={pickerOpen} {source} companyId={id} ondone={reload} />{/if}
  <CompanyDialog bind:open={editOpen} {id} onsaved={reload} ondeleted={() => router.navigate("#/companies")} />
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
  .actions,
  .tab-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .sections :global([role="tabpanel"]) {
    padding-top: 1.25rem;
  }
  .tab-actions {
    margin: 0 0 1rem;
  }
  .note {
    margin: 1.5rem 0 2rem;
    max-width: 70ch;
  }
  table :global(td.empty) {
    padding-block: 2rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
