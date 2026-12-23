<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { onMount } from "svelte"
  import LineItems from "../components/LineItems.svelte"
  import PaymentChoice from "../components/PaymentChoice.svelte"
  import PlaceholderMenu from "../components/custom/PlaceholderMenu.svelte"
  import AttentionField from "../components/recipient/AttentionField.svelte"
  import RecipientPicker from "../components/recipient/RecipientPicker.svelte"
  import TextField from "../components/TextField.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Article } from "../lib/api/generated/Article"
  import type { PeriodMode } from "../lib/api/generated/PeriodMode"
  import type { Project } from "../lib/api/generated/Project"
  import type { RecurringInput } from "../lib/api/generated/RecurringInput"
  import type { Settings } from "../lib/api/generated/Settings"
  import { createErrors } from "../lib/errors.svelte"
  import { parseDecimalDe, todayIso } from "../lib/format"
  import type { LineDraft } from "../lib/lineDraft"
  import { generateDue, PERIOD_MODES } from "../lib/recurring"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    /** `null`: neue Vorlage. */
    id: string | null
    /** Rechnung, aus der die neue Vorlage vorbelegt wird. */
    invoiceId?: string | null
  }

  const { id, invoiceId = null }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const errors = createErrors()
  const uid = $props.id()
  const LAST = "last"
  const DAYS = [...Array.from({ length: 31 }, (_, i) => ({ value: String(i + 1), label: `${i + 1}.` })), { value: LAST, label: "Monatsletzter" }]
  const UNITS = [{ value: "1", label: "Monate" }, { value: "12", label: "Jahre" }]

  let settings = $state<Settings | null>(null)
  let products = $state<Article[]>([])
  let projects = $state<Project[]>([])
  let name = $state("")
  let customerId = $state<string | null>(null)
  let attentionId = $state<string | null>(null)
  let projectId = $state<string | null>(null)
  let count = $state("1")
  let unit = $state("1")
  let day = $state("1")
  let nextDate = $state<string | null>(null)
  let endDate = $state<string | null>(null)
  let periodMode = $state<PeriodMode>("previous")
  let active = $state(true)
  let paymentDays = $state("14")
  let paymentMethodIds = $state<string[]>([])
  let buyerReference = $state("")
  let orderReference = $state("")
  let introText = $state("")
  let closingText = $state("")
  let lines = $state<LineDraft[]>([])
  let nextKey = 1
  let localErrors = $state<Record<string, string>>({})
  let busy = $state(false)
  let ready = $state(false)

  const toInput = (v: string) => v.replace(".", ",")
  const parsed = $derived(lines.map((l) => ({ quantity: parseDecimalDe(l.quantity), unitPrice: parseDecimalDe(l.unitPrice) })))
  // Ohne Vorschau keine Summen vom Core: je Zeile nur Menge mal Preis.
  const nets = $derived(Object.fromEntries(lines.map((l, i) => [l.key, (Number(parsed[i].quantity ?? 0) * Number(parsed[i].unitPrice ?? 0)).toFixed(2)])))
  const err = (field: string) => localErrors[field] ?? errors.for(field)

  function firstOfNextMonth() {
    const today = todayIso()
    return new Date(Date.UTC(Number(today.slice(0, 4)), Number(today.slice(5, 7)), 1)).toISOString().slice(0, 10)
  }

  function fill(input: RecurringInput) {
    name = input.name
    customerId = input.customerId
    attentionId = input.attentionId ?? null
    projectId = input.projectId ?? null
    unit = input.intervalMonths % 12 === 0 ? "12" : "1"
    count = String(input.intervalMonths / Number(unit))
    day = input.day ? String(input.day) : LAST
    nextDate = input.nextDate
    endDate = input.endDate ?? null
    periodMode = input.periodMode
    active = input.active
    paymentDays = String(input.paymentDays)
    paymentMethodIds = input.paymentMethodIds
    buyerReference = input.buyerReference
    orderReference = input.orderReference
    introText = input.introText
    closingText = input.closingText
    lines = input.lines.map((l) => ({
      key: nextKey++, kind: "item" as const, optional: false, articleId: l.articleId, title: l.title, description: l.description,
      quantity: toInput(l.quantity), unitCode: l.unitCode, unitPrice: toInput(l.unitPrice), taxRate: l.taxRate, timeEntryIds: [], offerLineId: null,
    }))
  }

  onMount(async () => {
    try {
      const [s, prods] = await Promise.all([api.settingsGet(), api.articlesList()])
      settings = s
      products = prods
      if (id) fill(await api.recurringGet(id))
      else if (invoiceId) fill(await api.recurringFromInvoice(invoiceId))
      else {
        nextDate = firstOfNextMonth()
        paymentDays = String(s.defaultPaymentDays)
        paymentMethodIds = s.paymentMethods.filter((m) => m.defaultOn).map((m) => m.id)
        introText = s.introText
        closingText = s.closingText
      }
      ready = true
    } catch (e) {
      toast(toApiError(e).message)
      router.navigate("#/recurring")
    }
  })

  $effect(() => {
    const c = customerId
    if (!c) return
    void api.projectsList(c, true).then((list) => {
      projects = list.filter((p) => p.status === "active" || p.id === projectId)
      if (projectId && !list.some((p) => p.id === projectId)) projectId = null
    })
  })

  async function save(event: SubmitEvent) {
    event.preventDefault()
    localErrors = {}
    errors.clear()
    const n = Number(count)
    const days = Number(paymentDays)
    if (!customerId) localErrors.customerId = "Empfänger wählen"
    if (!Number.isInteger(n) || n < 1) localErrors.intervalMonths = "Ganze Zahl ab 1"
    if (!paymentDays.trim() || !Number.isInteger(days) || days < 0) localErrors.paymentDays = "Ganze Zahl ab 0"
    if (!nextDate) localErrors.nextDate = "Termin wählen"
    if (parsed.some((p) => p.quantity === null || p.unitPrice === null)) localErrors.lines = "Menge und Einzelpreis jeder Position ausfüllen"
    if (Object.keys(localErrors).length || !customerId || !nextDate) return
    const input: RecurringInput = {
      name, customerId, attentionId, projectId, introText, closingText, buyerReference, orderReference,
      paymentDays: days, paymentMethodIds: $state.snapshot(paymentMethodIds),
      intervalMonths: n * Number(unit), day: day === LAST ? null : Number(day), nextDate, endDate, active, periodMode,
      lines: lines.map((l, i) => ({
        articleId: l.articleId, title: l.title, description: l.description, quantity: parsed[i].quantity!, unitCode: l.unitCode,
        unitPrice: parsed[i].unitPrice!, taxRate: l.taxRate, timeEntryIds: [], offerLineId: null,
      })),
    }
    busy = true
    try {
      if (id) await api.recurringUpdate(id, input)
      else await api.recurringCreate(input)
      toast("Vorlage gespeichert")
      await generateDue(api)
      router.navigate("#/recurring")
    } catch (e) {
      errors.take(e)
      toast(toApiError(e).message)
    } finally {
      busy = false
    }
  }
</script>

<nav class="crumbs" aria-label="Pfad">
  <a href="#/invoices">Rechnungen</a> / <a href="#/recurring">Wiederkehrend</a> / <span>{id ? name : "Neu"}</span>
</nav>
<header class="page-header">
  <h1>{id ? "Vorlage bearbeiten" : "Neue Vorlage"}</h1>
</header>

{#if ready && settings}
  <form onsubmit={save}>
    <div class="row">
      <TextField label="Name" bind:value={name} error={err("name")} placeholder="z. B. Wartung ACME" />
      <RecipientPicker bind:customerId bind:attentionId error={err("customerId")} />
      <AttentionField recipientId={customerId} bind:attentionId error={err("attentionId")} />
      <Field invalid={err("projectId") ? true : undefined}>
        <FieldLabel>Projekt</FieldLabel>
        <Select
          value={projectId ?? "none"}
          onValueChange={(v) => (projectId = !v || v === "none" ? null : (v as string))}
          items={[{ value: "none", label: "Kein Projekt" }, ...projects.map((p) => ({ value: p.id, label: p.name }))]}
        >
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value="none">Kein Projekt</SelectItem>
            {#each projects as p (p.id)}<SelectItem value={p.id}>{p.name}</SelectItem>{/each}
          </SelectContent>
        </Select>
        <FieldError>{err("projectId")}</FieldError>
      </Field>
    </div>

    <div class="row">
      <TextField label="Alle" bind:value={count} inputmode="numeric" error={err("intervalMonths")} />
      <Field>
        <FieldLabel>Einheit</FieldLabel>
        <Select bind:value={unit} items={UNITS}>
          <SelectTrigger aria-label="Einheit"><SelectValue /></SelectTrigger>
          <SelectContent>{#each UNITS as u (u.value)}<SelectItem value={u.value}>{u.label}</SelectItem>{/each}</SelectContent>
        </Select>
      </Field>
      <Field invalid={err("day") ? true : undefined}>
        <FieldLabel>Tag</FieldLabel>
        <Select bind:value={day} items={DAYS}>
          <SelectTrigger aria-label="Tag"><SelectValue /></SelectTrigger>
          <SelectContent>{#each DAYS as d (d.value)}<SelectItem value={d.value}>{d.label}</SelectItem>{/each}</SelectContent>
        </Select>
        <FieldError>{err("day")}</FieldError>
      </Field>
      <Field invalid={err("nextDate") ? true : undefined}>
        <FieldLabel>Nächster Termin</FieldLabel>
        <DateInput locale="de-DE" bind:value={nextDate} />
        <FieldError>{err("nextDate")}</FieldError>
      </Field>
      <Field>
        <FieldLabel>Ende (optional)</FieldLabel>
        <DateInput locale="de-DE" bind:value={endDate} />
      </Field>
    </div>
    <p class="hint">Liegt der Termin in der Vergangenheit, entsteht für jeden verpassten Termin ein Entwurf.</p>

    <div class="row">
      <Field>
        <FieldLabel>Leistungszeitraum</FieldLabel>
        <Select bind:value={periodMode} items={PERIOD_MODES}>
          <SelectTrigger aria-label="Leistungszeitraum"><SelectValue /></SelectTrigger>
          <SelectContent>{#each PERIOD_MODES as m (m.value)}<SelectItem value={m.value}>{m.label}</SelectItem>{/each}</SelectContent>
        </Select>
      </Field>
      <TextField label="Zahlungsziel (Tage)" bind:value={paymentDays} inputmode="numeric" error={err("paymentDays")} />
      <TextField label="Käuferreferenz / Leitweg-ID" bind:value={buyerReference} />
      <TextField label="Bestellreferenz" bind:value={orderReference} />
      <div class="switch-row">
        <Switch bind:checked={active} aria-labelledby={`${uid}-active`}><SwitchThumb /></Switch>
        <span id={`${uid}-active`}>Aktiv</span>
      </div>
    </div>

    <PlaceholderMenu scope="invoice" bind:value={introText} label="Einleitungstext">
      <TextField label="Einleitungstext" bind:value={introText} multiline />
    </PlaceholderMenu>
    <p class="hint">
      Variablen für Texte und Positionen: {"{Leistungszeitraum}"}, {"{Monat}"}, {"{Quartal}"}, {"{Jahr}"}, {"{letzter Monat}"}
    </p>
    <LineItems bind:lines {settings} {products} readOnly={false} {nets} {parsed} {errors} newKey={() => nextKey++} />
    {#if err("lines")}<p class="error" role="alert">{err("lines")}</p>{/if}
    <PlaceholderMenu scope="invoice" bind:value={closingText} label="Schlusstext">
      <TextField label="Schlusstext" bind:value={closingText} multiline />
    </PlaceholderMenu>
    <PaymentChoice methods={settings.paymentMethods} bind:selected={paymentMethodIds} legend="Zahlungsarten" />

    <div class="actions">
      <Button type="button" onclick={() => router.navigate("#/recurring")}>Abbrechen</Button>
      <Button type="submit" data-variant="solid" disabled={busy}>Vorlage speichern</Button>
    </div>
  </form>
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
  form {
    display: grid;
    gap: 1rem;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 1rem;
    align-items: start;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    align-self: end;
    padding-bottom: 0.4rem;
  }
  .hint {
    margin: 0;
    color: var(--quiet);
    font-size: 0.85rem;
  }
  .error {
    margin: 0;
    color: var(--alert);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
</style>
