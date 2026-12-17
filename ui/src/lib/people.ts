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
