import { activeFields, linkTargets } from "../components/custom/values"
import { toApiError, type BillingsApi, type CustomValues } from "./api/client"
import type { CustomField } from "./api/generated/CustomField"
import type { CustomerKind } from "./api/generated/CustomerKind"
import type { FieldFilter } from "./api/generated/FieldFilter"
import type { ListView } from "./api/generated/ListView"
import { fieldsFor } from "./people"
import { formatCell, LIST_MODEL, sortRows, type ListName, type Lookups } from "./customColumns"
import { toast } from "./toast"

/**
 * Eigene Spalten, Sortierung und Filter einer Liste. Spaltenauswahl und Sortierung
 * werden als `ListView` gespeichert; Filter gelten nur, solange die Liste offen ist.
 */
export class CustomList {
  readonly model
  fields = $state<CustomField[]>([])
  values = $state<Record<string, CustomValues>>({})
  view = $state<ListView>({ columns: [], sort: null })
  lookups = $state<Lookups>({})
  filters = $state<FieldFilter[]>([])
  /** IDs, die alle Filter erfüllen; `null` = kein Filter aktiv. */
  matching = $state<Set<string> | null>(null)
  #run = 0

  constructor(
    private readonly api: BillingsApi,
    readonly list: ListName,
    /** Nur Felder dieser Art (Modell Kunde). */
    private readonly kind?: CustomerKind,
  ) {
    this.model = LIST_MODEL[list]
  }

  readonly active = $derived(activeFields(this.fields))
  /** Sichtbare eigene Spalten in gespeicherter Reihenfolge; archivierte fallen weg. */
  readonly columns = $derived(this.view.columns.flatMap((id) => this.active.filter((f) => f.id === id)))
  readonly sortField = $derived(this.active.find((f) => f.id === this.view.sort?.column) ?? null)

  async load() {
    const [fields, values, view] = await Promise.all([
      this.api.customFields(this.model),
      this.api.customValuesAll(this.model),
      this.api.listViewGet(this.list),
    ])
    this.fields = this.kind ? fieldsFor(fields, this.kind) : fields
    this.values = values
    if (view) this.view = view
    const targets = new Set(activeFields(fields).flatMap((f) => (f.fieldType === "link" && f.linkModel ? [f.linkModel] : [])))
    await Promise.all([...targets].map(async (m) => (this.lookups[m] = await linkTargets(this.api, m))))
  }

  /** Nach Änderungen an Datensätzen: Werte und Filtertreffer neu lesen. */
  async refresh() {
    this.values = await this.api.customValuesAll(this.model)
    await this.evaluate()
  }

  cell(field: CustomField, recordId: string): string {
    return formatCell(field, this.values[recordId]?.[field.id], this.lookups)
  }

  ariaSort(field: CustomField): "ascending" | "descending" | undefined {
    if (this.sortField?.id !== field.id) return undefined
    return this.view.sort?.descending ? "descending" : "ascending"
  }

  /** Filtert auf die Treffer und sortiert nach der eigenen Spalte, falls gewählt. */
  apply<T>(rows: T[], idOf: (row: T) => string): T[] {
    const matching = this.matching
    const shown = matching ? rows.filter((r) => matching.has(idOf(r))) : rows
    const field = this.sortField
    if (!field) return shown
    return sortRows(shown, field, this.view.sort?.descending ?? false, (r) => this.values[idOf(r)]?.[field.id], this.lookups)
  }

  async setColumn(fieldId: string, visible: boolean) {
    const rest = this.view.columns.filter((c) => c !== fieldId)
    await this.save({ ...this.view, columns: visible ? [...rest, fieldId] : rest })
  }

  /** Erster Klick sortiert aufsteigend, jeder weitere kehrt die Richtung um. */
  async toggleSort(field: CustomField) {
    const descending = this.sortField?.id === field.id ? !this.view.sort?.descending : false
    await this.save({ ...this.view, sort: { column: field.id, descending } })
  }

  async addFilter(filter: FieldFilter) {
    const index = this.filters.length
    this.filters = [...this.filters, filter]
    // Vom Core abgelehnt: der Filter bleibt nicht als Chip stehen.
    if (!(await this.evaluate())) await this.removeFilter(index)
  }

  async removeFilter(index: number) {
    this.filters = this.filters.filter((_, i) => i !== index)
    await this.evaluate()
  }

  private async save(view: ListView) {
    this.view = view
    try {
      await this.api.listViewSave(this.list, $state.snapshot(view))
    } catch (e) {
      toast("Ansicht konnte nicht gespeichert werden", { description: toApiError(e).message })
    }
  }

  private async evaluate(): Promise<boolean> {
    const run = ++this.#run
    if (!this.filters.length) {
      this.matching = null
      return true
    }
    try {
      const ids = await this.api.customFilter(this.model, $state.snapshot(this.filters))
      if (run === this.#run) this.matching = new Set(ids)
      return true
    } catch (e) {
      toast("Filter nicht anwendbar", { description: toApiError(e).message })
      return false
    }
  }
}
