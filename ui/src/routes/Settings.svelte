<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { NumberInput, NumberInputControl, NumberInputDecrement, NumberInputGroup, NumberInputIncrement } from "@ui-sdk/svelte/number-input"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/svelte/tabs"
  import { onMount } from "svelte"
  import TextField from "../components/TextField.svelte"
  import { useApi } from "../lib/api/client"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { parseDecimalDe } from "../lib/format"
  import { formatNumberPreview } from "../lib/numbering"
  import { toast } from "../lib/toast"

  const api = useApi()
  const errors = createErrors()
  let settings = $state<Settings | null>(null)
  let nextNumber = $state<number | null>(1)
  let savedNext = 1
  let taxRates = $state<{ key: number; value: string }[]>([])
  let rateKey = 0
  let rateError = $state<string | undefined>()
  let saving = $state(false)

  onMount(async () => {
    settings = await api.settingsGet()
    taxRates = settings.taxRates.map((r) => ({ key: rateKey++, value: r.replace(".", ",") }))
    nextNumber = savedNext = (await api.sequenceGet()).nextNumber
  })

  const preview = $derived(settings ? formatNumberPreview(settings.numberFormat, nextNumber ?? 1) : "")

  async function save(event: SubmitEvent) {
    event.preventDefault()
    if (!settings) return
    saving = true
    errors.clear()
    try {
      const parsed = taxRates.map((r) => parseDecimalDe(r.value))
      if (parsed.some((r) => r === null) || parsed.length === 0) {
        rateError = "Jeder Steuersatz braucht eine gültige Zahl, z. B. 19 oder 7,5"
        return
      }
      rateError = undefined
      settings.taxRates = parsed as string[]
      settings = await api.settingsSave($state.snapshot(settings))
      if (nextNumber && nextNumber !== savedNext) savedNext = (await api.sequenceSetNext(nextNumber)).nextNumber
      toast("Einstellungen gespeichert")
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  async function chooseLogo() {
    const path = await api.pickLogoFile()
    if (!path) return
    try {
      settings = await api.settingsSetLogo(path)
      toast("Logo übernommen")
    } catch (e) {
      errors.take(e)
    }
  }
</script>

<header class="page-header">
  <h1>Einstellungen</h1>
</header>

{#if settings}
  <form onsubmit={save}>
    <Tabs defaultValue="company">
      <TabsList aria-label="Bereiche der Einstellungen">
        <TabsTab value="company">Firma</TabsTab>
        <TabsTab value="bank">Bank</TabsTab>
        <TabsTab value="tax">Steuer</TabsTab>
        <TabsTab value="invoice">Rechnung</TabsTab>
        <TabsTab value="data">Daten</TabsTab>
      </TabsList>

      <TabsPanel value="company">
        <div class="grid">
          <TextField label="Firmenname" bind:value={settings.company.name} error={errors.for("company.name")} class="wide" />
          <TextField label="Inhaber" bind:value={settings.company.ownerName} />
          <TextField label="Rechtsform" bind:value={settings.company.legalForm} placeholder="z. B. Einzelunternehmen, GmbH" />
          <TextField label="Straße und Hausnummer" bind:value={settings.company.street} error={errors.for("company.street")} class="wide" />
          <TextField label="PLZ" bind:value={settings.company.postalCode} error={errors.for("company.postalCode")} />
          <TextField label="Ort" bind:value={settings.company.city} error={errors.for("company.city")} />
          <TextField label="Telefon" bind:value={settings.company.phone} inputmode="tel" />
          <TextField label="E-Mail" bind:value={settings.company.email} inputmode="email" />
          <TextField label="Website" bind:value={settings.company.website} inputmode="url" />
          <TextField label="Handelsregister (Gericht)" bind:value={settings.company.registerCourt} placeholder="Amtsgericht Köln" />
          <TextField label="Handelsregisternummer" bind:value={settings.company.registerNumber} placeholder="HRB 12345" />
          <TextField label="Geschäftsführung" bind:value={settings.company.managingDirectors} />
        </div>
      </TabsPanel>

      <TabsPanel value="bank">
        <div class="grid">
          <TextField label="Kontoinhaber" bind:value={settings.bank.accountHolder} />
          <TextField label="Bank" bind:value={settings.bank.bankName} />
          <TextField label="IBAN" bind:value={settings.bank.iban} error={errors.for("bank.iban")} />
          <TextField label="BIC" bind:value={settings.bank.bic} />
        </div>
      </TabsPanel>

      <TabsPanel value="tax">
        <div class="grid">
          <TextField label="Steuernummer" bind:value={settings.company.taxNumber} error={errors.for("company.taxNumber")} />
          <TextField label="USt-IdNr." bind:value={settings.company.vatId} error={errors.for("company.vatId")} />
          <fieldset class="rates">
            <legend>Steuersätze in %</legend>
            {#each taxRates as rate, i (rate.key)}
              <div class="rate">
                <Input aria-label={`Steuersatz ${i + 1}`} inputmode="decimal" bind:value={rate.value} />
                <span class="muted">%</span>
                <Button type="button" class="quiet-button" aria-label={`Steuersatz ${i + 1} entfernen`} onclick={() => taxRates.splice(i, 1)}>Entfernen</Button>
              </div>
            {/each}
            <Button type="button" onclick={() => taxRates.push({ key: rateKey++, value: "" })}>Steuersatz hinzufügen</Button>
            {#if rateError ?? errors.for("taxRates")}<p class="error">{rateError ?? errors.for("taxRates")}</p>{/if}
          </fieldset>
          <Field class="wide">
            <label class="switch-row">
              <Switch bind:checked={settings.smallBusiness}><SwitchThumb /></Switch>
              Kleinunternehmer (§ 19 UStG)
            </label>
            <FieldDescription>Rechnungen enthalten dann keine Umsatzsteuer, sondern den Hinweis nach § 19 UStG.</FieldDescription>
          </Field>
          <TextField label="Hinweis Kleinunternehmer" bind:value={settings.notes.smallBusiness} multiline class="wide" />
          <TextField label="Hinweis Reverse Charge" bind:value={settings.notes.reverseCharge} multiline class="wide" />
          <TextField label="Hinweis Drittland" bind:value={settings.notes.thirdCountry} multiline class="wide" />
          <TextField
            label="Hinweis bei 0 % (Steuerbefreiung)"
            bind:value={settings.notes.zeroRate}
            multiline
            class="wide"
            error={errors.for("notes.zeroRate")}
            description="Pflicht, sobald eine Position mit 0 % abgerechnet wird, z. B. „Steuerfrei nach § 4 Nr. 21 UStG.“"
          />
        </div>
      </TabsPanel>

      <TabsPanel value="invoice">
        <div class="grid">
          <TextField
            label="Nummernformat"
            bind:value={settings.numberFormat}
            error={errors.for("numberFormat")}
            description={"Platzhalter: {YYYY} Jahr, {YY} kurzes Jahr, {MM} Monat, {NNNN} Laufnummer"}
          />
          <Field invalid={errors.for("nextNumber") ? true : undefined}>
            <FieldLabel>Nächste Laufnummer</FieldLabel>
            <NumberInput bind:value={nextNumber} min={1} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Laufnummer verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Laufnummer erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>Damit die Nummern lückenlos an deine bisherigen Rechnungen anschließen.</FieldDescription>
            {#if errors.for("nextNumber")}<FieldError match>{errors.for("nextNumber")}</FieldError>{/if}
          </Field>
          <p class="preview wide">Nächste Nummer: {preview}</p>
          <Field class="wide">
            <label class="switch-row">
              <Switch bind:checked={settings.yearlyReset}><SwitchThumb /></Switch>
              Laufnummer jedes Jahr neu bei 1 beginnen
            </label>
          </Field>
          <Field>
            <FieldLabel>Zahlungsziel in Tagen</FieldLabel>
            <NumberInput bind:value={settings.defaultPaymentDays} min={0} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Zahlungsziel verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Zahlungsziel erhöhen" />
              </NumberInputGroup>
            </NumberInput>
          </Field>
          <TextField
            label="Format Kundennummer"
            bind:value={settings.customerNumberFormat}
            error={errors.for("customerNumberFormat")}
            description={"Neue Kunden bekommen automatisch eine Nummer, z. B. K-{NNNN}"}
          />
          <Field invalid={errors.for("nextCustomerNumber") ? true : undefined}>
            <FieldLabel>Nächste Kundennummer</FieldLabel>
            <NumberInput bind:value={settings.nextCustomerNumber} min={1} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Kundennummer verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Kundennummer erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>Nächste: {formatNumberPreview(settings.customerNumberFormat, settings.nextCustomerNumber ?? 1)}</FieldDescription>
            {#if errors.for("nextCustomerNumber")}<FieldError match>{errors.for("nextCustomerNumber")}</FieldError>{/if}
          </Field>
          <TextField label="Einleitungstext" bind:value={settings.introText} multiline class="wide" />
          <TextField label="Schlusstext" bind:value={settings.closingText} multiline class="wide" />
          <div class="wide logo-row">
            <span>Logo: {settings.logoFile ?? "keins"}</span>
            <Button type="button" onclick={chooseLogo}>Logo wählen…</Button>
          </div>
        </div>
      </TabsPanel>

      <TabsPanel value="data">
        <p>Alle Daten liegen lokal auf diesem Rechner. Täglich wird automatisch eine Sicherung angelegt.</p>
        <Button type="button" onclick={() => api.appOpenDataDir()}>Datenordner öffnen</Button>
      </TabsPanel>
    </Tabs>

    <div class="actions">
      <Button type="submit" disabled={saving}>Speichern</Button>
    </div>
  </form>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem 1.5rem;
    max-width: 52rem;
    padding-block: 1rem;
  }
  .grid :global(.wide) {
    grid-column: 1 / -1;
  }
  .rates {
    border: 0;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.4rem;
  }
  .rates legend {
    font-weight: 500;
    font-size: var(--ui-font-size);
    margin-bottom: 0.4rem;
  }
  .rate {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .rate :global(input) {
    width: 6rem;
    text-align: end;
  }
  .error {
    color: var(--alert);
    margin: 0;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .preview {
    margin: 0;
    color: var(--ui-muted-foreground);
  }
  .logo-row {
    display: flex;
    align-items: center;
    gap: 1rem;
  }
  .actions {
    margin-top: 1rem;
  }
</style>
