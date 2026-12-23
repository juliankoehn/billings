import { sumAmounts } from "./money"

test("sums decimal strings exactly", () => {
  expect(sumAmounts(["0.10", "0.20", "1190.00"])).toBe("1190.30")
  expect(sumAmounts(["2975.00", "-2975.00"])).toBe("0.00")
  expect(sumAmounts(["-1190.00", "100.5"])).toBe("-1089.50")
  expect(sumAmounts([])).toBe("0.00")
})

import { overview } from "./invoices"

test("cancellation invoices never count as open or overdue", () => {
  const base = { customerId: "c", customerName: "ACME", invoiceDate: "2026-11-01", paidOn: null, relatedId: null, relatedNumber: null, projectId: null, projectName: null, offerId: null, dueRecurring: false }
  const o = overview(
    [
      { ...base, id: "1", status: "cancelled", kind: "invoice", number: "2026-0001", grossTotal: "1190.00", dueDate: "2026-11-15" },
      { ...base, id: "2", status: "issued", kind: "cancellation", number: "2026-0002", grossTotal: "-1190.00", dueDate: "2026-11-01" },
      { ...base, id: "3", status: "issued", kind: "invoice", number: "2026-0003", grossTotal: "100.00", dueDate: "2026-11-15" },
    ],
    "2026-12-01",
  )
  expect(o.open).toEqual({ count: 1, total: "100.00" })
  expect(o.overdue.count).toBe(1)
  expect(o.overdue.total).toBe("100.00")
})
