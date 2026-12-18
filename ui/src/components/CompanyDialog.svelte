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
  import type { Customer } from "../lib/api/generated/Customer"
  import { createDirty } from "../lib/dirty.svelte"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import BillingFields from "./BillingFields.svelte"
  import TextField from "./TextField.svelte"
  import { toApiError, useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import CustomFieldsSection from "./custom/CustomFieldsSection.svelte"
  import { customErrors } from "./custom/values"
  import type { CustomerInput } from "../lib/api/generated/CustomerInput"
  import { countries } from "../lib/countries"
  import { emptyCustomer } from "../lib/people"
  import { createErrors } from "../lib/errors.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    open: boolean
    id: string | null
    /** Vorbelegter Firmenname für eine neue Firma. */
    initialName?: string
    onsaved: (company?: Customer) => void
    ondeleted?: () => void
  }

  let { open = $bindable(), id, initialName = "", onsaved, ondeleted }: Props = $props()
  const api = useApi()
  const errors = createErrors()

  let input = $state<CustomerInput>(emptyCustomer("company"))
  let loaded = $state(false)
  let methods = $state<PaymentMethod[]>([])
  onMount(async () => (methods = (await api.settingsGet()).paymentMethods))
  let saving = $state(false)
  let linked = $state(false)
  let contactCount = $state(0)
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})
  // Mit ungespeicherten Änderungen schließt ein Klick neben den Dialog ihn nicht.
  const inputDirty = createDirty(() => input)
  const customDirty = createDirty(() => customValues)
  const dirty = $derived(inputDirty.dirty || customDirty.dirty)
  const baseline = (d: { reset(): void }) => void tick().then(() => d.reset())

  $effect(() => {
    if (!open) return
    errors.clear()
    const current = id
    loaded = false
    linked = false
    contactCount = 0
    customFields = null
    customValues = {}
    inputDirty.clear()
    customDirty.clear()
    if (!current) {
      input = { ...emptyCustomer("company"), companyName: initialName }
      loaded = true
      baseline(inputDirty)
      void api.customFields("company").then((f) => {
        if (!open || id !== current) return
        customFields = f
        baseline(customDirty)
      })
      return
    }
    void Promise.all([api.customFields("company"), api.customValues("company", current)]).then(([f, v]) => {
      if (!open || id !== current) return
      customValues = v
      customFields = f
      baseline(customDirty)
    })
    api.contactsLinkOf(current).then((l) => (linked = l !== null))
    api.customersContactsOf(current).then((list) => (contactCount = list.length))
    api.customersGet(current).then(({ id: _, createdAt, updatedAt, ...rest }) => {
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
      // Ohne geladenen Abschnitt bleibt `custom` weg; der Core lässt die Werte dann unverändert.
      const data = { ...$state.snapshot(input), kind: "company" as const, companyId: null, custom: customFields ? $state.snapshot(customValues) : undefined }
      const saved = id ? await api.customersUpdate(id, data) : await api.customersCreate(data)
      toast(id ? "Firma gespeichert" : "Firma angelegt")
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
    toast("Firma gelöscht")
    open = false
    if (ondeleted) ondeleted()
    else onsaved()
  }
</script>

<Dialog bind:open closeOnOutsidePress={!dirty}>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog">
    <DialogTitle>{id ? "Firma bearbeiten" : "Neue Firma"}</DialogTitle>
    <DialogDescription>Anschrift und Steuerangaben erscheinen so auf der Rechnung. Die Anschrift ist erst nötig, wenn ein Angebot, eine Rechnung oder eine Auftragsbestätigung rausgeht.</DialogDescription>
{#if loaded}
  <form onsubmit={save} class="dialog-form">
    {#if linked}<p class="wide muted">Name, Anschrift, E-Mail und Telefon kommen aus dem Adressbuch. Änderungen bitte dort vornehmen („Im Adressbuch bearbeiten“).</p>{/if}
    <TextField label="Firmenname" disabled={linked} bind:value={input.companyName} error={errors.for("companyName")} class="wide" />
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
    <TextField label="Telefon" disabled={linked} bind:value={input.phone} inputmode="tel" />
    <BillingFields bind:input {methods} error={errors.for} existing={id !== null} paymentLegend="Zahlungswege für diese Firma" />
    <TextField label="Notiz" bind:value={input.note} multiline class="wide" />
    {#if customFields}
      <CustomFieldsSection model="company" fields={customFields} bind:values={customValues} readonly={false} errors={customErrors(errors.all)} existing={id !== null} class="wide" />
    {/if}
    <div class="dialog-actions wide">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="submit" data-variant="solid" disabled={saving}>{id ? "Speichern" : "Firma anlegen"}</Button>
      {#if id}
        <AlertDialog container={document.body} onOpenChange={(open, details) => { if (!open) remove(details.returnValue) }}>
          <AlertDialogTrigger class="quiet-button delete">Firma löschen</AlertDialogTrigger>
          <AlertDialogBackdrop />
          <AlertDialogContent>
            <AlertDialogTitle>Firma löschen?</AlertDialogTitle>
            <AlertDialogDescription>
              Bestehende Rechnungen bleiben unverändert.
              {#if contactCount === 1}1 Kontakt wird von der Firma gelöst und bleibt als Kontakt ohne Firma erhalten.{:else if contactCount > 1}{contactCount} Kontakte werden von der Firma gelöst und bleiben als Kontakte ohne Firma erhalten.{/if}
            </AlertDialogDescription>
            <div class="dialog-actions">
              <AlertDialogClose>Abbrechen</AlertDialogClose>
              <AlertDialogClose value="confirm" data-agent-confirm="Löscht die Firma aus der Liste">Löschen</AlertDialogClose>
            </div>
          </AlertDialogContent>
        </AlertDialog>
      {/if}
    </div>
  </form>
{/if}
  </DialogContent>
</Dialog>
