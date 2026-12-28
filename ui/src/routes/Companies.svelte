<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { untrack } from "svelte"
  import CompanyDialog from "../components/CompanyDialog.svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import CrmFilters from "../components/crm/CrmFilters.svelte"
  import StatusLabel from "../components/crm/StatusLabel.svelte"
  import TagChips from "../components/crm/TagChips.svelte"
  import ViewSwitcher from "../components/crm/ViewSwitcher.svelte"
  import { useApi } from "../lib/api/client"
  import { companyIdsOf } from "../lib/people"
  import type { Customer } from "../lib/api/generated/Customer"
  import { CustomList } from "../lib/customList.svelte"

  interface Props {
    create?: boolean
  }

  const { create = false }: Props = $props()
  const api = useApi()
  let query = $state("")
  let companies = $state<Customer[]>([])
  let contactCounts = $state<Record<string, number>>({})
  let loaded = $state(false)
  let dialogOpen = $state(untrack(() => create))
  let version = $state(0)
  const custom = new CustomList(api, "customers")
  const rows = $derived(custom.apply(companies, (c) => c.id))

  $effect(() => {
    void custom.load()
  })

  $effect(() => {
    if (version) void custom.refresh()
  })

  $effect(() => {
    version
    void api.customersListFiltered({ kind: "person", billableOnly: false }).then((people) => {
      const counts: Record<string, number> = {}
      for (const p of people) for (const id of companyIdsOf(p)) counts[id] = (counts[id] ?? 0) + 1
      contactCounts = counts
    })
  })

  $effect(() => {
    version
    const q = query
    api.customersListFiltered({ query: q || null, kind: "company", billableOnly: false }).then((list) => {
      if (q === query) {
        companies = list
        loaded = true
      }
    })
  })
</script>

<header class="page-header">
  <h1>Firmen</h1>
  <div class="actions">
    <Button data-variant="solid" onclick={() => (dialogOpen = true)}>Neue Firma</Button>
  </div>
</header>

<div class="list-tools">
  <Input type="search" aria-label="Firmen suchen" placeholder="Name, Ort oder Kundennummer" bind:value={query} class="search" />
  <ViewSwitcher {custom} />
  <CrmFilters {custom} />
  {#if custom.active.length}<ColumnPicker {custom} />{/if}
  <CustomFilters {custom} />
</div>

<table class="data" aria-label="Firmen">
  <thead>
    <tr><th>Name</th><th>Ort</th><th class="num">Kontakte</th><th>Kundennr.</th><th>Status</th><th>Tags</th><CustomHeads {custom} /></tr>
  </thead>
  <tbody>
    {#each rows as c (c.id)}
      <tr>
        <td><a href={`#/companies/${c.id}`}>{c.companyName}</a></td>
        <td>{c.postalCode} {c.city}</td>
        <td class="num">{contactCounts[c.id] ?? 0}</td>
        <td class="muted">{c.customerNumber || "—"}</td>
        <td><StatusLabel status={custom.status(c.statusId)} /></td>
        <td><TagChips tags={custom.tagsOf(c.tagIds)} /></td>
        <CustomCells {custom} id={c.id} />
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan={6 + custom.columns.length} class="empty">{query || custom.matching !== null ? "Keine Firmen gefunden." : "Noch keine Firmen. Lege mit „Neue Firma“ die erste an."}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

<CompanyDialog bind:open={dialogOpen} id={null} onsaved={() => version++} />

<style>
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
