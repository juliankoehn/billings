import { tick } from "svelte"

// Seitenwechsel im Datenmodell tauschen die ganze Seite aus; der auslösende Knopf verschwindet
// und der Fokus fiele auf `body`. `DataModel` merkt sich den Wechsel, die neue Seite holt sich
// den Fokus, sobald sie gezeichnet ist: auf die zuletzt bearbeitete Zeile oder die Überschrift.

let armed = false
let row: string | null = null

/** Ein Seitenwechsel steht an; die nächste Seite soll den Fokus übernehmen. */
export function armPageFocus() {
  armed = true
}

/** Zurück auf der Modellseite soll der Link dieses Felds den Fokus bekommen. */
export function returnToRow(id: string | null) {
  row = id
}

/** Fokussiert nach einem Seitenwechsel den Link der gemerkten Zeile oder die `h2` in `root`. */
export async function claimPageFocus(root: HTMLElement | undefined) {
  const wanted = armed
  const id = row
  armed = false
  row = null
  if (!wanted) return
  await tick()
  if (!root?.isConnected) return
  const link = id ? root.querySelector<HTMLElement>(`a[href$="/${id}"]`) : null
  ;(link ?? root.querySelector<HTMLElement>("h2"))?.focus()
}
