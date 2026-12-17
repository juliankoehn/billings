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
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { NumberInput, NumberInputControl, NumberInputDecrement, NumberInputGroup, NumberInputIncrement } from "@ui-sdk/svelte/number-input"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/svelte/tabs"
  import { onMount } from "svelte"
  import DesignPanel from "../components/design/DesignPanel.svelte"
  import ContactsIntegration from "../components/ContactsIntegration.svelte"
  import DataModelSettings from "../components/custom/DataModelSettings.svelte"
  import PaymentMethods from "../components/PaymentMethods.svelte"
  import TaxRates from "../components/TaxRates.svelte"
  import TextField from "../components/TextField.svelte"
  import PlaceholderMenu from "../components/custom/PlaceholderMenu.svelte"
  import { useApi } from "../lib/api/client"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { formatNumberPreview } from "../lib/numbering"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  const api = useApi()
  const errors = createErrors()
  const router = useRouter()
  let settings = $state<Settings | null>(null)
  let nextNumber = $state<number | null>(1)
  let savedNext = 1
  let saving = $state(false)
  let tab = $state<string | null>(null)
  tab = (router.route.name === "settings" && router.route.tab) || "company"
  $effect(() => {
    const r = router.route
    if (r.name === "settings" && r.tab) tab = r.tab
  })
  // Vorgabetexte, die der Core bei einer Schlüsseländerung eines eigenen Felds umschreibt.
  const TEMPLATE_TEXTS = ["introText", "closingText", "offerIntroText", "offerClosingText", "confirmationIntroText"] as const
  type TemplateText = (typeof TEMPLATE_TEXTS)[number]
  // Server-Stand der Vorgabetexte beim letzten Laden/Speichern; Abweichung = lokal bearbeitet.
  let loadedTexts: Record<TemplateText, string> | null = null
  const remember = (s: Settings) => (loadedTexts = Object.fromEntries(TEMPLATE_TEXTS.map((k) => [k, s[k]])) as Record<TemplateText, string>)

  /** Übernimmt vom Server geänderte Vorgabetexte, sofern sie hier nicht bearbeitet wurden. */
  function takeServerTexts(current: Settings) {
    if (!settings || !loadedTexts) return
    for (const k of TEMPLATE_TEXTS) if (settings[k] === loadedTexts[k]) settings[k] = current[k]
    remember(current)
  }

  async function modelChanged() {
    takeServerTexts(await api.settingsGet())
  }

  let version = $state<string | null>(null)
  let autoUpdate = $state(false)

  onMount(async () => {
    settings = await api.settingsGet()
    remember(settings)
    nextNumber = savedNext = (await api.sequenceGet()).nextNumber
    version = await api.appVersion().catch(() => null)
    autoUpdate = await api.appUpdateAllowed().catch(() => false)
  })

  const preview = $derived(settings ? formatNumberPreview(settings.numberFormat, nextNumber ?? 1) : "")

  async function save(event: SubmitEvent) {
    event.preventDefault()
    if (!settings || tab === "integrations" || tab === "datamodel") return
    saving = true
    errors.clear()
    try {
      const current = await api.settingsGet()
      settings.taxRates = current.taxRates
      settings.paymentMethods = current.paymentMethods
      settings.design = current.design
      settings.logoFile = current.logoFile
      takeServerTexts(current)
      settings = await api.settingsSave($state.snapshot(settings))
      remember(settings)
      if (nextNumber && nextNumber !== savedNext) savedNext = (await api.sequenceSetNext(nextNumber)).nextNumber
      toast("Einstellungen gespeichert")
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

</script>

<header class="page-header">
  <h1>Einstellungen</h1>
</header>

{#if settings}
  <form onsubmit={save}>
    <Tabs bind:value={tab}>
      <TabsList aria-label="Bereiche der Einstellungen">
        <TabsTab value="company">Firma</TabsTab>
        <TabsTab value="payment">Zahlung</TabsTab>
        <TabsTab value="tax">Steuer</TabsTab>
        <TabsTab value="invoice">Rechnung</TabsTab>
        <TabsTab value="offers">Angebote</TabsTab>
        <TabsTab value="numbers">Nummernkreise</TabsTab>
        <TabsTab value="design">Design</TabsTab>
        <TabsTab value="data">Daten</TabsTab>
        <TabsTab value="datamodel">Datenmodell</TabsTab>
        <TabsTab value="integrations">Integrationen</TabsTab>
        <TabsTab value="info">Info</TabsTab>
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

      <TabsPanel value="payment">
        <PaymentMethods bind:methods={settings.paymentMethods} />
      </TabsPanel>

      <TabsPanel value="tax">
        <div class="grid">
          <TextField label="Steuernummer" bind:value={settings.company.taxNumber} error={errors.for("company.taxNumber")} />
          <TextField label="USt-IdNr." bind:value={settings.company.vatId} error={errors.for("company.vatId")} />
          <div class="wide-ish"><TaxRates bind:rates={settings.taxRates} /></div>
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
          <Field class="wide">
            <label class="switch-row">
              <Switch bind:checked={settings.zugferd}><SwitchThumb /></Switch>
              E-Rechnung (ZUGFeRD) in jede Rechnung einbetten
            </label>
            <FieldDescription>Das PDF enthält zusätzlich die strukturierte Rechnung nach EN 16931. Buchhaltungsprogramme lesen sie automatisch aus, für Menschen bleibt es ein normales PDF.</FieldDescription>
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
          <PlaceholderMenu scope="invoice" bind:value={settings.introText} label="Einleitungstext" class="wide">
            <TextField label="Einleitungstext" bind:value={settings.introText} multiline />
          </PlaceholderMenu>
          <PlaceholderMenu scope="invoice" bind:value={settings.closingText} label="Schlusstext" class="wide">
            <TextField label="Schlusstext" bind:value={settings.closingText} multiline />
          </PlaceholderMenu>
        </div>
      </TabsPanel>

      <TabsPanel value="numbers">
        <p class="intro">Platzhalter überall: {"{YYYY}"} Jahr, {"{YY}"} kurzes Jahr, {"{MM}"} Monat, {"{NNNN}"} Laufnummer mit Stellenzahl.</p>
        <h2 class="group">Rechnungen</h2>
        <div class="grid">
          <TextField
            label="Nummernformat"
            bind:value={settings.numberFormat}
            error={errors.for("numberFormat")}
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
        </div>
        <h2 class="group">Firmen und Kontakte</h2>
        <div class="grid">
          <TextField
            label="Format Kundennummer"
            bind:value={settings.customerNumberFormat}
            error={errors.for("customerNumberFormat")}
            description={"Neue Firmen und Kontakte ohne Firma bekommen automatisch eine Nummer, z. B. K-{NNNN}"}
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
        </div>
        <h2 class="group">Projekte</h2>
        <div class="grid">
          <TextField
            label="Format Projektnummer"
            bind:value={settings.projectNumberFormat}
            error={errors.for("projectNumberFormat")}
            description={"Leer lassen, wenn Projekte keine Nummer bekommen sollen"}
          />
          <Field invalid={errors.for("nextProjectNumber") ? true : undefined}>
            <FieldLabel>Nächste Projektnummer</FieldLabel>
            <NumberInput bind:value={settings.nextProjectNumber} min={1} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Projektnummer verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Projektnummer erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>{settings.projectNumberFormat.trim() ? `Nächste: ${formatNumberPreview(settings.projectNumberFormat, settings.nextProjectNumber ?? 1)}` : "Ausgeschaltet"}</FieldDescription>
            {#if errors.for("nextProjectNumber")}<FieldError match>{errors.for("nextProjectNumber")}</FieldError>{/if}
          </Field>
        </div>
        <h2 class="group">Angebote</h2>
        <div class="grid">
          <TextField label="Format Angebotsnummer" bind:value={settings.offerNumberFormat} error={errors.for("offerNumberFormat")} />
          <Field invalid={errors.for("nextOfferNumber") ? true : undefined}>
            <FieldLabel>Nächste Angebotsnummer</FieldLabel>
            <NumberInput bind:value={settings.nextOfferNumber} min={1} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Angebotsnummer verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Angebotsnummer erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>Nächste: {formatNumberPreview(settings.offerNumberFormat, settings.nextOfferNumber ?? 1)}</FieldDescription>
            {#if errors.for("nextOfferNumber")}<FieldError match>{errors.for("nextOfferNumber")}</FieldError>{/if}
          </Field>
        </div>
        <h2 class="group">Auftragsbestätigungen</h2>
        <div class="grid">
          <TextField label="Format Auftragsbestätigung" bind:value={settings.confirmationNumberFormat} error={errors.for("confirmationNumberFormat")} />
          <Field invalid={errors.for("nextConfirmationNumber") ? true : undefined}>
            <FieldLabel>Nächste AB-Nummer</FieldLabel>
            <NumberInput bind:value={settings.nextConfirmationNumber} min={1} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="AB-Nummer verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="AB-Nummer erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>Nächste: {formatNumberPreview(settings.confirmationNumberFormat, settings.nextConfirmationNumber ?? 1)}</FieldDescription>
            {#if errors.for("nextConfirmationNumber")}<FieldError match>{errors.for("nextConfirmationNumber")}</FieldError>{/if}
          </Field>
        </div>
      </TabsPanel>

      <TabsPanel value="offers">
        <div class="grid">
          <Field invalid={errors.for("offerValidDays") ? true : undefined}>
            <FieldLabel>Angebote gültig (Tage)</FieldLabel>
            <NumberInput bind:value={settings.offerValidDays} min={1} max={365} step={1}>
              <NumberInputGroup>
                <NumberInputDecrement aria-label="Gültigkeit verringern" />
                <NumberInputControl />
                <NumberInputIncrement aria-label="Gültigkeit erhöhen" />
              </NumberInputGroup>
            </NumberInput>
            <FieldDescription>Neue Angebote sind so lange gültig; im Angebot änderbar.</FieldDescription>
            {#if errors.for("offerValidDays")}<FieldError match>{errors.for("offerValidDays")}</FieldError>{/if}
          </Field>
          <PlaceholderMenu scope="offer" bind:value={settings.offerIntroText} label="Einleitungstext Angebot" class="wide">
            <TextField label="Einleitungstext Angebot" bind:value={settings.offerIntroText} multiline />
          </PlaceholderMenu>
          <PlaceholderMenu scope="offer" bind:value={settings.offerClosingText} label="Schlusstext Angebot" class="wide">
            <TextField label="Schlusstext Angebot" bind:value={settings.offerClosingText} multiline />
          </PlaceholderMenu>
          <PlaceholderMenu scope="offer" bind:value={settings.confirmationIntroText} label="Einleitungstext Auftragsbestätigung" class="wide">
            <TextField
              label="Einleitungstext Auftragsbestätigung"
              bind:value={settings.confirmationIntroText}
              multiline
              description={"{Nummer} und {Datum} werden durch Nummer und Datum des Angebots ersetzt."}
            />
          </PlaceholderMenu>
        </div>
      </TabsPanel>

      <TabsPanel value="design">
        <DesignPanel />
      </TabsPanel>

      <TabsPanel value="data">
        <p>Alle Daten liegen lokal auf diesem Rechner. Täglich wird automatisch eine Sicherung angelegt.</p>
        <Button type="button" onclick={() => api.appOpenDataDir()}>Datenordner öffnen</Button>
      </TabsPanel>

      <TabsPanel value="datamodel">
        <DataModelSettings onchange={() => void modelChanged().catch(() => {})} />
      </TabsPanel>

      <TabsPanel value="integrations">
        <ContactsIntegration />
      </TabsPanel>

      <TabsPanel value="info">
        <div class="about">
          <h2>Billings</h2>
          <p class="version">{version ? `Version ${version}` : "Version unbekannt"}</p>
          <p class="preview">
            {autoUpdate
              ? "Updates werden automatisch geladen und beim nächsten Start aktiv."
              : "Updates kommen über die Paketverwaltung, mit der Billings installiert wurde."}
          </p>
        </div>
      </TabsPanel>
    </Tabs>

    {#if tab !== "payment" && tab !== "data" && tab !== "datamodel" && tab !== "integrations" && tab !== "design" && tab !== "info"}
      <div class="actions">
        <Button type="submit" data-variant="solid" disabled={saving}>Speichern</Button>
      </div>
    {/if}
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
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .preview {
    margin: 0;
    color: var(--ui-muted-foreground);
  }
  .actions {
    margin-top: 1rem;
  }
  .intro {
    margin: 1rem 0 0;
    color: var(--ui-muted-foreground);
  }
  h2.group {
    font-size: 1rem;
    margin: 1.5rem 0 0;
  }
  .about {
    padding-block: 1rem;
  }
  .about h2 {
    margin: 0;
    font-size: 1.25rem;
  }
  .version {
    margin: 0.25rem 0 0.75rem;
    font-variant-numeric: tabular-nums;
  }
</style>
