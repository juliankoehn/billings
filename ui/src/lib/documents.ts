import type { DraftInput } from "./api/generated/DraftInput"
import type { Invoice } from "./api/generated/Invoice"
import type { Offer } from "./api/generated/Offer"
import type { OfferInput } from "./api/generated/OfferInput"

/** Eingabe, die einen Rechnungsentwurf unverändert speichert (eigene Werte bleiben unberührt). */
export const draftInputOf = (inv: Invoice): DraftInput => ({
  customerId: inv.customerId,
  attentionId: inv.attentionId ?? null,
  invoiceDate: inv.invoiceDate,
  serviceTime: inv.serviceTime,
  paymentDays: inv.paymentDays,
  buyerReference: inv.buyerReference,
  orderReference: inv.orderReference,
  introText: inv.introText,
  closingText: inv.closingText,
  paymentMethodIds: inv.paymentMethodIds,
  projectId: inv.projectId,
  timeReport: inv.timeReport,
  expectedUpdatedAt: inv.updatedAt,
  lines: inv.lines.map((l) => ({
    articleId: l.articleId, title: l.title, description: l.description, quantity: l.quantity, unitCode: l.unitCode,
    unitPrice: l.unitPrice, taxRate: l.taxRate, timeEntryIds: l.timeEntryIds, quantityLocked: l.quantityLocked, offerLineId: l.offerLineId ?? null,
  })),
})

/** Eingabe, die ein Angebot unverändert speichert (eigene Werte bleiben unberührt). */
export const offerInputOf = (o: Offer): OfferInput => ({
  customerId: o.customerId,
  attentionId: o.attentionId ?? null,
  projectId: o.projectId,
  offerDate: o.offerDate,
  validUntil: o.validUntil,
  title: o.title,
  introText: o.introText,
  closingText: o.closingText,
  paymentPlan: o.paymentPlan,
  expectedUpdatedAt: o.updatedAt,
  lines: o.lines.map((l) => ({
    kind: l.kind, articleId: l.articleId, title: l.title, description: l.description, quantity: l.quantity,
    unitCode: l.unitCode, unitPrice: l.unitPrice, taxRate: l.taxRate, optional: l.optional,
  })),
})
