<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import BudgetBar from "../components/project/BudgetBar.svelte"
  import ProjectDialog from "../components/project/ProjectDialog.svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { ProjectOverview } from "../lib/api/generated/ProjectOverview"
  import { CustomList } from "../lib/customList.svelte"
  import { formatDate, formatMoney } from "../lib/format"
  import { hrefFor } from "../lib/people"
  import { effortHours, formatHours, PROJECT_SORTS, type ProjectSort, sortProjects, STATUS_FILTERS, type StatusFilter, usage } from "../lib/projects"

  const api = useApi()
  const ALL = "all"
  let rows = $state<ProjectOverview[]>([])
  let loaded = $state(false)
  let status = $state<StatusFilter>("active")
  let customerFilter = $state(ALL)
  let sort = $state<ProjectSort>("usage")
  let dialogOpen = $state(false)
  let kinds = $state(new Map<string, Customer["kind"]>())
  const custom = new CustomList(api, "projects")
  const customers = $derived(
    [...new Map(rows.map((r) => [r.project.customerId, r.project.customerName]))]
      .map(([value, label]) => ({ value, label }))
      .sort((a, b) => a.label.localeCompare(b.label, "de")),
  )
  const filtered = $derived(
    rows.filter(
      (r) => (status === "all" || r.project.status === status) && (customerFilter === ALL || r.project.customerId === customerFilter),
    ),
  )
  const shown = $derived(custom.apply(sortProjects(filtered, sort), (r) => r.project.id))
  const filtering = $derived(custom.filters.length > 0 || customerFilter !== ALL || status !== "active")

  async function reload() {
    rows = await api.projectsOverview(undefined, true)
    loaded = true
  }

  onMount(() => {
    void custom.load()
    void reload()
    void api.customersList().then((list) => (kinds = new Map(list.map((c) => [c.id, c.kind]))))
  })

  const active = $derived(rows.filter((r) => r.project.status === "active"))
  const openMinutes = $derived(active.reduce((s, r) => s + r.stats.openMinutes, 0))
  const openValue = $derived(active.reduce((s, r) => s + Number(r.stats.unbilledValue ?? 0), 0))
  const nearLimit = $derived(active.filter((r) => (usage(r.stats) ?? 0) >= 0.8).length)
</script>

<header class="page-header">
  <h1>Projekte</h1>
  <Button data-variant="solid" onclick={() => (dialogOpen = true)}>Neues Projekt</Button>
</header>

<MoneyStrip
  label="Projektübersicht"
  cells={[
    { label: "Aktive Projekte", value: String(active.length), money: false, hint: "laufen gerade" },
    { label: "Stunden offen", value: formatHours(openMinutes / 60), money: false, hint: `${formatMoney(String(openValue))} noch nicht abgerechnet` },
    { label: "Über 80 %", value: String(nearLimit), money: false, alert: nearLimit > 0, hint: "Budget fast aufgebraucht" },
  ]}
/>

<div class="filters">
  <Select bind:value={customerFilter} items={[{ value: ALL, label: "Alle Kunden" }, ...customers]}>
    <SelectTrigger aria-label="Kunde"><SelectValue /></SelectTrigger>
    <SelectContent>
      <SelectItem value={ALL}>Alle Kunden</SelectItem>
      {#each customers as c (c.value)}<SelectItem value={c.value}>{c.label}</SelectItem>{/each}
    </SelectContent>
  </Select>
  <Select bind:value={status} items={STATUS_FILTERS}>
    <SelectTrigger aria-label="Status"><SelectValue /></SelectTrigger>
    <SelectContent>
      {#each STATUS_FILTERS as f (f.value)}<SelectItem value={f.value}>{f.label}</SelectItem>{/each}
    </SelectContent>
  </Select>
  <span>Sortieren nach</span>
  <Select bind:value={sort} items={PROJECT_SORTS}>
    <SelectTrigger aria-label="Sortieren nach"><SelectValue /></SelectTrigger>
    <SelectContent>
      {#each PROJECT_SORTS as o (o.value)}<SelectItem value={o.value}>{o.label}</SelectItem>{/each}
    </SelectContent>
  </Select>
  {#if custom.active.length}<ColumnPicker {custom} /><CustomFilters {custom} />{/if}
</div>

<table class="data" aria-label="Projekte">
  <thead>
    <tr><th>Projekt</th><th>Empfänger</th><th>Ende</th><th>Budget</th><th>Stunden</th><th class="num">Offen</th><CustomHeads {custom} /></tr>
  </thead>
  <tbody>
    {#each shown as { project: p, stats: s } (p.id)}
      {@const h = effortHours(s)}
      <tr data-closed={p.status === "closed" ? "" : undefined}>
        <td>
          <span class="dot" style:background={p.color} aria-hidden="true"></span>
          <a href={`#/projects/${p.id}`}>{p.name}</a>
          {#if p.number}<span class="muted"> {p.number}</span>{/if}
          {#if p.status === "closed"}<span class="muted"> · abgeschlossen</span>{/if}
        </td>
        <td><a class="plain" href={hrefFor(p.customerId, kinds)}>{p.customerName}</a></td>
        <td class:overdue={s.overdue}>{p.endDate ? `${formatDate(p.endDate)}${s.overdue ? " · überschritten" : ""}` : "–"}</td>
        <td>
          <BudgetBar label={`Budget ${p.name}`} unit="eur" max={p.budgetAmount ? Number(p.budgetAmount) : null}
            segments={[{ value: Number(s.billedNet), tone: "solid", label: "abgerechnet" }]} />
        </td>
        <td>
          <BudgetBar label={`Stunden ${p.name}`} unit="hours" max={p.budgetHours ? Number(p.budgetHours) : null}
            segments={[
              { value: h.billed, tone: "solid", label: "abgerechnet" },
              { value: h.open, tone: "soft", label: "offen" },
              { value: h.nonbillable, tone: "hatched", label: "nicht abrechenbar" },
            ]} />
        </td>
        <td class="num">{formatMoney(s.openGross)}</td>
        <CustomCells {custom} id={p.id} />
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan={6 + custom.columns.length} class="empty">{filtering && rows.length ? "Keine Projekte in diesem Filter." : "Noch keine Projekte. Lege mit „Neues Projekt“ dein erstes an."}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

<ProjectDialog bind:open={dialogOpen} project={null} onsaved={() => Promise.all([reload(), custom.refresh()])} />

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
    margin: -1rem 0 1rem;
  }
  .dot {
    display: inline-block;
    width: 0.7rem;
    height: 0.7rem;
    margin-right: 0.4rem;
    vertical-align: baseline;
  }
  .muted {
    color: var(--quiet);
  }
  .plain {
    color: inherit;
  }
  .overdue {
    color: var(--alert);
    font-weight: 600;
  }
  tr[data-closed] {
    opacity: 0.7;
  }
</style>
