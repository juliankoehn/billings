import type { BillingsApi } from "./client"
import type { Customer } from "./generated/Customer"
import type { Recurring } from "./generated/Recurring"
import type { RecurringInput } from "./generated/RecurringInput"

export type RecurringApi = Pick<
  BillingsApi,
  "recurringList" | "recurringGet" | "recurringCreate" | "recurringUpdate" | "recurringDelete" | "recurringFromInvoice" | "recurringGenerate"
>

interface Deps {
  id: () => string
  today: string
  customers: Map<string, Customer>
  deleted: Set<string>
  api: () => BillingsApi
  /** Erzeugte Rechnungen, für die Markierung „Fällig“. */
  generated: Set<string>
  track: (name: string, args: unknown[]) => void
  notFound: () => Error
  validation: (field: string, message: string) => Error
}

const iso = (y: number, m: number, d: number) => new Date(Date.UTC(y, m, d)).toISOString().slice(0, 10)
const parts = (date: string) => ({ y: Number(date.slice(0, 4)), m: Number(date.slice(5, 7)) - 1, d: Number(date.slice(8, 10)) })
/** `day` im Monat `months` nach `date`, höchstens dessen Letzter; `null` = Monatsletzter. */
function onDay(date: string, months: number, day: number | null) {
  const { y, m } = parts(date)
  const last = parts(iso(y, m + months + 1, 0)).d
  return iso(y, m + months, Math.min(day ?? last, last))
}

export function createRecurringStore(deps: Deps) {
  const rows = new Map<string, RecurringInput>()
  const get = (rid: string) => rows.get(rid) ?? (() => { throw deps.notFound() })()

  const view = (rid: string): Recurring => {
    const r = get(rid)
    const c = deps.customers.get(r.customerId)
    return {
      ...structuredClone(r),
      id: rid,
      customerName: c?.companyName || c?.contactName || "",
      netTotal: r.lines.reduce((s, l) => s + Number(l.quantity) * Number(l.unitPrice), 0).toFixed(2),
      problem: deps.deleted.has(r.customerId) ? "Empfänger wurde gelöscht" : null,
    }
  }

  const prepare = (input: RecurringInput): RecurringInput => {
    if (!input.name.trim()) throw deps.validation("name", "Name fehlt")
    if (!input.lines.length) throw deps.validation("lines", "Mindestens eine Position")
    if (!(input.intervalMonths >= 1 && input.intervalMonths <= 120)) throw deps.validation("intervalMonths", "Intervall zwischen 1 und 120 Monaten")
    return { ...structuredClone(input), name: input.name.trim(), nextDate: onDay(input.nextDate, 0, input.day ?? null) }
  }

  const api: RecurringApi = {
    async recurringList() {
      return [...rows.keys()].map(view).sort((a, b) => a.nextDate.localeCompare(b.nextDate) || a.name.localeCompare(b.name))
    },
    async recurringGet(rid) {
      return view(rid)
    },
    async recurringCreate(input) {
      deps.track("recurringCreate", [input])
      const rid = deps.id()
      rows.set(rid, prepare(input))
      return view(rid)
    },
    async recurringUpdate(rid, input) {
      deps.track("recurringUpdate", [rid, input])
      get(rid)
      rows.set(rid, prepare(input))
      return view(rid)
    },
    async recurringDelete(rid) {
      deps.track("recurringDelete", [rid])
      get(rid)
      rows.delete(rid)
    },
    async recurringFromInvoice(invoiceId) {
      const i = await deps.api().invoicesGet(invoiceId)
      const nextDate = onDay(deps.today, 1, parts(deps.today).d)
      return {
        name: i.customerName, customerId: i.customerId, attentionId: i.attentionId, projectId: i.projectId,
        lines: i.lines.map((l) => ({
          articleId: l.articleId, title: l.title, description: l.description, quantity: l.quantity, unitCode: l.unitCode,
          unitPrice: l.unitPrice, taxRate: l.taxRate, timeEntryIds: [], offerLineId: null,
        })),
        introText: i.introText, closingText: i.closingText, paymentDays: i.paymentDays, paymentMethodIds: i.paymentMethodIds,
        buyerReference: i.buyerReference, orderReference: i.orderReference,
        intervalMonths: 1, day: parts(nextDate).d, nextDate, endDate: null, active: true, periodMode: "previous",
      }
    },
    async recurringGenerate() {
      let created = 0
      for (const [rid, r] of rows) {
        while (r.active && !view(rid).problem && r.nextDate <= deps.today && (!r.endDate || r.nextDate <= r.endDate)) {
          const { y, m } = parts(r.nextDate)
          const from = m + (r.periodMode === "previous" ? -r.intervalMonths : r.periodMode === "next" ? 1 : 0)
          const draft = await deps.api().invoicesCreateDraft(r.customerId)
          await deps.api().invoicesUpdateDraft(draft.id, {
            customerId: r.customerId, attentionId: r.attentionId ?? null, invoiceDate: deps.today,
            serviceTime: { type: "period", from: iso(y, from, 1), to: iso(y, from + r.intervalMonths, 0) },
            paymentDays: r.paymentDays, buyerReference: r.buyerReference, orderReference: r.orderReference,
            introText: r.introText, closingText: r.closingText, lines: structuredClone(r.lines),
            paymentMethodIds: r.paymentMethodIds, projectId: r.projectId ?? null, timeReport: false,
          })
          deps.generated.add(draft.id)
          r.nextDate = onDay(r.nextDate, r.intervalMonths, r.day ?? null)
          created++
        }
      }
      return created
    },
  }
  return { api }
}
