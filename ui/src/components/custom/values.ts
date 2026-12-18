import type { BillingsApi, CustomValues } from "../../lib/api/client"
import type { CustomField } from "../../lib/api/generated/CustomField"
import type { CustomModel } from "../../lib/api/generated/CustomModel"
import type { CustomValue } from "../../lib/api/generated/CustomValue"
import { noteLabel } from "../../lib/notes"
import { formatDate, formatMoney, formatNumber } from "../../lib/format"

export type LinkTarget = { value: string; label: string }

export const activeFields = (fields: CustomField[]) =>
  fields.filter((f) => f.status === "active").sort((a, b) => a.position - b.position)

export const isEmpty = (v: CustomValue | undefined) =>
  v === undefined ||
  (v.type === "options" ? v.value.length === 0 : v.type === "bool" ? false : String(v.value).trim() === "")

/** Fehler der eigenen Felder (`custom.<feldId>`) nach Feld-ID. */
export function customErrors(issues: { field: string; message: string }[]): Record<string, string> {
  return Object.fromEntries(issues.filter((i) => i.field.startsWith("custom.")).map((i) => [i.field.slice(7), i.message]))
}

export async function linkTargets(api: BillingsApi, model: CustomModel): Promise<LinkTarget[]> {
  switch (model) {
    case "customer":
      return (await api.customersList()).map((c) => ({ value: c.id, label: c.companyName || c.contactName }))
    case "company":
    case "person":
      return (await api.customersList())
        .filter((c) => c.kind === model)
        .map((c) => ({ value: c.id, label: c.companyName || c.contactName }))
    case "article":
      return (await api.articlesList()).map((a) => ({ value: a.id, label: a.title }))
    case "project":
      return (await api.projectsList(undefined, true)).map((p) => ({ value: p.id, label: p.name }))
    case "offer":
      return (await api.offersList()).map((o) => ({
        value: o.id,
        label: [o.number ?? "Angebotsentwurf", o.title || o.customerName].filter(Boolean).join(" – "),
      }))
    case "invoice":
      return (await api.invoicesList()).map((i) => ({ value: i.id, label: `${i.number ?? "Rechnungsentwurf"} – ${i.customerName}` }))
    case "note":
      return (await api.notesList({})).map((n) => ({ value: n.id, label: noteLabel(n) }))
  }
}

export function displayValue(f: CustomField, v: CustomValue | undefined, links: LinkTarget[] = []): string {
  if (isEmpty(v) || !v) return "–"
  const option = (id: string) => f.options.find((o) => o.id === id)?.label ?? id
  switch (v.type) {
    case "number":
      return f.fieldType === "amount" ? formatMoney(v.value) : formatNumber(v.value)
    case "date":
      return formatDate(v.value)
    case "bool":
      return v.value ? "Ja" : "Nein"
    case "option":
      return option(v.value)
    case "options":
      return v.value.map(option).join(", ")
    case "link":
      return links.find((l) => l.value === v.value)?.label ?? "(gelöscht)"
    case "text":
      return v.value
  }
}
