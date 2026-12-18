<script lang="ts">
  import { ApiError, useApi, type CustomValues } from "../../lib/api/client"
  import type { ContactSourceInfo } from "../../lib/api/generated/ContactSourceInfo"
  import type { Customer } from "../../lib/api/generated/Customer"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomValue } from "../../lib/api/generated/CustomValue"
  import type { LinkInfo } from "../../lib/api/generated/LinkInfo"
  import { taxModeLabels } from "../../lib/countries"
  import { parseDecimalDe } from "../../lib/format"
  import { isBillable } from "../../lib/people"
  import AddressBookLink from "../AddressBookLink.svelte"
  import { activeFields, displayValue } from "../custom/values"
  import AddressField from "./AddressField.svelte"
  import DetailCard from "./DetailCard.svelte"
  import InlineField from "./InlineField.svelte"
  import SelectField from "./SelectField.svelte"

  interface Props {
    record: Customer
    link: LinkInfo | null
    source: ContactSourceInfo | null
    /** Neu geladene eigene Felder nach Änderungen von außen. */
    version: number
    onchanged: (record: Customer) => void
    onlinkchanged: () => void
  }

  const { record, link, source, version, onchanged, onlinkchanged }: Props = $props()
  const api = useApi()
  const NONE = "none"
  const model = $derived(record.kind === "company" ? "company" : "person")
  let fields = $state<CustomField[]>([])
  let values = $state<CustomValues>({})

  $effect(() => {
    void version
    const m = model
    const id = record.id
    void Promise.all([api.customFields(m), api.customValues(m, id)]).then(([f, v]) => {
      fields = activeFields(f)
      values = v
    })
  })

  const locked = $derived(link !== null)
  const billable = $derived(isBillable(record))
  // Privatpersonen: Reverse Charge nur, solange es noch gesetzt ist.
  const taxItems = $derived(
    Object.entries(taxModeLabels)
      .filter(([value]) => record.kind === "company" || value !== "euReverseCharge" || record.taxMode === value)
      .map(([value, label]) => ({ value, label })),
  )
  const formatItems = [
    { value: "zugferd", label: "ZUGFeRD im PDF" },
    { value: "xrechnung", label: "XRechnung" },
  ]

  async function save(key: string, value: unknown) {
    onchanged(await api.customersUpdateField(record.id, key, value))
  }

  async function saveCustom(f: CustomField, value: CustomValue | null) {
    await save(`custom.${f.id}`, value)
    values = await api.customValues(model, record.id)
  }

  const invalid = (field: string, message: string) => new ApiError({ code: "validation", message, issues: [{ field, message }] })

  function customText(f: CustomField, v: CustomValue | undefined) {
    if (!v) return ""
    if (v.type === "number") return v.value.replace(".", ",")
    return v.type === "text" ? v.value : ""
  }

  function saveCustomText(f: CustomField, text: string) {
    const t = text.trim()
    if (!t) return saveCustom(f, null)
    if (f.fieldType === "number" || f.fieldType === "amount") {
      const n = parseDecimalDe(t)
      if (n === null) throw invalid(`custom.${f.id}`, "Bitte eine Zahl eingeben")
      return saveCustom(f, { type: "number", value: n })
    }
    return saveCustom(f, { type: "text", value: text })
  }

  const TEXTISH = ["text", "longText", "email", "phone", "url", "number", "amount"]
</script>

<DetailCard card="details" title="Details">
  <dl class="inline-fields">
    {#if record.kind === "company"}
      <InlineField label="Firmenname" value={record.companyName} locked={locked} onsave={(v) => save("companyName", v)} />
    {:else}
      <InlineField label="Vorname" value={record.firstName} locked={locked} onsave={(v) => save("firstName", v)} />
      <InlineField label="Nachname" value={record.lastName} locked={locked} onsave={(v) => save("lastName", v)} />
      <InlineField label="Position" value={record.position} onsave={(v) => save("position", v)} />
    {/if}
    <InlineField label="E-Mail" value={record.email} inputmode="email" locked={locked} onsave={(v) => save("email", v)} />
    <InlineField label="Telefon" value={record.phone} inputmode="tel" locked={locked} onsave={(v) => save("phone", v)} />
    {#if record.kind === "person"}
      <InlineField label="Mobil" value={record.mobile} inputmode="tel" onsave={(v) => save("mobile", v)} />
    {/if}
    {#if billable}
      <AddressField value={record} {locked} onsave={(v) => save("address", v)} />
      <InlineField label="Kundennummer" value={record.customerNumber} onsave={(v) => save("customerNumber", v)} />
      <SelectField label="Umsatzsteuer" value={record.taxMode} items={taxItems} onsave={(v) => save("taxMode", v)} />
      {#if record.kind === "company"}<InlineField label="USt-IdNr." value={record.vatId} onsave={(v) => save("vatId", v)} />{/if}
      <InlineField
        label="Zahlungsziel"
        value={record.paymentDays === null ? "" : String(record.paymentDays)}
        display={record.paymentDays === null ? "Standard" : `${record.paymentDays} Tage`}
        inputmode="numeric"
        onsave={(v) => save("paymentDays", v.trim() === "" ? null : v.trim())}
      />
      {#if record.kind === "company"}
        <SelectField label="E-Rechnung" value={record.eInvoiceFormat} items={formatItems} onsave={(v) => save("eInvoiceFormat", v)} />
        <InlineField label="Leitweg-ID" value={record.leitwegId} onsave={(v) => save("leitwegId", v)} />
      {/if}
    {/if}
    <InlineField label="Notiz" value={record.note} multiline onsave={(v) => save("note", v)} />
    {#each fields as f (f.id)}
      {@const v = values[f.id]}
      {#if TEXTISH.includes(f.fieldType)}
        <InlineField
          label={f.label}
          value={customText(f, v)}
          display={v ? displayValue(f, v) : ""}
          multiline={f.fieldType === "longText"}
          inputmode={f.fieldType === "number" || f.fieldType === "amount" ? "decimal" : undefined}
          onsave={(t) => saveCustomText(f, t)}
        />
      {:else if f.fieldType === "select"}
        {@const items = [{ value: NONE, label: "–" }, ...f.options.filter((o) => !o.hidden || (v?.type === "option" && v.value === o.id)).map((o) => ({ value: o.id, label: o.label }))]}
        <SelectField
          label={f.label}
          value={v?.type === "option" ? v.value : NONE}
          {items}
          onsave={(id) => saveCustom(f, id === NONE ? null : { type: "option", value: id })}
        />
      {:else}
        <div class="inline-field"><dt>{f.label}</dt><dd><span class="value">{displayValue(f, v)}</span></dd></div>
      {/if}
    {/each}
  </dl>
  {#if link || source}
    <div class="address-book">
      {#if link}<span class="label-caps">Mit Adressbuch verknüpft</span>{/if}
      <AddressBookLink id={record.id} {link} {source} openable={false} onchanged={onlinkchanged} />
    </div>
  {/if}
</DetailCard>

<style>
  .address-book {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.9rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--rule-soft);
  }
</style>
