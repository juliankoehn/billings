const KEY = "billings.detailCards"

function read(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, boolean>
  } catch {
    return {}
  }
}

/** Auf- oder zugeklappt, gemerkt je Karte (für alle Detailseiten gemeinsam). */
export const cardOpen = (id: string) => read()[id] ?? true

export function rememberCard(id: string, open: boolean) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...read(), [id]: open }))
  } catch {
    // Ohne Speicher bleibt es beim Standard.
  }
}
