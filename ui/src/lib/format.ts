const money = new Intl.NumberFormat("de-DE", { style: "currency", currency: "EUR" })
const number = new Intl.NumberFormat("de-DE", { maximumFractionDigits: 4 })

export function formatMoney(value: string): string {
  return money.format(Number(value))
}

export function formatNumber(value: string): string {
  return number.format(Number(value))
}

export function formatDate(iso: string): string {
  const [y, m, d] = iso.split("-")
  return `${d}.${m}.${y}`
}

export function todayIso(): string {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

const thousands = /^[1-9]\d{0,2}(\.\d{3})+$/

export function parseDecimalDe(input: string): string | null {
  let s = input.replace(/[\s €]/g, "")
  let sign = ""
  if (s.startsWith("-")) {
    sign = "-"
    s = s.slice(1)
  }
  if (s === "") return null
  let int = s
  let frac = ""
  if (s.includes(",")) {
    const parts = s.split(",")
    if (parts.length !== 2) return null
    ;[int, frac] = parts
    if (int.includes(".")) {
      if (!thousands.test(int)) return null
      int = int.replaceAll(".", "")
    }
  } else if (s.includes(".")) {
    if (thousands.test(s)) {
      int = s.replaceAll(".", "")
    } else {
      const parts = s.split(".")
      if (parts.length !== 2) return null
      ;[int, frac] = parts
    }
  }
  if (!/^\d+$/.test(int) || (frac !== "" && !/^\d+$/.test(frac))) return null
  return sign + int + (frac ? `.${frac}` : "")
}
