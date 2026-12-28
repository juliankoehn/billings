import type { ChangeSource } from "./api/generated/ChangeSource"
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
  otherCompanies: "Weitere Firmen",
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

export type TimelineFilter = "all" | "activities" | "invoices" | "offers" | "changes"

export function matchesFilter(e: TimelineEntry, filter: TimelineFilter): boolean {
  switch (filter) {
    case "all":
      return true
    case "activities":
      return e.kind === "activity"
    case "changes":
      return e.kind === "change"
    case "invoices":
      return e.kind.startsWith("invoice")
    case "offers":
      return e.kind.startsWith("offer")
  }
}

/** Absätze eines Klartexts: getrennt durch Leerzeilen. */
export const paragraphs = (text: string) =>
  text
    .split(/\r?\n\s*\r?\n/)
    .map((p) => p.trim())
    .filter(Boolean)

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
