import { formatDate, formatMoney, parseDecimalDe } from "./format"

test.each([
  ["1,5", "1.5"],
  ["1.234,50", "1234.50"],
  ["95 €", "95"],
  ["1.5", "1.5"],
  ["-0,5", "-0.5"],
  ["1.234", "1234"],
  ["12.5", "12.5"],
  [" 2500 ", "2500"],
  ["0.500", "0.500"],
  ["0,5", "0.5"],
])("parseDecimalDe(%j) = %j", (input, expected) => {
  expect(parseDecimalDe(input)).toBe(expected)
})

test.each(["abc", "", "1,2,3", "1..2"])("parseDecimalDe(%j) is null", (input) => {
  expect(parseDecimalDe(input)).toBeNull()
})

test("formatMoney uses German grouping and euro sign", () => {
  expect(formatMoney("-1190.00").replace(/\s/g, " ")).toBe("-1.190,00 €")
  expect(formatMoney("3.5").replace(/\s/g, " ")).toBe("3,50 €")
})

test("formatDate renders TT.MM.JJJJ", () => {
  expect(formatDate("2026-12-01")).toBe("01.12.2026")
})
