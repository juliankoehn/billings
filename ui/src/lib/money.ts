export function toCents(value: string): bigint {
  const negative = value.trim().startsWith("-")
  const [int, frac = ""] = value.trim().replace("-", "").split(".")
  const cents = BigInt(int || "0") * 100n + BigInt((frac + "00").slice(0, 2))
  return negative ? -cents : cents
}

export function sumAmounts(values: string[]): string {
  const total = values.reduce((acc, v) => acc + toCents(v), 0n)
  const negative = total < 0n
  const abs = negative ? -total : total
  return `${negative ? "-" : ""}${abs / 100n}.${String(abs % 100n).padStart(2, "0")}`
}
