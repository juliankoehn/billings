import type { ProjectInput } from "./api/generated/ProjectInput"
import type { Project } from "./api/generated/Project"
import type { ProjectOverview } from "./api/generated/ProjectOverview"
import type { ProjectStats } from "./api/generated/ProjectStats"

const hours = new Intl.NumberFormat("de-DE", { maximumFractionDigits: 2 })

export type BudgetLevel = "ok" | "warn" | "over"

export function budgetLevel(ratio: number | null): BudgetLevel {
  if (ratio === null) return "ok"
  if (ratio >= 1) return "over"
  return ratio >= 0.8 ? "warn" : "ok"
}

export function formatHours(value: number): string {
  return `${hours.format(value)} h`
}

export function minutesToHours(minutes: number): number {
  return minutes / 60
}

/// Aufwand in Stunden: abgerechnet, offen erfasst und nicht abrechenbar.
export function effortHours(stats: ProjectStats) {
  return {
    billed: Number(stats.billedHours),
    open: minutesToHours(stats.openMinutes),
    nonbillable: minutesToHours(stats.nonbillableMinutes),
  }
}

export function usage(stats: ProjectStats): number | null {
  const values = [stats.amountRatio, stats.hoursRatio].filter((v): v is string => v !== null).map(Number)
  return values.length ? Math.max(...values) : null
}

export type ProjectSort = "usage" | "name" | "customer" | "endDate" | "open"
export type StatusFilter = "active" | "closed" | "all"

export const PROJECT_SORTS: { value: ProjectSort; label: string }[] = [
  { value: "usage", label: "Budgetauslastung" },
  { value: "name", label: "Name" },
  { value: "customer", label: "Kunde" },
  { value: "endDate", label: "Enddatum" },
  { value: "open", label: "Offener Betrag" },
]

export const STATUS_FILTERS: { value: StatusFilter; label: string }[] = [
  { value: "active", label: "Aktiv" },
  { value: "closed", label: "Abgeschlossen" },
  { value: "all", label: "Alle" },
]

const byText = (a: string, b: string) => a.localeCompare(b, "de")

/// Bei Gleichstand immer nach Name. Projekte ohne Enddatum oder Budget stehen hinten.
export function sortProjects(rows: ProjectOverview[], sort: ProjectSort): ProjectOverview[] {
  const compare: Record<ProjectSort, (a: ProjectOverview, b: ProjectOverview) => number> = {
    usage: (a, b) => (usage(b.stats) ?? -1) - (usage(a.stats) ?? -1),
    name: () => 0,
    customer: (a, b) => byText(a.project.customerName, b.project.customerName),
    endDate: (a, b) => byText(a.project.endDate ?? "9999", b.project.endDate ?? "9999"),
    open: (a, b) => Number(b.stats.openGross) - Number(a.stats.openGross),
  }
  return [...rows].sort((a, b) => compare[sort](a, b) || byText(a.project.name, b.project.name))
}

export function toInput(p: Project): ProjectInput {
  return {
    customerId: p.customerId, name: p.name, number: p.number, status: p.status, notes: p.notes,
    budgetAmount: p.budgetAmount, budgetHours: p.budgetHours, billingIncrementMinutes: p.billingIncrementMinutes,
    billable: p.billable, startDate: p.startDate, endDate: p.endDate, color: p.color,
    includeTimeReport: p.includeTimeReport,
    rates: p.rates.map((r) => ({ articleId: r.articleId, hourlyRate: r.hourlyRate })),
  }
}

export const PROJECT_COLORS = ["#1e4078", "#b45309", "#047857", "#7c3aed", "#be123c", "#0e7490", "#4d7c0f", "#57534e"]
