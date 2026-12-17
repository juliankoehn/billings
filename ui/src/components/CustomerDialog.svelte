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
  import { Field, FieldDescription, FieldLabel } from "@ui-sdk/svelte/field"
  import { NumberInput, NumberInputControl, NumberInputGroup } from "@ui-sdk/svelte/number-input"
  import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/svelte/radio"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { onMount } from "svelte"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import PaymentChoice from "./PaymentChoice.svelte"
  import TextField from "./TextField.svelte"
  import { useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import CustomFieldsSection from "./custom/CustomFieldsSection.svelte"
  import { customErrors } from "./custom/values"
  import type { CustomerInput } from "../lib/api/generated/CustomerInput"
  import type { EInvoiceFormat } from "../lib/api/generated/EInvoiceFormat"
  import type { TaxMode } from "../lib/api/generated/TaxMode"
  import { countries, taxModeLabels } from "../lib/countries"
  import { createErrors } from "../lib/errors.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    open: boolean
    id: string | null
    onsaved: () => void
    ondeleted?: () => void
  }

  let { open = $bindable(), id, onsaved, ondeleted }: Props = $props()
  const api = useApi()
  const errors = createErrors()
  const empty = (): CustomerInput => ({
    customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "DE",
    email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
    kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
  })

  let input = $state<CustomerInput>(empty())
  let loaded = $state(false)
  let methods = $state<PaymentMethod[]>([])
  onMount(async () => (methods = (await api.settingsGet()).paymentMethods))
  let saving = $state(false)
  let linked = $state(false)
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})

  $effect(() => {
    if (!open) return
    errors.clear()
    const current = id
    loaded = false
    linked = false
    customFields = null
    customValues = {}
    if (!current) {
      input = empty()
      loaded = true
      void api.customFields("customer").then((f) => {
        if (open && id === current) customFields = f
      })
      return
    }
    void Promise.all([api.customFields("customer"), api.customValues("customer", current)]).then(([f, v]) => {
      if (!open || id !== current) return
      customValues = v
      customFields = f
    })
    api.contactsLinkOf(current).then((l) => (linked = l !== null))
    api.customersGet(current).then(({ id: _, createdAt, updatedAt, ...rest }) => {
      input = rest
      loaded = true
    })
  })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    errors.clear()
    try {
      // Ohne geladenen Abschnitt bleibt `custom` weg; der Core lässt die Werte dann unverändert.
      const data = { ...$state.snapshot(input), custom: customFields ? $state.snapshot(customValues) : undefined }
      if (id) await api.customersUpdate(id, data)
      else await api.customersCreate(data)
      toast(id ? "Kunde gespeichert" : "Kunde angelegt")
      open = false
      onsaved()
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  async function remove(value: unknown) {
    if (value !== "confirm" || !id) return
    await api.customersDelete(id)
    toast("Kunde gelöscht")
    open = false
    if (ondeleted) ondeleted()
    else onsaved()
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog">
    <DialogTitle>{id ? "Kunde bearbeiten" : "Neuer Kunde"}</DialogTitle>
    <DialogDescription>Anschrift und Steuerangaben erscheinen so auf der Rechnung.</DialogDescription>
{#if loaded}
  <form onsubmit={save} class="dialog-form">
    {#if linked}<p class="wide muted">Name, Anschrift und E-Mail kommen aus dem Adressbuch. Änderungen bitte dort vornehmen („Im Adressbuch bearbeiten“).</p>{/if}
    <TextField label="Firmenname" disabled={linked} bind:value={input.companyName} error={errors.for("companyName")} />
    <TextField label="Ansprechpartner" disabled={linked} bind:value={input.contactName} />
    <TextField label="Straße und Hausnummer" disabled={linked} bind:value={input.street} error={errors.for("street")} class="wide" />
    <TextField label="PLZ" disabled={linked} bind:value={input.postalCode} error={errors.for("postalCode")} />
    <TextField label="Ort" disabled={linked} bind:value={input.city} error={errors.for("city")} />
    <Field>
      <FieldLabel>Land</FieldLabel>
      <Select bind:value={input.country} items={countries} disabled={linked}>
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          {#each countries as c (c.value)}
            <SelectItem value={c.value}>{c.label}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
    </Field>
    <TextField label="E-Mail" disabled={linked} bind:value={input.email} inputmode="email" />
    <Field class="wide">
      <FieldLabel>Umsatzsteuer</FieldLabel>
      <RadioGroup value={input.taxMode} onValueChange={(v) => { if (v) input.taxMode = v as TaxMode }} class="radio-row">
        {#each Object.entries(taxModeLabels) as [value, label] (value)}
          <label><Radio {value}><RadioIndicator /></Radio>{label}</label>
        {/each}
      </RadioGroup>
      <FieldDescription>Bestimmt Steuersatz und Hinweistext auf der Rechnung.</FieldDescription>
    </Field>
    <TextField label="USt-IdNr." bind:value={input.vatId} error={errors.for("vatId")} />
    <TextField label="Kundennummer" bind:value={input.customerNumber} placeholder="automatisch" description={id ? undefined : "Leer lassen für die nächste freie Nummer."} />
    <Field>
      <FieldLabel>Zahlungsziel in Tagen</FieldLabel>
      <NumberInput bind:value={input.paymentDays} min={0} step={1}>
        <NumberInputGroup><NumberInputControl placeholder="Standard" /></NumberInputGroup>
      </NumberInput>
      <FieldDescription>Leer lassen für den Standard aus den Einstellungen.</FieldDescription>
    </Field>
    <TextField label="Leitweg-ID" bind:value={input.leitwegId} description="Für Rechnungen an Behörden (XRechnung)." />
    <Field class="wide">
      <FieldLabel>E-Rechnung</FieldLabel>
      <RadioGroup value={input.eInvoiceFormat} onValueChange={(v) => { if (v) input.eInvoiceFormat = v as EInvoiceFormat }} class="radio-row">
        <label><Radio value="zugferd"><RadioIndicator /></Radio>ZUGFeRD im PDF (Standard)</label>
        <label><Radio value="xrechnung"><RadioIndicator /></Radio>XRechnung (Behörden, Leitweg-ID nötig)</label>
      </RadioGroup>
      <FieldDescription>XRechnung legt zusätzlich eine XML-Datei für Behördenportale ab.</FieldDescription>
    </Field>
    <Field class="wide">
      <FieldLabel>Zahlungswege</FieldLabel>
      <RadioGroup
        value={input.paymentMethodIds === null ? "default" : "custom"}
        onValueChange={(v) => {
          input.paymentMethodIds = v === "custom" ? methods.filter((m) => m.defaultOn).map((m) => m.id) : null
        }}
        class="radio-row"
      >
        <label><Radio value="default"><RadioIndicator /></Radio>Standard aus den Einstellungen</label>
        <label><Radio value="custom"><RadioIndicator /></Radio>Eigene Auswahl</label>
      </RadioGroup>
    </Field>
    {#if input.paymentMethodIds !== null}
      <div class="wide"><PaymentChoice {methods} bind:selected={input.paymentMethodIds} legend="Zahlungswege für diesen Kunden" /></div>
    {/if}
    <TextField label="Notiz" bind:value={input.note} multiline class="wide" />
    {#if customFields}
      <CustomFieldsSection model="customer" fields={customFields} bind:values={customValues} readonly={false} errors={customErrors(errors.all)} existing={id !== null} class="wide" />
    {/if}
    <div class="dialog-actions wide">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="submit" data-variant="solid" disabled={saving}>{id ? "Speichern" : "Kunde anlegen"}</Button>
      {#if id}
        <AlertDialog container={document.body} onOpenChange={(open, details) => { if (!open) remove(details.returnValue) }}>
          <AlertDialogTrigger class="quiet-button delete">Kunde löschen</AlertDialogTrigger>
          <AlertDialogBackdrop />
          <AlertDialogContent>
            <AlertDialogTitle>Kunde löschen?</AlertDialogTitle>
            <AlertDialogDescription>Bestehende Rechnungen bleiben unverändert.</AlertDialogDescription>
            <div class="dialog-actions">
              <AlertDialogClose>Abbrechen</AlertDialogClose>
              <AlertDialogClose value="confirm" data-agent-confirm="Löscht den Kunden aus der Liste">Löschen</AlertDialogClose>
            </div>
          </AlertDialogContent>
        </AlertDialog>
      {/if}
    </div>
  </form>
{/if}
  </DialogContent>
</Dialog>
