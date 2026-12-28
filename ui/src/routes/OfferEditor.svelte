<script lang="ts">
  import { Copy, Trash2 } from "@lucide/svelte"
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onDestroy, onMount, untrack } from "svelte"
  import AttentionField from "../components/recipient/AttentionField.svelte"
  import RecipientPicker from "../components/recipient/RecipientPicker.svelte"
  import IconButton from "../components/IconButton.svelte"
  import LineItems from "../components/LineItems.svelte"
  import ProjectDialog from "../components/project/ProjectDialog.svelte"
  import PdfPreview from "../components/PdfPreview.svelte"
  import TextField from "../components/TextField.svelte"
  import AcceptDialog from "../components/offer/AcceptDialog.svelte"
  import BillPositionsDialog from "../components/offer/BillPositionsDialog.svelte"
  import InstallmentDialog from "../components/offer/InstallmentDialog.svelte"
  import PaymentPlan from "../components/offer/PaymentPlan.svelte"
  import OfferBilling from "../components/offer/OfferBilling.svelte"
  import ConfirmationDialog from "../components/offer/ConfirmationDialog.svelte"
  import CustomFieldsSection from "../components/custom/CustomFieldsSection.svelte"
  import PlaceholderMenu from "../components/custom/PlaceholderMenu.svelte"
  import { customErrors } from "../components/custom/values"
  import { toApiError, useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import type { Article } from "../lib/api/generated/Article"
  import type { InstallmentInput } from "../lib/api/generated/InstallmentInput"
  import type { Offer } from "../lib/api/generated/Offer"
  import type { OfferInput } from "../lib/api/generated/OfferInput"
  import type { PaymentPlanItem } from "../lib/api/generated/PaymentPlanItem"
  import type { PositionQuantity } from "../lib/api/generated/PositionQuantity"
  import type { Project } from "../lib/api/generated/Project"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { formatDate, formatMoney, parseDecimalDe } from "../lib/format"
  import type { LineDraft } from "../lib/lineDraft"
  import { offerStateLabel } from "../lib/offers"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const errors = createErrors()

  let offer = $state<Offer | null>(null)
  let settings = $state<Settings | null>(null)
  let products = $state<Article[]>([])
  let projects = $state<Project[]>([])
  let customerId = $state<string | null>(null)
  let attentionId = $state<string | null>(null)
  let projectId = $state<string | null>(null)
  let offerDate = $state<string | null>(null)
  let validUntil = $state<string | null>(null)
  let title = $state("")
  let introText = $state("")
  let closingText = $state("")
  let paymentPlan = $state<PaymentPlanItem[]>([])
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})
  let lines = $state<LineDraft[]>([])
  let nets = $state<Record<number, string>>({})
  let nextKey = 1
  let saveState = $state<"idle" | "saving" | "saved" | "error">("idle")
  let previewVersion = $state(0)
  let acceptOpen = $state(false)
  let billOpen = $state(false)
  let installmentOpen = $state(false)
  let confirmOpen = $state(false)
  let projectOpen = $state(false)
  let busy = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  let ready = false
  let dirty = false

  const editable = $derived(offer?.status === "draft" || offer?.status === "open")
  const toInput = (v: string) => v.replace(".", ",")

  function load(o: Offer) {
    offer = o
    customerId = o.customerId
    attentionId = o.attentionId ?? null
    projectId = o.projectId
    offerDate = o.offerDate
    validUntil = o.validUntil
    title = o.title
    introText = o.introText
    closingText = o.closingText
    paymentPlan = o.paymentPlan.map((p) => ({ label: p.label, percent: toInput(p.percent) }))
    lines = o.lines.map((l) => {
      const key = nextKey++
      nets[key] = l.net
      return {
        key, kind: l.kind, optional: l.optional, articleId: l.articleId, title: l.title, description: l.description,
        quantity: toInput(l.quantity), unitCode: l.unitCode, unitPrice: toInput(l.unitPrice), taxRate: l.taxRate, timeEntryIds: [], offerLineId: null,
      }
    })
  }

  let mailReady = $state(false)

  onMount(async () => {
    // Ohne eigene Felder bleibt `custom` beim Speichern weg und die Werte unverändert.
    const custom = Promise.all([api.customFields("offer"), api.customValues("offer", id)]).catch(() => null)
    const [o, s, prods, loaded] = await Promise.all([api.offersGet(id), api.settingsGet(), api.articlesList(), custom])
    if (loaded) [customFields, customValues] = loaded
    settings = s
    mailReady = !!(await api.mailSettingsGet().catch(() => null))?.client
    products = prods
    load(o)
    ready = true
  })

  let projectsFor = ""
  $effect(() => {
    const c = customerId
    if (!c) return
    untrack(() => {
      // Das Projekt gehört zum bisherigen Empfänger.
      if (projectsFor && projectsFor !== c) projectId = null
      projectsFor = c
      void api.projectsList(c, true).then((list) => (projects = list))
    })
  })

  // Abgeschlossene Projekte werden nicht angeboten – außer dem, das dem Angebot schon zugeordnet ist.
  const projectOptions = $derived(
    projects
      .filter((p) => p.status === "active" || p.id === offer?.projectId || p.id === projectId)
      .map((p) => ({ value: p.id, label: p.status === "closed" ? `${p.name} (abgeschlossen)` : p.name })),
  )

  onDestroy(() => {
    clearTimeout(timer)
    if (dirty) void save()
  })

  const parsed = $derived(lines.map((l) => ({ quantity: parseDecimalDe(l.quantity), unitPrice: parseDecimalDe(l.unitPrice) })))

  function buildInput(): OfferInput | null {
    if (!offerDate || !validUntil || !customerId) return null
    if (parsed.some((p, i) => lines[i].kind === "item" && (p.quantity === null || p.unitPrice === null))) return null
    return {
      customerId, attentionId, projectId, offerDate, validUntil, title, introText, closingText,
      custom: customFields ? $state.snapshot(customValues) : undefined,
      // Ganz leere Zeilen (gerade hinzugefügt) werden noch nicht gespeichert; alles andere prüft der Core.
      paymentPlan: paymentPlan
        .filter((p) => p.label.trim() || p.percent.trim())
        .map((p) => ({ label: p.label, percent: parseDecimalDe(p.percent) ?? "0" })),
      lines: lines.map((l, i) => ({
        kind: l.kind, articleId: l.articleId, title: l.title, description: l.description, optional: l.optional,
        quantity: l.kind === "item" ? parsed[i].quantity! : "0", unitCode: l.unitCode,
        unitPrice: l.kind === "item" ? parsed[i].unitPrice! : "0", taxRate: l.taxRate,
      })),
    }
  }

  // Speichern läuft nacheinander, damit jede Speicherung auf dem Stand der vorigen aufbaut.
  let queue: Promise<boolean> = Promise.resolve(true)
  function save(): Promise<boolean> {
    queue = queue.then(saveNow, saveNow)
    return queue
  }

  async function saveNow(): Promise<boolean> {
    const input = buildInput()
    if (!input || !offer || !editable) return false
    saveState = "saving"
    dirty = false
    const keys = lines.map((l) => l.key)
    try {
      offer = await api.offersUpdateDraft(id, { ...input, expectedUpdatedAt: offer.updatedAt })
      nets = Object.fromEntries(keys.map((k, i) => [k, offer!.lines[i]?.net ?? ""]))
      errors.clear()
      saveState = "saved"
      previewVersion++
      return true
    } catch (e) {
      if (toApiError(e).issueFor("updatedAt")) {
        load(await api.offersGet(id))
        if (customFields) customValues = await api.customValues("offer", id)
        dirty = false
        clearTimeout(timer)
        saveState = "idle"
        toast("Das Angebot wurde inzwischen geändert – neu geladen")
        return false
      }
      errors.take(e)
      saveState = "error"
      dirty = true
      return false
    }
  }

  $effect(() => {
    JSON.stringify([customerId, attentionId, projectId, offerDate, validUntil, title, introText, closingText, lines, paymentPlan, customValues])
    if (!untrack(() => ready) || !untrack(() => editable)) return
    dirty = true
    clearTimeout(timer)
    timer = setTimeout(save, 600)
  })

  async function flush(): Promise<boolean> {
    clearTimeout(timer)
    // Auch eine schon laufende Speicherung abwarten: `dirty` ist währenddessen bereits false.
    await queue.catch(() => false)
    return dirty ? save() : true
  }

  async function run(action: () => Promise<Offer>, message: string) {
    busy = true
    try {
      if (!(await flush())) {
        toast("Bitte zuerst die markierten Eingaben korrigieren")
        return
      }
      load(await action())
      previewVersion++
      toast(message)
    } catch (e) {
      errors.take(e)
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  async function accept(acceptedOptional: string[]) {
    acceptOpen = false
    await run(() => api.offersAccept(id, acceptedOptional), "Angebot angenommen")
  }

  async function confirm(input: { date: string; introText: string; closingText: string }) {
    busy = true
    try {
      const ab = await api.offersConfirm(id, input)
      confirmOpen = false
      load(await api.offersGet(id))
      toast(`Auftragsbestätigung ${ab.number} erstellt`)
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  async function openAccept() {
    busy = true
    try {
      if (!(await flush())) {
        toast("Bitte zuerst die markierten Eingaben korrigieren")
        return
      }
      acceptOpen = true
    } finally {
      busy = false
    }
  }

  async function createInvoice() {
    if (busy) return
    busy = true
    try {
      const inv = await api.offersCreateInvoice(id)
      router.navigate(`#/invoices/${inv.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  async function billPositions(quantities: PositionQuantity[]) {
    if (busy) return
    busy = true
    errors.clear()
    try {
      const inv = await api.offersBillPositions(id, quantities)
      billOpen = false
      router.navigate(`#/invoices/${inv.id}`)
    } catch (e) {
      errors.take(e)
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  async function createInstallment(input: InstallmentInput) {
    if (busy) return
    busy = true
    errors.clear()
    try {
      const inv = await api.offersCreateInstallment(id, input)
      installmentOpen = false
      router.navigate(`#/invoices/${inv.id}`)
    } catch (e) {
      errors.take(e)
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  async function createFinal() {
    if (busy) return
    busy = true
    try {
      const inv = await api.offersCreateFinalInvoice(id)
      router.navigate(`#/invoices/${inv.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  /** Gleich auswählen; gespeichert wird es wie jede andere Änderung am Angebot. */
  function projectCreated(project: Project) {
    projects = [...projects, project]
    projectId = project.id
  }

  async function duplicate() {
    if (busy) return
    busy = true
    try {
      await flush()
      const copy = await api.offersDuplicate(id)
      toast("Angebot dupliziert")
      router.navigate(`#/offers/${copy.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }

  let deleteOpen = $state(false)
  async function removeDraft(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    clearTimeout(timer)
    dirty = false
    try {
      await api.offersDeleteDraft(id)
      toast("Entwurf gelöscht")
      router.navigate("#/offers")
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function savePdf() {
    try {
      const target = await api.offersSavePdfAs(id)
      if (target) toast("PDF gespeichert", { description: target })
    } catch (e) {
      toast("PDF konnte nicht gespeichert werden", { description: toApiError(e).message })
    }
  }

  async function composeMail() {
    busy = true
    try {
      // Offene Angebote sind noch editierbar: erst speichern, dann aus dem Stand mailen.
      if (!(await flush())) {
        toast("Bitte zuerst die markierten Eingaben korrigieren")
        return
      }
      await api.offersComposeMail(id)
      toast("Mail vorbereitet", { description: "Bitte im Mailprogramm prüfen und absenden." })
    } catch (e) {
      toast("Mail konnte nicht vorbereitet werden", { description: toApiError(e).message })
    } finally {
      busy = false
    }
  }

  const heading = $derived(!offer ? "" : offer.status === "draft" ? `Angebotsentwurf – ${offer.customerName}` : `Angebot ${offer.number}`)
  const hasFinal = $derived(offer?.invoices.some((i) => i.kind === "final" && i.status !== "cancelled") ?? false)
  const canReopenAccepted = $derived(offer?.state === "accepted" && offer.confirmations.length === 0 && offer.invoiceIds.length === 0)
</script>

{#if offer && settings}
  <nav class="crumbs" aria-label="Pfad"><a href="#/offers">Angebote</a> / <span>{offer.number ?? "Entwurf"}</span></nav>
  <header class="page-header">
    <div class="title">
      <h1>{heading}</h1>
      <span class="state" data-state={offer.state}>{offerStateLabel[offer.state]}</span>
      {#if editable}
        <span class="muted" role="status" aria-live="polite">
          {saveState === "saving" ? "Speichert…" : saveState === "saved" ? "Gespeichert" : saveState === "error" ? "Nicht gespeichert" : ""}
        </span>
      {/if}
    </div>
    <div class="actions">
      {#if offer.status === "draft"}
        <IconButton icon={Trash2} label="Entwurf löschen" onclick={() => (deleteOpen = true)} />
        <IconButton icon={Copy} label="Duplizieren" disabled={busy} onclick={duplicate} />
        <Button data-variant="solid" disabled={busy} onclick={() => run(() => api.offersFinalize(id), "Angebot abgeschlossen")}>Angebot abschließen</Button>
      {:else}
        <Button onclick={savePdf}>PDF speichern unter…</Button>
        {#if mailReady}<Button disabled={busy} onclick={composeMail}>Per Mail senden</Button>{/if}
        <IconButton icon={Copy} label="Duplizieren" disabled={busy} onclick={duplicate} />
        {#if offer.status === "open"}
          <Button onclick={() => run(() => api.offersReject(id), "Als abgelehnt markiert")}>Abgelehnt</Button>
          <Button data-variant="solid" disabled={busy} onclick={openAccept}>Angenommen…</Button>
        {:else if offer.status === "rejected"}
          <Button onclick={() => run(() => api.offersReopen(id), "Wieder geöffnet")}>Wieder öffnen</Button>
        {:else if offer.status === "accepted"}
          {#if canReopenAccepted}<Button onclick={() => run(() => api.offersReopen(id), "Zurück auf offen")}>Zurück auf offen</Button>{/if}
          <Button onclick={() => (confirmOpen = true)}>Auftragsbestätigung…</Button>
          {#if offer.billingMode === null || offer.billingMode === "positions"}<Button disabled={busy} onclick={() => (billOpen = true)}>Positionen abrechnen…</Button>{/if}
          {#if !hasFinal && (offer.billingMode === null || offer.billingMode === "installments")}<Button disabled={busy} onclick={() => (installmentOpen = true)}>Abschlag erstellen…</Button>{/if}
          {#if !hasFinal && offer.billingMode === "installments"}<Button data-variant="solid" disabled={busy} onclick={createFinal}>Schlussrechnung erstellen</Button>{/if}
          {#if offer.billingMode === null}<Button data-variant="solid" disabled={busy} onclick={createInvoice}>Rechnung erstellen</Button>{/if}
        {/if}
      {/if}
    </div>
  </header>

  <AlertDialog bind:open={deleteOpen} onOpenChange={(open, d) => removeDraft(open, d.returnValue)}>
    <AlertDialogBackdrop />
    <AlertDialogContent>
      <AlertDialogTitle>Entwurf löschen?</AlertDialogTitle>
      <AlertDialogDescription>Der Entwurf hat noch keine Nummer und wird endgültig entfernt.</AlertDialogDescription>
      <div class="dialog-actions">
        <AlertDialogClose>Abbrechen</AlertDialogClose>
        <AlertDialogClose value="confirm" data-agent-confirm="Löscht den Angebotsentwurf">Löschen</AlertDialogClose>
      </div>
    </AlertDialogContent>
  </AlertDialog>

  {#if offer.confirmations.length}
    <section class="linked" aria-labelledby="confirmations-title">
      <h2 id="confirmations-title">Auftragsbestätigungen</h2>
      <ul>
        {#each offer.confirmations as c (c.id)}
          <li>
            <strong>{c.number}</strong> vom {formatDate(c.date)}
            <Button onclick={() => api.confirmationsOpenPdf(c.id).catch((e) => toast(toApiError(e).message))}>PDF öffnen</Button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if offer.invoices.length}
    <OfferBilling {offer} />
  {/if}

  <div class="layout">
    <form class="editor" onsubmit={(e) => e.preventDefault()}>
      <fieldset disabled={!editable}>
        <div class="row">
          <RecipientPicker bind:customerId bind:attentionId disabled={!editable} error={errors.for("customerId")} />
          <AttentionField recipientId={customerId} bind:attentionId disabled={!editable} error={errors.for("attentionId")} />
          {#if projectOptions.length || projectId || (editable && customerId)}
            <Field invalid={errors.for("projectId") ? true : undefined}>
              <FieldLabel>Projekt</FieldLabel>
              <Select
                value={projectId ?? "none"}
                onValueChange={(v) => (projectId = !v || v === "none" ? null : (v as string))}
                disabled={!editable}
                items={[{ value: "none", label: "Kein Projekt" }, ...projectOptions]}
              >
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="none">Kein Projekt</SelectItem>
                  {#each projectOptions as p (p.value)}<SelectItem value={p.value}>{p.label}</SelectItem>{/each}
                </SelectContent>
              </Select>
              <FieldError>{errors.for("projectId")}</FieldError>
              {#if editable && customerId}
                <Button type="button" onclick={() => (projectOpen = true)}>Neues Projekt</Button>
              {/if}
            </Field>
          {/if}
          <Field>
            <FieldLabel>Angebotsdatum</FieldLabel>
            <DateInput locale="de-DE" bind:value={offerDate} disabled={!editable} />
          </Field>
          <Field invalid={errors.for("validUntil") ? true : undefined}>
            <FieldLabel>Gültig bis</FieldLabel>
            <DateInput locale="de-DE" bind:value={validUntil} disabled={!editable} />
            <FieldError>{errors.for("validUntil")}</FieldError>
          </Field>
        </div>
        <TextField label="Titel / Betreff" bind:value={title} disabled={!editable} placeholder="z. B. Relaunch der Website" />
        {#if customFields}
          <CustomFieldsSection model="offer" fields={customFields} bind:values={customValues} readonly={!editable} errors={customErrors(errors.all)} existing />
        {/if}
        <PlaceholderMenu scope="offer" bind:value={introText} label="Einleitungstext" disabled={!editable}>
          <TextField label="Einleitungstext" bind:value={introText} multiline disabled={!editable} />
        </PlaceholderMenu>
        <LineItems bind:lines {settings} {products} readOnly={!editable} {nets} {parsed} {errors} newKey={() => nextKey++} allowKinds />
        <dl class="totals">
          <dt>Nettobetrag</dt>
          <dd>{formatMoney(offer.totals.netTotal)}</dd>
          <dt>Umsatzsteuer</dt>
          <dd>{formatMoney(offer.totals.taxTotal)}</dd>
          <dt class="strong">Gesamtbetrag</dt>
          <dd class="strong">{formatMoney(offer.totals.grossTotal)}</dd>
        </dl>
        {#if editable || paymentPlan.length}
          <PaymentPlan bind:plan={paymentPlan} netTotal={offer.totals.netTotal} readOnly={!editable} {errors} />
        {/if}
        <PlaceholderMenu scope="offer" bind:value={closingText} label="Schlusstext" disabled={!editable}>
          <TextField label="Schlusstext" bind:value={closingText} multiline disabled={!editable} />
        </PlaceholderMenu>
      </fieldset>
    </form>
    <PdfPreview invoiceId={id} version={previewVersion} load={api.offersPreview} />
  </div>

  <ProjectDialog bind:open={projectOpen} project={null} {customerId} onsaved={projectCreated} />
  <AcceptDialog bind:open={acceptOpen} {offer} onaccept={accept} />
  <InstallmentDialog
    bind:open={installmentOpen}
    {offer}
    project={projects.find((p) => p.id === offer?.projectId) ?? null}
    {busy}
    {errors}
    oncreate={createInstallment}
  />
  <BillPositionsDialog bind:open={billOpen} {offer} {busy} {errors} onbill={billPositions} />
  <ConfirmationDialog bind:open={confirmOpen} introDefault={settings.confirmationIntroText} {busy} onconfirm={confirm} />
{/if}

<style>
  .crumbs {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-bottom: 0.6rem;
  }
  .crumbs a {
    color: var(--quiet);
  }
  .title {
    display: flex;
    align-items: center;
    gap: 0.9rem;
  }
  .title h1 {
    margin: 0;
  }
  .state {
    padding: 0.1rem 0.5rem;
    border: 1px solid var(--ink);
    font-size: 0.78rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .state[data-state="expired"],
  .state[data-state="rejected"] {
    color: var(--alert);
    border-color: var(--alert);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .linked {
    margin-bottom: 1.25rem;
  }
  .linked h2 {
    font-size: 1rem;
    margin: 0 0 0.4rem;
  }
  .linked ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.35rem;
  }
  .linked li {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: 2rem;
    align-items: start;
  }
  .layout > :global(.preview) {
    position: sticky;
    top: 1rem;
  }
  fieldset {
    border: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 1rem;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 1rem;
  }
  .totals {
    display: grid;
    grid-template-columns: auto auto;
    justify-content: end;
    gap: 0.3rem 1.5rem;
    margin: 0;
  }
  .totals dd {
    margin: 0;
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .strong {
    font-weight: 700;
  }
  .muted {
    color: var(--quiet);
  }
  @media (max-width: 1600px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
