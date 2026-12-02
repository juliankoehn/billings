<script lang="ts">
  import { ArrowDown, ArrowUp, Trash2 } from "@lucide/svelte"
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
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { NumberInput, NumberInputControl, NumberInputGroup } from "@ui-sdk/svelte/number-input"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { onDestroy, onMount, untrack } from "svelte"
  import PaidDialog from "../components/PaidDialog.svelte"
  import PaymentChoice from "../components/PaymentChoice.svelte"
  import PdfPreview from "../components/PdfPreview.svelte"
  import RLabel from "../components/RLabel.svelte"
  import StatusBadge from "../components/StatusBadge.svelte"
  import TextField from "../components/TextField.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Article } from "../lib/api/generated/Article"
  import type { Customer } from "../lib/api/generated/Customer"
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

  interface LineDraft {
    key: number
    articleId: string | null
    title: string
    description: string
    quantity: string
    unitCode: string
    unitPrice: string
    taxRate: string
    timeEntryIds: string[]
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const errors = createErrors()

  let invoice = $state<Invoice | null>(null)
  let related = $state<Invoice | null>(null)
  let customers = $state<Customer[]>([])
  let products = $state<Article[]>([])
  let settings = $state<Settings | null>(null)
  let customerId = $state("")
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
      articleId: l.articleId,
      title: l.title,
      description: l.description,
      quantity: toInput(l.quantity),
      unitCode: l.unitCode,
      unitPrice: toInput(l.unitPrice),
      taxRate: l.taxRate,
      timeEntryIds: l.timeEntryIds,
    }))
  }

  onMount(async () => {
    const [inv, list, s, prods] = await Promise.all([api.invoicesGet(id), api.customersList(), api.settingsGet(), api.articlesList()])
    customers = list.some((c) => c.id === inv.customerId) ? list : [...list, await api.customersGet(inv.customerId)]
    products = prods
    settings = s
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
    if (!invoiceDate) return null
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
      lines: lines.map((l, i) => ({
        articleId: l.articleId,
        title: l.title,
        description: l.description,
        quantity: parsed[i].quantity!,
        unitCode: l.unitCode,
        unitPrice: parsed[i].unitPrice!,
        taxRate: l.taxRate,
        timeEntryIds: [...l.timeEntryIds],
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
    JSON.stringify([customerId, invoiceDate, serviceMode, serviceFrom, serviceTo, serviceDate, paymentDays, buyerReference, orderReference, introText, closingText, lines, paymentMethodIds, projectId, timeReport])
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

  function addLine() {
    const rate = settings?.taxRates[0] ?? "19"
    lines.push({ key: nextKey++, articleId: null, title: "", description: "", quantity: "1", unitCode: "HUR", unitPrice: "", taxRate: rate, timeEntryIds: [] })
  }

  function addProduct(productId: unknown) {
    const p = products.find((x) => x.id === productId)
    if (!p) return
    lines.push({
      key: nextKey++,
      articleId: p.id,
      title: p.title,
      description: p.description,
      quantity: "1",
      unitCode: p.unitCode,
      unitPrice: toInput(p.unitPrice),
      taxRate: p.taxRate,
      timeEntryIds: [],
    })
  }

  function move(index: number, delta: number) {
    const [line] = lines.splice(index, 1)
    lines.splice(index + delta, 0, line)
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

  async function duplicate() {
    if (!readOnly && !(await flush())) {
      toast("Bitte zuerst die markierten Eingaben korrigieren")
      return
    }
    const copy = await api.invoicesDuplicate(id)
    toast("Duplikat angelegt")
    router.navigate(`#/invoices/${copy.id}`)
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

  async function removeDraft(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    clearTimeout(timer)
    await api.invoicesDeleteDraft(id)
    toast("Entwurf gelöscht")
    router.navigate("#/invoices")
  }

  const title = $derived(
    !invoice
      ? ""
      : invoice.status === "draft"
        ? `Rechnungsentwurf – ${invoice.customerName}`
        : `${invoice.kind === "cancellation" ? "Stornorechnung" : "Rechnung"} ${invoice.number}`,
  )
</script>

{#if invoice && settings}
  <header class="page-header">
    <div class="title">
      <RLabel number={invoice.number} size="lg" overdue={invoice.kind === "invoice" && invoice.status === "issued" && invoice.dueDate < todayIso()} cancelled={invoice.status === "cancelled"} />
      <div>
        <h1>{title}</h1>
        <StatusBadge status={invoice.status} overdue={invoice.kind === "invoice" && invoice.status === "issued" && invoice.dueDate < todayIso()} />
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
        {#if invoice.xmlFile}<Button onclick={() => api.invoicesRevealXml(id).catch((e) => toast("XML nicht gefunden", { description: toApiError(e).message }))}>E-Rechnung (XML) zeigen</Button>{/if}
        {#if invoice.kind === "invoice"}<Button onclick={duplicate}>Duplizieren</Button>{/if}
        {#if invoice.kind === "invoice" && invoice.status === "issued"}<Button onclick={() => (paidOpen = true)}>Als bezahlt markieren</Button>{/if}
        {#if invoice.status === "paid"}<Button onclick={markUnpaid}>Zahlung zurücknehmen</Button>{/if}
        {#if invoice.kind === "invoice" && (invoice.status === "issued" || invoice.status === "paid")}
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
        <Button onclick={duplicate}>Duplizieren</Button>
        <Button data-variant="solid" onclick={startIssue} disabled={busy}>Rechnung stellen</Button>
      {/if}
    </div>
  </header>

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
          <Field>
            <FieldLabel>Kunde</FieldLabel>
            <Select bind:value={customerId} disabled={readOnly || hasTimeLines} items={customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName }))}>
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                {#each customers as c (c.id)}
                  <SelectItem value={c.id}>{c.companyName || c.contactName}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </Field>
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

        <TextField label="Einleitungstext" bind:value={introText} multiline disabled={readOnly} />

        <table class="lines" aria-label="Positionen">
          <colgroup>
            <col />
            <col style="width: 4.5rem" />
            <col style="width: 7rem" />
            <col style="width: 6.5rem" />
            <col style="width: 5.75rem" />
            <col style="width: 6rem" />
            <col style="width: 6.25rem" />
          </colgroup>
          <thead>
            <tr>
              <th>Bezeichnung</th>
              <th class="num">Menge</th>
              <th>Einheit</th>
              <th class="num">Einzelpreis €</th>
              <th>USt</th>
              <th class="num">Gesamt €</th>
              <th><span class="sr-only">Aktionen</span></th>
            </tr>
          </thead>
          <tbody>
            {#each lines as line, i (line.key)}
              {@const n = i + 1}
              <tr>
                <td>
                  <Input aria-label={`Bezeichnung Position ${n}`} bind:value={line.title} disabled={readOnly} />
                  <Input aria-label={`Beschreibung Position ${n}`} placeholder="Beschreibung (optional)" bind:value={line.description} disabled={readOnly} class="desc" />
                </td>
                <td class="num">
                  <Field invalid={parsed[i]?.quantity === null || errors.for(`lines.${i}.quantity`) ? true : undefined}>
                    <Input aria-label={`Menge Position ${n}`} inputmode="decimal" bind:value={line.quantity} disabled={readOnly} readonly={line.timeEntryIds.length > 0} class="narrow" />
                    {#if line.timeEntryIds.length}<span class="from-time">aus erfasster Zeit</span>{/if}
                    {#if parsed[i]?.quantity === null}<FieldError match>Keine gültige Zahl</FieldError>
                    {:else if errors.for(`lines.${i}.quantity`)}<FieldError match>{errors.for(`lines.${i}.quantity`)}</FieldError>{/if}
                  </Field>
                </td>
                <td>
                  <Select bind:value={line.unitCode} disabled={readOnly || line.timeEntryIds.length > 0} items={settings.units.map((u) => ({ value: u.code, label: u.label }))}>
                    <SelectTrigger aria-label={`Einheit Position ${n}`}><SelectValue /></SelectTrigger>
                    <SelectContent>
                      {#each settings.units as u (u.code)}<SelectItem value={u.code}>{u.label}</SelectItem>{/each}
                    </SelectContent>
                  </Select>
                </td>
                <td class="num">
                  <Field invalid={parsed[i]?.unitPrice === null || errors.for(`lines.${i}.unitPrice`) ? true : undefined}>
                    <Input aria-label={`Einzelpreis Position ${n}`} inputmode="decimal" bind:value={line.unitPrice} disabled={readOnly} class="narrow" />
                    {#if parsed[i]?.unitPrice === null}<FieldError match>{line.unitPrice.trim() === "" ? "Preis fehlt" : "Keine gültige Zahl"}</FieldError>
                    {:else if errors.for(`lines.${i}.unitPrice`)}<FieldError match>{errors.for(`lines.${i}.unitPrice`)}</FieldError>{/if}
                  </Field>
                </td>
                <td>
                  <Select bind:value={line.taxRate} disabled={readOnly} items={settings.taxRates.map((r) => ({ value: r, label: `${r} %` }))}>
                    <SelectTrigger aria-label={`Steuersatz Position ${n}`}><SelectValue /></SelectTrigger>
                    <SelectContent>
                      {#each settings.taxRates as r (r)}<SelectItem value={r}>{r} %</SelectItem>{/each}
                    </SelectContent>
                  </Select>
                </td>
                <td class="num">{nets[line.key] ? formatMoney(nets[line.key]).replace(/\s?€/, "") : "—"}</td>
                <td class="row-actions">
                  {#if !readOnly}
                    <Button aria-label={`Position ${n} nach oben`} disabled={i === 0} onclick={() => move(i, -1)}><ArrowUp aria-hidden="true" size={16} /></Button>
                    <Button aria-label={`Position ${n} nach unten`} disabled={i === lines.length - 1} onclick={() => move(i, 1)}><ArrowDown aria-hidden="true" size={16} /></Button>
                    <Button aria-label={`Position ${n} entfernen`} onclick={() => lines.splice(i, 1)}><Trash2 aria-hidden="true" size={16} /></Button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if errors.for("lines")}<p class="error">{errors.for("lines")}</p>{/if}
        {#if !readOnly}
          <div class="add-row">
            <Menu onAction={addProduct}>
              <MenuTrigger data-variant="solid">Produkt hinzufügen</MenuTrigger>
              <MenuContent>
                {#each products as p (p.id)}
                  <MenuItem value={p.id}>{p.title} · {formatMoney(p.unitPrice)}</MenuItem>
                {:else}
                  <MenuItem value="" disabled>Noch keine Produkte angelegt</MenuItem>
                {/each}
              </MenuContent>
            </Menu>
            <Button onclick={addLine}>Position hinzufügen</Button>
          </div>
        {/if}

        <dl class="totals">
          <dt>Nettobetrag</dt>
          <dd>{formatMoney(invoice.totals.netTotal)}</dd>
          {#each invoice.totals.groups.filter((g) => g.category === "S" || g.category === "Z") as g (g.rate)}
            <dt>USt {g.rate} % auf {formatMoney(g.net)}</dt>
            <dd>{formatMoney(g.tax)}</dd>
          {/each}
          <dt class="strong">Gesamtbetrag</dt>
          <dd class="strong"><output aria-label="Gesamtbetrag">{formatMoney(invoice.totals.grossTotal)}</output></dd>
        </dl>

        <div class="row">
          <TextField label="Ihre Referenz / Leitweg-ID" bind:value={buyerReference} disabled={readOnly} />
          <TextField label="Bestellnummer des Kunden" bind:value={orderReference} disabled={readOnly} />
        </div>
        <PaymentChoice methods={settings.paymentMethods} bind:selected={paymentMethodIds} legend="Zahlungswege auf dieser Rechnung" disabled={readOnly} />
        {#if errors.for("paymentMethods")}<p class="error" role="alert">{errors.for("paymentMethods")}</p>{/if}

        <TextField label="Schlusstext" bind:value={closingText} multiline disabled={readOnly} />
        {#if hasTimeLines || timeReport}
          <div class="switch-row">
            <Switch bind:checked={timeReport} disabled={readOnly} aria-labelledby="time-report-label"><SwitchThumb /></Switch>
            <span id="time-report-label">Stundennachweis anhängen</span>
          </div>
        {/if}
        {#if hasTimeLines && !readOnly}<p class="hint">Kunde und Projekt sind gesperrt, solange Positionen aus erfasster Zeit enthalten sind.</p>{/if}

        {#if !readOnly}
          <div class="danger">
            <AlertDialog onOpenChange={(open, d) => removeDraft(open, d.returnValue)}>
              <AlertDialogTrigger>Entwurf löschen</AlertDialogTrigger>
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
          </div>
        {/if}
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
  .editor fieldset {
    background: var(--paper);
    border: var(--frame);
    padding: 1.5rem;
  }
  .totals {
    border-top: var(--frame);
    padding-top: 0.75rem;
  }
  .lines thead th {
    border-bottom: var(--frame);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.7rem;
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
  .lines {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .lines :global(input),
  .lines :global([data-slot="select-trigger"]) {
    width: 100%;
    box-sizing: border-box;
    min-width: 0;
  }
  .lines th {
    text-align: start;
    font-size: 0.8rem;
    color: var(--ui-muted-foreground);
    font-weight: 600;
    padding: 0.3rem;
  }
  .lines td {
    padding: 0.3rem;
    vertical-align: top;
    border-bottom: 1px solid var(--ui-border);
  }
  .lines .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .lines :global(.narrow) {
    text-align: end;
  }
  .lines :global(.desc) {
    margin-top: 0.3rem;
    font-size: 0.85rem;
  }
  .row-actions {
    white-space: nowrap;
  }
  .row-actions :global([data-slot="button"]) {
    width: calc(var(--ui-spacing) * 6.5);
    height: calc(var(--ui-spacing) * 6.5);
    padding: 0;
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
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .add-row {
    display: flex;
    gap: 0.5rem;
  }
  .danger {
    padding-top: 1rem;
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
  .from-time {
    display: block;
    font-size: 0.72rem;
    color: var(--quiet);
    white-space: nowrap;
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
