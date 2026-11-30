import { sumAmounts } from "./money"

test("sums decimal strings exactly", () => {
  expect(sumAmounts(["0.10", "0.20", "1190.00"])).toBe("1190.30")
  expect(sumAmounts(["2975.00", "-2975.00"])).toBe("0.00")
  expect(sumAmounts(["-1190.00", "100.5"])).toBe("-1089.50")
  expect(sumAmounts([])).toBe("0.00")
})
