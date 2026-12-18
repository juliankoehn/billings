import type { OfferLineKind } from "./api/generated/OfferLineKind"

export interface LineDraft {
  key: number
  kind: OfferLineKind
  optional: boolean
  articleId: string | null
  title: string
  description: string
  quantity: string
  unitCode: string
  unitPrice: string
  taxRate: string
  timeEntryIds: string[]
  quantityLocked?: boolean
  offerLineId: string | null
}

export interface ParsedLine {
  quantity: string | null
  unitPrice: string | null
}
