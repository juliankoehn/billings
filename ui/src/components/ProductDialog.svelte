<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import CustomFieldsSection from "./custom/CustomFieldsSection.svelte"
  import { customErrors } from "./custom/values"
  import type { Article } from "../lib/api/generated/Article"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { parseDecimalDe } from "../lib/format"
  import { toast } from "../lib/toast"
  import TextField from "./TextField.svelte"

  interface Props {
    open: boolean
    product: Article | null
    settings: Settings
    onsaved: () => void
  }

  let { open = $bindable(), product, settings, onsaved }: Props = $props()
  const api = useApi()
  const errors = createErrors()
  let title = $state("")
  let description = $state("")
  let unitCode = $state("HUR")
  let price = $state("")
  let taxRate = $state("19")
  let priceError = $state<string | undefined>()
  let saving = $state(false)
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})

  $effect(() => {
    if (!open) return
    errors.clear()
    priceError = undefined
    title = product?.title ?? ""
    description = product?.description ?? ""
    unitCode = product?.unitCode ?? "HUR"
    price = product ? product.unitPrice.replace(".", ",") : ""
    taxRate = product?.taxRate ?? settings.taxRates[0] ?? "19"
    customFields = null
    customValues = {}
    const current = product?.id ?? null
    void Promise.all([api.customFields("article"), current ? api.customValues("article", current) : {}]).then(([f, v]) => {
      if (!open || (product?.id ?? null) !== current) return
      customValues = v
      customFields = f
    })
  })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const unitPrice = parseDecimalDe(price)
    priceError = unitPrice === null ? "Keine gültige Zahl, z. B. 180,00" : undefined
    if (unitPrice === null) return
    saving = true
    try {
      const custom = customFields ? $state.snapshot(customValues) : undefined
      const input = { title, description, unitCode, unitPrice, taxRate, custom }
      if (product) await api.articlesUpdate(product.id, input)
      else await api.articlesCreate(input)
      toast(product ? "Produkt gespeichert" : "Produkt angelegt")
      open = false
      onsaved()
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>{product ? "Produkt bearbeiten" : "Neues Produkt"}</DialogTitle>
    <DialogDescription>Fester Preis und Steuersatz. In jeder Rechnung mit einem Klick übernehmen.</DialogDescription>
    <form onsubmit={save} class="dialog-form">
      <TextField label="Bezeichnung" bind:value={title} error={errors.for("title")} placeholder="z. B. Beratung / Softwareentwicklung" class="wide" />
      <TextField label="Preis netto" bind:value={price} inputmode="decimal" error={priceError ?? errors.for("unitPrice")} placeholder="180,00" />
      <Field>
        <FieldLabel>Einheit</FieldLabel>
        <Select bind:value={unitCode} items={settings.units.map((u) => ({ value: u.code, label: u.label }))}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each settings.units as u (u.code)}<SelectItem value={u.code}>{u.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <Field>
        <FieldLabel>Steuersatz</FieldLabel>
        <Select bind:value={taxRate} items={settings.taxRates.map((r) => ({ value: r, label: `${r} %` }))}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each settings.taxRates as r (r)}<SelectItem value={r}>{r} %</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <TextField label="Beschreibung (optional)" multiline bind:value={description} description="Erscheint unter der Bezeichnung auf der Rechnung." class="wide" />
      {#if customFields}
        <CustomFieldsSection model="article" fields={customFields} bind:values={customValues} readonly={false} errors={customErrors(errors.all)} existing={product !== null} class="wide" />
      {/if}
      <div class="dialog-actions wide">
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid" disabled={saving}>{product ? "Speichern" : "Produkt anlegen"}</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>
