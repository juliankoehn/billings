<script lang="ts" module>
  import type { PeriodKind } from "../lib/period"

  interface Remembered {
    kind: PeriodKind
    anchor: string
    from: string | null
    to: string | null
    basis: "invoiceDate" | "paymentDate"
    articleIds: string[]
    customerIds: string[]
    projectIds: string[]
    groupBy: "service" | "customer" | "month"
  }

  // Filter bleiben bis zum Neustart der App erhalten, je API-Instanz (in Tests je Testfall).
  const remembered = new WeakMap<object, Remembered>()
</script>

<script lang="ts">
  import { Check, ChevronLeft, ChevronRight } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectItemIndicator, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import ReportBookings from "../components/report/ReportBookings.svelte"
  import ReportGroups from "../components/report/ReportGroups.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Article } from "../lib/api/generated/Article"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { Project } from "../lib/api/generated/Project"
  import type { Report } from "../lib/api/generated/Report"
  import type { ReportFilter } from "../lib/api/generated/ReportFilter"
  import type { ReportFormat } from "../lib/api/generated/ReportFormat"
  import { formatNumber, todayIso } from "../lib/format"
  import { periodLabel, periodRange, rangeProblem, shiftPeriod } from "../lib/period"
  import { toast } from "../lib/toast"

  const api = useApi()
  const start = periodRange("year", todayIso())
  const s = $state<Remembered>(
    remembered.get(api) ?? {
      kind: "year", anchor: todayIso(), from: start.from, to: start.to, basis: "invoiceDate",
      articleIds: [], customerIds: [], projectIds: [], groupBy: "service",
    },
  )
  $effect(() => {
    remembered.set(api, $state.snapshot(s))
  })

  let report = $state<Report | null>(null)
  let withBookings = $state(false)
  let articles = $state<Article[]>([])
  let customers = $state<Customer[]>([])
  let projects = $state<Project[]>([])

  onMount(async () => {
    ;[articles, customers, projects] = await Promise.all([api.articlesList(), api.customersList(), api.projectsList(undefined, true)])
  })

  const problem = $derived(s.kind === "custom" ? rangeProblem(s.from, s.to) : null)
  const range = $derived(s.kind === "custom" ? { from: s.from ?? "", to: s.to ?? "" } : periodRange(s.kind, s.anchor))
  const filter = $derived<ReportFilter>({
    from: range.from, to: range.to, basis: s.basis,
    articleIds: [...s.articleIds], customerIds: [...s.customerIds], projectIds: [...s.projectIds],
  })

  let request = 0
  $effect(() => {
    const f = filter
    const mine = ++request
    // Ohne gültigen Zeitraum keine Abfrage und keine alten Zahlen unter neuem Zeitraum.
    if (problem) {
      report = null
      return
    }
    api.reportsRun(f).then(
      (r) => {
        if (mine === request) report = r
      },
      (e) => {
        if (mine === request) toast(toApiError(e).message)
      },
    )
  })

  const kinds: { value: PeriodKind; label: string }[] = [
    { value: "month", label: "Monat" },
    { value: "quarter", label: "Quartal" },
    { value: "year", label: "Jahr" },
    { value: "custom", label: "Frei" },
  ]
  const groups = $derived(!report ? [] : s.groupBy === "service" ? report.byService : s.groupBy === "customer" ? report.byCustomer : report.byMonth)
  const filteredByService = $derived(s.articleIds.length > 0)

  function shift(delta: number) {
    if (s.kind !== "custom") s.anchor = shiftPeriod(s.kind, s.anchor, delta)
  }

  function setKind(kind: PeriodKind) {
    if (kind === "custom") Object.assign(s, range)
    s.kind = kind
  }

  async function save(format: ReportFormat) {
    if (problem) {
      toast(problem)
      return
    }
    try {
      const target = await api.reportsSaveAs(filter, format, { groupBy: s.groupBy, withBookings })
      if (target) toast("Gespeichert", { description: target })
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  const summary = (labels: string[], none: string) => (labels.length === 0 ? none : labels.length > 2 ? `${labels.length} ausgewählt` : labels.join(", "))
</script>

<header class="page-header">
  <h1>Auswertung</h1>
  <div class="actions">
    <Menu onAction={(v) => save(v as ReportFormat)}>
      <MenuTrigger>Exportieren…</MenuTrigger>
      <MenuContent>
        <MenuItem value="csv">CSV</MenuItem>
        <MenuItem value="json">JSON</MenuItem>
      </MenuContent>
    </Menu>
    <label class="check">
      <Checkbox bind:checked={withBookings} aria-label="Buchungen mitdrucken">
        <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
      </Checkbox>
      <span aria-hidden="true">Buchungen mitdrucken</span>
    </label>
    <Button data-variant="solid" onclick={() => save("pdf")}>Drucken / als PDF…</Button>
  </div>
</header>

<section class="filters" aria-label="Zeitraum und Filter">
  <div class="period">
    <Field>
      <FieldLabel>Zeitraum</FieldLabel>
      <Select value={s.kind} onValueChange={(v) => v && setKind(v as PeriodKind)} items={kinds}>
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          {#each kinds as k (k.value)}<SelectItem value={k.value}>{k.label}</SelectItem>{/each}
        </SelectContent>
      </Select>
    </Field>
    {#if s.kind === "custom"}
      <Field><FieldLabel>Von</FieldLabel><DateInput locale="de-DE" bind:value={s.from} /></Field>
      <Field invalid={problem ? true : undefined}>
        <FieldLabel>Bis</FieldLabel>
        <DateInput locale="de-DE" bind:value={s.to} />
        {#if problem}<FieldError match>{problem}</FieldError>{/if}
      </Field>
    {:else}
      <div class="stepper">
        <Button aria-label="Vorheriger Zeitraum" onclick={() => shift(-1)}><ChevronLeft size={16} aria-hidden="true" /></Button>
        <span class="label" aria-live="polite">{periodLabel(s.kind, range.from, range.to)}</span>
        <Button aria-label="Nächster Zeitraum" onclick={() => shift(1)}><ChevronRight size={16} aria-hidden="true" /></Button>
      </div>
    {/if}
  </div>
  <SegmentedControl aria-label="Zählweise" bind:value={s.basis as string | null}>
    <SegmentedControlIndicator />
    <SegmentedControlItem value="invoiceDate">Rechnungsdatum</SegmentedControlItem>
    <SegmentedControlItem value="paymentDate">Zahlungseingang</SegmentedControlItem>
  </SegmentedControl>
  <div class="multi">
    {#each [
      { label: "Leistung", items: articles.map((a) => ({ value: a.id, label: a.title })), key: "articleIds" as const },
      { label: "Kunde", items: customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName })), key: "customerIds" as const },
      { label: "Projekt", items: projects.map((p) => ({ value: p.id, label: p.name })), key: "projectIds" as const },
    ] as f (f.key)}
      <Field>
        <FieldLabel>{f.label}</FieldLabel>
        <Select multiple value={s[f.key]} onValueChange={(v) => (s[f.key] = (v as string[]) ?? [])} items={f.items} placeholder="Alle">
          <SelectTrigger>
            <SelectValue>
              {#snippet children(state)}{summary(state.labels, "Alle")}{/snippet}
            </SelectValue>
          </SelectTrigger>
          <SelectContent>
            {#each f.items as item (item.value)}
              <SelectItem value={item.value}><SelectItemIndicator><Check size={14} aria-hidden="true" /></SelectItemIndicator>{item.label}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </Field>
    {/each}
  </div>
</section>

{#if report}
  <MoneyStrip
    label="Summen"
    cells={[
      { label: "Netto", value: report.totals.net, hint: s.basis === "invoiceDate" ? "nach Rechnungsdatum" : "nach Zahlungseingang" },
      { label: "USt", value: report.totals.tax ?? "–", money: report.totals.tax !== null, hint: "" },
      { label: "Brutto", value: report.totals.gross ?? "–", money: report.totals.gross !== null, hint: "" },
      { label: "Stunden", value: formatNumber(report.totals.hours), money: false, hint: "aus Stunden-Positionen" },
      { label: "Rechnungen", value: String(report.totals.invoices), money: false, hint: "Stornos abgezogen" },
    ]}
  />
  {#if filteredByService}<p class="note">USt und Brutto nur ohne Leistungsfilter</p>{/if}

  {#if report.bookings.length === 0}
    <p class="empty">Keine Buchungen in diesem Zeitraum</p>
  {:else}
    <section aria-labelledby="groups-title">
      <div class="section-head">
        <h2 id="groups-title">Gruppen</h2>
        <SegmentedControl aria-label="Gruppierung" bind:value={s.groupBy as string | null}>
          <SegmentedControlIndicator />
          <SegmentedControlItem value="service">Leistung</SegmentedControlItem>
          <SegmentedControlItem value="customer">Kunde</SegmentedControlItem>
          <SegmentedControlItem value="month">Monat</SegmentedControlItem>
        </SegmentedControl>
      </div>
      <ReportGroups {groups} />
    </section>
    <section aria-labelledby="bookings-title">
      <h2 id="bookings-title">Buchungen</h2>
      <ReportBookings bookings={report.bookings} />
    </section>
  {/if}
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    cursor: pointer;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 1.25rem 2rem;
    margin-bottom: 1.75rem;
  }
  .period,
  .multi {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem;
  }
  .multi :global([data-slot="field"]) {
    min-width: 12rem;
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .stepper .label {
    min-width: 8rem;
    text-align: center;
    font-weight: 600;
  }
  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
  }
  h2 {
    font-size: 1.05rem;
    margin: 1.75rem 0 0.6rem;
  }
  .note,
  .empty {
    color: var(--quiet);
  }
  .note {
    margin: -1.5rem 0 1.5rem;
    font-size: 0.85rem;
  }
</style>
