<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
    AlertDialogTrigger,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import ProductDialog from "../components/ProductDialog.svelte"
  import { useApi } from "../lib/api/client"
  import type { Article } from "../lib/api/generated/Article"
  import type { Settings } from "../lib/api/generated/Settings"
  import { CustomList } from "../lib/customList.svelte"
  import { formatMoney } from "../lib/format"

  const api = useApi()
  let products = $state<Article[]>([])
  let settings = $state<Settings | null>(null)
  let loaded = $state(false)
  let dialogOpen = $state(false)
  let editing = $state<Article | null>(null)
  const custom = new CustomList(api, "articles")
  const rows = $derived(custom.apply(products, (p) => p.id))

  async function reload() {
    products = await api.articlesList()
    loaded = true
  }

  onMount(async () => {
    void custom.load()
    settings = await api.settingsGet()
    await reload()
  })

  async function saved() {
    await Promise.all([reload(), custom.refresh()])
  }

  const unitLabel = (code: string) => settings?.units.find((u) => u.code === code)?.label ?? code

  function openDialog(product: Article | null) {
    editing = product
    dialogOpen = true
  }

  async function remove(id: string, open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    await api.articlesDelete(id)
    await reload()
  }
</script>

<header class="page-header">
  <h1>Produkte</h1>
  <Button data-variant="solid" onclick={() => openDialog(null)}>Neues Produkt</Button>
</header>

{#if custom.active.length}
  <div class="list-tools"><ColumnPicker {custom} /><CustomFilters {custom} /></div>
{/if}

<table class="data" aria-label="Produkte">
  <thead>
    <tr><th>Bezeichnung</th><th>Einheit</th><th class="num">Preis netto</th><th class="num">USt</th><CustomHeads {custom} /><th><span class="sr-only">Aktionen</span></th></tr>
  </thead>
  <tbody>
    {#each rows as p (p.id)}
      <tr>
        <td>
          <button class="link" onclick={() => openDialog(p)}>{p.title}</button>
          {#if p.description}<div class="muted small">{p.description}</div>{/if}
        </td>
        <td>{unitLabel(p.unitCode)}</td>
        <td class="num strong">{formatMoney(p.unitPrice)}</td>
        <td class="num">{p.taxRate} %</td>
        <CustomCells {custom} id={p.id} />
        <td class="num">
          <AlertDialog onOpenChange={(open, d) => remove(p.id, open, d.returnValue)}>
            <AlertDialogTrigger class="quiet-button">Löschen</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>„{p.title}“ löschen?</AlertDialogTitle>
              <AlertDialogDescription>Bestehende Rechnungen behalten ihre Positionen.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Entfernt das Produkt aus der Liste">Löschen</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        </td>
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan={5 + custom.columns.length} class="empty">{custom.filters.length ? "Keine Produkte in diesem Filter." : "Noch keine Produkte. Lege mit „Neues Produkt“ z. B. deinen Stundensatz an."}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

{#if settings}
  <ProductDialog bind:open={dialogOpen} product={editing} {settings} onsaved={saved} />
{/if}

<style>
  .small {
    font-size: 0.85rem;
  }
  .strong {
    font-weight: 600;
  }
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
