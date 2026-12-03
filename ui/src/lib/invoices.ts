import type { InvoiceSummary } from "./api/generated/InvoiceSummary"
import type { InvoiceKind } from "./api/generated/InvoiceKind"
import { sumAmounts } from "./money"

export const invoiceKindLabel: Record<InvoiceKind, string> = {
  invoice: "Rechnung",
  cancellation: "Stornorechnung",
  installment: "Abschlagsrechnung",
  final: "Schlussrechnung",
}

/** Rechnungen, die Geld fordern: alles außer Stornorechnungen. */
export const isClaim = (kind: InvoiceKind) => kind !== "cancellation"

export const isOverdue = (i: InvoiceSummary, today: string) => isClaim(i.kind) && i.status === "issued" && i.dueDate < today

export function overview(invoices: InvoiceSummary[], today: string) {
  const open = invoices.filter((i) => isClaim(i.kind) && i.status === "issued")
  const overdue = open.filter((i) => isOverdue(i, today))
  const daysOverdue = overdue.length
    ? Math.max(...overdue.map((i) => Math.round((Date.parse(today) - Date.parse(i.dueDate)) / 86_400_000)))
    : 0
  return {
    open: { count: open.length, total: sumAmounts(open.map((i) => i.grossTotal)) },
    overdue: { count: overdue.length, total: sumAmounts(overdue.map((i) => i.grossTotal)), days: daysOverdue },
    drafts: invoices.filter((i) => i.status === "draft").length,
    paidIn: (prefix: string) => {
      const paid = invoices.filter((i) => i.status === "paid" && i.paidOn?.startsWith(prefix))
      return { count: paid.length, total: sumAmounts(paid.map((i) => i.grossTotal)) }
    },
    billedIn: (prefix: string) => {
      const billed = invoices.filter((i) => i.status !== "draft" && i.status !== "cancelled" && isClaim(i.kind) && i.invoiceDate.startsWith(prefix))
      return { count: billed.length, total: sumAmounts(billed.map((i) => i.grossTotal)) }
    },
  }
}

export const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`
