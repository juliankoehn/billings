import type { BillingsApi } from "./api/client"
import type { PeriodMode } from "./api/generated/PeriodMode"
import { toast } from "./toast"

export const PERIOD_MODES: { value: PeriodMode; label: string }[] = [
  { value: "previous", label: "Vorheriger Zeitraum" },
  { value: "current", label: "Laufender Zeitraum" },
  { value: "next", label: "Kommender Zeitraum" },
]

export function intervalLabel(months: number): string {
  if (months === 1) return "Monatlich"
  if (months === 12) return "Jährlich"
  return months % 12 === 0 ? `Alle ${months / 12} Jahre` : `Alle ${months} Monate`
}

const running = new WeakMap<BillingsApi, Promise<void>>()

/** Legt fällige Entwürfe an und meldet ihre Zahl. Gleichzeitige Aufrufe teilen sich den Lauf. */
export function generateDue(api: BillingsApi): Promise<void> {
  let run = running.get(api)
  if (!run) {
    run = api
      .recurringGenerate()
      .then((n) => {
        if (n > 0) toast(n === 1 ? "1 wiederkehrende Rechnung als Entwurf angelegt" : `${n} wiederkehrende Rechnungen als Entwürfe angelegt`)
      })
      .catch(() => {
        toast("Wiederkehrende Rechnungen konnten nicht angelegt werden")
      })
      .finally(() => running.delete(api))
    running.set(api, run)
  }
  return run
}
