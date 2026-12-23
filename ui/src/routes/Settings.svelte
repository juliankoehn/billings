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
  import { onMount } from "svelte"
  import DesignPanel from "../components/design/DesignPanel.svelte"
  import ContactsIntegration from "../components/ContactsIntegration.svelte"
  import DataModel from "../components/custom/DataModel.svelte"
  import TagSettings from "../components/crm/TagSettings.svelte"
  import ActivityTypeSettings from "../components/activity/ActivityTypeSettings.svelte"
  import SettingsNav from "../components/settings/SettingsNav.svelte"
  import { SETTINGS_SECTIONS, sectionOf } from "../components/settings/sections"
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
  import type { MailAccount } from "../lib/api/generated/MailAccount"
  import type { MailClientInfo } from "../lib/api/generated/MailClientInfo"
  import type { MailSettings } from "../lib/api/generated/MailSettings"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"

  const api = useApi()
  const errors = createErrors()
  const router = useRouter()
  let settings = $state<Settings | null>(null)
  let nextNumber = $state<number | null>(1)
  let savedNext = 1
  let saving = $state(false)
  const route = $derived(router.route.name === "settings" ? router.route : null)
  const section = $derived(sectionOf(route?.tab))
  // Unbekannter Bereich: Unternehmen zeigen und die Adresse dazu passend umschreiben.
  $effect(() => {
    if (route?.tab && !SETTINGS_SECTIONS.some((s) => s.id === route.tab)) router.redirect("#/settings/company")
  })
  const tab = $derived(section.id)

  // Beim Bereichswechsel nicht in der alten Scrollposition hängen bleiben:
  // Ist der Inhalt schon über die Kopfzeile hinaus gescrollt, auf den Anfang
  // des Inhalts zurück, sodass die (sticky) Navigation an ihrer Stelle bleibt.
  let layout = $state<HTMLDivElement>()
  let lastTab: string | undefined
  $effect(() => {
    const current = tab
    if (lastTab !== undefined && lastTab !== current && layout) {
      let scroller = layout.parentElement
      while (scroller && !/(auto|scroll)/.test(getComputedStyle(scroller).overflowY)) scroller = scroller.parentElement
      if (scroller) {
        const top = layout.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop
        if (scroller.scrollTop > top) scroller.scrollTop = top
      }
    }
    lastTab = current
  })
  const FORM_SECTIONS = ["company", "tax", "invoice", "numbers", "offers", "mail"]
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

  // E-Mail-Versand: Mailprogramm und Konto gelten nur für diesen Rechner.
  const NO_CHOICE = "none"
  let mailClients = $state<MailClientInfo[]>([])
  let mailAccounts = $state<MailAccount[]>([])
  let mailClient = $state(NO_CHOICE)
  let mailAccount = $state(NO_CHOICE)
  let offerAccount = $state(NO_CHOICE)
  let savedMail: MailSettings = { client: null, account: null }
  const mailInfo = $derived(mailClients.find((c) => c.id === mailClient))

  async function loadAccounts(client: string) {
    mailAccounts = client === NO_CHOICE ? [] : await api.mailAccounts(client).catch(() => [])
    if (!mailAccounts.some((a) => a.id === mailAccount)) mailAccount = NO_CHOICE
    if (!mailAccounts.some((a) => a.id === offerAccount)) offerAccount = NO_CHOICE
  }

  async function loadMail() {
    const [clients, current] = await Promise.all([api.mailClients().catch(() => []), api.mailSettingsGet().catch(() => savedMail)])
    mailClients = clients
    savedMail = current
    mailClient = current.client ?? NO_CHOICE
    mailAccount = current.account ?? NO_CHOICE
    await loadAccounts(mailClient)
    mailAccount = current.account ?? NO_CHOICE
    offerAccount = current.offerAccount ?? NO_CHOICE
  }

  let version = $state<string | null>(null)
  let autoUpdate = $state(false)

  onMount(async () => {
    settings = await api.settingsGet()
    remember(settings)
    nextNumber = savedNext = (await api.sequenceGet()).nextNumber
    await loadMail()
    version = await api.appVersion().catch(() => null)
    autoUpdate = await api.appUpdateAllowed().catch(() => false)
  })

  const preview = $derived(settings ? formatNumberPreview(settings.numberFormat, nextNumber ?? 1) : "")

  async function save(event: SubmitEvent) {
    event.preventDefault()
    if (!settings || !FORM_SECTIONS.includes(tab)) return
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
      if (tab === "mail") {
        savedMail = await api.mailSettingsSave({
          client: mailClient === NO_CHOICE ? null : mailClient,
          account: mailClient === NO_CHOICE || mailAccount === NO_CHOICE ? null : mailAccount,
          offerAccount: mailClient === NO_CHOICE || offerAccount === NO_CHOICE ? null : offerAccount,
        })
      }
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

<div class="settings-layout" bind:this={layout}>
  <SettingsNav current={tab} />
  <div class="settings-content" data-transition-scope>
    {#if settings}
      {#if tab !== "datamodel" && tab !== "tags" && tab !== "activity-types"}<h2 class="section-title">{section.label}</h2>{/if}
      {#if FORM_SECTIONS.includes(tab)}
        <form onsubmit={save}>
          {#if tab === "company"}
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
          {:else if tab === "tax"}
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
          {:else if tab === "invoice"}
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
          {:else if tab === "mail"}
            <div class="grid">
              <Field class="wide">
                <FieldLabel>Mailprogramm</FieldLabel>
                <Select
                  bind:value={mailClient}
                  onValueChange={(v) => void loadAccounts(v ?? NO_CHOICE)}
                  items={[{ value: NO_CHOICE, label: "Keins (kein Mailversand)" }, ...mailClients.map((c) => ({ value: c.id, label: c.name }))]}
                >
                  <SelectTrigger aria-label="Mailprogramm"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value={NO_CHOICE}>Keins (kein Mailversand)</SelectItem>
                    {#each mailClients as c (c.id)}<SelectItem value={c.id}>{c.name}</SelectItem>{/each}
                  </SelectContent>
                </Select>
                <FieldDescription>
                  Ist ein Mailprogramm gewählt, erscheint bei gestellten Rechnungen und abgeschlossenen Angeboten „Per Mail senden“. Billings bereitet die Mail mit dem PDF nur vor; abgesendet wird im Mailprogramm. Die Wahl gilt nur für diesen Rechner.
                  {#if mailInfo && !mailInfo.available}<br />Dieses Mailprogramm wurde auf diesem Rechner nicht gefunden.{/if}
                </FieldDescription>
              </Field>
              {#if mailInfo?.supportsAccounts}
                <Field class="wide">
                  <FieldLabel>Konto für Rechnungen</FieldLabel>
                  <Select
                    bind:value={mailAccount}
                    items={[{ value: NO_CHOICE, label: "Standardkonto des Mailprogramms" }, ...mailAccounts.map((a) => ({ value: a.id, label: a.label }))]}
                  >
                    <SelectTrigger aria-label="Konto für Rechnungen"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value={NO_CHOICE}>Standardkonto des Mailprogramms</SelectItem>
                      {#each mailAccounts as a (a.id)}<SelectItem value={a.id}>{a.label}</SelectItem>{/each}
                    </SelectContent>
                  </Select>
                  <FieldDescription>Von diesem Konto werden Rechnungen abgesendet.</FieldDescription>
                </Field>
                <Field class="wide">
                  <FieldLabel>Konto für Angebote</FieldLabel>
                  <Select
                    bind:value={offerAccount}
                    items={[{ value: NO_CHOICE, label: "Wie Rechnungen" }, ...mailAccounts.map((a) => ({ value: a.id, label: a.label }))]}
                  >
                    <SelectTrigger aria-label="Konto für Angebote"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectItem value={NO_CHOICE}>Wie Rechnungen</SelectItem>
                      {#each mailAccounts as a (a.id)}<SelectItem value={a.id}>{a.label}</SelectItem>{/each}
                    </SelectContent>
                  </Select>
                  <FieldDescription>Von diesem Konto werden Angebote abgesendet.</FieldDescription>
                </Field>
              {/if}
              <TextField
                label="Betreff Rechnung"
                bind:value={settings.invoiceMailSubject}
                class="wide"
                description="Platzhalter: {'{Nummer}'}, {'{Kunde}'}, {'{Betrag}'}, {'{Datum}'}, {'{Faellig}'}, {'{Firma}'}"
              />
              <TextField label="Text Rechnung" bind:value={settings.invoiceMailBody} multiline class="wide" description="Gleiche Platzhalter wie im Betreff. Empfänger ist die E-Mail-Adresse des Kunden." />
              <TextField
                label="Betreff Angebot"
                bind:value={settings.offerMailSubject}
                class="wide"
                description="Platzhalter: {'{Nummer}'}, {'{Kunde}'}, {'{Betrag}'}, {'{Datum}'}, {'{Gueltig}'}, {'{Firma}'}"
              />
              <TextField label="Text Angebot" bind:value={settings.offerMailBody} multiline class="wide" description="Gleiche Platzhalter wie im Betreff Angebot." />
            </div>
          {:else if tab === "numbers"}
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
          {:else if tab === "offers"}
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
          {/if}
          <div class="actions">
            <Button type="submit" data-variant="solid" disabled={saving}>Speichern</Button>
          </div>
        </form>
      {:else if tab === "payment"}
        <PaymentMethods bind:methods={settings.paymentMethods} />
      {:else if tab === "design"}
        <DesignPanel />
      {:else if tab === "data"}
        <p>Alle Daten liegen lokal auf diesem Rechner. Täglich wird automatisch eine Sicherung angelegt.</p>
        <Button type="button" onclick={() => api.appOpenDataDir()}>Datenordner öffnen</Button>
      {:else if tab === "datamodel"}
        <DataModel path={route?.sub ?? []} onchange={() => void modelChanged().catch(() => {})} />
      {:else if tab === "tags"}
        <TagSettings />
      {:else if tab === "activity-types"}
        <ActivityTypeSettings />
      {:else if tab === "integrations"}
        <ContactsIntegration />
      {:else if tab === "info"}
        <div class="about">
          <h2>Billings</h2>
          <p class="version">{version ? `Version ${version}` : "Version unbekannt"}</p>
          <p class="preview">
            {autoUpdate
              ? "Updates werden automatisch geladen und beim nächsten Start aktiv."
              : "Updates kommen über die Paketverwaltung, mit der Billings installiert wurde."}
          </p>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .settings-layout {
    display: grid;
    grid-template-columns: 12rem minmax(0, 1fr);
    gap: 2.5rem;
    align-items: start;
  }
  @media (width < 760px) {
    .settings-layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 0;
    }
  }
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
