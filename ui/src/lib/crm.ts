import type { ChangeSource } from "./api/generated/ChangeSource"
import type { Customer } from "./api/generated/Customer"
import type { CustomerInput } from "./api/generated/CustomerInput"
import type { CustomField } from "./api/generated/CustomField"
import type { TimelineEntry } from "./api/generated/TimelineEntry"

const FIELD_LABELS: Record<string, string> = {
  created: "Angelegt",
  kind: "Art",
  customerNumber: "Kundennummer",
  companyName: "Firmenname",
  contactName: "Name",
  firstName: "Vorname",
  lastName: "Nachname",
  companyId: "Firma",
  position: "Position",
  email: "E-Mail",
  phone: "Telefon",
  mobile: "Mobil",
  street: "Straße",
  postalCode: "PLZ",
  city: "Ort",
  country: "Land",
  vatId: "USt-IdNr.",
  leitwegId: "Leitweg-ID",
  note: "Notiz",
  taxMode: "Umsatzsteuer",
  paymentDays: "Zahlungsziel",
  paymentMethodIds: "Zahlungsarten",
  eInvoiceFormat: "E-Rechnungsformat",
  status: "Status",
  tags: "Tags",
}

export const SOURCE_LABELS: Record<ChangeSource, string> = {
  manual: "manuell",
  addressbook: "Adressbuch",
  system: "System",
  migration: "Migration",
}

/** Anzeigename eines Protokollfelds; eigene Felder über `custom:<id>`. */
export function changeFieldLabel(field: string, customFields: CustomField[]): string {
  if (field.startsWith("custom:")) {
    const id = field.slice(7)
    return customFields.find((f) => f.id === id)?.label ?? "Eigenes Feld (gelöscht)"
  }
  return FIELD_LABELS[field] ?? field
}

export type TimelineFilter = "all" | "notes" | "documents" | "changes"

export function matchesFilter(e: TimelineEntry, filter: TimelineFilter): boolean {
  switch (filter) {
    case "all":
      return true
    case "notes":
      return e.kind === "note"
    case "changes":
      return e.kind === "change"
    case "documents":
      return e.kind !== "note" && e.kind !== "change"
  }
}

/** Absätze eines Klartexts: getrennt durch Leerzeilen. */
export const paragraphs = (text: string) =>
  text
    .split(/\r?\n\s*\r?\n/)
    .map((p) => p.trim())
    .filter(Boolean)

export const inputOf = (c: Customer): CustomerInput => ({
  customerNumber: c.customerNumber, companyName: c.companyName, contactName: c.contactName, street: c.street,
  postalCode: c.postalCode, city: c.city, country: c.country, email: c.email, vatId: c.vatId, leitwegId: c.leitwegId,
  note: c.note, taxMode: c.taxMode, paymentDays: c.paymentDays, paymentMethodIds: c.paymentMethodIds,
  eInvoiceFormat: c.eInvoiceFormat, kind: c.kind, companyId: c.companyId, firstName: c.firstName, lastName: c.lastName,
  position: c.position, phone: c.phone, mobile: c.mobile, statusId: c.statusId,
})

/** Wert für `<input type="datetime-local">` in lokaler Zeit. */
export function toLocalInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

export function formatDateTime(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" })
}
