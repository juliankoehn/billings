import type { CustomModel } from "./generated/CustomModel"
import type { FieldType } from "./generated/FieldType"
import type { SystemField } from "./generated/SystemField"

// Wie `system_fields` im Core (services/system_fields.rs), nur für UI-Tests.

type Spec = [key: string, label: string, type: FieldType | null, required?: boolean]

const ADDRESS: Spec[] = [["street", "Straße", "text"], ["postalCode", "PLZ", "text"], ["city", "Ort", "text"], ["country", "Land", "select"]]
const BILLING: Spec[] = [
  ["vatId", "USt-IdNr.", "text"], ["leitwegId", "Leitweg-ID", "text"], ["taxMode", "Steuermodus", "select", true],
  ["paymentDays", "Zahlungsziel", "number"], ["eInvoiceFormat", "E-Rechnungsformat", "select", true],
]
const STATUS: Spec = ["status", "Status", "select", true]
const COMPANY: Spec[] = [
  ["companyName", "Name", "text", true], ["customerNumber", "Kundennummer", "text"], ...ADDRESS,
  ["email", "E-Mail", "email"], ["phone", "Telefon", "phone"], ...BILLING, STATUS,
]
const PERSON: Spec[] = [
  ["firstName", "Vorname", "text"], ["lastName", "Nachname", "text"], ["companyId", "Firma", null], ["position", "Position", "text"],
  ["customerNumber", "Kundennummer", "text"], ["email", "E-Mail", "email"], ["phone", "Telefon", "phone"], ["mobile", "Mobil", "phone"],
  ...ADDRESS, ...BILLING, STATUS,
]

const SPECS: Record<CustomModel, Spec[]> = {
  company: COMPANY,
  person: PERSON,
  customer: [...COMPANY, ...PERSON.filter(([k]) => !COMPANY.some(([c]) => c === k))],
  note: [["title", "Titel", "text"], ["body", "Text", "longText"], ["notedAt", "Datum", "date"], ["links", "Verknüpfungen", null]],
  project: [
    ["customerId", "Empfänger", null, true], ["name", "Name", "text", true], ["number", "Projektnummer", "text"], ["status", "Status", "select", true],
    ["notes", "Notizen", "longText"], ["budgetAmount", "Budget", "amount"], ["budgetHours", "Budget in Stunden", "number"],
    ["billingIncrementMinutes", "Abrechnungstakt", "select", true], ["billable", "Abrechenbar", "boolean"], ["startDate", "Beginn", "date"],
    ["endDate", "Ende", "date"], ["color", "Farbe", "text"], ["rates", "Stundensätze", null],
  ],
  offer: [
    ["number", "Angebotsnummer", "text"], ["customerId", "Empfänger", null, true], ["attentionId", "Ansprechpartner", null],
    ["projectId", "Projekt", null], ["offerDate", "Angebotsdatum", "date", true], ["validUntil", "Gültig bis", "date", true],
    ["title", "Titel", "text"], ["introText", "Einleitungstext", "longText"], ["closingText", "Schlusstext", "longText"],
    ["lines", "Positionen", null, true], ["paymentPlan", "Zahlungsplan", null],
  ],
  invoice: [
    ["number", "Rechnungsnummer", "text"], ["customerId", "Empfänger", null, true], ["attentionId", "Ansprechpartner", null],
    ["projectId", "Projekt", null], ["invoiceDate", "Rechnungsdatum", "date", true], ["serviceTime", "Leistungszeitraum", null, true],
    ["paymentDays", "Zahlungsziel", "number", true], ["buyerReference", "Käuferreferenz", "text"], ["orderReference", "Bestellnummer", "text"],
    ["introText", "Einleitungstext", "longText"], ["closingText", "Schlusstext", "longText"], ["lines", "Positionen", null, true],
    ["paymentMethodIds", "Zahlungsarten", null],
  ],
  article: [
    ["title", "Bezeichnung", "text", true], ["description", "Beschreibung", "longText"], ["unitCode", "Einheit", "select", true],
    ["unitPrice", "Einzelpreis", "amount", true], ["taxRate", "Steuersatz", "select", true],
  ],
}

export const systemFields = (model: CustomModel): SystemField[] =>
  SPECS[model].map(([key, label, fieldType, required]) => ({ key, label, fieldType, required: !!required }))
