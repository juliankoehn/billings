<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { untrack } from "svelte"
  import CustomerDialog from "../components/CustomerDialog.svelte"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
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
  <Button data-variant="solid" onclick={() => (dialogOpen = true)}>Neuer Kunde</Button>
</header>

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

<style>
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
