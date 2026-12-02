import type { OfferState } from "./api/generated/OfferState"

export const offerStateLabel: Record<OfferState, string> = {
  draft: "Entwurf",
  open: "offen",
  expired: "abgelaufen",
  accepted: "angenommen",
  rejected: "abgelehnt",
  inBilling: "in Abrechnung",
  partiallyBilled: "teilweise abgerechnet",
  billed: "abgerechnet",
}
