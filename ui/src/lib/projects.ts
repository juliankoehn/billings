import type { ProjectInput } from "./api/generated/ProjectInput"
import type { Project } from "./api/generated/Project"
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
