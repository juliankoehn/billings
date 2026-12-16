import { periodLabel, periodRange, rangeProblem, shiftPeriod } from "./period"

test("ranges per period kind", () => {
  expect(periodRange("month", "2026-02-15")).toEqual({ from: "2026-02-01", to: "2026-02-28" })
  expect(periodRange("quarter", "2026-11-15")).toEqual({ from: "2026-10-01", to: "2026-12-31" })
  expect(periodRange("year", "2026-11-15")).toEqual({ from: "2026-01-01", to: "2026-12-31" })
})

test("shifting moves by the period's own length", () => {
  expect(shiftPeriod("month", "2026-01-10", -1)).toBe("2025-12-10")
  expect(shiftPeriod("quarter", "2026-11-15", 1)).toBe("2027-02-15")
  expect(shiftPeriod("year", "2026-03-31", -1)).toBe("2025-03-31")
  expect(shiftPeriod("month", "2026-03-31", -1)).toBe("2026-02-28")
})

test("labels", () => {
  expect(periodLabel("month", "2026-11-01", "2026-11-30")).toBe("November 2026")
  expect(periodLabel("quarter", "2026-10-01", "2026-12-31")).toBe("Q4 2026")
  expect(periodLabel("year", "2026-01-01", "2026-12-31")).toBe("2026")
  expect(periodLabel("custom", "2026-11-01", "2026-12-15")).toBe("01.11.2026 – 15.12.2026")
})

test("custom ranges are checked before querying", () => {
  expect(rangeProblem("2026-11-01", "2026-12-15")).toBeNull()
  expect(rangeProblem(null, "2026-12-15")).toBe("Zeitraum unvollständig")
  expect(rangeProblem("2026-11-01", null)).toBe("Zeitraum unvollständig")
  expect(rangeProblem("2026-12-16", "2026-12-15")).toBe("Ende liegt vor dem Anfang")
})
