<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { untrack } from "svelte"
  import ContactChangesDialog from "../components/ContactChangesDialog.svelte"
  import ContactPickerDialog from "../components/ContactPickerDialog.svelte"
  import ContactsLoginExpired from "../components/ContactsLoginExpired.svelte"
  import CustomerDialog from "../components/CustomerDialog.svelte"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { ContactChange } from "../lib/api/generated/ContactChange"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import { contactSource } from "../lib/contacts"
  import { taxModeLabels } from "../lib/countries"

  interface Props {
    create?: boolean
  }

  const { create = false }: Props = $props()
  const api = useApi()
  let query = $state("")
  let customers = $state<Customer[]>([])
  let loaded = $state(false)
  let dialogOpen = $state(untrack(() => create))
  let version = $state(0)
  let source = $state<ContactSourceInfo | null>(null)
  let pickerOpen = $state(false)
  let changesOpen = $state(false)
  let changes = $state<ContactChange[]>([])

  async function checkContacts() {
    if (source?.availability !== "available") return
    try {
      changes = await api.contactsCheck(source.id)
    } catch {
      // Ein defektes Adressbuch darf die Kundenliste nicht blockieren.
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
      checkContacts()
    })
  })

  $effect(() => {
    version
    const q = query
    api.customersList(q || undefined).then((list) => {
      if (q === query) {
        customers = list
        loaded = true
      }
    })
  })
</script>

<header class="page-header">
  <h1>Kunden</h1>
  <div class="actions">
    {#if source}
      <Button onclick={() => (pickerOpen = true)}>Aus Adressbuch übernehmen</Button>
      {#if source.availability === "available"}<Button onclick={checkContacts}>Abgleichen</Button>{/if}
    {/if}
    <Button data-variant="solid" onclick={() => (dialogOpen = true)}>Neuer Kunde</Button>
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

<Input type="search" aria-label="Kunden suchen" placeholder="Name, Ort oder Kundennummer" bind:value={query} class="search" />

<table class="data" aria-label="Kunden">
  <thead>
    <tr><th>Name</th><th>Ort</th><th>Umsatzsteuer</th><th>Kundennr.</th></tr>
  </thead>
  <tbody>
    {#each customers as c (c.id)}
      <tr>
        <td>
          <a href={`#/customers/${c.id}`}>{c.companyName || c.contactName}</a>
          {#if c.companyName && c.contactName}<span class="muted"> · {c.contactName}</span>{/if}
        </td>
        <td>{c.postalCode} {c.city}</td>
        <td>{taxModeLabels[c.taxMode]}</td>
        <td class="muted">{c.customerNumber || "—"}</td>
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan="4" class="empty">{query ? "Keine Kunden gefunden." : "Noch keine Kunden. Lege mit „Neuer Kunde“ den ersten an."}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

<CustomerDialog bind:open={dialogOpen} id={null} onsaved={() => version++} />
{#if source}
  <ContactPickerDialog bind:open={pickerOpen} {source} ondone={async (c, linkedExisting) => {
      version++
      await checkContacts()
      // Verknüpft ohne Überschreiben: Abweichungen gleich feldweise entscheiden lassen.
      if (linkedExisting && changes.some((x) => x.customerId === c.id)) changesOpen = true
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
