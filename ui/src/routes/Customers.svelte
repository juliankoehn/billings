<script lang="ts">
  import { Input } from "@ui-sdk/svelte/input"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import { taxModeLabels } from "../lib/countries"

  const api = useApi()
  let query = $state("")
  let customers = $state<Customer[]>([])
  let loaded = $state(false)

  $effect(() => {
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
  <a class="button-link" href="#/customers/new">Neuer Kunde</a>
</header>

<Input type="search" aria-label="Kunden suchen" placeholder="Suchen…" bind:value={query} class="search" />

<table class="data" aria-label="Kunden">
  <thead>
    <tr><th>Name</th><th>Ort</th><th>Steuer</th></tr>
  </thead>
  <tbody>
    {#each customers as c (c.id)}
      <tr>
        <td><a href={`#/customers/${c.id}`}>{c.companyName || c.contactName}</a>{#if c.companyName && c.contactName}<span class="muted"> · {c.contactName}</span>{/if}</td>
        <td>{c.postalCode} {c.city}</td>
        <td>{taxModeLabels[c.taxMode]}</td>
      </tr>
    {:else}
      {#if loaded}<tr><td colspan="3" class="muted">Keine Kunden gefunden.</td></tr>{/if}
    {/each}
  </tbody>
</table>
