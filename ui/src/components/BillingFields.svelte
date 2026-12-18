<script lang="ts">
  import { Field, FieldDescription, FieldLabel } from "@ui-sdk/svelte/field"
  import { NumberInput, NumberInputControl, NumberInputGroup } from "@ui-sdk/svelte/number-input"
  import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/svelte/radio"
  import type { CustomerInput } from "../lib/api/generated/CustomerInput"
  import type { EInvoiceFormat } from "../lib/api/generated/EInvoiceFormat"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import type { TaxMode } from "../lib/api/generated/TaxMode"
  import { taxModeLabels } from "../lib/countries"
  import PaymentChoice from "./PaymentChoice.svelte"
  import TextField from "./TextField.svelte"

  interface Props {
    input: CustomerInput
    methods: PaymentMethod[]
    error: (field: string) => string | undefined
    existing: boolean
    paymentLegend: string
    /** Privatperson: ohne USt-IdNr., Leitweg-ID, E-Rechnungsformat und Reverse Charge. */
    person?: boolean
  }

  let { input = $bindable(), methods, error, existing, paymentLegend, person = false }: Props = $props()
  // Ein schon gesetztes Reverse Charge bleibt sichtbar, damit es sich abwählen lässt.
  const taxModes = $derived(
    Object.entries(taxModeLabels).filter(([value]) => !person || value !== "euReverseCharge" || input.taxMode === value),
  )
</script>

<Field class="wide">
  <FieldLabel>Umsatzsteuer</FieldLabel>
  <RadioGroup value={input.taxMode} onValueChange={(v) => { if (v) input.taxMode = v as TaxMode }} class="radio-row">
    {#each taxModes as [value, label] (value)}
      <label><Radio {value}><RadioIndicator /></Radio>{label}</label>
    {/each}
  </RadioGroup>
  <FieldDescription>Bestimmt Steuersatz und Hinweistext auf der Rechnung.</FieldDescription>
</Field>
{#if !person}<TextField label="USt-IdNr." bind:value={input.vatId} error={error("vatId")} />{/if}
<TextField label="Kundennummer" bind:value={input.customerNumber} placeholder="automatisch" description={existing ? undefined : "Leer lassen für die nächste freie Nummer."} />
<Field>
  <FieldLabel>Zahlungsziel in Tagen</FieldLabel>
  <NumberInput bind:value={input.paymentDays} min={0} step={1}>
    <NumberInputGroup><NumberInputControl placeholder="Standard" /></NumberInputGroup>
  </NumberInput>
  <FieldDescription>Leer lassen für den Standard aus den Einstellungen.</FieldDescription>
</Field>
{#if !person}
<TextField label="Leitweg-ID" bind:value={input.leitwegId} description="Für Rechnungen an Behörden (XRechnung)." />
<Field class="wide">
  <FieldLabel>E-Rechnung</FieldLabel>
  <RadioGroup value={input.eInvoiceFormat} onValueChange={(v) => { if (v) input.eInvoiceFormat = v as EInvoiceFormat }} class="radio-row">
    <label><Radio value="zugferd"><RadioIndicator /></Radio>ZUGFeRD im PDF (Standard)</label>
    <label><Radio value="xrechnung"><RadioIndicator /></Radio>XRechnung (Behörden, Leitweg-ID nötig)</label>
  </RadioGroup>
  <FieldDescription>XRechnung legt zusätzlich eine XML-Datei für Behördenportale ab.</FieldDescription>
</Field>
{/if}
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
  <div class="wide"><PaymentChoice {methods} bind:selected={input.paymentMethodIds} legend={paymentLegend} /></div>
{/if}
