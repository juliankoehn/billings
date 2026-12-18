import { describe, expect, it } from "vitest"
import { formatQuantity, parseQuantity } from "./quantity"

describe("parseQuantity", () => {
  it.each([
    ["1", "1"],
    ["0,5", "0.5"],
    ["2.5", "2.5"],
    [" 12 ", "12"],
  ])("liest %s als %s", (input, out) => expect(parseQuantity(input)).toBe(out))

  it.each(["", "abc", "0", "-1", "1,2,3", "1e3", "100001", "1,23456"])("lehnt %s ab", (input) =>
    expect(parseQuantity(input)).toBeNull(),
  )
})

describe("formatQuantity", () => {
  it("zeigt deutsche Dezimalkommas", () => {
    expect(formatQuantity("2.5")).toBe("2,5")
    expect(formatQuantity("3")).toBe("3")
  })
})
