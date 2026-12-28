<script lang="ts">
  import { onMount } from "svelte"
  import FocusList from "../components/activity/FocusList.svelte"
  import PlanActivity from "../components/activity/PlanActivity.svelte"
  import ContactCompanies from "../components/ContactCompanies.svelte"
  import CrmHeader from "../components/crm/CrmHeader.svelte"
  import Timeline from "../components/crm/Timeline.svelte"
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
  import { isBillable } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let person = $state<Customer | null>(null)
  let companies = $state<Customer[]>([])
  let invoices = $state<InvoiceSummary[]>([])
  let editOpen = $state(false)
  let link = $state<LinkInfo | null>(null)
  let source = $state<ContactSourceInfo | null>(null)
  let version = $state(0)

  async function reload() {
    const [p, all, l, src, list] = await Promise.all([
      api.customersGet(id),
      api.invoicesList(),
      api.contactsLinkOf(id),
      contactSource(api),
      api.customersListFiltered({ kind: "company", billableOnly: false }),
    ])
    if (person) version++
    person = p
    companies = list
    link = l
    source = src
    invoices = all.filter((i) => i.customerId === id)
  }

  onMount(reload)

  const billable = $derived(person !== null && isBillable(person))
  const company = $derived(companies.find((c) => c.id === person?.companyId))
  const others = $derived(companies.filter((c) => person?.otherCompanies.some((l) => l.companyId === c.id)))

  function changed(c: Customer) {
    person = c
    version++
  }
</script>

{#if person}
  <nav class="crumbs" aria-label="Pfad"><a href="#/contacts">Kontakte</a> / <span>{person.contactName}</span></nav>
  <header class="page-header detail-head">
    <div>
      <h1>{person.contactName}</h1>
      {#if company || person.position}
        <p class="role">
          {person.position}{#if company && person.position}{" · "}{/if}{#if company}<a href={`#/companies/${company.id}`}>{company.companyName}</a>{/if}{#each others as c (c.id)}, <a href={`#/companies/${c.id}`}>{c.companyName}</a>{/each}
        </p>
      {/if}
      <CrmHeader record={person} onchanged={changed} />
    </div>
    <DetailActions record={person} {billable} {invoices} {link} {source} onedit={() => (editOpen = true)} ondeleted={() => router.navigate("#/contacts")} />
  </header>

  <div class="detail-grid">
    <aside class="detail-side" aria-label="Kontaktdaten">
      <DetailsCard record={person} {link} {source} {version} onchanged={changed} onlinkchanged={reload} />
      <DetailCard card="company" title="Firmen">
        <ContactCompanies {person} {companies} onchanged={changed} oncompany={(c) => (companies = [...companies, c])} />
      </DetailCard>
      {#if billable}
        <ProjectsCard customerId={id} canCreate />
        <OverviewCard customerId={id} {version} />
      {/if}
    </aside>

    <div class="detail-main">
      <PlanActivity links={[{ entity: "customer", entityId: id }]} />
      <FocusList entity={{ entity: "customer", entityId: id }} />
      <Timeline customerId={id} includeContacts={false} {version} />
    </div>
  </div>

  <PersonDialog bind:open={editOpen} {id} onsaved={reload} ondeleted={() => router.navigate("#/contacts")} />
{/if}

<style>
  .role {
    margin: 0.35rem 0 0.6rem;
    font-size: 1.05rem;
  }
</style>
