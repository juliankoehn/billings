export type PeriodKind = "month" | "quarter" | "year" | "custom"

const months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
const pad = (n: number) => String(n).padStart(2, "0")
const iso = (y: number, m: number, d: number) => `${y}-${pad(m)}-${pad(d)}`
const daysIn = (y: number, m: number) => new Date(Date.UTC(y, m, 0)).getUTCDate()
const parts = (date: string) => date.split("-").map(Number) as [number, number, number]

/** Zeitraum, in dem der Stichtag liegt. */
export function periodRange(kind: Exclude<PeriodKind, "custom">, anchor: string): { from: string; to: string } {
  const [y, m] = parts(anchor)
  if (kind === "year") return { from: iso(y, 1, 1), to: iso(y, 12, 31) }
  if (kind === "month") return { from: iso(y, m, 1), to: iso(y, m, daysIn(y, m)) }
  const first = Math.floor((m - 1) / 3) * 3 + 1
  return { from: iso(y, first, 1), to: iso(y, first + 2, daysIn(y, first + 2)) }
}

/** Verschiebt den Stichtag um `delta` Zeiträume; der Tag wird auf das Monatsende gekürzt. */
export function shiftPeriod(kind: Exclude<PeriodKind, "custom">, anchor: string, delta: number): string {
  const [y, m, d] = parts(anchor)
  const step = kind === "year" ? 12 : kind === "quarter" ? 3 : 1
  const total = y * 12 + (m - 1) + step * delta
  const ny = Math.floor(total / 12)
  const nm = (total % 12) + 1
  return iso(ny, nm, Math.min(d, daysIn(ny, nm)))
}

const de = (date: string) => {
  const [y, m, d] = parts(date)
  return `${pad(d)}.${pad(m)}.${y}`
}

export function periodLabel(kind: PeriodKind, from: string, to: string): string {
  const [y, m] = parts(from)
  if (kind === "year") return String(y)
  if (kind === "month") return `${months[m - 1]} ${y}`
  if (kind === "quarter") return `Q${Math.floor((m - 1) / 3) + 1} ${y}`
  return `${de(from)} – ${de(to)}`
}

/** Prüft einen freien Zeitraum, bevor er abgefragt wird; `null`, wenn er gültig ist. */
export function rangeProblem(from: string | null, to: string | null): string | null {
  if (!from || !to) return "Zeitraum unvollständig"
  if (from > to) return "Ende liegt vor dem Anfang"
  return null
}
