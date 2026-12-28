<script lang="ts">
  import { PlusIcon, X } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import {
    Combobox,
    ComboboxContent,
    ComboboxCreate,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { toApiError, useApi } from "../lib/api/client"
  import type { CompanyLink } from "../lib/api/generated/CompanyLink"
  import type { Customer } from "../lib/api/generated/Customer"
  import { companyIdsOf } from "../lib/people"
  import { toast } from "../lib/toast"
  import CompanyDialog from "./CompanyDialog.svelte"
  import InlineField from "./detail/InlineField.svelte"

  interface Props {
    person: Customer
    companies: Customer[]
    onchanged: (person: Customer) => void
    /** Eine Firma wurde neu angelegt. */
    oncompany: (company: Customer) => void
  }

  const { person, companies, onchanged, oncompany }: Props = $props()
  const api = useApi()
  let query = $state("")
  let value = $state<string | null>(null)
  let dialogOpen = $state(false)
  let newName = $state("")

  const own = $derived(companyIdsOf(person))
  const nameById = $derived(new Map(companies.map((c) => [c.id, c.companyName])))
  const items = $derived(companies.filter((c) => !own.includes(c.id)).map((c) => ({ value: c.id, label: c.companyName })))
  const inherited = (text: string) => (text ? `${text} (vom Kontakt)` : "")

  async function change(action: () => Promise<Customer>, done: string) {
    try {
      onchanged(await action())
      toast(done)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function add(id: string | null) {
    if (!id) return
    await change(() => api.customersAddCompany(person.id, id), "Firma zugeordnet")
    value = null
    query = ""
  }

  async function created(company?: Customer) {
    if (!company) return
    oncompany(company)
    await add(company.id)
  }

  const remove = (id: string) => change(() => api.customersRemoveCompany(person.id, id), "Firma entfernt")

  async function save(link: CompanyLink, details: Partial<CompanyLink>) {
    const { companyId, ...rest } = { ...link, ...details }
    onchanged(await api.customersUpdateCompanyLink(person.id, companyId, rest))
  }
</script>

{#snippet head(id: string, main: boolean)}
  {@const name = nameById.get(id) ?? ""}
  <div class="company-head">
    <a href={`#/companies/${id}`}>{name}</a>
    {#if main}<small>Hauptfirma</small>{/if}
    <Button class="quiet-button" aria-label={`${name} entfernen`} onclick={() => remove(id)}><X size={14} aria-hidden="true" /></Button>
  </div>
{/snippet}

{#snippet contactFields(link: CompanyLink)}
  <dl class="inline-fields">
    {#if link.companyId !== person.companyId}
      <InlineField label="Position" value={link.position} onsave={(position) => save(link, { position })} />
    {/if}
    <InlineField label="E-Mail" value={link.email} display={link.email || inherited(person.email)} inputmode="email" onsave={(email) => save(link, { email })} />
    <InlineField label="Telefon" value={link.phone} display={link.phone || inherited(person.phone)} inputmode="tel" onsave={(phone) => save(link, { phone })} />
  </dl>
{/snippet}

{#if person.companyId}
  <ul class="companies" aria-label={`Firmen von ${person.contactName}`}>
    <li>
      {@render head(person.companyId, person.otherCompanies.length > 0)}
      {#if person.mainCompanyDetails}{@render contactFields(person.mainCompanyDetails)}{/if}
    </li>
    {#each person.otherCompanies as link (link.companyId)}
      <li>
        {@render head(link.companyId, false)}
        {@render contactFields(link)}
      </li>
    {/each}
  </ul>
{:else}
  <p class="card-empty">Ohne Firma – bekommt selbst Rechnungen.</p>
{/if}

<Combobox {value} onValueChange={(v) => void add(v as string | null)} bind:query {items} autoHighlight>
  <ComboboxInput aria-label="Firma hinzufügen" placeholder={person.companyId ? "Weitere Firma hinzufügen…" : "Firma hinzufügen…"} />
  <ComboboxContent>
    <ComboboxEmpty>Keine Firma gefunden.</ComboboxEmpty>
    <ComboboxList>
      {#each items as c (c.value)}<ComboboxItem value={c.value} label={c.label}>{c.label}</ComboboxItem>{/each}
      <ComboboxCreate minLength={1} onCreate={(name: string) => { newName = name.trim(); dialogOpen = true }}>
        {#snippet children(state)}
          <PlusIcon aria-hidden="true" /> Firma „{state.query}“ anlegen
        {/snippet}
      </ComboboxCreate>
    </ComboboxList>
  </ComboboxContent>
</Combobox>
<CompanyDialog bind:open={dialogOpen} id={null} initialName={newName} onsaved={created} />

<style>
  .companies {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
    display: grid;
    gap: 0.75rem;
  }
  .company-head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .company-head a {
    font-weight: 600;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .company-head small {
    color: var(--quiet);
  }
  .company-head :global(.quiet-button) {
    margin-left: auto;
  }
</style>
