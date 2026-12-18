import { displayValue, isEmpty, type LinkTarget } from "../components/custom/values"
import type { CustomField } from "./api/generated/CustomField"
import type { CustomModel } from "./api/generated/CustomModel"
import type { CustomValue } from "./api/generated/CustomValue"
import type { FieldFilter } from "./api/generated/FieldFilter"
import { formatDate, formatNumber } from "./format"

/** Anzeigenamen der Verknüpfungsziele je Modell. */
export type Lookups = Partial<Record<CustomModel, LinkTarget[]>>

/** Listen mit gespeicherter Ansicht und ihr Modell. */
export const LIST_MODEL = {
  /** Firmen; der Name stammt aus der Zeit vor Firmen und Kontakten und hält gespeicherte Ansichten. */
  customers: "company",
  contacts: "person",
  articles: "article",
  projects: "project",
  offers: "offer",
  invoices: "invoice",
  activities: "activity",
} as const satisfies Record<string, CustomModel>

export type ListName = keyof typeof LIST_MODEL

const links = (f: CustomField, lookups: Lookups) => (f.linkModel ? lookups[f.linkModel] : undefined)

/** Zellinhalt einer eigenen Spalte: Zahlen mit Komma, Datum `TT.MM.JJJJ`, leer als „–“. */
export function formatCell(field: CustomField, value: CustomValue | undefined, lookups: Lookups): string {
  // Ziele noch nicht geladen: nicht vorschnell „(gelöscht)“ zeigen.
  if (value?.type === "link" && !links(field, lookups)) return ""
  return displayValue(field, value, links(field, lookups) ?? [])
}

const text = new Intl.Collator("de-DE", { sensitivity: "base", numeric: true })

/** Aufsteigender Vergleich zweier Zellen; leere Werte stehen immer hinten. */
export function compareCells(field: CustomField, a: CustomValue | undefined, b: CustomValue | undefined, lookups: Lookups = {}): number {
  const ea = isEmpty(a)
  const eb = isEmpty(b)
  if (ea || eb) return ea === eb ? 0 : ea ? 1 : -1
  if (a!.type === "number" && b!.type === "number") return Number(a!.value) - Number(b!.value)
  if (a!.type === "date" && b!.type === "date") return a!.value < b!.value ? -1 : a!.value > b!.value ? 1 : 0
  if (a!.type === "bool" && b!.type === "bool") return Number(a!.value) - Number(b!.value)
  return text.compare(formatCell(field, a, lookups), formatCell(field, b, lookups))
}

/** Sortiert Zeilen nach einer eigenen Spalte; stabil, leere Werte bleiben auch absteigend hinten. */
export function sortRows<T>(rows: T[], field: CustomField, descending: boolean, valueOf: (row: T) => CustomValue | undefined, lookups: Lookups): T[] {
  return rows.slice().sort((x, y) => {
    const a = valueOf(x)
    const b = valueOf(y)
    if (isEmpty(a) || isEmpty(b)) return compareCells(field, a, b, lookups)
    const c = compareCells(field, a, b, lookups)
    return descending ? -c : c
  })
}

export type FilterKind = "contains" | "range" | "is" | "anyOf" | "linkIs"

/** Welcher Wertfilter zu einem Feldtyp passt (zusätzlich zu leer/nicht leer). */
export function filterKind(field: CustomField): FilterKind | null {
  switch (field.fieldType) {
    case "text":
    case "longText":
    case "email":
    case "phone":
    case "url":
      return "contains"
    case "number":
    case "amount":
    case "date":
      return "range"
    case "boolean":
      return "is"
    case "select":
    case "multiSelect":
      return "anyOf"
    case "link":
      return "linkIs"
    case "unsupported":
      return null
  }
}

export const FILTER_KIND_LABEL: Record<FilterKind, string> = {
  contains: "enthält",
  range: "von–bis",
  is: "ist",
  anyOf: "ist eine von",
  linkIs: "ist",
}

/** Text eines Filter-Chips, z. B. „Branche enthält „Bau““. */
export function describeFilter(field: CustomField, filter: FieldFilter, lookups: Lookups): string {
  const op = filter.op
  const option = (id: string) => field.options.find((o) => o.id === id)?.label ?? id
  const bound = (v: string) => (field.fieldType === "date" ? formatDate(v) : field.fieldType === "amount" || field.fieldType === "number" ? formatNumber(v) : v)
  switch (op.op) {
    case "empty":
      return `${field.label} ${op.value ? "ist leer" : "ist nicht leer"}`
    case "contains":
      return `${field.label} enthält „${op.value}“`
    case "is":
      return `${field.label}: ${op.value ? "Ja" : "Nein"}`
    case "anyOf":
      return `${field.label} ist ${op.value.map(option).join(" oder ")}`
    case "linkIs":
      return `${field.label} ist ${links(field, lookups)?.find((l) => l.value === op.value)?.label ?? "(gelöscht)"}`
    case "range": {
      const { from, to } = op.value
      if (from !== null && to !== null) return `${field.label} ${bound(from)} bis ${bound(to)}`
      if (from !== null) return `${field.label} ab ${bound(from)}`
      return `${field.label} bis ${bound(to ?? "")}`
    }
  }
}
