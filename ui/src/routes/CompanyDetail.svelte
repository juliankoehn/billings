<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import FocusList from "../components/activity/FocusList.svelte"
  import PlanActivity from "../components/activity/PlanActivity.svelte"
  import CrmHeader from "../components/crm/CrmHeader.svelte"
  import Timeline from "../components/crm/Timeline.svelte"
  import ContactAdder from "../components/ContactAdder.svelte"
  import CompanyDialog from "../components/CompanyDialog.svelte"
  import ContactPickerDialog from "../components/ContactPickerDialog.svelte"
  import DetailActions from "../components/detail/DetailActions.svelte"
  import DetailCard from "../components/detail/DetailCard.svelte"
  import DetailsCard from "../components/detail/DetailsCard.svelte"
  import OverviewCard from "../components/detail/OverviewCard.svelte"
  import ProjectsCard from "../components/detail/ProjectsCard.svelte"
  import PersonDialog from "../components/PersonDialog.svelte"
  import { useApi } from "../lib/api/client"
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
  let editOpen = $state(false)
  let personOpen = $state(false)
  let pickerOpen = $state(false)
  let personName = $state("")
  let link = $state<LinkInfo | null>(null)
  let source = $state<ContactSourceInfo | null>(null)
  let version = $state(0)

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
    contacts = people
    link = l
    source = src
    invoices = all.filter((i) => i.customerId === id)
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
  <header class="page-header detail-head">
    <div>
      <h1>{company.companyName}</h1>
      <CrmHeader record={company} onchanged={changed} />
    </div>
    <DetailActions record={company} billable {invoices} {link} contactCount={contacts.length} {source} onedit={() => (editOpen = true)} ondeleted={() => router.navigate("#/companies")} />
  </header>

  <div class="detail-grid">
    <aside class="detail-side" aria-label="Firmendaten">
      <DetailsCard record={company} {link} {source} {version} onchanged={changed} onlinkchanged={reload} />
      <DetailCard card="contacts" title="Kontakte">
        {#if contacts.length}
          <ul class="card-list" aria-label={`Kontakte von ${company.companyName}`}>
            {#each contacts as p (p.id)}
              <li>
                <a href={`#/contacts/${p.id}`}>{p.contactName}</a>
                {#if p.position}<small>{p.position}</small>{/if}
                {#if p.email || p.phone || p.mobile}<small>{p.email || p.phone || p.mobile}</small>{/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="card-empty">Noch keine Kontakte bei dieser Firma.</p>
        {/if}
        <div class="card-add">
          <ContactAdder companyId={id} {version} oncreate={(name) => { personName = name; personOpen = true }} onadded={reload} />
        </div>
        {#if source}<Button class="quiet-button card-more" onclick={() => (pickerOpen = true)}>Aus Adressbuch übernehmen</Button>{/if}
      </DetailCard>
      <ProjectsCard customerId={id} canCreate />
      <OverviewCard customerId={id} {version} />
    </aside>

    <div class="detail-main">
      <PlanActivity links={[{ entity: "customer", entityId: id }]} />
      <FocusList entity={{ entity: "customer", entityId: id }} />
      <Timeline customerId={id} includeContacts {people} {version} />
    </div>
  </div>

  <PersonDialog bind:open={personOpen} id={null} companyId={id} initialName={personName} onsaved={reload} />
  {#if source}<ContactPickerDialog bind:open={pickerOpen} {source} companyId={id} ondone={reload} />{/if}
  <CompanyDialog bind:open={editOpen} {id} onsaved={reload} ondeleted={() => router.navigate("#/companies")} />
{/if}
