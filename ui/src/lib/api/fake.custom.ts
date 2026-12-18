import { ApiError, type CustomValues } from "./client"
import type { ConversionFailure } from "./generated/ConversionFailure"
import type { CustomField } from "./generated/CustomField"
import type { CustomModel } from "./generated/CustomModel"
import type { CustomValue } from "./generated/CustomValue"
import type { FieldFilter } from "./generated/FieldFilter"
import type { FieldInput } from "./generated/FieldInput"
import type { FieldOption } from "./generated/FieldOption"
import type { FieldPatch } from "./generated/FieldPatch"
import type { FieldType } from "./generated/FieldType"
import type { FieldUsage } from "./generated/FieldUsage"
import type { ListView } from "./generated/ListView"
import type { Revision } from "./generated/Revision"
import type { TypeChangePreview } from "./generated/TypeChangePreview"
import type { SystemField } from "./generated/SystemField"
import SYSTEM_FIELDS from "./generated/systemFields.json"

// In-memory Nachbildung des CustomFieldService, nur für UI-Tests. Fehlertexte wie im Core.

const MAX_FIELDS_PER_MODEL = 100
const NIL = "00000000-0000-0000-0000-000000000000"
const LISTS = ["customers", "contacts", "articles", "projects", "offers", "invoices", "activities"]
/** Firma und Kontakt liegen beide in `customers`; `customer` ist die gemeinsame Sicht. */
const PEOPLE: CustomModel[] = ["customer", "company", "person"]
const storage = (model: CustomModel): CustomModel => (PEOPLE.includes(model) ? "customer" : model)
const TYPE_LABEL: Record<FieldType, string> = {
  text: "Text", longText: "Langer Text", number: "Zahl", amount: "Betrag", date: "Datum", boolean: "Ja/Nein",
  select: "Auswahl", multiSelect: "Mehrfachauswahl", email: "E-Mail", phone: "Telefon", url: "Link",
  link: "Verknüpfung", unsupported: "Unbekannt",
}
const TEXTUAL: FieldType[] = ["text", "longText", "email", "phone", "url"]

const invalid = (field: string, message: string) =>
  new ApiError({ code: "validation", message, issues: [{ field, message }] })

/** Wie `derive_key` im Core. */
export function deriveKey(label: string): string {
  let s = ""
  for (const c of label.toLowerCase()) {
    const m = c === "ä" ? "ae" : c === "ö" ? "oe" : c === "ü" ? "ue" : c === "ß" ? "ss" : /[a-z0-9]/.test(c) ? c : null
    if (m) s += m
    else if (!s.endsWith("_")) s += "_"
  }
  let key = s.replace(/^_+|_+$/g, "")
  if (!key) return "feld"
  if (!/^[a-z]/.test(key)) key = `f_${key}`
  return key.slice(0, 40).replace(/_+$/, "")
}

/** `YYYYMMDD-HHMMSS` wie im Dateinamen der Sicherung. */
const backupStamp = (iso: string) => `${iso.slice(0, 10).replace(/-/g, "")}-${iso.slice(11, 19).replace(/:/g, "")}`

const validKey = (key: string) => /^[a-z][a-z0-9_]{0,39}$/.test(key)

function compatible(from: FieldType, to: FieldType): boolean {
  if (TEXTUAL.includes(from)) return TEXTUAL.includes(to) || ["number", "amount", "select", "date"].includes(to)
  if (from === "number") return to === "amount" || to === "text"
  if (from === "amount") return to === "number" || to === "text"
  if (from === "select") return to === "text" || to === "multiSelect"
  if (from === "date" || from === "boolean") return to === "text"
  return false
}

/** Deutsche Zahleneingabe (`1.234,50`, `1,5`) nach `1234.50` bzw. `1.5`. */
function normalizeNumber(raw: string): string | null {
  const t = raw.trim()
  const s = t.includes(",") ? t.replace(/\./g, "").replace(",", ".") : t
  return /^-?\d+(\.\d+)?$/.test(s) ? s : null
}

export interface CustomStoreDeps {
  id: () => string
  now: () => string
  /** IDs der vorhandenen (nicht gelöschten) Datensätze eines Modells. */
  recordIds: (model: CustomModel) => string[]
  /** Schlüssel geändert: Platzhalter in Vorgabetexten umschreiben (wie der Core). */
  onKeyChange?: (model: CustomModel, from: string, to: string) => void
  /** Gespeicherte Ansichten, die das Feld als Spalte oder Filter nutzen. */
  savedViewUsage?: (fieldId: string) => number
}

export function createCustomStore({ id, now, recordIds, onKeyChange, savedViewUsage }: CustomStoreDeps) {
  const fields = new Map<string, CustomField>()
  const values = new Map<CustomModel, Map<string, CustomValues>>()
  const revisions: Revision[] = []
  const views = new Map<string, ListView>()

  const valuesOf = (model: CustomModel) => {
    let m = values.get(storage(model))
    if (!m) values.set(storage(model), (m = new Map()))
    return m
  }
  const field = (fieldId: string): CustomField => {
    const f = fields.get(fieldId)
    if (!f) throw new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
    return f
  }
  const rank = (m: CustomModel) => (m === "person" ? 1 : 0)
  const ofModel = (model: CustomModel) =>
    [...fields.values()]
      .filter((f) => (model === "customer" ? f.model === "company" || f.model === "person" : f.model === model))
      .sort((a, b) => rank(a.model) - rank(b.model) || a.position - b.position)
  const record = (kind: Revision["kind"], f: { model: CustomModel; id: string }, before: unknown, after: unknown, backup: string | null = null) => {
    const nr = (revisions[revisions.length - 1]?.nr ?? 0) + 1
    const undoable = kind !== "fieldDeleted" && kind !== "fieldTypeChanged"
    revisions.push({ nr, at: now(), kind, model: f.model, fieldId: f.id, before: structuredClone(before), after: structuredClone(after), backup, undoable })
  }
  const touch = (f: CustomField) => void (f.updatedAt = now())

  const normalizeOptions = (options: FieldOption[]): FieldOption[] => {
    const seen = new Set<string>()
    return options.map((o) => {
      const label = o.label.trim()
      if (!label) throw invalid("options", "Beschriftung der Option fehlt")
      const oid = o.id.trim() || id()
      if (seen.has(oid)) throw invalid("options", "Option mehrfach vorhanden")
      seen.add(oid)
      return { id: oid, label, hidden: o.hidden }
    })
  }
  const checkOptions = (type: FieldType, options: FieldOption[]) => {
    if ((type === "select" || type === "multiSelect") && !options.some((o) => !o.hidden))
      throw invalid("options", "Mindestens eine Option ist nötig")
  }
  const keyTaken = (model: CustomModel, key: string, except?: string) =>
    ofModel(model).some((f) => f.key === key && f.id !== except)
  const usedOption = (f: CustomField, optionId: string) =>
    [...valuesOf(f.model).values()].filter((v) => {
      const x = v[f.id]
      return x?.type === "option" ? x.value === optionId : x?.type === "options" ? x.value.includes(optionId) : false
    }).length
  const changeable = (f: CustomField) => {
    if (f.status === "damaged" || f.status === "unsupported")
      throw invalid("status", "Dieses Feld ist beschädigt oder wird nicht unterstützt und lässt sich nicht ändern")
  }

  /** Prüft und normalisiert einen Wert gegen den Feldtyp; `null` heißt „leer“. */
  const toStored = (f: CustomField, v: CustomValue): CustomValue | null => {
    const bad = (m: string) => invalid(`custom.${f.id}`, m)
    switch (f.fieldType) {
      case "text": case "longText": case "email": case "phone": case "url": {
        if (v.type !== "text") throw bad(`Ungültiger Wert für „${f.label}“`)
        const t = v.value.trim()
        if (!t) return null
        if (f.fieldType === "email" && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(t)) throw bad(`„${f.label}“ ist keine gültige E-Mail-Adresse`)
        return { type: "text", value: t }
      }
      case "number": case "amount": {
        if (v.type !== "number") throw bad(`Ungültiger Wert für „${f.label}“`)
        if (!v.value.trim()) return null
        const n = normalizeNumber(v.value)
        if (n === null) throw bad(`„${f.label}“ ist keine gültige Zahl`)
        return { type: "number", value: n }
      }
      case "date":
        if (v.type !== "date") throw bad(`Ungültiger Wert für „${f.label}“`)
        if (!v.value.trim()) return null
        if (!/^\d{4}-\d{2}-\d{2}$/.test(v.value)) throw bad(`„${f.label}“ ist kein gültiges Datum`)
        return v
      case "boolean":
        if (v.type !== "bool") throw bad(`Ungültiger Wert für „${f.label}“`)
        return v
      case "select":
        if (v.type !== "option") throw bad(`Ungültiger Wert für „${f.label}“`)
        if (!v.value) return null
        if (!f.options.some((o) => o.id === v.value)) throw bad(`Unbekannte Option für „${f.label}“`)
        return v
      case "multiSelect":
        if (v.type !== "options") throw bad(`Ungültiger Wert für „${f.label}“`)
        if (!v.value.length) return null
        if (v.value.some((o) => !f.options.some((x) => x.id === o))) throw bad(`Unbekannte Option für „${f.label}“`)
        return v
      case "link":
        if (v.type !== "link") throw bad(`Ungültiger Wert für „${f.label}“`)
        return v.value ? v : null
      default:
        throw bad("Feldtyp wird nicht unterstützt")
    }
  }

  /**
   * Schreibt Werte; `custom` fehlt/`null` = unverändert, sonst ersetzt es die Werte aller
   * aktiven Felder (nicht genannte werden leer). Pflichtfelder prüft nur `enforceRequired`.
   */
  const write = (model: CustomModel, recordId: string, custom: CustomValues | null | undefined, enforceRequired: boolean) => {
    if (custom == null) return
    const all = ofModel(model)
    const issues: { field: string; message: string }[] = []
    for (const key of Object.keys(custom)) {
      const f = all.find((x) => x.id === key)
      if (!f) issues.push({ field: `custom.${key}`, message: "Unbekanntes Feld" })
      else if (f.status === "unsupported") issues.push({ field: `custom.${key}`, message: "Feldtyp wird nicht unterstützt" })
      else if (f.status !== "active") issues.push({ field: `custom.${key}`, message: `Feld „${f.label}“ ist nicht beschreibbar` })
    }
    const next: CustomValues = {}
    const current = valuesOf(model).get(recordId) ?? {}
    for (const f of all) {
      if (f.status !== "active") {
        if (current[f.id]) next[f.id] = current[f.id]
        continue
      }
      let stored: CustomValue | null = null
      if (custom[f.id] !== undefined) {
        try {
          stored = toStored(f, custom[f.id])
        } catch (e) {
          if (e instanceof ApiError) issues.push(...e.issues)
          else throw e
          continue
        }
      }
      if (enforceRequired && f.required && !stored) issues.push({ field: `custom.${f.id}`, message: `Pflichtfeld „${f.label}“ fehlt` })
      if (stored) next[f.id] = stored
    }
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
    valuesOf(model).set(recordId, next)
  }

  /** Fehlende Pflichtfelder eines Datensatzes, wie der Core sie beim Abschließen meldet. */
  const requiredIssues = (model: CustomModel, recordId: string) => {
    const current = valuesOf(model).get(recordId) ?? {}
    return ofModel(model)
      .filter((f) => f.status === "active" && f.required && !current[f.id])
      .map((f) => ({ field: `custom.${f.id}`, message: `Pflichtfeld „${f.label}“ fehlt` }))
  }

  const matches = (f: CustomField, v: CustomValue | undefined, filter: FieldFilter): boolean => {
    const op = filter.op
    if (op.op === "empty") return (v === undefined) === op.value
    if (op.op === "contains") {
      if (!TEXTUAL.includes(f.fieldType)) throw invalid("filters", "Textsuche passt nicht zu diesem Feld")
      return v?.type === "text" && v.value.toLowerCase().includes(op.value.toLowerCase())
    }
    if (op.op === "is") return v?.type === "bool" && v.value === op.value
    if (op.op === "anyOf") {
      if (!op.value.length) throw invalid("filters", "Mindestens eine Option ist nötig")
      if (v?.type === "option") return op.value.includes(v.value)
      return v?.type === "options" && v.value.some((o) => op.value.includes(o))
    }
    if (op.op === "linkIs") return v?.type === "link" && v.value === op.value
    // range
    const { from, to } = op.value
    if (v?.type === "number") {
      const n = Number(v.value)
      const lo = from === null ? null : normalizeNumber(from)
      const hi = to === null ? null : normalizeNumber(to)
      if ((from !== null && lo === null) || (to !== null && hi === null)) throw invalid("filters", `Keine gültige Zahl: ${from ?? to}`)
      return (lo === null || n >= Number(lo)) && (hi === null || n <= Number(hi))
    }
    if (v?.type === "date") return (from === null || v.value >= from) && (to === null || v.value <= to)
    return false
  }

  const api = {
    async customFields(model: CustomModel): Promise<CustomField[]> {
      return structuredClone(ofModel(model))
    },
    async customSystemFields(model: CustomModel): Promise<SystemField[]> {
      // Vom Core erzeugt (Test `system_fields_json_is_up_to_date`), damit die Liste nur dort steht.
      return structuredClone((SYSTEM_FIELDS as Record<CustomModel, SystemField[]>)[model])
    },
    async customFieldCreate(model: CustomModel, input: FieldInput): Promise<CustomField> {
      const label = input.label.trim()
      if (!label) throw invalid("label", "Beschriftung fehlt")
      if (input.fieldType === "unsupported") throw invalid("fieldType", "Feldtyp wird nicht unterstützt")
      // Wie der Core: `customer` + Art wird zum Modell Firma bzw. Kontakt.
      if (model === "customer") model = input.appliesTo === "person" ? "person" : "company"
      const key = input.key?.trim() || deriveKey(label)
      if (!validKey(key))
        throw invalid("key", "Schlüssel: Kleinbuchstaben, Ziffern und _, beginnt mit einem Buchstaben, höchstens 40 Zeichen")
      const isSelect = input.fieldType === "select" || input.fieldType === "multiSelect"
      const options = isSelect ? normalizeOptions(input.options) : []
      checkOptions(input.fieldType, options)
      if (input.fieldType === "link" && !input.linkModel) throw invalid("linkModel", "Verknüpfungsziel fehlt")
      const existing = ofModel(model)
      if (existing.length >= MAX_FIELDS_PER_MODEL)
        throw invalid("label", `Höchstens ${MAX_FIELDS_PER_MODEL} eigene Felder je Modell`)
      if (keyTaken(model, key)) throw invalid("key", "Schlüssel ist bereits vergeben")
      const fieldId = id()
      const f: CustomField = {
        id: fieldId, model, column: `f_${fieldId.replace(/-/g, "")}`, key, label, fieldType: input.fieldType,
        required: input.required, options, linkModel: input.fieldType === "link" ? input.linkModel : null,
        showOnDocuments: input.showOnDocuments, position: existing.length, status: "active",
        createdAt: now(), updatedAt: now(),
        appliesTo: model === "company" || model === "person" ? model : null,
      }
      fields.set(f.id, f)
      record("fieldCreated", f, null, f)
      return structuredClone(f)
    },
    async customFieldUpdate(fieldId: string, patch: FieldPatch): Promise<CustomField> {
      const f = field(fieldId)
      changeable(f)
      const before = structuredClone(f)
      const label = patch.label.trim()
      if (!label) throw invalid("label", "Beschriftung fehlt")
      if (!validKey(patch.key))
        throw invalid("key", "Schlüssel: Kleinbuchstaben, Ziffern und _, beginnt mit einem Buchstaben, höchstens 40 Zeichen")
      if (keyTaken(f.model, patch.key, f.id)) throw invalid("key", "Schlüssel ist bereits vergeben")
      const isSelect = f.fieldType === "select" || f.fieldType === "multiSelect"
      const options = isSelect ? normalizeOptions(patch.options) : []
      checkOptions(f.fieldType, options)
      for (const removed of before.options.filter((o) => !options.some((n) => n.id === o.id))) {
        const n = usedOption(f, removed.id)
        if (n > 0) throw invalid("options", `Option „${removed.label}“ wird von ${n} Datensätzen verwendet – blende sie stattdessen aus`)
      }
      Object.assign(f, { label, key: patch.key, required: patch.required, options, showOnDocuments: patch.showOnDocuments })
      if (before.key !== patch.key) onKeyChange?.(f.model, before.key, patch.key)
      touch(f)
      const kind: Revision["kind"] =
        JSON.stringify(before.options) !== JSON.stringify(options) ? "optionsChanged"
        : before.label !== label || before.key !== patch.key ? "fieldRenamed" : "fieldChanged"
      record(kind, f, before, f)
      return structuredClone(f)
    },
    async customFieldsReorder(model: CustomModel, ids: string[]): Promise<void> {
      const list = ofModel(model)
      if (ids.length !== list.length || new Set(ids).size !== ids.length || !list.every((f) => ids.includes(f.id)))
        throw invalid("ids", "Die Reihenfolge muss alle Felder des Modells genau einmal enthalten")
      const before = list.map((f) => f.id)
      ids.forEach((fid, i) => (field(fid).position = i))
      record("fieldReordered", { model, id: NIL }, before, ids)
    },
    async customFieldArchive(fieldId: string): Promise<CustomField> {
      const f = field(fieldId)
      changeable(f)
      if (f.status === "archived") throw invalid("status", "Das Feld ist bereits archiviert")
      const before = structuredClone(f)
      f.status = "archived"
      touch(f)
      record("fieldArchived", f, before, f)
      return structuredClone(f)
    },
    async customFieldRestore(fieldId: string): Promise<CustomField> {
      const f = field(fieldId)
      changeable(f)
      if (f.status !== "archived") throw invalid("status", "Nur archivierte Felder lassen sich wiederherstellen")
      const before = structuredClone(f)
      f.status = "active"
      touch(f)
      record("fieldRestored", f, before, f)
      return structuredClone(f)
    },
    async customFieldUsage(fieldId: string): Promise<FieldUsage> {
      const f = field(fieldId)
      const records = [...valuesOf(f.model).values()].filter((v) => v[f.id] !== undefined).length
      const listViews = [...views.values()].filter((v) => v.columns.includes(f.id)).length + (savedViewUsage?.(f.id) ?? 0)
      return { records, templates: [], drafts: [], listViews }
    },
    async customFieldDelete(fieldId: string): Promise<Revision> {
      const f = field(fieldId)
      if (f.status !== "archived" && f.status !== "damaged")
        throw invalid("status", "Nur archivierte oder beschädigte Felder lassen sich endgültig löschen")
      const stamp = backupStamp(now())
      fields.delete(f.id)
      for (const m of valuesOf(f.model).values()) delete m[f.id]
      for (const v of views.values()) {
        v.columns = v.columns.filter((c) => c !== f.id)
        if (v.sort?.column === f.id) v.sort = null
      }
      ofModel(f.model).forEach((x, i) => (x.position = i))
      record("fieldDeleted", f, f, null, `vor-feldaenderung-${stamp}.sqlite3`)
      return structuredClone(revisions[revisions.length - 1])
    },
    async customFieldTypePreview(fieldId: string, to: FieldType): Promise<TypeChangePreview> {
      const f = field(fieldId)
      checkTypeChange(f, to)
      const failures: ConversionFailure[] = []
      let total = 0
      for (const [recordId, v] of valuesOf(f.model)) {
        const x = v[f.id]
        if (!x) continue
        total++
        if (!convert(x, f, to) && x) failures.push({ recordId, value: display(x) })
      }
      return { total, failures }
    },
    async customFieldChangeType(fieldId: string, to: FieldType): Promise<CustomField> {
      const f = field(fieldId)
      checkTypeChange(f, to)
      const before = structuredClone(f)
      const stamp = backupStamp(now())
      for (const v of valuesOf(f.model).values()) {
        const x = v[f.id]
        if (!x) continue
        const c = convert(x, f, to)
        if (c) v[f.id] = c
        else delete v[f.id]
      }
      f.fieldType = to
      if (to !== "select" && to !== "multiSelect") f.options = []
      touch(f)
      record("fieldTypeChanged", f, before, f, `vor-feldaenderung-${stamp}.sqlite3`)
      return structuredClone(f)
    },
    async customRevisions(): Promise<Revision[]> {
      // Neueste zuerst; zurücknehmbar nur die jüngste Änderung je Feld (Umsortieren je Modell).
      const seen = new Set<string>()
      return [...revisions].reverse().map((r) => {
        const scope = r.kind === "fieldReordered" ? `${r.model}:order` : r.fieldId
        const latest = !seen.has(scope) && !seen.has(`${r.model}:order`)
        seen.add(scope)
        if (r.kind !== "fieldReordered") seen.add(r.fieldId)
        return structuredClone({ ...r, undoable: r.undoable && latest })
      })
    },
    async customRevisionUndo(nr: number): Promise<Revision> {
      const list = await api.customRevisions()
      const rev = list.find((r) => r.nr === nr)
      if (!rev) throw new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
      if (!rev.undoable) {
        const fixed = rev.kind === "fieldDeleted" || rev.kind === "fieldTypeChanged"
        throw invalid(
          "nr",
          fixed
            ? "Endgültiges Löschen und Typänderungen lassen sich nicht zurücknehmen; die Sicherung liegt im Ordner „backups“"
            : "Nur die jüngste Änderung eines Felds lässt sich zurücknehmen",
        )
      }
      const before = rev.before as CustomField & Array<string>
      if (rev.kind === "fieldCreated" || rev.kind === "fieldRestored") await api.customFieldArchive(rev.fieldId)
      else if (rev.kind === "fieldArchived") await api.customFieldRestore(rev.fieldId)
      else if (rev.kind === "fieldReordered") await api.customFieldsReorder(rev.model, before as unknown as string[])
      else
        await api.customFieldUpdate(rev.fieldId, {
          label: before.label, key: before.key, required: before.required,
          options: before.options, showOnDocuments: before.showOnDocuments,
        })
      return structuredClone(revisions[revisions.length - 1])
    },
    async customValues(model: CustomModel, recordId: string): Promise<CustomValues> {
      const active = new Set(ofModel(model).filter((f) => f.status === "active").map((f) => f.id))
      const v = valuesOf(model).get(recordId) ?? {}
      return structuredClone(Object.fromEntries(Object.entries(v).filter(([k]) => active.has(k))))
    },
    async customValuesAll(model: CustomModel): Promise<Record<string, CustomValues>> {
      const active = new Set(ofModel(model).filter((f) => f.status === "active").map((f) => f.id))
      const out: Record<string, CustomValues> = {}
      for (const [rid, v] of valuesOf(model)) {
        const kept = Object.fromEntries(Object.entries(v).filter(([k]) => active.has(k)))
        if (Object.keys(kept).length) out[rid] = structuredClone(kept)
      }
      return out
    },
    async customFilter(model: CustomModel, filters: FieldFilter[]): Promise<string[]> {
      const list = ofModel(model)
      for (const fl of filters) if (!list.some((f) => f.id === fl.fieldId)) throw invalid("filters", "Unbekanntes Feld")
      return recordIds(model).filter((rid) => {
        const v = valuesOf(model).get(rid) ?? {}
        return filters.every((fl) => matches(list.find((f) => f.id === fl.fieldId)!, v[fl.fieldId], fl))
      })
    },
    async listViewGet(list: string): Promise<ListView | null> {
      if (!LISTS.includes(list)) throw invalid("list", "Unbekannte Liste")
      const v = views.get(list)
      return v ? structuredClone(v) : null
    },
    async listViewSave(list: string, view: ListView): Promise<void> {
      if (!LISTS.includes(list)) throw invalid("list", "Unbekannte Liste")
      views.set(list, structuredClone(view))
    },
  }

  /** Aktuelle Werte eines Datensatzes (Kopie). */
  const snapshot = (model: CustomModel, recordId: string): CustomValues => structuredClone(valuesOf(model).get(recordId) ?? {})
  /** Anzeigetext eines Werts wie `format_value` im Core (vereinfacht). */
  const displayValue = (fieldId: string, x: CustomValue) => display(x, fields.get(fieldId))

  return { write, requiredIssues, snapshot, displayValue, fields: ofModel, api }

  function checkTypeChange(f: CustomField, to: FieldType) {
    changeable(f)
    if (f.fieldType === to) throw invalid("fieldType", "Das Feld hat bereits diesen Typ")
    if (!compatible(f.fieldType, to))
      throw invalid("fieldType", `„${TYPE_LABEL[f.fieldType]}“ lässt sich nicht in „${TYPE_LABEL[to]}“ umwandeln`)
  }

  /** Vereinfachte Umwandlung; `null` = nicht umwandelbar (Wert wird geleert). */
  function convert(x: CustomValue, from: CustomField, to: FieldType): CustomValue | null {
    if (to === "text") return { type: "text", value: display(x, from) }
    if (to === "number" || to === "amount") {
      if (x.type === "number") return x
      if (x.type !== "text") return null
      const n = normalizeNumber(x.value)
      return n === null ? null : { type: "number", value: n }
    }
    if (to === "date") return x.type === "text" && /^\d{4}-\d{2}-\d{2}$/.test(x.value) ? { type: "date", value: x.value } : null
    if (to === "multiSelect") return x.type === "option" ? { type: "options", value: [x.value] } : null
    if (TEXTUAL.includes(to)) return x.type === "text" ? x : null
    return null
  }

  function display(x: CustomValue, f?: CustomField): string {
    switch (x.type) {
      case "bool": return x.value ? "Ja" : "Nein"
      case "option": return f?.options.find((o) => o.id === x.value)?.label ?? x.value
      case "options": return x.value.map((v) => f?.options.find((o) => o.id === v)?.label ?? v).join(", ")
      default: return x.value
    }
  }
}

export type CustomStore = ReturnType<typeof createCustomStore>
