export function formatNumberPreview(pattern: string, seq: number, date = new Date()): string {
  return pattern.replace(/\{(YYYY|YY|MM|N+)\}/g, (_, token: string) => {
    if (token === "YYYY") return String(date.getFullYear())
    if (token === "YY") return String(date.getFullYear() % 100).padStart(2, "0")
    if (token === "MM") return String(date.getMonth() + 1).padStart(2, "0")
    return String(seq).padStart(token.length, "0")
  })
}
