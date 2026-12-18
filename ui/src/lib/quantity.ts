const MAX_QUANTITY = 100_000

/// Mengen-Eingabe wie „1“, „0,5“ oder „2.5“ als Dezimaltext für die API; `null` bei ungültiger Eingabe.
export function parseQuantity(input: string): string | null {
  const s = input.trim().replace(",", ".")
  if (!/^\d+(\.\d{1,4})?$/.test(s)) return null
  const n = Number(s)
  return n > 0 && n <= MAX_QUANTITY ? String(n) : null
}

/// Dezimaltext der API mit deutschem Komma.
export function formatQuantity(value: string): string {
  return value.replace(".", ",")
}
