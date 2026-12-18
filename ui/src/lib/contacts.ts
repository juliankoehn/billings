import type { BillingsApi } from "./api/client"
import type { ContactSourceInfo } from "./api/generated/ContactSourceInfo"

/** Erstes nutzbares Adressbuch dieses Systems, sonst `null` (dann blendet die Oberfläche alles aus). */
export async function contactSource(api: BillingsApi): Promise<ContactSourceInfo | null> {
  const sources = await api.contactsSources()
  return sources.find((s) => s.availability !== "unsupported") ?? null
}

/** CardDAV-Quelle bei iCloud? Nur dort kann die Quelle „Im Adressbuch bearbeiten“ (icloud.com/contacts). */
export function isIcloudSource(source: ContactSourceInfo): boolean {
  return source.id === "carddav" && source.canOpen
}

export const fieldLabels = {
  companyName: "Firma",
  contactName: "Ansprechpartner",
  firstName: "Vorname",
  lastName: "Nachname",
  street: "Straße",
  postalCode: "PLZ",
  city: "Ort",
  country: "Land",
  email: "E-Mail",
  phone: "Telefon",
} as const
