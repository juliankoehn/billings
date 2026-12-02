import { createFakeApi } from "../lib/api/fake"
import type { ProjectInput } from "../lib/api/generated/ProjectInput"

export type FakeApi = ReturnType<typeof createFakeApi>

export function projectInput(customerId: string, name: string, extra: Partial<ProjectInput> = {}): ProjectInput {
  return {
    customerId, name, number: "", status: "active", notes: "", budgetAmount: null, budgetHours: null,
    billingIncrementMinutes: 1, billable: true, startDate: null, endDate: null, color: "",
    includeTimeReport: true, rates: [], ...extra,
  }
}

export async function seedProjects() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Andere AG" }], today: "2026-12-02" })
  const [acme] = await api.customersList()
  return { api, acme }
}

export async function issuedInvoice(api: FakeApi, customerId: string, projectId: string | null, quantity: string, price = "100") {
  const draft = await api.invoicesCreateDraft(customerId)
  await api.invoicesUpdateDraft(draft.id, {
    customerId, invoiceDate: draft.invoiceDate, serviceTime: draft.serviceTime, paymentDays: draft.paymentDays,
    buyerReference: "", orderReference: "", introText: "", closingText: "", paymentMethodIds: [], projectId, timeReport: false,
    lines: [{ articleId: null, title: "Entwicklung", description: "", quantity, unitCode: "HUR", unitPrice: price, taxRate: "19", timeEntryIds: [] }],
  })
  return api.invoicesIssue(draft.id)
}
