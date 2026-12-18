<script lang="ts">
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import FocusList from "../components/activity/FocusList.svelte"
  import PlanActivity from "../components/activity/PlanActivity.svelte"
  import CrmHeader from "../components/crm/CrmHeader.svelte"
  import Timeline from "../components/crm/Timeline.svelte"
  import DetailActions from "../components/detail/DetailActions.svelte"
  import DetailCard from "../components/detail/DetailCard.svelte"
  import DetailsCard from "../components/detail/DetailsCard.svelte"
  import OverviewCard from "../components/detail/OverviewCard.svelte"
  import ProjectsCard from "../components/detail/ProjectsCard.svelte"
  import PersonDialog from "../components/PersonDialog.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import type { LinkInfo } from "../lib/api/generated/LinkInfo"
  import { contactSource } from "../lib/contacts"
  import { isBillable } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const NONE = "none"
  let person = $state<Customer | null>(null)
  let company = $state<Customer | null>(null)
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
    company = p.companyId ? await api.customersGet(p.companyId) : null
    if (person) version++
    person = p
    companies = list
    link = l
    source = src
    invoices = all.filter((i) => i.customerId === id)
  }

  onMount(reload)

  const billable = $derived(person !== null && isBillable(person))
  const companyItems = $derived([{ value: NONE, label: "Ohne Firma" }, ...companies.map((c) => ({ value: c.id, label: c.companyName }))])

  async function changed(c: Customer) {
    const moved = c.companyId !== person?.companyId
    person = c
    version++
    if (moved) company = c.companyId ? await api.customersGet(c.companyId) : null
  }

  async function setCompany(value: unknown) {
    const next = value === NONE || value == null ? null : String(value)
    if (next === (person?.companyId ?? null)) return
    try {
      await changed(await api.customersUpdateField(id, "companyId", next))
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

{#if person}
  <nav class="crumbs" aria-label="Pfad"><a href="#/contacts">Kontakte</a> / <span>{person.contactName}</span></nav>
  <header class="page-header detail-head">
    <div>
      <h1>{person.contactName}</h1>
      {#if company || person.position}
        <p class="role">
          {person.position}{#if company && person.position}{" · "}{/if}{#if company}<a href={`#/companies/${company.id}`}>{company.companyName}</a>{/if}
        </p>
      {/if}
      <CrmHeader record={person} onchanged={changed} />
    </div>
    <DetailActions record={person} {billable} {invoices} {link} {source} onedit={() => (editOpen = true)} ondeleted={() => router.navigate("#/contacts")} />
  </header>

  <div class="detail-grid">
    <aside class="detail-side" aria-label="Kontaktdaten">
      <DetailsCard record={person} {link} {source} {version} onchanged={changed} onlinkchanged={reload} />
      <DetailCard card="company" title="Firma">
        {#if company}
          <p class="card-company"><a href={`#/companies/${company.id}`}>{company.companyName}</a></p>
        {:else}
          <p class="card-empty">Ohne Firma – bekommt selbst Rechnungen.</p>
        {/if}
        <Select value={person.companyId ?? NONE} items={companyItems} onValueChange={setCompany}>
          <SelectTrigger aria-label="Firma wählen"><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each companyItems as c (c.value)}<SelectItem value={c.value}>{c.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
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
  .card-company {
    margin: 0 0 0.6rem;
    font-weight: 600;
  }
</style>
