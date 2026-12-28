<script lang="ts">
  import { Copy, Trash2 } from "@lucide/svelte"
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
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { NumberInput, NumberInputControl, NumberInputGroup } from "@ui-sdk/svelte/number-input"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { onDestroy, onMount, untrack } from "svelte"
  import AttentionField from "../components/recipient/AttentionField.svelte"
  import RecipientPicker from "../components/recipient/RecipientPicker.svelte"
  import PaidDialog from "../components/PaidDialog.svelte"
  import PaymentChoice from "../components/PaymentChoice.svelte"
  import PdfPreview from "../components/PdfPreview.svelte"
  import RLabel from "../components/RLabel.svelte"
  import StatusBadge from "../components/StatusBadge.svelte"
  import TextField from "../components/TextField.svelte"
  import IconButton from "../components/IconButton.svelte"
  import LineItems from "../components/LineItems.svelte"
  import type { LineDraft } from "../lib/lineDraft"
  import { invoiceKindLabel, isClaim } from "../lib/invoices"
  import CustomFieldsSection from "../components/custom/CustomFieldsSection.svelte"
  import PlaceholderMenu from "../components/custom/PlaceholderMenu.svelte"
  import { customErrors } from "../components/custom/values"
  import { toApiError, useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import type { Article } from "../lib/api/generated/Article"
  import type { DraftInput } from "../lib/api/generated/DraftInput"
  import type { Invoice } from "../lib/api/generated/Invoice"
  import type { IssueCheck } from "../lib/api/generated/IssueCheck"
  import type { Project } from "../lib/api/generated/Project"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { formatDate, formatMoney, parseDecimalDe, todayIso } from "../lib/format"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    id: string
  }


  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const errors = createErrors()

  let invoice = $state<Invoice | null>(null)
  let related = $state<Invoice | null>(null)
  let products = $state<Article[]>([])
  let settings = $state<Settings | null>(null)
  let mailReady = $state(false)
  let customerId = $state<string | null>(null)
  let attentionId = $state<string | null>(null)
  let invoiceDate = $state<string | null>(null)
  let serviceMode = $state<"period" | "date">("period")
  let serviceFrom = $state<string | null>(null)
  let serviceTo = $state<string | null>(null)
  let serviceDate = $state<string | null>(null)
  let paymentDays = $state<number | null>(14)
  let buyerReference = $state("")
  let orderReference = $state("")
  let introText = $state("")
  let closingText = $state("")
  let lines = $state<LineDraft[]>([])
  let paymentMethodIds = $state<string[]>([])
  let projectId = $state<string | null>(null)
  let timeReport = $state(false)
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})
  let nextKey = 1
  let nets = $state<Record<number, string>>({})
  let saveState = $state<"idle" | "saving" | "saved" | "error">("idle")
  let previewVersion = $state(0)
  let issueOpen = $state(false)
  let paidOpen = $state(false)
  let check = $state<IssueCheck | null>(null)
  let busy = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  let ready = false
  let dirty = false

  const readOnly = $derived(invoice?.status !== "draft")
  const toInput = (v: string) => v.replace(".", ",")

  function registerNet(net: string): number {
    const key = nextKey++
    nets[key] = net
    return key
  }

  function load(inv: Invoice) {
    invoice = inv
    const relatedId = inv.cancelledById ?? inv.cancelsId
    if (relatedId) api.invoicesGet(relatedId).then((r) => (related = r))
    else related = null
    customerId = inv.customerId
    attentionId = inv.attentionId ?? null
    invoiceDate = inv.invoiceDate
    if (inv.serviceTime.type === "period") {
      serviceMode = "period"
      serviceFrom = inv.serviceTime.from
      serviceTo = inv.serviceTime.to
    } else {
      serviceMode = "date"
      serviceDate = inv.serviceTime.date
    }
    paymentDays = inv.paymentDays
    buyerReference = inv.buyerReference
    orderReference = inv.orderReference
    introText = inv.introText
    closingText = inv.closingText
    paymentMethodIds = inv.paymentMethodIds
    projectId = inv.projectId
    timeReport = inv.timeReport
    lines = inv.lines.map((l) => ({
      key: registerNet(l.net),
      kind: "item" as const,
      optional: false,
      articleId: l.articleId,
      title: l.title,
      description: l.description,
      quantity: toInput(l.quantity),
      unitCode: l.unitCode,
      unitPrice: toInput(l.unitPrice),
      taxRate: l.taxRate,
      timeEntryIds: l.timeEntryIds,
      quantityLocked: l.quantityLocked ?? false,
      offerLineId: l.offerLineId ?? null,
    }))
  }

  onMount(async () => {
    // Ohne eigene Felder bleibt `custom` beim Speichern weg und die Werte unverändert.
    const custom = Promise.all([api.customFields("invoice"), api.customValues("invoice", id)]).catch(() => null)
    const [inv, s, prods, loaded] = await Promise.all([api.invoicesGet(id), api.settingsGet(), api.articlesList(), custom])
    if (loaded) [customFields, customValues] = loaded
    products = prods
    settings = s
    mailReady = !!(await api.mailSettingsGet().catch(() => null))?.client
    load(inv)
    ready = true
  })

  onDestroy(() => {
    clearTimeout(timer)
    if (dirty) void save()
  })

  async function flush(): Promise<boolean> {
    clearTimeout(timer)
    return dirty ? save() : true
  }

  const parsed = $derived(
    lines.map((l) => ({ quantity: parseDecimalDe(l.quantity), unitPrice: parseDecimalDe(l.unitPrice) })),
  )

  function buildInput(): DraftInput | null {
    if (!invoiceDate || !customerId) return null
    if (parsed.some((p) => p.quantity === null || p.unitPrice === null)) return null
    const serviceTime =
      serviceMode === "period"
        ? serviceFrom && serviceTo
          ? { type: "period" as const, from: serviceFrom, to: serviceTo }
          : null
        : serviceDate
          ? { type: "date" as const, date: serviceDate }
          : null
    if (!serviceTime) return null
    return {
      customerId,
      attentionId,
      invoiceDate,
      serviceTime,
      paymentDays: paymentDays ?? 0,
      buyerReference,
      orderReference,
      introText,
      closingText,
      paymentMethodIds: [...paymentMethodIds],
      projectId,
      timeReport,
      custom: customFields ? $state.snapshot(customValues) : undefined,
      lines: lines.map((l, i) => ({
        articleId: l.articleId,
        title: l.title,
        description: l.description,
        quantity: parsed[i].quantity!,
        unitCode: l.unitCode,
        unitPrice: parsed[i].unitPrice!,
        taxRate: l.taxRate,
        timeEntryIds: [...l.timeEntryIds],
        quantityLocked: l.quantityLocked ?? false,
        offerLineId: l.offerLineId,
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
    if (!input || !invoice || readOnly) return false
    saveState = "saving"
    dirty = false
    const keys = lines.map((l) => l.key)
    try {
      invoice = await api.invoicesUpdateDraft(id, { ...input, expectedUpdatedAt: invoice.updatedAt })
      nets = Object.fromEntries(keys.map((k, i) => [k, invoice!.lines[i]?.net ?? ""]))
      errors.clear()
      saveState = "saved"
      previewVersion++
      return true
    } catch (e) {
      const err = toApiError(e)
      if (err.issueFor("updatedAt")) {
        load(await api.invoicesGet(id))
        if (customFields) customValues = await api.customValues("invoice", id)
        dirty = false
        clearTimeout(timer)
        saveState = "idle"
        previewVersion++
        toast("Der Entwurf wurde inzwischen geändert – neu geladen")
        return false
      }
      errors.take(e)
      saveState = "error"
      dirty = true
      return false
    }
  }

  $effect(() => {
    JSON.stringify([customerId, attentionId, invoiceDate, serviceMode, serviceFrom, serviceTo, serviceDate, paymentDays, buyerReference, orderReference, introText, closingText, lines, paymentMethodIds, projectId, timeReport, customValues])
    if (!untrack(() => ready) || untrack(() => readOnly)) return
    dirty = true
    clearTimeout(timer)
    timer = setTimeout(save, 600)
  })

  const hasTimeLines = $derived(lines.some((l) => l.timeEntryIds.length > 0))
  let projects = $state<Project[]>([])
  let projectsFor = ""
  $effect(() => {
    const c = customerId
    if (!c) return
    untrack(() => {
      if (projectsFor && projectsFor !== c) projectId = null
      projectsFor = c
      void api.projectsList(c, true).then((list) => {
        projects = list.filter((p) => p.status === "active" || p.id === projectId)
      })
    })
  })

  async function assignIssued(next: string | null) {
    try {
      invoice = await api.invoicesSetProject(id, next)
      projectId = next
      toast(next ? "Projekt zugeordnet" : "Zuordnung gelöst")
    } catch (e) {
      toast(toApiError(e).message)
    }
  }


  async function startIssue() {
    clearTimeout(timer)
    busy = true
    try {
      if (!(await save())) {
        toast("Bitte zuerst die markierten Eingaben korrigieren")
        return
      }
      check = await api.invoicesIssueCheck(id)
      issueOpen = true
    } catch (e) {
      errors.take(e)
    } finally {
      busy = false
    }
  }

  async function issue(withToday: boolean) {
    busy = true
    try {
      if (withToday) {
        invoiceDate = todayIso()
        if (!(await save())) {
          toast("Bitte zuerst die markierten Eingaben korrigieren")
          return
        }
      }
      load(await api.invoicesIssue(id))
      previewVersion++
      toast(`Rechnung ${invoice?.number} gestellt`)
    } catch (e) {
      errors.take(e)
    } finally {
      busy = false
    }
  }

  function onIssueDialog(open: boolean, returnValue: unknown) {
    issueOpen = open
    if (open) return
    if (returnValue === "confirm") issue(false)
    if (returnValue === "today") issue(true)
  }

  async function savePdf(invoiceId: string) {
    try {
      const target = await api.invoicesSavePdfAs(invoiceId)
      if (target) toast("PDF gespeichert", { description: target })
    } catch (e) {
      toast("PDF konnte nicht gespeichert werden", { description: toApiError(e).message })
    }
  }

  async function openPdf(invoiceId: string) {
    try {
      await api.invoicesOpenPdf(invoiceId)
    } catch (e) {
      toast("PDF konnte nicht geöffnet werden", { description: toApiError(e).message })
    }
  }

  async function composeMail(invoiceId: string) {
    try {
      await api.invoicesComposeMail(invoiceId)
      toast("Mail vorbereitet", { description: "Bitte im Mailprogramm prüfen und absenden." })
    } catch (e) {
      toast("Mail konnte nicht vorbereitet werden", { description: toApiError(e).message })
    }
  }

  async function duplicate() {
    if (!readOnly && !(await flush())) {
      toast("Bitte zuerst die markierten Eingaben korrigieren")
      return
    }
    const copy = await api.invoicesDuplicate(id)
    toast("Duplikat angelegt")
    router.navigate(`#/invoices/${copy.id}`)
  }

  async function useAsTemplate() {
    if (!readOnly && !(await flush())) {
      toast("Bitte zuerst die markierten Eingaben korrigieren")
      return
    }
    router.navigate(`#/recurring/new/${id}`)
  }

  async function markPaid(paidOn: string) {
    load(await api.invoicesMarkPaid(id, paidOn))
    toast("Als bezahlt markiert")
  }

  async function markUnpaid() {
    load(await api.invoicesMarkUnpaid(id))
  }

  async function cancelInvoice(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    try {
      const storno = await api.invoicesCancel(id)
      toast(`Stornorechnung ${storno.number} erstellt`)
      router.navigate(`#/invoices/${storno.id}`)
    } catch (e) {
      errors.take(e)
    }
  }

  let deleteOpen = $state(false)
  async function removeDraft(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    clearTimeout(timer)
    dirty = false
    try {
      await api.invoicesDeleteDraft(id)
      toast("Entwurf gelöscht")
      router.navigate("#/invoices")
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  const title = $derived(
    !invoice
      ? ""
      : invoice.status === "draft"
        ? `${invoiceKindLabel[invoice.kind]}sentwurf – ${invoice.customerName}`
        : `${invoiceKindLabel[invoice.kind]} ${invoice.number}`,
  )
</script>

{#if invoice && settings}
  <header class="page-header">
    <div class="title">
      <RLabel number={invoice.number} size="lg" overdue={isClaim(invoice.kind) && invoice.status === "issued" && invoice.dueDate < todayIso()} cancelled={invoice.status === "cancelled"} />
      <div>
        <h1>{title}</h1>
        <StatusBadge status={invoice.status} overdue={isClaim(invoice.kind) && invoice.status === "issued" && invoice.dueDate < todayIso()} />
      </div>
      {#if !readOnly}
        <span class="muted save-state" role="status" aria-live="polite">
          {saveState === "saving" ? "Speichert…" : saveState === "saved" ? "Gespeichert" : saveState === "error" ? "Nicht gespeichert" : ""}
        </span>
      {/if}
    </div>
    <div class="actions">
      {#if readOnly}
        <Button onclick={() => openPdf(id)}>PDF öffnen</Button>
        <Button onclick={() => savePdf(id)}>PDF speichern unter…</Button>
        {#if mailReady && invoice.pdfFile}<Button onclick={() => composeMail(id)}>Per Mail senden</Button>{/if}
        {#if invoice.xmlFile}<Button onclick={() => api.invoicesRevealXml(id).catch((e) => toast("XML nicht gefunden", { description: toApiError(e).message }))}>E-Rechnung (XML) zeigen</Button>{/if}
        {#if invoice.kind === "invoice"}
          <IconButton icon={Copy} label="Duplizieren" onclick={duplicate} />
          <Button onclick={useAsTemplate}>Als Vorlage übernehmen</Button>
        {/if}
        {#if isClaim(invoice.kind) && invoice.status === "issued"}<Button onclick={() => (paidOpen = true)}>Als bezahlt markieren</Button>{/if}
        {#if invoice.status === "paid"}<Button onclick={markUnpaid}>Zahlung zurücknehmen</Button>{/if}
        {#if isClaim(invoice.kind) && (invoice.status === "issued" || invoice.status === "paid")}
          <AlertDialog onOpenChange={(open, d) => cancelInvoice(open, d.returnValue)}>
            <AlertDialogTrigger>Stornieren</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>Rechnung {invoice.number} stornieren?</AlertDialogTitle>
              <AlertDialogDescription>Es wird eine Stornorechnung mit eigener Nummer erstellt und archiviert.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-agent-confirm="Erstellt eine Stornorechnung">Stornieren</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        {/if}
      {:else}
        <IconButton icon={Trash2} label="Entwurf löschen" onclick={() => (deleteOpen = true)} />
        <IconButton icon={Copy} label="Duplizieren" onclick={duplicate} />
        {#if invoice.kind === "invoice"}<Button onclick={useAsTemplate}>Als Vorlage übernehmen</Button>{/if}
        <Button data-variant="solid" onclick={startIssue} disabled={busy}>Rechnung stellen</Button>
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
        <AlertDialogClose value="confirm" data-agent-confirm="Löscht den Entwurf">Löschen</AlertDialogClose>
      </div>
    </AlertDialogContent>
  </AlertDialog>

  {#if invoice.paidOn}<p class="muted">Bezahlt am {formatDate(invoice.paidOn)}</p>{/if}

  {#if related && invoice.status === "cancelled"}
    <div class="linked" role="note">
      <a href={`#/invoices/${related.id}`}>
        <RLabel number={related.number} />
        <span>Storniert durch Stornorechnung {related.number} vom {formatDate(related.invoiceDate)}</span>
      </a>
      <Button onclick={() => openPdf(related!.id)}>Storno-PDF öffnen</Button>
    </div>
  {:else if related && invoice.kind === "cancellation"}
    <div class="linked" role="note">
      <a href={`#/invoices/${related.id}`}>
        <RLabel number={related.number} cancelled />
        <span>Storno zu Rechnung {related.number} vom {formatDate(related.invoiceDate)}</span>
      </a>
      <Button onclick={() => openPdf(related!.id)}>Original-PDF öffnen</Button>
    </div>
  {/if}

  {#snippet projectField(onchange: (projectId: string | null) => void, locked: boolean)}
    <Field invalid={errors.for("projectId") ? true : undefined}>
      <FieldLabel>Projekt</FieldLabel>
      <Select
        value={projectId ?? "none"}
        onValueChange={(v) => onchange(!v || v === "none" ? null : (v as string))}
        disabled={locked}
        items={[{ value: "none", label: "Kein Projekt" }, ...projects.map((p) => ({ value: p.id, label: p.name }))]}
      >
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          <SelectItem value="none">Kein Projekt</SelectItem>
          {#each projects as p (p.id)}<SelectItem value={p.id}>{p.name}</SelectItem>{/each}
        </SelectContent>
      </Select>
      <FieldError>{errors.for("projectId")}</FieldError>
    </Field>
  {/snippet}

  {#if readOnly && invoice.kind === "invoice" && (projects.length || projectId)}
    <div class="assign">
      {@render projectField(assignIssued, hasTimeLines)}
      <p class="hint">{hasTimeLines ? "Enthält erfasste Zeit – die Zuordnung bleibt beim Projekt." : "Ändert nur die Zuordnung. PDF und E-Rechnung bleiben unverändert."}</p>
    </div>
  {/if}

  <div class="layout">
    <form class="editor" onsubmit={(e) => e.preventDefault()}>
      <fieldset disabled={readOnly}>
        <div class="row">
          <RecipientPicker bind:customerId bind:attentionId disabled={readOnly || hasTimeLines} error={errors.for("customerId")} />
          <AttentionField recipientId={customerId} bind:attentionId disabled={readOnly} error={errors.for("attentionId")} />
          {#if !readOnly && (projects.length || projectId)}
            {@render projectField((v) => (projectId = v), hasTimeLines)}
          {/if}
          <Field invalid={errors.for("invoiceDate") ? true : undefined}>
            <FieldLabel>Rechnungsdatum</FieldLabel>
            <DateInput locale="de-DE" bind:value={invoiceDate} disabled={readOnly} />
          </Field>
          <Field>
            <FieldLabel>Zahlungsziel (Tage)</FieldLabel>
            <NumberInput bind:value={paymentDays} min={0} step={1} disabled={readOnly}>
              <NumberInputGroup><NumberInputControl /></NumberInputGroup>
            </NumberInput>
          </Field>
        </div>

        <div class="row">
          <SegmentedControl aria-label="Art der Leistungsangabe" bind:value={serviceMode as string | null} disabled={readOnly}>
            <SegmentedControlIndicator />
            <SegmentedControlItem value="period">Zeitraum</SegmentedControlItem>
            <SegmentedControlItem value="date">Datum</SegmentedControlItem>
          </SegmentedControl>
          {#if serviceMode === "period"}
            <Field>
              <FieldLabel>Leistung von</FieldLabel>
              <DateInput locale="de-DE" bind:value={serviceFrom} disabled={readOnly} />
            </Field>
            <Field>
              <FieldLabel>Leistung bis</FieldLabel>
              <DateInput locale="de-DE" bind:value={serviceTo} disabled={readOnly} />
            </Field>
          {:else}
            <Field>
              <FieldLabel>Leistungsdatum</FieldLabel>
              <DateInput locale="de-DE" bind:value={serviceDate} disabled={readOnly} />
            </Field>
          {/if}
        </div>

        {#if errors.for("serviceTime")}<p class="error" role="alert">{errors.for("serviceTime")}</p>{/if}

        <PlaceholderMenu scope="invoice" bind:value={introText} label="Einleitungstext" disabled={readOnly}>
          <TextField label="Einleitungstext" bind:value={introText} multiline disabled={readOnly} />
        </PlaceholderMenu>

        <LineItems bind:lines {settings} {products} {readOnly} {nets} {parsed} {errors} newKey={() => nextKey++} />

        <dl class="totals">
          <dt>Nettobetrag</dt>
          <dd>{formatMoney(invoice.totals.netTotal)}</dd>
          {#each invoice.totals.groups.filter((g) => g.category === "S" || g.category === "Z") as g (g.rate)}
            <dt>USt {g.rate} % auf {formatMoney(g.net)}</dt>
            <dd>{formatMoney(g.tax)}</dd>
          {/each}
          <dt class="strong">Gesamtbetrag</dt>
          <dd class="strong"><output aria-label="Gesamtbetrag">{formatMoney(invoice.totals.grossTotal)}</output></dd>
          {#each invoice.deductions as d (d.invoiceId)}
            <dt>Abzüglich Abschlag {d.number}</dt>
            <dd>{formatMoney(String(-Number(d.gross)))}</dd>
          {/each}
          {#if invoice.deductions.length}
            <dt class="strong">Zahlbetrag</dt>
            <dd class="strong"><output aria-label="Zahlbetrag">{formatMoney(invoice.amountDue)}</output></dd>
          {/if}
        </dl>

        <div class="row">
          <TextField label="Ihre Referenz / Leitweg-ID" bind:value={buyerReference} disabled={readOnly} />
          <TextField label="Bestellnummer des Empfängers" bind:value={orderReference} disabled={readOnly} />
        </div>
        {#if customFields}
          <CustomFieldsSection
            model="invoice"
            fields={customFields}
            bind:values={customValues}
            readonly={readOnly}
            errors={customErrors(errors.all)}
            existing
            frozen={invoice.snapshot?.customFields ?? null}
          />
        {/if}
        <PaymentChoice methods={settings.paymentMethods} bind:selected={paymentMethodIds} legend="Zahlungswege auf dieser Rechnung" disabled={readOnly} />
        {#if errors.for("paymentMethods")}<p class="error" role="alert">{errors.for("paymentMethods")}</p>{/if}

        <PlaceholderMenu scope="invoice" bind:value={closingText} label="Schlusstext" disabled={readOnly}>
          <TextField label="Schlusstext" bind:value={closingText} multiline disabled={readOnly} />
        </PlaceholderMenu>
        {#if hasTimeLines || timeReport}
          <div class="switch-row">
            <Switch bind:checked={timeReport} disabled={readOnly} aria-labelledby="time-report-label"><SwitchThumb /></Switch>
            <span id="time-report-label">Stundennachweis anhängen</span>
          </div>
        {/if}
        {#if hasTimeLines && !readOnly}<p class="hint">Empfänger und Projekt sind gesperrt, solange Positionen aus erfasster Zeit enthalten sind.</p>{/if}
      </fieldset>
    </form>

    <PdfPreview invoiceId={id} version={previewVersion} />
  </div>

  <PaidDialog bind:open={paidOpen} number={invoice.number} invoiceDate={invoice.invoiceDate} onconfirm={markPaid} />

  <AlertDialog open={issueOpen} onOpenChange={(open, d) => onIssueDialog(open, d.returnValue)}>
    <AlertDialogBackdrop />
    <AlertDialogContent>
      {#if check && check.issues.length}
        <AlertDialogTitle>Rechnung kann noch nicht gestellt werden</AlertDialogTitle>
        <AlertDialogDescription>Bitte ergänze zuerst:</AlertDialogDescription>
        <ul>
          {#each check.issues as issue (issue.field)}<li>{issue.message}</li>{/each}
        </ul>
        <div class="dialog-actions">
          <AlertDialogClose>Schließen</AlertDialogClose>
        </div>
      {:else if check}
        <AlertDialogTitle>Rechnung jetzt stellen?</AlertDialogTitle>
        <AlertDialogDescription>
          Die Rechnung bekommt eine Nummer und wird danach unveränderbar archiviert. Korrekturen sind nur noch per Storno möglich.
        </AlertDialogDescription>
        {#if check.earlierThanLastIssued}
          <p class="warning">Achtung: Die letzte gestellte Rechnung ist vom {formatDate(check.earlierThanLastIssued)}, diese ist älter datiert.</p>
        {/if}
        {#if check.invoiceDateInPast}
          <p class="warning">Das Rechnungsdatum liegt in der Vergangenheit.</p>
        {/if}
        <div class="dialog-actions">
          <AlertDialogClose>Abbrechen</AlertDialogClose>
          {#if check.invoiceDateInPast}
            <AlertDialogClose value="today">Mit heutigem Datum stellen</AlertDialogClose>
          {/if}
          <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Vergibt die Rechnungsnummer und sperrt die Rechnung">Jetzt stellen</AlertDialogClose>
        </div>
      {/if}
    </AlertDialogContent>
  </AlertDialog>
{/if}

<style>
  .linked {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    border: var(--frame);
    background: var(--paper);
    padding: 0.75rem 1rem;
    margin-bottom: 1.25rem;
  }
  .linked a {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    font-weight: 600;
    text-decoration: none;
  }
  .linked a:hover span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 1.25rem;
  }
  .title h1 {
    margin: 0 0 0.15rem;
  }
  .page-header {
    flex-wrap: wrap;
  }
  .actions {
    flex-wrap: wrap;
    margin-left: auto;
  }
  .editor fieldset {
    background: var(--paper);
    border: var(--frame);
    padding: 1.5rem;
  }
  .totals {
    border-top: var(--frame);
    padding-top: 0.75rem;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(18rem, 24rem);
    gap: 2rem;
    align-items: start;
  }
  .layout > :global(.preview) {
    position: sticky;
    top: 1rem;
  }
  @media (max-width: 1600px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }
    .layout > :global(.preview) {
      position: static;
      max-width: 44rem;
    }
  }
  fieldset > :global([data-slot="button"]) {
    align-self: flex-start;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
    align-items: end;
  }
  .totals {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.35rem 1.5rem;
    margin: 0 0 0 auto;
    min-width: 20rem;
    font-variant-numeric: tabular-nums;
  }
  .totals dd {
    margin: 0;
    text-align: end;
  }
  .strong {
    font-weight: 700;
    font-size: 1.1rem;
    padding-top: 0.35rem;
  }
  .warning {
    color: light-dark(#92400e, #fcd34d);
  }
  .error {
    color: var(--ui-destructive);
  }
  .assign {
    display: flex;
    align-items: flex-end;
    gap: 1rem;
    max-width: 40rem;
    margin-bottom: 1.25rem;
  }
  .assign :global([data-slot="field"]) {
    min-width: 16rem;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .hint {
    margin: 0;
    font-size: 0.85rem;
    color: var(--quiet);
  }
</style>
