<script lang="ts">
  import FocusList from "../components/activity/FocusList.svelte"
  import PlanActivity from "../components/activity/PlanActivity.svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import InvoiceTable from "../components/InvoiceTable.svelte"
  import MoneyStrip from "../components/MoneyStrip.svelte"
  import AssignInvoicesDialog from "../components/project/AssignInvoicesDialog.svelte"
  import BudgetBar from "../components/project/BudgetBar.svelte"
  import ProjectContacts from "../components/project/ProjectContacts.svelte"
  import ProjectDialog from "../components/project/ProjectDialog.svelte"
  import TimeEntries from "../components/project/TimeEntries.svelte"
  import OfferList from "../components/offer/OfferList.svelte"
  import WeekChart from "../components/project/WeekChart.svelte"
  import { useTimer } from "../lib/timer.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { InvoiceSummary } from "../lib/api/generated/InvoiceSummary"
  import type { Project } from "../lib/api/generated/Project"
  import type { ProjectStats } from "../lib/api/generated/ProjectStats"
  import { formatDate, formatMoney } from "../lib/format"
  import { effortHours, formatHours, toInput } from "../lib/projects"
  import { hrefFor, recordHref } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let project = $state<Project | null>(null)
  let stats = $state<ProjectStats | null>(null)
  let invoices = $state<InvoiceSummary[]>([])
  let loaded = $state(false)
  let editOpen = $state(false)
  let assignOpen = $state(false)
  let recipientHref = $state("")

  async function reload() {
    const [p, s, all] = await Promise.all([api.projectsGet(id), api.projectsStats(id), api.invoicesList()])
    project = p
    recipientHref = hrefFor(p.customerId, new Map())
    void api.customersGet(p.customerId).then((c) => (recipientHref = recordHref(c)), () => {})
    stats = s
    invoices = all.filter((i) => i.projectId === id)
    loaded = true
  }

  onMount(reload)

  const timer = useTimer()
  $effect(() => {
    if (timer.changes) void reload()
  })

  async function newInvoice() {
    if (!project) return
    try {
      const draft = await api.invoicesCreateDraft(project.customerId)
      await api.invoicesUpdateDraft(draft.id, {
        customerId: draft.customerId, invoiceDate: draft.invoiceDate, serviceTime: draft.serviceTime,
        paymentDays: draft.paymentDays, buyerReference: draft.buyerReference, orderReference: draft.orderReference,
        introText: draft.introText, closingText: draft.closingText, lines: [], paymentMethodIds: draft.paymentMethodIds,
        projectId: project.id, timeReport: false,
      })
      router.navigate(`#/invoices/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function setStatus(status: "active" | "closed") {
    if (!project) return
    try {
      project = await api.projectsUpdate(project.id, { ...toInput(project), status })
      toast(status === "closed" ? "Projekt abgeschlossen" : "Projekt wieder geöffnet")
      await reload()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  const hours = $derived(stats ? effortHours(stats) : null)
</script>

{#if project && stats && hours}
  <nav class="crumbs" aria-label="Pfad"><a href="#/projects">Projekte</a> / <span>{project.name}</span></nav>
  <header class="page-header head">
    <div>
      <h1><span class="dot" style:background={project.color} aria-hidden="true"></span>{project.name}</h1>
      <p class="sub">
        <a href={recipientHref}>{project.customerName}</a>
        {#if project.number} · {project.number}{/if}
        {#if project.startDate || project.endDate}
          · {project.startDate ? formatDate(project.startDate) : "…"} – {project.endDate ? formatDate(project.endDate) : "offen"}
        {/if}
        {#if stats.overdue}<span class="overdue"> · Ende überschritten</span>{/if}
        {#if project.status === "closed"}<span class="badge">abgeschlossen</span>{/if}
        {#if !project.billable}<span class="badge">Festpreis</span>{/if}
      </p>
    </div>
    <div class="actions">
      <Button onclick={() => (editOpen = true)}>Bearbeiten</Button>
      {#if project.status === "active"}
        <Button onclick={() => setStatus("closed")}>Abschließen</Button>
        <Button onclick={() => (assignOpen = true)}>Rechnungen zuordnen</Button>
        <Button data-variant="solid" onclick={newInvoice}>Neue Rechnung</Button>
      {:else}
        <Button onclick={() => setStatus("active")}>Wieder öffnen</Button>
      {/if}
    </div>
  </header>

  <section class="bars" aria-label="Budget">
    <BudgetBar label="Budget" showLabel unit="eur" max={project.budgetAmount ? Number(project.budgetAmount) : null}
      segments={[{ value: Number(stats.billedNet), tone: "solid", label: "abgerechnet" }]} />
    <BudgetBar label="Stunden" showLabel unit="hours" max={project.budgetHours ? Number(project.budgetHours) : null}
      segments={[
        { value: hours.billed, tone: "solid", label: "abgerechnet" },
        { value: hours.open, tone: "soft", label: "offen" },
        { value: hours.nonbillable, tone: "hatched", label: "nicht abrechenbar" },
      ]} />
    <WeekChart weeks={stats.weekly} color={project.color} />
  </section>

  <MoneyStrip
    label="Projektzahlen"
    cells={[
      { label: "Abgerechnet", value: stats.billedNet, hint: "netto, inkl. Storno" },
      { label: "Offen", value: stats.openGross, alert: false, hint: "brutto, noch nicht bezahlt" },
      { label: "Geplant", value: stats.plannedNet, hint: "Entwürfe, netto" },
      {
        label: "Stunden offen",
        value: formatHours(hours.open),
        money: false,
        hint: stats.unbilledValue ? `${formatMoney(stats.unbilledValue)} nicht abgerechnet` : "noch nicht abgerechnet",
      },
    ]}
  />

  <div class="activities">
    <PlanActivity links={[{ entity: "project", entityId: project.id }]} />
    <FocusList entity={{ entity: "project", entityId: project.id }} />
  </div>

  {#if project.notes}<p class="note"><span class="label-caps">Notiz</span> {project.notes}</p>{/if}

  <ProjectContacts {project} onchanged={(p) => (project = p)} />

  <h2 class="section">Rechnungen</h2>
  <InvoiceTable {invoices} {loaded} hideCustomer unassignable label={`Rechnungen von ${project.name}`} empty="Diesem Projekt ist noch keine Rechnung zugeordnet." onchanged={reload} />

  <TimeEntries {project} onchanged={reload} />

  <div class="offers"><OfferList customerId={project.customerId} projectId={project.id} /></div>

  <ProjectDialog bind:open={editOpen} {project} onsaved={reload} />
  <AssignInvoicesDialog bind:open={assignOpen} {project} onassigned={reload} />
{/if}

<style>
  .activities {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 1.5rem;
    align-items: start;
    margin: 0 0 2.5rem;
  }
  @media (max-width: 900px) {
    .activities {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .crumbs {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-bottom: 0.6rem;
  }
  .crumbs a {
    color: var(--quiet);
  }
  .head {
    align-items: flex-start;
    margin-bottom: 1.25rem;
  }
  .dot {
    display: inline-block;
    width: 0.8rem;
    height: 0.8rem;
    margin-right: 0.6rem;
    vertical-align: middle;
  }
  .sub {
    margin: 0.35rem 0 0;
    font-size: 1.05rem;
  }
  .sub a {
    color: inherit;
  }
  .overdue {
    color: var(--alert);
    font-weight: 600;
  }
  .badge {
    margin-left: 0.6rem;
    padding: 0.1rem 0.45rem;
    border: 1px solid var(--ink);
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .bars {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    align-items: start;
    gap: 2rem;
    margin-bottom: 1.5rem;
  }
  .note {
    margin: -1rem 0 2rem;
    max-width: 70ch;
  }
  .offers {
    margin-top: 2.5rem;
  }
  .section {
    font-size: 1.15rem;
    margin: 0 0 0.75rem;
  }
</style>
