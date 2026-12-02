const MAX_MINUTES = 24 * 60

function valid(minutes: number): number | null {
  return Number.isFinite(minutes) && minutes >= 1 && minutes <= MAX_MINUTES ? Math.round(minutes) : null
}

/// Dauer-Eingabe wie „1:30“, „1,5“, „90m“, „2h“ oder „1h 15m“ in Minuten.
export function parseDuration(input: string): number | null {
  const s = input.trim().toLowerCase().replace(",", ".")
  if (!s) return null
  let m = /^(\d+):(\d{2})$/.exec(s)
  if (m) return Number(m[2]) < 60 ? valid(Number(m[1]) * 60 + Number(m[2])) : null
  m = /^(\d+)\s*h\s*(\d+)\s*m(in)?$/.exec(s)
  if (m) return valid(Number(m[1]) * 60 + Number(m[2]))
  m = /^(\d+)\s*m(in)?$/.exec(s)
  if (m) return valid(Number(m[1]))
  m = /^(\d+(\.\d+)?)\s*(h|std)?$/.exec(s)
  if (m) return valid(Number(m[1]) * 60)
  return null
}

export function formatDuration(minutes: number): string {
  return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")} h`
}
