<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/svelte/radio"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { AddressBookInfo } from "../lib/api/generated/AddressBookInfo"
  import type { ContactAccountInput } from "../lib/api/generated/ContactAccountInput"
  import type { ContactsIntegration } from "../lib/api/generated/ContactsIntegration"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { SwitchReport } from "../lib/api/generated/SwitchReport"
  import { hrefFor } from "../lib/people"
  import { toast } from "../lib/toast"
  import TextField from "./TextField.svelte"

  type Choice = "mac" | "icloud" | "generic" | "none"

  const MAC = "mac-contacts"
  const CARDDAV = "carddav"
  const ICLOUD_URL = "https://contacts.icloud.com/"
  const AUTH_ICLOUD =
    "Anmeldung fehlgeschlagen. Erzeuge ein neues App-Passwort – nach einer Änderung des Apple-ID-Passworts werden alle App-Passwörter ungültig."
  const AUTH_GENERIC = "Anmeldung fehlgeschlagen. Prüfe Benutzername und Passwort."

  const api = useApi()
  let info = $state<ContactsIntegration | null>(null)
  let choice = $state<Choice>("none")
  let username = $state("")
  let serverUrl = $state("")
  let password = $state("")
  let books = $state<AddressBookInfo[]>([])
  let bookUrl = $state<string | null>(null)
  let tested = $state(false)
  let testError = $state<string | null>(null)
  let fieldErrors = $state<Record<string, string>>({})
  let busy = $state(false)
  let report = $state<SwitchReport | null>(null)
  let kinds = $state(new Map<string, Customer["kind"]>())
  let sectionError = $state<string | null>(null)

  let askOpen = $state(false)
  let ask = $state<{ title: string; text: string; confirm: string; run: () => Promise<void>; cancel?: () => void } | null>(null)
  let askAnswered = false

  const account = $derived(info?.carddav ?? null)
  const isIcloud = $derived(choice === "icloud")
  const showCard = $derived(choice === "icloud" || choice === "generic")
  const selectedBook = $derived(books.find((b) => b.url === bookUrl) ?? books[0] ?? null)

  function choiceOf(i: ContactsIntegration): Choice {
    if (i.active === MAC) return "mac"
    if (i.active === CARDDAV && i.carddav) return i.carddav.provider === "iCloud" ? "icloud" : "generic"
    return "none"
  }

  function fillFromAccount(i: ContactsIntegration) {
    if (i.carddav) {
      username = i.carddav.username
      serverUrl = i.carddav.provider === "generic" ? i.carddav.serverUrl : ""
      bookUrl = i.carddav.addressbookUrl
    }
  }

  async function load() {
    const i = await api.integrationsContactsGet()
    info = i
    choice = choiceOf(i)
    fillFromAccount(i)
  }

  onMount(load)

  function sourceName(id: string | null): string {
    if (id === MAC) return "der Kontakte-App"
    if (id === CARDDAV) return account?.provider === "iCloud" ? "iCloud" : "dem CardDAV-Server"
    return "keiner Quelle"
  }

  const plural = (n: number, one: string, many: string) => (n === 1 ? one : many)

  function reset() {
    tested = false
    testError = null
    fieldErrors = {}
    books = []
  }

  function onChoice(next: string | null | undefined) {
    if (!next || !info || busy) return
    const to = next as Choice
    if (to === choice) return
    const previous = choice
    choice = to
    reset()
    sectionError = null
    password = ""
    if (to === "mac" || to === "none") {
      void requestSwitch(to === "mac" ? MAC : null, () => (choice = previous))
    } else if (account) {
      fillFromAccount(info)
    }
  }

  function input(): ContactAccountInput {
    if (account) {
      return { provider: account.provider, serverUrl: account.serverUrl, username: account.username, addressbookUrl: account.addressbookUrl }
    }
    return {
      provider: isIcloud ? "iCloud" : "generic",
      serverUrl: isIcloud ? ICLOUD_URL : serverUrl.trim(),
      username: username.trim(),
      // Immer das gewählte oder einzige Adressbuch – nie die Server-Adresse.
      addressbookUrl: selectedBook?.url ?? null,
    }
  }

  function validate(): boolean {
    const errs: Record<string, string> = {}
    if (!account) {
      if (!isIcloud && !serverUrl.trim()) errs.serverUrl = "Server-URL fehlt"
      if (!username.trim()) errs.username = isIcloud ? "Apple-ID fehlt" : "Benutzername fehlt"
    }
    if (!password && !info?.hasPassword) errs.password = isIcloud ? "App-Passwort fehlt" : "Passwort fehlt"
    fieldErrors = errs
    return Object.keys(errs).length === 0
  }

  function describe(e: unknown): string {
    const err = toApiError(e)
    if (err.code !== "contacts") return err.message
    const [, kind, text] = /^(auth|network|notCardDav|noAddressbook|insecure):(.*)$/s.exec(err.message) ?? []
    switch (kind) {
      case "auth":
        return isIcloud ? AUTH_ICLOUD : AUTH_GENERIC
      case "network":
        return "Server nicht erreichbar"
      case "notCardDav":
      case "noAddressbook":
        return "Unter dieser Adresse wurde kein Adressbuch gefunden"
      default:
        return (text ?? err.message).trim() || err.message
    }
  }

  async function test() {
    testError = null
    tested = false
    if (!validate()) return
    busy = true
    try {
      books = await api.integrationsCarddavTest(input(), password || null)
      if (!books.length) {
        testError = "Unter dieser Adresse wurde kein Adressbuch gefunden"
        return
      }
      bookUrl = account?.addressbookUrl ?? books[0].url
      tested = true
    } catch (e) {
      testError = describe(e)
    } finally {
      busy = false
    }
  }

  async function save() {
    if (!tested) return
    busy = true
    sectionError = null
    let saved = false
    try {
      await api.integrationsCarddavSave(input(), password || null)
      saved = true
    } catch (e) {
      const err = toApiError(e)
      if (err.issues.length) fieldErrors = Object.fromEntries(err.issues.map((i) => [i.field, i.message]))
      else testError = describe(e)
      tested = false
    } finally {
      busy = false
    }
    if (!saved) return
    password = ""
    try {
      await load()
    } catch (e) {
      sectionError = describe(e)
      return
    }
    if (info?.active !== CARDDAV) await requestSwitch(CARDDAV)
    else toast("Verbindung gespeichert")
  }

  async function requestSwitch(to: string | null, cancel?: () => void) {
    const from = info?.active ?? null
    if (from === to) return
    let n = 0
    sectionError = null
    try {
      n = from ? await api.contactsCountLinks(from) : 0
    } catch (e) {
      sectionError = `Verknüpfungen konnten nicht geprüft werden, die Quelle wurde nicht gewechselt: ${describe(e)}`
      cancel?.()
      return
    }
    const run = () => doSwitch(to)
    if (n === 0) {
      await run()
      return
    }
    const subject = n === 1 ? "1 Kontakt ist" : `${n} Kontakte sind`
    const target = to === null ? "keiner Quelle" : to === MAC ? "der Kontakte-App" : sourceName(CARDDAV)
    ask = {
      title: "Kontaktquelle wechseln?",
      text:
        to === null
          ? `${subject} mit ${sourceName(from)} verknüpft. Die Verknüpfungen werden gelöst und die Felder wieder bearbeitbar.`
          : `${subject} mit ${sourceName(from)} verknüpft. Billings ordnet sie ${target} zu; nicht eindeutig zuordenbare werden entsperrt.`,
      confirm: "Wechseln",
      run,
      cancel,
    }
    askAnswered = false
    askOpen = true
  }

  async function doSwitch(to: string | null) {
    busy = true
    try {
      const r = await api.contactsSwitchSource(to)
      report = r.relinked + r.released.length > 0 ? r : null
      if (r.released.length) kinds = new Map((await api.customersList()).map((c) => [c.id, c.kind]))
      await load()
    } catch (e) {
      sectionError = `Die Quelle konnte nicht gewechselt werden: ${describe(e)}`
      await load().catch(() => {})
    } finally {
      busy = false
    }
  }

  function askRemove() {
    ask = {
      title: "Verbindung trennen?",
      text: "Das Konto, das gespeicherte Passwort und die Verknüpfungen mit diesem Adressbuch werden gelöscht. Verknüpfte Firmen und Kontakte werden wieder bearbeitbar.",
      confirm: "Trennen",
      run: remove,
    }
    askAnswered = false
    askOpen = true
  }

  async function remove() {
    busy = true
    try {
      await api.integrationsCarddavRemove()
      password = ""
      username = ""
      serverUrl = ""
      bookUrl = null
      report = null
      reset()
      await load()
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  function onAskChange(open: boolean, details: { returnValue?: string }) {
    if (open || askAnswered) return
    askAnswered = true
    const current = ask
    if (details.returnValue === "confirm") void current?.run()
    else current?.cancel?.()
  }

  function onEdit() {
    tested = false
    testError = null
    fieldErrors = {}
  }

  const apple = () => api.integrationsOpenAppleAccount().catch((e) => toast(toApiError(e).message))
</script>

{#if info}
  <section class="contacts">
    <h2 class="group" id="contacts-source">Kontakte übernehmen aus</h2>
    <RadioGroup aria-labelledby="contacts-source" value={choice} onValueChange={onChoice} class="choices">
      {#if info.macAvailable}
        <label class="choice"><Radio value="mac" disabled={busy}><RadioIndicator /></Radio> Kontakte-App dieses Macs</label>
      {/if}
      <label class="choice">
        <Radio value="icloud" disabled={busy || (!!account && account.provider !== "iCloud")}><RadioIndicator /></Radio> iCloud
      </label>
      <label class="choice">
        <Radio value="generic" disabled={busy || (!!account && account.provider !== "generic")}><RadioIndicator /></Radio> Anderer CardDAV-Server
      </label>
      <label class="choice"><Radio value="none" disabled={busy}><RadioIndicator /></Radio> Keine</label>
    </RadioGroup>
    {#if account}
      <p class="muted hint">Zum Wechseln des Anbieters erst die Verbindung trennen.</p>
    {/if}

    {#if sectionError}
      <p class="bad section-error" role="alert">{sectionError}</p>
    {/if}

    {#if report}
      <div class="report" role="region" aria-label="Ergebnis des Wechsels">
        <p>{report.relinked} von {report.relinked + report.released.length} Kontakten neu verknüpft.</p>
        {#if report.released.length}
          <p>{report.released.length} nicht gefunden:</p>
          <ul>
            {#each report.released as c (c.customerId)}
              <li><a href={hrefFor(c.customerId, kinds)}>{c.customerName}</a></li>
            {/each}
          </ul>
          <p class="muted">In der Firma oder im Kontakt lässt sich die Verknüpfung unter „Mit Adressbuch verknüpfen“ neu setzen.</p>
        {/if}
      </div>
    {/if}

    {#if showCard}
      <div class="card">
        <div class="grid">
          {#if !isIcloud}
            <TextField
              label="Server-URL"
              bind:value={serverUrl}
              disabled={!!account}
              inputmode="url"
              placeholder="https://…"
              error={fieldErrors.serverUrl}
              onchange={onEdit}
              class="wide"
            />
          {/if}
          <TextField
            label={isIcloud ? "Apple-ID" : "Benutzername"}
            bind:value={username}
            disabled={!!account}
            autocomplete="off"
            error={fieldErrors.username}
            onchange={onEdit}
            class="wide"
          />
          <Field invalid={fieldErrors.password ? true : undefined} class="wide">
            <FieldLabel>{isIcloud ? "App-Passwort" : "Passwort"}</FieldLabel>
            <Input type="password" bind:value={password} autocomplete="new-password" oninput={onEdit} />
            {#if info.hasPassword}
              <FieldDescription>Passwort gespeichert im Schlüsselbund – ein neues Passwort ersetzt es.</FieldDescription>
            {/if}
            {#if fieldErrors.password}<FieldError match>{fieldErrors.password}</FieldError>{/if}
          </Field>
        </div>
        {#if isIcloud}
          <Button type="button" class="quiet-button" onclick={apple}>App-spezifisches Passwort bei account.apple.com erzeugen</Button>
        {/if}

        <div class="row">
          <Button type="button" onclick={test} disabled={busy}>Verbindung testen</Button>
          {#if tested && selectedBook}
            <span class="ok" role="status">
              <span aria-hidden="true">✓ </span><span>Verbunden – Adressbuch „{selectedBook.name}“, {selectedBook.count} {plural(selectedBook.count, "Kontakt", "Kontakte")}</span>
            </span>
          {:else if testError}
            <span class="bad" role="alert">{testError}</span>
          {/if}
        </div>

        {#if tested && books.length > 1}
          <Field class="book">
            <FieldLabel>Adressbuch</FieldLabel>
            <Select
              bind:value={bookUrl}
              disabled={!!account}
              items={books.map((b) => ({ value: b.url, label: b.name }))}
            >
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                {#each books as b (b.url)}<SelectItem value={b.url}>{b.name}</SelectItem>{/each}
              </SelectContent>
            </Select>
          </Field>
        {/if}

        <div class="row spread">
          <Button type="button" data-variant="solid" onclick={save} disabled={busy || !tested}>Speichern</Button>
          {#if account}
            <Button type="button" class="quiet-button" onclick={askRemove} disabled={busy}>Verbindung trennen</Button>
          {/if}
        </div>
      </div>
    {/if}
  </section>

  <AlertDialog bind:open={askOpen} container={document.body} onOpenChange={onAskChange}>
    <AlertDialogBackdrop />
    <AlertDialogContent>
      <AlertDialogTitle>{ask?.title}</AlertDialogTitle>
      <AlertDialogDescription>{ask?.text}</AlertDialogDescription>
      <div class="dialog-actions">
        <AlertDialogClose>Abbrechen</AlertDialogClose>
        <AlertDialogClose value="confirm" data-variant="solid">{ask?.confirm}</AlertDialogClose>
      </div>
    </AlertDialogContent>
  </AlertDialog>
{/if}

<style>
  .contacts {
    padding-block: 1rem;
    max-width: 40rem;
  }
  h2.group {
    font-size: 1rem;
    margin: 0 0 0.75rem;
  }
  .contacts :global(.choices) {
    display: grid;
    gap: 0.35rem;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .hint {
    margin: 0.5rem 0 0;
  }
  .card {
    display: grid;
    gap: 1rem;
    margin-top: 1.25rem;
    padding: 1rem;
    border: var(--frame);
  }
  .grid {
    display: grid;
    gap: 1rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }
  .spread {
    justify-content: space-between;
  }
  .ok {
    color: var(--ink);
  }
  .bad {
    color: var(--alert);
  }
  .section-error {
    margin: 0.75rem 0 0;
  }
  .report {
    margin-top: 1rem;
    padding: 0.75rem 1rem;
    border: var(--frame);
  }
  .report p {
    margin: 0 0 0.35rem;
  }
  .report ul {
    margin: 0 0 0.5rem;
    padding-left: 1.25rem;
  }
</style>
