<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { onMount } from "svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import { useApi } from "../lib/api/client"
  import type { Note } from "../lib/api/generated/Note"
  import { CustomList } from "../lib/customList.svelte"
  import { formatDateTime } from "../lib/crm"
  import { describeLink, noteLabel, noteTargets, type LinkInfo } from "../lib/notes"
  import { useRouter } from "../lib/router.svelte"

  const api = useApi()
  const router = useRouter()
  let notes = $state<Note[]>([])
  let targets = $state<Map<string, LinkInfo>>(new Map())
  let query = $state("")
  let loaded = $state(false)
  let request = 0
  const custom = new CustomList(api, "notes")
  const rows = $derived(custom.apply(notes, (n) => n.id))

  async function load() {
    const nr = ++request
    const list = await api.notesList({ query: query.trim() || null })
    if (nr !== request) return
    notes = list
    loaded = true
  }

  onMount(async () => {
    void custom.load()
    targets = await noteTargets(api)
  })

  $effect(() => {
    void query
    void load()
  })
</script>

<header class="page-header">
  <h1>Notizen</h1>
  <Button data-variant="solid" onclick={() => router.navigate("#/notes/new")}>Neue Notiz</Button>
</header>

<div class="list-tools">
  <Input type="search" bind:value={query} aria-label="Notizen durchsuchen" placeholder="Suchen…" class="search" />
  {#if custom.active.length}<ColumnPicker {custom} /><CustomFilters {custom} />{/if}
</div>

<table class="data" aria-label="Notizen">
  <thead>
    <tr><th>Titel</th><th>Verknüpft mit</th><th>Datum</th><CustomHeads {custom} /></tr>
  </thead>
  <tbody>
    {#each rows as n (n.id)}
      <tr>
        <td><a href={`#/notes/${n.id}`}>{noteLabel(n)}</a></td>
        <td>
          <ul class="link-chips">
            {#each n.links.map((l) => describeLink(targets, l)) as l (l.key)}
              <li>{#if l.href}<a href={l.href}>{l.name}</a>{:else}{l.name}{/if}</li>
            {/each}
          </ul>
        </td>
        <td class="date">{formatDateTime(n.notedAt)}</td>
        <CustomCells {custom} id={n.id} />
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan={3 + custom.columns.length} class="empty">{query.trim() || custom.matching !== null ? "Keine Notiz gefunden." : "Noch keine Notizen."}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

<style>
  .list-tools :global(.search) {
    max-width: 22rem;
  }
  .link-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .link-chips li {
    padding: 0.05rem 0.5rem;
    border: 1px solid var(--rule);
    border-radius: 999px;
    font-size: 0.85rem;
  }
  .date {
    white-space: nowrap;
  }
  .empty {
    padding-block: 2rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
