import { activeFields, linkTargets } from "../components/custom/values"
import { toApiError, type BillingsApi, type CustomValues } from "./api/client"
import type { CrmModel } from "./api/generated/CrmModel"
import type { CrmStatus } from "./api/generated/CrmStatus"
import type { CustomField } from "./api/generated/CustomField"
import type { FieldFilter } from "./api/generated/FieldFilter"
import type { ListFilter } from "./api/generated/ListFilter"
import type { ListView } from "./api/generated/ListView"
import type { SavedView } from "./api/generated/SavedView"
import type { Tag } from "./api/generated/Tag"
import { formatCell, LIST_MODEL, sortRows, type ListName, type Lookups } from "./customColumns"
import { toast } from "./toast"

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/**
 * Eigene Spalten, Sortierung und Filter einer Liste. Spalten und Sortierung werden in der
 * aktiven Ansicht gespeichert (Standard = `ListView`, sonst die gespeicherte Ansicht); Filter
 * gelten, solange die Liste offen ist, und landen nur ausdrücklich in einer gespeicherten Ansicht.
 * Bei Firmen und Kontakten kommen Status- und Tag-Filter dazu.
 */
export class CustomList {
  readonly model
  /** Firma oder Kontakt: Status, Tags und gespeicherte Ansichten. */
  readonly crm: CrmModel | null
  fields = $state<CustomField[]>([])
  values = $state<Record<string, CustomValues>>({})
  view = $state<ListView>({ columns: [], sort: null })
  lookups = $state<Lookups>({})
  filters = $state<FieldFilter[]>([])
  statusIds = $state<string[]>([])
  tagIds = $state<string[]>([])
  statuses = $state<CrmStatus[]>([])
  tags = $state<Tag[]>([])
  views = $state<SavedView[]>([])
  /** Aktive gespeicherte Ansicht; `null` = Standard. */
  current = $state<string | null>(null)
  /** IDs, die alle Filter erfüllen; `null` = kein Filter aktiv. */
  matching = $state<Set<string> | null>(null)
  #run = 0

  constructor(
    private readonly api: BillingsApi,
    readonly list: ListName,
  ) {
    this.model = LIST_MODEL[list]
    this.crm = this.model === "company" || this.model === "person" ? this.model : null
  }

  readonly active = $derived(activeFields(this.fields))
  /** Sichtbare eigene Spalten in gespeicherter Reihenfolge; archivierte fallen weg. */
  readonly columns = $derived(this.view.columns.flatMap((id) => this.active.filter((f) => f.id === id)))
  readonly sortField = $derived(this.active.find((f) => f.id === this.view.sort?.column) ?? null)
  readonly currentView = $derived(this.views.find((v) => v.id === this.current) ?? null)
  /** Filter der aktiven gespeicherten Ansicht weichen vom Gespeicherten ab. */
  readonly dirty = $derived(this.currentView !== null && !same(this.currentView.filters, this.listFilters()))

  async load() {
    const [fields, values, view] = await Promise.all([
      this.api.customFields(this.model),
      this.api.customValuesAll(this.model),
      this.api.listViewGet(this.list),
    ])
    this.fields = fields
    this.values = values
    if (view) this.view = view
    const targets = new Set(activeFields(fields).flatMap((f) => (f.fieldType === "link" && f.linkModel ? [f.linkModel] : [])))
    const crm = this.crm
    await Promise.all([
      ...[...targets].map(async (m) => (this.lookups[m] = await linkTargets(this.api, m))),
      ...(crm
        ? [this.api.crmStatuses(crm).then((s) => (this.statuses = s)), this.api.tagsList().then((t) => (this.tags = t))]
        : []),
      ...(crm || this.list === "activities" ? [this.api.savedViews(this.list).then((v) => (this.views = v))] : []),
    ])
  }

  /** Nach Änderungen an Datensätzen: Werte und Filtertreffer neu lesen. */
  async refresh() {
    this.values = await this.api.customValuesAll(this.model)
    if (this.crm) this.tags = await this.api.tagsList()
    await this.evaluate()
  }

  cell(field: CustomField, recordId: string): string {
    return formatCell(field, this.values[recordId]?.[field.id], this.lookups)
  }

  status(id: string | null): CrmStatus | null {
    return this.statuses.find((s) => s.id === id) ?? null
  }

  tagsOf(ids: string[]): Tag[] {
    return ids.flatMap((id) => this.tags.filter((t) => t.id === id))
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

  /** Alle aktiven Filter in der Form des Core (Felder, dann Status, dann Tags). */
  listFilters(): ListFilter[] {
    return [
      ...this.filters.map((value): ListFilter => ({ kind: "field", value })),
      ...(this.statusIds.length ? [{ kind: "status", value: [...this.statusIds] } as ListFilter] : []),
      ...(this.tagIds.length ? [{ kind: "tags", value: [...this.tagIds] } as ListFilter] : []),
    ]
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

  async setStatusFilter(ids: string[]) {
    this.statusIds = ids.filter((id) => this.statuses.some((s) => s.id === id))
    await this.evaluate()
  }

  async setTagFilter(ids: string[]) {
    this.tagIds = ids.filter((id) => this.tags.some((t) => t.id === id))
    await this.evaluate()
  }

  /** Wechselt die Ansicht; `null` = Standard ohne Filter. */
  async selectView(id: string | null) {
    const saved = this.views.find((v) => v.id === id) ?? null
    this.current = saved?.id ?? null
    if (saved) {
      this.view = { columns: [...saved.columns], sort: saved.sort }
      this.filters = saved.filters.flatMap((f) => (f.kind === "field" ? [f.value] : []))
      this.statusIds = saved.filters.flatMap((f) => (f.kind === "status" ? f.value : []))
      this.tagIds = saved.filters.flatMap((f) => (f.kind === "tags" ? f.value : []))
    } else {
      this.view = (await this.api.listViewGet(this.list)) ?? { columns: [], sort: null }
      this.filters = []
      this.statusIds = []
      this.tagIds = []
    }
    await this.evaluate()
  }

  /** Legt eine Ansicht aus dem aktuellen Stand an und wechselt zu ihr; Fehler gehen an den Aufrufer. */
  async saveAs(name: string) {
    const saved = await this.api.savedViewSave(null, {
      list: this.list, name, columns: [...this.view.columns], sort: $state.snapshot(this.view.sort), filters: this.listFilters(),
    })
    this.views = [...this.views, saved]
    this.current = saved.id
  }

  /** Übernimmt die aktuellen Filter in die aktive gespeicherte Ansicht. */
  async saveFilters() {
    const v = this.currentView
    if (!v) return
    try {
      this.replace(await this.api.savedViewSave(v.id, {
        list: this.list, name: v.name, columns: [...this.view.columns], sort: $state.snapshot(this.view.sort), filters: this.listFilters(),
      }))
    } catch (e) {
      toast("Ansicht konnte nicht gespeichert werden", { description: toApiError(e).message })
    }
  }

  async rename(name: string) {
    if (!this.current) return
    this.replace(await this.api.savedViewRename(this.current, name))
  }

  async deleteCurrent() {
    const id = this.current
    if (!id) return
    await this.api.savedViewDelete(id)
    this.views = this.views.filter((v) => v.id !== id)
    await this.selectView(null)
  }

  private replace(saved: SavedView) {
    this.views = this.views.map((v) => (v.id === saved.id ? saved : v))
  }

  private async save(view: ListView) {
    this.view = view
    const saved = this.currentView
    try {
      if (saved) {
        this.replace(await this.api.savedViewSave(saved.id, {
          list: this.list, name: saved.name, columns: [...view.columns], sort: $state.snapshot(view.sort), filters: $state.snapshot(saved.filters),
        }))
      } else {
        await this.api.listViewSave(this.list, $state.snapshot(view))
      }
    } catch (e) {
      toast("Ansicht konnte nicht gespeichert werden", { description: toApiError(e).message })
    }
  }

  private async evaluate(): Promise<boolean> {
    const run = ++this.#run
    const filters = this.listFilters()
    if (!filters.length) {
      this.matching = null
      return true
    }
    try {
      const ids = await this.api.customListFilter(this.model, filters)
      if (run === this.#run) this.matching = new Set(ids)
      return true
    } catch (e) {
      toast("Filter nicht anwendbar", { description: toApiError(e).message })
      return false
    }
  }
}
