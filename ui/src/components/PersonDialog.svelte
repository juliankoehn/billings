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
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { onMount, tick } from "svelte"
  import { toApiError, useApi, type CustomValues } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { CustomerInput } from "../lib/api/generated/CustomerInput"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import { countries } from "../lib/countries"
  import { createErrors } from "../lib/errors.svelte"
  import { emptyCustomer } from "../lib/people"
  import { toast } from "../lib/toast"
  import { createDirty } from "../lib/dirty.svelte"
  import BillingFields from "./BillingFields.svelte"
  import CompanyDialog from "./CompanyDialog.svelte"
  import CompanyPicker from "./CompanyPicker.svelte"
  import CustomFieldsSection from "./custom/CustomFieldsSection.svelte"
  import { customErrors } from "./custom/values"
  import TextField from "./TextField.svelte"

  interface Props {
    open: boolean
    id: string | null
    /** Vorbelegte Firma für neue Kontakte. */
    companyId?: string | null
    /** Vorbelegter Name für neue Kontakte („Vorname Nachname“). */
    initialName?: string
    onsaved: (person: Customer) => void
    ondeleted?: () => void
    /** Außerhalb eines Formulars rendern, z. B. aus einem Editor heraus. */
    container?: Element | null
  }

  let { open = $bindable(), id, companyId = null, initialName = "", onsaved, ondeleted, container }: Props = $props()
  const api = useApi()
  const errors = createErrors()

  let input = $state<CustomerInput>(emptyCustomer("person"))
  let loaded = $state(false)
  let saving = $state(false)
  let linked = $state(false)
  let companies = $state<Customer[]>([])
  let methods = $state<PaymentMethod[]>([])
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})
  onMount(async () => (methods = (await api.settingsGet()).paymentMethods))

  // Mit ungespeicherten Änderungen schließt ein Klick neben den Dialog ihn nicht.
  const inputDirty = createDirty(() => input)
  const customDirty = createDirty(() => customValues)
  const dirty = $derived(inputDirty.dirty || customDirty.dirty)
  const baseline = (d: { reset(): void }) => void tick().then(() => d.reset())

  let hasOthers = $state(false)
  let companyOpen = $state(false)
  let companyName = $state("")
  function createCompany(name: string) {
    companyName = name
    companyOpen = true
  }
  function companyCreated(company?: Customer) {
    if (!company) return
    companies = [...companies, company]
    input.companyId = company.id
  }

  $effect(() => {
    if (!open) return
    errors.clear()
    const current = id
    loaded = false
    linked = false
    hasOthers = false
    customFields = null
    customValues = {}
    inputDirty.clear()
    customDirty.clear()
    void api.customersListFiltered({ kind: "company", billableOnly: false }).then((list) => (companies = list))
    if (!current) {
      const name = initialName.trim()
      const cut = name.lastIndexOf(" ")
      input = { ...emptyCustomer("person", companyId), firstName: cut > 0 ? name.slice(0, cut) : name, lastName: cut > 0 ? name.slice(cut + 1) : "" }
      loaded = true
      baseline(inputDirty)
      void api.customFields("person").then((f) => {
        if (!open || id !== current) return
        customFields = f
        baseline(customDirty)
      })
      return
    }
    void Promise.all([api.customFields("person"), api.customValues("person", current)]).then(([f, v]) => {
      if (!open || id !== current) return
      customValues = v
      customFields = f
      baseline(customDirty)
    })
    api.contactsLinkOf(current).then((l) => (linked = l !== null))
    api.customersGet(current).then(({ id: _, createdAt, updatedAt, otherCompanies, mainCompanyDetails: _m, ...rest }) => {
      hasOthers = otherCompanies.length > 0
      input = rest
      loaded = true
      baseline(inputDirty)
    })
  })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    errors.clear()
    try {
      const data = { ...$state.snapshot(input), kind: "person" as const, custom: customFields ? $state.snapshot(customValues) : undefined }
      const saved = id ? await api.customersUpdate(id, data) : await api.customersCreate(data)
      toast(id ? "Kontakt gespeichert" : "Kontakt angelegt")
      open = false
      onsaved(saved)
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  async function remove(value: unknown) {
    if (value !== "confirm" || !id) return
    try {
      await api.customersDelete(id)
    } catch (e) {
      toast(toApiError(e).message)
      return
    }
    toast("Kontakt gelöscht")
    open = false
    ondeleted?.()
  }
</script>

<Dialog bind:open {container} closeOnOutsidePress={!dirty}>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog">
    <DialogTitle>{id ? "Kontakt bearbeiten" : "Neuer Kontakt"}</DialogTitle>
    <DialogDescription>Kontakte einer Firma sind Ansprechpartner; Kontakte ohne Firma bekommen selbst Rechnungen.</DialogDescription>
{#if loaded}
  <form onsubmit={save} class="dialog-form">
    {#if linked}<p class="wide muted">Name, E-Mail und Telefon kommen aus dem Adressbuch. Änderungen bitte dort vornehmen („Im Adressbuch bearbeiten“).</p>{/if}
    <TextField label="Vorname" disabled={linked} bind:value={input.firstName} error={errors.for("firstName")} />
    <TextField label="Nachname" disabled={linked} bind:value={input.lastName} error={errors.for("lastName")} />
    <CompanyPicker bind:companyId={() => input.companyId ?? null, (v) => (input.companyId = v)} {companies} label={hasOthers ? "Hauptfirma" : "Firma"} oncreate={createCompany} error={errors.for("companyId")} />
    <TextField label="Position" bind:value={input.position} placeholder="z. B. Buchhaltung" />
    <TextField label="E-Mail" disabled={linked} bind:value={input.email} inputmode="email" />
    <TextField label="Telefon" disabled={linked} bind:value={input.phone} inputmode="tel" />
    <TextField label="Mobil" bind:value={input.mobile} inputmode="tel" />
    {#if !input.companyId}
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
      <BillingFields bind:input {methods} error={errors.for} existing={id !== null} paymentLegend="Zahlungswege für diesen Kontakt" person />
    {/if}
    <TextField label="Notiz" bind:value={input.note} multiline class="wide" />
    {#if customFields}
      <CustomFieldsSection model="person" fields={customFields} bind:values={customValues} readonly={false} errors={customErrors(errors.all)} existing={id !== null} class="wide" />
    {/if}
    <div class="dialog-actions wide">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="submit" data-variant="solid" disabled={saving}>{id ? "Speichern" : "Kontakt anlegen"}</Button>
      {#if id}
        <AlertDialog container={document.body} onOpenChange={(open, details) => { if (!open) remove(details.returnValue) }}>
          <AlertDialogTrigger class="quiet-button delete">Kontakt löschen</AlertDialogTrigger>
          <AlertDialogBackdrop />
          <AlertDialogContent>
            <AlertDialogTitle>Kontakt löschen?</AlertDialogTitle>
            <AlertDialogDescription>Bestehende Rechnungen bleiben unverändert. Offene Entwürfe verlieren diesen Ansprechpartner.</AlertDialogDescription>
            <div class="dialog-actions">
              <AlertDialogClose>Abbrechen</AlertDialogClose>
              <AlertDialogClose value="confirm" data-agent-confirm="Löscht den Kontakt aus der Liste">Löschen</AlertDialogClose>
            </div>
          </AlertDialogContent>
        </AlertDialog>
      {/if}
    </div>
  </form>
  <CompanyDialog bind:open={companyOpen} id={null} initialName={companyName} onsaved={companyCreated} />
{/if}
  </DialogContent>
</Dialog>
