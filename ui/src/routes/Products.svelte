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
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import TextField from "../components/TextField.svelte"
  import { useApi } from "../lib/api/client"
  import type { Article } from "../lib/api/generated/Article"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { formatMoney, parseDecimalDe } from "../lib/format"
  import { toast } from "../lib/toast"

  const api = useApi()
  const errors = createErrors()
  let products = $state<Article[]>([])
  let settings = $state<Settings | null>(null)
  let editing = $state<string | null>(null)
  let title = $state("")
  let description = $state("")
  let unitCode = $state("HUR")
  let price = $state("")
  let taxRate = $state("19")
  let priceError = $state<string | undefined>()

  onMount(async () => {
    settings = await api.settingsGet()
    taxRate = settings.taxRates[0] ?? "19"
    products = await api.articlesList()
  })

  const unitLabel = (code: string) => settings?.units.find((u) => u.code === code)?.label ?? code

  function reset() {
    editing = null
    title = description = price = ""
    unitCode = "HUR"
    taxRate = settings?.taxRates[0] ?? "19"
    errors.clear()
    priceError = undefined
  }

  function edit(p: Article) {
    editing = p.id
    title = p.title
    description = p.description
    unitCode = p.unitCode
    price = p.unitPrice.replace(".", ",")
    taxRate = p.taxRate
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const unitPrice = parseDecimalDe(price)
    priceError = unitPrice === null ? "Keine gültige Zahl" : undefined
    if (unitPrice === null) return
    const input = { title, description, unitCode, unitPrice, taxRate }
    try {
      if (editing) await api.articlesUpdate(editing, input)
      else await api.articlesCreate(input)
      toast(editing ? "Produkt gespeichert" : "Produkt angelegt")
      products = await api.articlesList()
      reset()
    } catch (e) {
      errors.take(e)
    }
  }

  async function remove(id: string, open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    await api.articlesDelete(id)
    products = await api.articlesList()
    if (editing === id) reset()
  }
</script>

<header class="page-header">
  <h1>Produkte</h1>
</header>

<p class="muted lead">Wiederkehrende Positionen mit festem Preis und Steuersatz. In der Rechnung per „Produkt hinzufügen“ übernehmen.</p>

{#if settings}
  <form class="product-form" onsubmit={save} aria-label={editing ? "Produkt bearbeiten" : "Neues Produkt"}>
    <TextField label="Bezeichnung" bind:value={title} error={errors.for("title")} class="title" />
    <Field>
      <FieldLabel>Einheit</FieldLabel>
      <Select bind:value={unitCode} items={settings.units.map((u) => ({ value: u.code, label: u.label }))}>
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          {#each settings.units as u (u.code)}<SelectItem value={u.code}>{u.label}</SelectItem>{/each}
        </SelectContent>
      </Select>
    </Field>
    <TextField label="Preis netto" bind:value={price} inputmode="decimal" error={priceError ?? errors.for("unitPrice")} placeholder="180,00" />
    <Field>
      <FieldLabel>Steuersatz</FieldLabel>
      <Select bind:value={taxRate} items={settings.taxRates.map((r) => ({ value: r, label: `${r} %` }))}>
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          {#each settings.taxRates as r (r)}<SelectItem value={r}>{r} %</SelectItem>{/each}
        </SelectContent>
      </Select>
    </Field>
    <TextField label="Beschreibung (optional)" bind:value={description} class="wide" />
    <div class="actions wide">
      <Button type="submit" data-variant="solid">{editing ? "Speichern" : "Produkt anlegen"}</Button>
      {#if editing}<Button type="button" onclick={reset}>Abbrechen</Button>{/if}
    </div>
  </form>
{/if}

<table class="data" aria-label="Produkte">
  <thead>
    <tr><th>Bezeichnung</th><th>Einheit</th><th class="num">Preis netto</th><th class="num">USt</th><th><span class="sr-only">Aktionen</span></th></tr>
  </thead>
  <tbody>
    {#each products as p (p.id)}
      <tr>
        <td>{p.title}{#if p.description}<div class="muted small">{p.description}</div>{/if}</td>
        <td>{unitLabel(p.unitCode)}</td>
        <td class="num">{formatMoney(p.unitPrice)}</td>
        <td class="num">{p.taxRate} %</td>
        <td class="num">
          <Button onclick={() => edit(p)}>Bearbeiten</Button>
          <AlertDialog onOpenChange={(open, d) => remove(p.id, open, d.returnValue)}>
            <AlertDialogTrigger>Löschen</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>„{p.title}“ löschen?</AlertDialogTitle>
              <AlertDialogDescription>Bestehende Rechnungen behalten ihre Positionen.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-agent-confirm="Entfernt das Produkt aus der Liste">Löschen</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        </td>
      </tr>
    {:else}
      <tr><td colspan="5" class="muted">Noch keine Produkte. Lege oben z. B. deinen Stundensatz an.</td></tr>
    {/each}
  </tbody>
</table>

<style>
  .lead {
    margin: -0.5rem 0 1.25rem;
  }
  .product-form {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr 1fr;
    gap: 1rem;
    align-items: start;
    margin-bottom: 2rem;
    max-width: 64rem;
  }
  .product-form :global(.wide) {
    grid-column: 1 / -1;
  }
  .small {
    font-size: 0.85rem;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
