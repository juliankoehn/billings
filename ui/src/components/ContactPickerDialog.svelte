<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Input } from "@ui-sdk/svelte/input"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Availability } from "../lib/api/generated/Availability"
  import type { Contact } from "../lib/api/generated/Contact"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import type { ContactSummary } from "../lib/api/generated/ContactSummary"
  import type { CompanyChoice } from "../lib/api/generated/CompanyChoice"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { CustomerMatch } from "../lib/api/generated/CustomerMatch"
  import type { CustomerExtras } from "../lib/api/generated/CustomerExtras"
  import type { TaxMode } from "../lib/api/generated/TaxMode"
  import { taxModeLabels } from "../lib/countries"
  import ContactsLoginExpired from "./ContactsLoginExpired.svelte"

  interface Props {
    open: boolean
    source: ContactSourceInfo
    /** Gesetzt: bestehenden Datensatz verknüpfen. Sonst: neu übernehmen. */
    customerId?: string | null
    /** Personenkarten werden Kontakt dieser Firma. */
    companyId?: string | null
    /** `linkedExisting`: der Kontakt wurde mit einem vorhandenen Datensatz verknüpft, ohne dessen Felder zu ändern. */
    ondone: (customer: Customer, linkedExisting?: boolean) => void
  }

  let { open = $bindable(), source, customerId = null, companyId = null, ondone }: Props = $props()
  const api = useApi()
  let extras = $state<CustomerExtras>(freshExtras())
  function freshExtras(): CustomerExtras {
    return { vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" }
  }

  let availability = $state<Availability>("available")
  let query = $state("")
  let results = $state<ContactSummary[]>([])
  let picked = $state<Contact | null>(null)
  let addressIndex = $state(0)
  let emailIndex = $state(0)
  let duplicates = $state<CustomerMatch[] | null>(null)
  let duplicateChoice = $state("new")
  let error = $state("")
  let busy = $state(false)
  let preset = $state<Customer | null>(null)
  let suggestion = $state<Customer | null>(null)
  let companyKind = $state<"existing" | "create" | "none">("none")

  // `isCompany` kommt abgeleitet aus dem Core (gekennzeichnet oder ohne Namen mit Organisation).
  const personCard = $derived(picked !== null && !picked.isCompany)
  const organization = $derived(picked?.organization.trim() ?? "")
  // Rechnungsfelder gehören zum Empfänger: zur Karte selbst oder zur neu angelegten Firma.
  const showExtras = $derived(!personCard || companyKind !== "existing")
  /** Die Angaben gehören zu einer Privatperson (Kontakt ohne Firma). */
  const personExtras = $derived(personCard && companyKind === "none")

  $effect(() => {
    if (!open) return
    availability = source.availability
    query = ""
    picked = null
    duplicates = null
    error = ""
    extras = freshExtras()
    preset = null
    suggestion = null
    const presetId = companyId
    if (presetId) api.customersGet(presetId).then((c) => (preset = c))
  })

  $effect(() => {
    if (!open || availability !== "available" || picked) return
    const q = query
    api.contactsSearch(source.id, q).then((list) => {
      if (q === query) results = list
    }).catch((e) => (error = toApiError(e).message))
  })

  async function allow() {
    try {
      availability = await api.contactsRequestAccess(source.id)
    } catch (e) {
      error = toApiError(e).message
    }
  }

  async function pick(s: ContactSummary) {
    error = ""
    try {
      const c = await api.contactsGet(source.id, s.reference.externalId)
      const work = (labels: string[]) => Math.max(0, labels.indexOf("work"))
      addressIndex = work(c.addresses.map((a) => a.label))
      emailIndex = work(c.emails.map((e) => e.label))
      if (!customerId) {
        suggestion = null
        if (c.isCompany) companyKind = "none"
        else if (companyId) companyKind = "existing"
        else if (c.organization.trim()) {
          suggestion = await api.contactsSuggestCompany(c.organization)
          companyKind = suggestion ? "existing" : "create"
        } else companyKind = "none"
        const found = await api.contactsMatches(s.reference.externalId, { addressIndex, emailIndex })
        duplicates = found.length ? found : null
        duplicateChoice = found[0]?.customerId ?? "new"
      }
      picked = c
    } catch (e) {
      error = toApiError(e).message
    }
  }

  const reasonLabels = { email: "gleiche E-Mail", nameAndPostalCode: "gleicher Name und PLZ", nameAndCompany: "gleicher Name und Firma" } as const

  async function continueDuplicates() {
    if (!picked) return
    if (duplicateChoice === "new") {
      duplicates = null
      return
    }
    busy = true
    error = ""
    try {
      const customer = await api.contactsLinkKeeping(duplicateChoice, picked.reference.externalId, { addressIndex, emailIndex })
      open = false
      ondone(customer, true)
    } catch (e) {
      error = toApiError(e).message
    } finally {
      busy = false
    }
  }

  function back() {
    picked = null
    duplicates = null
  }

  async function submit() {
    if (!picked) return
    busy = true
    error = ""
    try {
      const choice = { addressIndex, emailIndex }
      const id = picked.reference.externalId
      const existing = companyId ?? suggestion?.id
      const company: CompanyChoice | undefined = !personCard
        ? undefined
        : companyKind === "existing" && existing
          ? { kind: "existing", id: existing }
          : { kind: companyKind === "create" ? "create" : "none" }
      const customer = customerId
        ? await api.contactsLink(customerId, source.id, id, choice)
        : await api.contactsCreateCustomer(source.id, id, { ...choice, company }, $state.snapshot(extras))
      open = false
      ondone(customer)
    } catch (e) {
      const err = toApiError(e)
      error = err.issues.length ? err.issues.map((i) => i.message).join(" · ") : err.message
    } finally {
      busy = false
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Kontakt aus Adressbuch</DialogTitle>
    <DialogDescription>{source.name}: Name, Anschrift und E-Mail werden übernommen und bleiben mit dem Kontakt verknüpft.</DialogDescription>
    {#if availability === "needsPermission"}
      <p>Billings braucht Ihre Erlaubnis, Kontakte zu lesen.</p>
      <Button data-variant="solid" onclick={allow}>Zugriff erlauben</Button>
    {:else if availability === "denied" && source.id === "carddav"}
      <ContactsLoginExpired {source} onretry={(a) => (availability = a)} onnavigate={() => (open = false)} />
    {:else if availability === "denied"}
      <p>Zugriff auf Kontakte ist nicht erlaubt. Bitte in den Systemeinstellungen unter „Datenschutz &amp; Sicherheit › Kontakte“ erlauben.</p>
    {:else if picked && duplicates}
      <fieldset>
        <legend>Diesen Kontakt gibt es vielleicht schon:</legend>
        {#each duplicates as m (m.customerId)}
          <label><input type="radio" name="duplicate" checked={duplicateChoice === m.customerId} onchange={() => (duplicateChoice = m.customerId)} />{m.customerName} · {m.customerNumber} · {reasonLabels[m.reason]}</label>
        {/each}
        <label><input type="radio" name="duplicate" checked={duplicateChoice === "new"} onchange={() => (duplicateChoice = "new")} />Neu anlegen</label>
      </fieldset>
      {#if error}<p role="alert">{error}</p>{/if}
      <div class="dialog-actions">
        <Button type="button" onclick={back}>Zurück</Button>
        <Button type="button" data-variant="solid" disabled={busy} onclick={continueDuplicates}>Weiter</Button>
      </div>
    {:else if picked}
      <p><strong>{personCard ? `${picked.givenName} ${picked.familyName}`.trim() : picked.organization}</strong>{#if personCard && organization} · {organization}{/if}</p>
      {#if !customerId && personCard}
        {#if companyId}
          <p>Wird Kontakt von {preset?.companyName ?? "dieser Firma"}.</p>
        {:else if organization}
          <fieldset>
            <legend>Firma</legend>
            {#if suggestion}
              <label><input type="radio" name="company" checked={companyKind === "existing"} onchange={() => (companyKind = "existing")} />Zu Firma {suggestion.companyName} hinzufügen</label>
            {/if}
            <label><input type="radio" name="company" checked={companyKind === "create"} onchange={() => (companyKind = "create")} />Firma {organization} neu anlegen</label>
            <label><input type="radio" name="company" checked={companyKind === "none"} onchange={() => (companyKind = "none")} />Ohne Firma</label>
          </fieldset>
        {/if}
      {/if}
      {#if picked.addresses.length > 1}
        <fieldset>
          <legend>Adresse</legend>
          {#each picked.addresses as a, i (i)}
            <label><input type="radio" name="address" checked={addressIndex === i} onchange={() => (addressIndex = i)} />{a.street}, {a.postalCode} {a.city}{a.label ? ` (${a.label})` : ""}</label>
          {/each}
        </fieldset>
      {/if}
      {#if picked.emails.length > 1}
        <fieldset>
          <legend>E-Mail</legend>
          {#each picked.emails as m, i (i)}
            <label><input type="radio" name="email" checked={emailIndex === i} onchange={() => (emailIndex = i)} />{m.address}{m.label ? ` (${m.label})` : ""}</label>
          {/each}
        </fieldset>
      {/if}
      {#if !customerId && showExtras}
        <fieldset>
          <legend>Umsatzsteuer</legend>
          {#each Object.entries(taxModeLabels).filter(([value]) => !personExtras || value !== "euReverseCharge") as [value, label] (value)}
            <label><input type="radio" name="taxMode" checked={extras.taxMode === value} onchange={() => (extras.taxMode = value as TaxMode)} />{label}</label>
          {/each}
        </fieldset>
        {#if !personExtras}
        <label class="extra">USt-IdNr.<Input aria-label="USt-IdNr." bind:value={extras.vatId} /></label>
        <label class="extra">Leitweg-ID<Input aria-label="Leitweg-ID" bind:value={extras.leitwegId} /></label>
        <fieldset>
          <legend>E-Rechnung</legend>
          <label><input type="radio" name="eInvoice" checked={extras.eInvoiceFormat === "zugferd"} onchange={() => (extras.eInvoiceFormat = "zugferd")} />ZUGFeRD im PDF (Standard)</label>
          <label><input type="radio" name="eInvoice" checked={extras.eInvoiceFormat === "xrechnung"} onchange={() => (extras.eInvoiceFormat = "xrechnung")} />XRechnung (Behörden, Leitweg-ID nötig)</label>
        </fieldset>
        {/if}
      {/if}
      {#if error}<p role="alert">{error}</p>{/if}
      <div class="dialog-actions">
        <Button type="button" onclick={back}>Zurück</Button>
        <Button type="button" data-variant="solid" disabled={busy} onclick={submit}>{customerId ? "Verknüpfen" : "Übernehmen"}</Button>
      </div>
    {:else}
      <Input type="search" aria-label="Kontakte suchen" placeholder="Name oder Firma" bind:value={query} />
      <ul class="contact-results">
        {#each results as r (r.reference.externalId)}
          <li><button type="button" class="quiet-button" onclick={() => pick(r)}>{r.label}{r.subtitle ? ` · ${r.subtitle}` : ""}</button></li>
        {:else}
          <li class="muted">Keine Kontakte gefunden.</li>
        {/each}
      </ul>
      {#if error}<p role="alert">{error}</p>{/if}
    {/if}
    <div class="dialog-actions">
      <DialogClose type="button">Schließen</DialogClose>
    </div>
  </DialogContent>
</Dialog>

<style>
  .contact-results {
    list-style: none;
    margin: 0.75rem 0;
    padding: 0;
    max-height: 18rem;
    overflow: auto;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0.75rem 0;
  }
  fieldset label {
    display: block;
  }
</style>
