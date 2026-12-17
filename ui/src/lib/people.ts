import type { Customer } from "./api/generated/Customer"
import type { CustomerInput } from "./api/generated/CustomerInput"
import type { CustomerKind } from "./api/generated/CustomerKind"
import type { CustomField } from "./api/generated/CustomField"

export const emptyCustomer = (kind: CustomerKind, companyId: string | null = null): CustomerInput => ({
  customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "DE",
  email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
  kind, companyId, firstName: "", lastName: "", position: "", phone: "", mobile: "",
})

/** Firmen und Personen ohne Firma bekommen Rechnungen. */
export const isBillable = (c: Pick<Customer, "kind" | "companyId">) => c.kind === "company" || !c.companyId

export const recordHref = (c: Pick<Customer, "id" | "kind">) => (c.kind === "person" ? `#/contacts/${c.id}` : `#/companies/${c.id}`)

/** Eigene Felder, die zur Art passen. */
export const fieldsFor = (fields: CustomField[], kind: CustomerKind) =>
  fields.filter((f) => f.model !== "customer" || f.appliesTo === "both" || f.appliesTo === kind)

/** Anzeigename: Person „Vorname Nachname“, Firma ihr Name. */
export const nameOf = (c: Pick<Customer, "kind" | "companyName" | "contactName" | "firstName" | "lastName">) =>
  c.kind === "person" ? `${c.firstName} ${c.lastName}`.trim() || c.contactName : c.companyName || c.contactName

/** Link auf Firma oder Kontakt; ohne bekannte Art über die alte Route, die weiterleitet. */
export const hrefFor = (id: string, kinds: Map<string, Customer["kind"]>) => {
  const kind = kinds.get(id)
  return kind ? recordHref({ id, kind }) : `#/customers/${id}`
}
