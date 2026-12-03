import { createFakeApi } from "../lib/api/fake"
import type { OfferLineInput } from "../lib/api/generated/OfferLineInput"

export type FakeApi = ReturnType<typeof createFakeApi>

export function offerItem(title: string, quantity: string, unitPrice: string, extra: Partial<OfferLineInput> = {}): OfferLineInput {
  return { kind: "item", articleId: null, title, description: "", quantity, unitCode: "HUR", unitPrice, taxRate: "19", optional: false, ...extra }
}

export async function seedOffers() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Andere AG" }], today: "2026-12-02" })
  const [acme] = await api.customersList()
  return { api, acme }
}

export async function offerWith(api: FakeApi, customerId: string, lines: OfferLineInput[], extra: { validUntil?: string; title?: string } = {}) {
  const o = await api.offersCreateDraft(customerId)
  return api.offersUpdateDraft(o.id, {
    customerId, projectId: null, offerDate: o.offerDate, validUntil: extra.validUntil ?? o.validUntil, title: extra.title ?? "",
    introText: "", closingText: "", lines, paymentPlan: [],
  })
}
