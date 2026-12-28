<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { untrack } from "svelte"
  import ContactChangesDialog from "../components/ContactChangesDialog.svelte"
  import ContactPickerDialog from "../components/ContactPickerDialog.svelte"
  import ContactsLoginExpired from "../components/ContactsLoginExpired.svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import CrmFilters from "../components/crm/CrmFilters.svelte"
  import StatusLabel from "../components/crm/StatusLabel.svelte"
  import TagChips from "../components/crm/TagChips.svelte"
  import ViewSwitcher from "../components/crm/ViewSwitcher.svelte"
  import PersonDialog from "../components/PersonDialog.svelte"
  import { useApi } from "../lib/api/client"
  import { companyIdsOf } from "../lib/people"
  import type { ContactChange } from "../lib/api/generated/ContactChange"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import type { Customer } from "../lib/api/generated/Customer"
  import { contactSource } from "../lib/contacts"
  import { CustomList } from "../lib/customList.svelte"
  import { useRouter } from "../lib/router.svelte"

  interface Props {
    create?: boolean
  }

  const { create = false }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const uid = $props.id()
  let query = $state("")
  let withoutCompany = $state(false)
  let people = $state<Customer[]>([])
  let companyNames = $state<Record<string, string>>({})
  let loaded = $state(false)
  let dialogOpen = $state(untrack(() => create))
  let version = $state(0)
  let source = $state<ContactSourceInfo | null>(null)
  let sourceKnown = $state(false)
  let pickerOpen = $state(false)
  let changesOpen = $state(false)
  let changes = $state<ContactChange[]>([])
  const custom = new CustomList(api, "contacts")
  const shown = $derived(withoutCompany ? people.filter((p) => !p.companyId) : people)
  const rows = $derived(custom.apply(shown, (c) => c.id))

  async function checkContacts() {
    if (source?.availability !== "available") return
    try {
      changes = await api.contactsCheck(source.id)
    } catch {
      // Ein defektes Adressbuch darf die Liste nicht blockieren.
      changes = []
      // Abgelaufene Anmeldung: die Quelle meldet sich danach als „denied“.
      try {
        source = await contactSource(api)
      } catch {
        // Der Hinweis ist nur eine Zugabe.
      }
    }
    if (!changes.length) changesOpen = false
  }

  $effect(() => {
    contactSource(api).then((s) => {
      source = s
      sourceKnown = true
      checkContacts()
    })
  })

  $effect(() => {
    void custom.load()
  })

  $effect(() => {
    if (version) void custom.refresh()
  })

  $effect(() => {
    version
    void api.customersListFiltered({ kind: "company", billableOnly: false }).then((list) => {
      companyNames = Object.fromEntries(list.map((c) => [c.id, c.companyName]))
    })
  })

  $effect(() => {
    version
    const q = query
    api.customersListFiltered({ query: q || null, kind: "person", billableOnly: false }).then((list) => {
      if (q === query) {
        people = list
        loaded = true
      }
    })
  })

  const filtered = $derived(query || withoutCompany || custom.matching !== null)
</script>

<header class="page-header">
  <h1>Kontakte</h1>
  <div class="actions">
    {#if source}
      <Button onclick={() => (pickerOpen = true)}>Aus Adressbuch übernehmen</Button>
      {#if source.availability === "available"}<Button onclick={checkContacts}>Abgleichen</Button>{/if}
    {/if}
    <Button data-variant="solid" onclick={() => (dialogOpen = true)}>Neuer Kontakt</Button>
  </div>
</header>

{#if source?.id === "carddav" && source.availability === "denied"}
  <ContactsLoginExpired
    {source}
    onretry={(availability) => {
      if (!source) return
      source = { ...source, availability }
      checkContacts()
    }}
  />
{/if}

{#if changes.length}
  <p class="notice" role="status">
    Ich habe neue Kontaktdaten gefunden ({changes.length})
    <Button onclick={() => (changesOpen = true)}>Ansehen</Button>
  </p>
{/if}

<div class="list-tools">
  <Input type="search" aria-label="Kontakte suchen" placeholder="Name oder Kundennummer" bind:value={query} class="search" />
  <Switch bind:checked={withoutCompany} aria-labelledby={`${uid}-without`}><SwitchThumb /></Switch>
  <span id={`${uid}-without`}>Nur ohne Firma</span>
  <ViewSwitcher {custom} />
  <CrmFilters {custom} />
  {#if custom.active.length}<ColumnPicker {custom} />{/if}
  <CustomFilters {custom} />
</div>

<table class="data" aria-label="Kontakte">
  <thead>
    <tr><th>Name</th><th>Firma</th><th>Position</th><th>E-Mail</th><th>Telefon</th><th>Status</th><th>Tags</th><CustomHeads {custom} /></tr>
  </thead>
  <tbody>
    {#each rows as p (p.id)}
      <tr>
        <td><a href={`#/contacts/${p.id}`}>{p.contactName}</a></td>
        <td>
          {#each companyIdsOf(p) as id, i (id)}{#if i}, {/if}<a class="plain" href={`#/companies/${id}`}>{companyNames[id] ?? ""}</a>{:else}<span class="muted">—</span>{/each}
        </td>
        <td>{p.position}</td>
        <td>{#if p.email}<a class="plain" href={`mailto:${p.email}`}>{p.email}</a>{/if}</td>
        <td>{p.phone || p.mobile}</td>
        <td><StatusLabel status={custom.status(p.statusId)} /></td>
        <td><TagChips tags={custom.tagsOf(p.tagIds)} /></td>
        <CustomCells {custom} id={p.id} />
      </tr>
    {:else}
      {#if loaded}
        <tr>
          <td colspan={7 + custom.columns.length} class="empty">
            {#if filtered}
              Keine Kontakte gefunden.
            {:else if sourceKnown && !source}
              Noch keine Kontakte. Lege mit „Neuer Kontakt“ den ersten an oder <a href="#/settings/integrations">Adressbuch verbinden</a>.
            {:else}
              Noch keine Kontakte. Lege mit „Neuer Kontakt“ den ersten an oder übernimm sie aus dem Adressbuch.
            {/if}
          </td>
        </tr>
      {/if}
    {/each}
  </tbody>
</table>

<PersonDialog bind:open={dialogOpen} id={null} onsaved={() => version++} />
{#if source}
  <ContactPickerDialog bind:open={pickerOpen} {source} ondone={async (c, linkedExisting) => {
      version++
      await checkContacts()
      // Verknüpft ohne Überschreiben: Abweichungen gleich feldweise entscheiden lassen.
      if (linkedExisting && changes.some((x) => x.customerId === c.id)) changesOpen = true
      else if (!linkedExisting && c.kind === "company") router.navigate(`#/companies/${c.id}`)
    }} />
  <ContactChangesDialog bind:open={changesOpen} source={source.id} {changes} onresolved={() => { version++; checkContacts() }} ondismiss={(id) => (changes = changes.filter((c) => c.customerId !== id))} />
{/if}

<style>
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  .notice {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    margin: 0 0 1rem;
  }
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
