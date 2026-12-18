/**
 * Merkt sich einen Ausgangsstand und meldet, ob sich der gelesene Wert seitdem geändert hat.
 * Vor dem ersten `reset()` gilt nichts als geändert.
 */
export function createDirty(read: () => unknown) {
  let baseline = $state<string | null>(null)
  return {
    reset() {
      baseline = JSON.stringify(read())
    },
    clear() {
      baseline = null
    },
    get dirty() {
      return baseline !== null && JSON.stringify(read()) !== baseline
    },
  }
}
