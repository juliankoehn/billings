import { ApiError, type CustomValues } from "./client"
import type { CustomStore } from "./fake.custom"
import type { Change } from "./generated/Change"
import type { ChangeSource } from "./generated/ChangeSource"
import type { CrmColor } from "./generated/CrmColor"
import type { CrmModel } from "./generated/CrmModel"
import type { CrmStatus } from "./generated/CrmStatus"
import type { Customer } from "./generated/Customer"
import type { CustomModel } from "./generated/CustomModel"
import type { Invoice } from "./generated/Invoice"
import type { ListFilter } from "./generated/ListFilter"
import type { Note } from "./generated/Note"
import type { NoteInput } from "./generated/NoteInput"
import type { NoteLink } from "./generated/NoteLink"
import type { Offer } from "./generated/Offer"
import type { Project } from "./generated/Project"
import type { ProjectContactInput } from "./generated/ProjectContactInput"
import type { SavedView } from "./generated/SavedView"
import type { SavedViewInput } from "./generated/SavedViewInput"
import type { Settings } from "./generated/Settings"
import type { Tag } from "./generated/Tag"
import type { TimelineEntry } from "./generated/TimelineEntry"
import type { TimelinePage } from "./generated/TimelinePage"

// In-memory Nachbildung von Status, Tags, Protokoll, Notizen, Zeitleiste und gespeicherten
// Ansichten des Core, nur für UI-Tests. Fehlertexte wie im Core.

export const DEFAULT_STATUSES: [string, CrmColor][] = [["Lead", "gray"], ["Interessent", "blue"], ["Kunde", "green"], ["Inaktiv", "red"]]
const LIST_MODEL: Record<string, CustomModel> = {
  customers: "company", contacts: "person", articles: "article", projects: "project", offers: "offer", invoices: "invoice", notes: "note",
}

const invalid = (field: string, message: string) => new ApiError({ code: "validation", message, issues: [{ field, message }] })
const notFound = () => new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
/** Wie `fold_case` im Core (vereinfacht). */
const fold = (s: string) => s.toLowerCase().replaceAll("ß", "ss")
const modelOf = (c: Pick<Customer, "kind">): CrmModel => c.kind
const nameOf = (c: Customer) => (c.kind === "person" ? `${c.firstName} ${c.lastName}`.trim() : c.companyName)

export interface CrmDeps {
  id: () => string
  today: string
  customers: Map<string, Customer>
  deleted: Set<string>
  invoices: Map<string, Invoice>
  offers: Map<string, Offer>
  projects: Map<string, Project>
  custom: CustomStore
  settings: () => Settings
}

export function createCrmStore({ id, today, customers, deleted, invoices, offers, projects, custom, settings }: CrmDeps) {
  const statuses = new Map<string, CrmStatus & { order: number }>()
  const tags = new Map<string, Tag>()
  const changes: Change[] = []
  const notes = new Map<string, Note & { deleted: boolean }>()
  const views = new Map<string, SavedView>()
  /** Zeitpunkte von Ereignissen an Dokumenten, z. B. `issued:<id>`. */
  const stamps = new Map<string, string>()
  const after: Record<CrmModel, string | null> = { company: null, person: null }
  let clock = Date.parse(`${today}T09:00:00.000Z`)
  let order = 0
  /** Streng steigende Zeitstempel, damit die Reihenfolge in Tests feststeht. */
  const tick = () => new Date((clock += 1000)).toISOString()

  const live = (customerId: string) => customers.has(customerId) && !deleted.has(customerId)
  const ofModel = (model: CrmModel) =>
    [...statuses.values()].filter((s) => s.model === model).sort((a, b) => a.position - b.position || a.order - b.order)
  const strip = ({ order: _, ...s }: CrmStatus & { order: number }): CrmStatus => structuredClone(s)
  const status = (statusId: string) => {
    const s = statuses.get(statusId)
    if (!s) throw notFound()
    return s
  }
  const tag = (tagId: string) => {
    const t = tags.get(tagId)
    if (!t) throw notFound()
    return t
  }
  const cleanLabel = (label: string) => {
    const l = label.trim()
    if (!l) throw invalid("label", "Bezeichnung fehlt")
    return l
  }
  const insertStatus = (model: CrmModel, label: string, color: CrmColor) => {
    const position = Math.max(0, ...ofModel(model).map((s) => s.position)) + 1
    const s = { id: id(), model, label, color, position, archived: false, order: ++order }
    statuses.set(s.id, s)
    return s
  }
  for (const model of ["company", "person"] as const)
    for (const [label, color] of DEFAULT_STATUSES) {
      const s = insertStatus(model, label, color)
      if (label === "Kunde") after[model] = s.id
    }
  const defaultStatus = (model: CrmModel) => ofModel(model).find((s) => !s.archived)?.id ?? null
  const ensureOtherActive = (s: CrmStatus) => {
    if (!ofModel(s.model).some((x) => x.id !== s.id && !x.archived)) throw invalid("id", "Mindestens ein Status muss wählbar bleiben")
  }

  /** Wie `settle_status` im Core. */
  const settleStatus = (kind: Customer["kind"], wanted: string | null | undefined, current: string | null): string | null => {
    const model: CrmModel = kind
    if (wanted && wanted !== current) {
      const s = statuses.get(wanted)
      if (!s || s.model !== model || s.archived) throw invalid("statusId", "Status ist nicht wählbar")
      return wanted
    }
    if (current && statuses.get(current)?.model === model) return current
    return defaultStatus(model)
  }

  const sortedTagIds = (ids: string[]) =>
    [...ids].sort((a, b) => fold(tags.get(a)?.label ?? "").localeCompare(fold(tags.get(b)?.label ?? "")))
  const tagLabels = (ids: string[]) =>
    ids.map((t) => tags.get(t)?.label).filter((l): l is string => !!l).sort((a, b) => fold(a).localeCompare(fold(b))).join(", ")

  const TAX: Record<Customer["taxMode"], string> = { domestic: "Inland", euReverseCharge: "EU (Reverse Charge)", thirdCountry: "Drittland" }
  const displayFields = (c: Customer): [string, string][] => [
    ["kind", c.kind === "company" ? "Firma" : "Kontakt"],
    ["customerNumber", c.customerNumber],
    ["companyName", c.companyName],
    ["firstName", c.firstName],
    ["lastName", c.lastName],
    ["companyId", c.companyId ? (customers.get(c.companyId)?.companyName ?? "") : ""],
    ["position", c.position],
    ["email", c.email],
    ["phone", c.phone],
    ["mobile", c.mobile],
    ["street", c.street],
    ["postalCode", c.postalCode],
    ["city", c.city],
    ["country", c.country],
    ["vatId", c.vatId],
    ["leitwegId", c.leitwegId],
    ["note", c.note],
    ["taxMode", TAX[c.taxMode]],
    ["paymentDays", c.paymentDays === null ? "" : String(c.paymentDays)],
    ["paymentMethodIds", (c.paymentMethodIds ?? []).map((m) => settings().paymentMethods.find((x) => x.id === m)?.label ?? m).join(", ")],
    ["eInvoiceFormat", c.eInvoiceFormat === "zugferd" ? "ZUGFeRD" : "XRechnung"],
    ["status", c.statusId ? (statuses.get(c.statusId)?.label ?? "") : ""],
    ["tags", tagLabels(c.tagIds)],
  ]
  const writeChange = (customerId: string, field: string, oldValue: string, newValue: string, source: ChangeSource) =>
    changes.push({ id: id(), customerId, field, oldValue, newValue, source, changedAt: tick() })

  /** Wie `record_changes`: je geändertem Feld eine Zeile, ohne Vorstand `created`. */
  const recordChanges = (before: Customer | null, now: Customer, source: ChangeSource) => {
    if (!before) return writeChange(now.id, "created", "", nameOf(now), source)
    const a = displayFields(before)
    const b = displayFields(now)
    a.forEach(([field, old], i) => {
      if (old !== b[i][1]) writeChange(now.id, field, old, b[i][1], source)
    })
  }
  const recordCustomChanges = (customerId: string, before: CustomValues, now: CustomValues, source: ChangeSource) => {
    for (const f of custom.fields("customer").filter((x) => x.status === "active")) {
      const text = (v: CustomValues[string] | undefined) => (v ? custom.displayValue(f.id, v) : "")
      const [a, b] = [text(before[f.id]), text(now[f.id])]
      if (a !== b) writeChange(customerId, `custom:${f.id}`, a, b, source)
    }
  }

  /** Statusautomatik beim Stellen einer Rechnung. */
  const applyFirstInvoice = (recipientId: string) => {
    const c = customers.get(recipientId)
    if (!c) return
    const model = modelOf(c)
    const target = after[model] ? statuses.get(after[model]!) : undefined
    if (!target || target.model !== model || target.archived) return
    const current = c.statusId ? statuses.get(c.statusId) : undefined
    if (current && current.model === model && current.position >= target.position) return
    const next = { ...c, statusId: target.id }
    customers.set(c.id, next)
    recordChanges(c, next, "system")
  }

  // --- Projekt-Ansprechpersonen ---------------------------------------------------------
  const checkProjectContacts = (customerId: string, contacts: ProjectContactInput[]) => {
    if (!contacts.length) return
    if (customers.get(customerId)?.kind !== "company") throw invalid("contacts", "Ansprechpersonen gibt es nur bei Firmen als Empfänger")
    const issues: { field: string; message: string }[] = []
    const seen = new Set<string>()
    for (const c of contacts) {
      const p = customers.get(c.personId)
      if (!p || p.kind !== "person" || deleted.has(p.id) || p.companyId !== customerId)
        issues.push({ field: "contacts", message: "Ansprechperson gehört nicht zur Firma des Projekts" })
      if (seen.has(c.personId)) issues.push({ field: "contacts", message: "Ansprechperson ist doppelt" })
      seen.add(c.personId)
    }
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
  }
  /** Person aus Projekten entfernen (alle oder nur die der Firma `companyId`). */
  const dropProjectContact = (personId: string, companyId: string | null = null) => {
    for (const p of projects.values()) {
      if (companyId && p.customerId !== companyId) continue
      if (!p.contacts.some((c) => c.personId === personId)) continue
      p.contacts = p.contacts.filter((c) => c.personId !== personId).map((c, position) => ({ ...c, position }))
    }
  }

  // --- Notizen ------------------------------------------------------------------------
  const targetLive = (l: NoteLink) => (l.entity === "customer" ? live(l.entityId) : projects.has(l.entityId))
  const note = (noteId: string) => {
    const n = notes.get(noteId)
    if (!n || n.deleted) throw notFound()
    return n
  }
  const view = (n: Note & { deleted: boolean }): Note => {
    const { deleted: _, ...rest } = n
    return structuredClone({ ...rest, custom: custom.snapshot("note", n.id) })
  }
  const validateNote = (input: NoteInput, current: NoteLink[]) => {
    const issues: { field: string; message: string }[] = []
    if (!input.title.trim() && !input.body.trim()) issues.push({ field: "title", message: "Titel oder Text fehlt" })
    const same = (a: NoteLink, b: NoteLink) => a.entity === b.entity && a.entityId === b.entityId
    const links: NoteLink[] = []
    for (const l of input.links) {
      if (links.some((x) => same(x, l))) continue
      if (!current.some((x) => same(x, l)) && !targetLive(l)) {
        issues.push({ field: "links", message: l.entity === "customer" ? "Firma oder Kontakt nicht gefunden" : "Projekt nicht gefunden" })
        continue
      }
      links.push({ entity: l.entity, entityId: l.entityId })
    }
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
    return links
  }

  // --- Filter und Ansichten -----------------------------------------------------------
  const crmFilterIds = (model: CustomModel, filters: ListFilter[]): Set<string> | null => {
    const hits: Set<string>[] = []
    for (const f of filters) {
      if (f.kind === "field") continue
      if (!["customer", "company", "person"].includes(model))
        throw invalid("filters", "Status und Tags gibt es nur bei Firmen und Kontakten")
      if (!f.value.length) throw invalid("filters", f.kind === "status" ? "Mindestens ein Status ist nötig" : "Mindestens ein Tag ist nötig")
      const hit = new Set(
        [...customers.values()]
          .filter((c) => (f.kind === "status" ? f.value.includes(c.statusId ?? "") : c.tagIds.some((t) => f.value.includes(t))))
          .map((c) => c.id),
      )
      hits.push(hit)
    }
    if (!hits.length) return null
    return new Set([...hits[0]].filter((x) => hits.every((h) => h.has(x))))
  }
  const viewName = (list: string, name: string, except: string | null) => {
    const n = name.trim()
    if (!n) throw invalid("name", "Name fehlt")
    if ([...views.values()].some((v) => v.list === list && v.id !== except && fold(v.name) === fold(n))) throw invalid("name", "Ansicht gibt es bereits")
    return n
  }
  const checkViewFilters = (model: CustomModel, filters: ListFilter[]) => {
    crmFilterIds(model, filters)
    for (const f of filters) {
      if (f.kind === "field") {
        const fl = custom.fields(model).find((x) => x.id === f.value.fieldId)
        if (!fl) throw invalid("filters", "Unbekanntes Feld")
      } else if (f.kind === "status") {
        for (const s of f.value) if (statuses.get(s)?.model !== model) throw invalid("filters", "Status gehört nicht zu dieser Liste")
      } else for (const t of f.value) if (!tags.has(t)) throw invalid("filters", "Tag nicht gefunden")
    }
  }

  // --- Zeitleiste ---------------------------------------------------------------------
  const iso = (s: string) => new Date(s.length === 10 ? `${s}T00:00:00Z` : s).toISOString()
  const stampOf = (key: string, fallback: string) => stamps.get(key) ?? iso(fallback)
  const timeline = (customerId: string, includeContacts: boolean, limit = 50, cursor?: string | null): TimelinePage => {
    const subject = customers.get(customerId)
    if (!subject) throw notFound()
    const members = [customerId]
    if (includeContacts && subject.kind === "company")
      members.push(...[...customers.values()].filter((c) => c.companyId === customerId && !deleted.has(c.id)).map((c) => c.id).sort())
    const out: TimelineEntry[] = []
    for (const n of notes.values()) {
      if (n.deleted) continue
      const linked = members.filter((m) => n.links.some((l) => l.entity === "customer" && l.entityId === m))
      if (!linked.length) continue
      out.push({ kind: "note", at: iso(n.notedAt), customerId: linked[0], noteId: n.id, title: n.title, body: n.body })
    }
    for (const c of changes)
      if (members.includes(c.customerId))
        out.push({ kind: "change", at: c.changedAt, customerId: c.customerId, changeId: c.id, field: c.field, oldValue: c.oldValue, newValue: c.newValue, source: c.source })
    const concerns = (doc: { customerId: string; attentionId?: string | null }) =>
      doc.customerId === customerId || (subject.kind === "person" && doc.attentionId === customerId)
    for (const inv of invoices.values()) {
      if (inv.status === "draft" || !inv.issuedAt || inv.kind === "cancellation" || !concerns(inv)) continue
      const base = {
        customerId, invoiceId: inv.id, invoiceKind: inv.kind, number: inv.number, invoiceDate: inv.invoiceDate, gross: inv.totals.grossTotal,
        paidOn: inv.paidOn, cancellationId: null, cancellationNumber: null,
      }
      const issuedAt = stampOf(`issued:${inv.id}`, inv.issuedAt)
      out.push({ kind: "invoiceIssued", at: issuedAt, ...base })
      if (inv.paidOn) {
        const at = new Date(Math.max(Date.parse(iso(inv.paidOn)), Date.parse(issuedAt) + 1)).toISOString()
        out.push({ kind: "invoicePaid", at, ...base })
      }
      const storno = inv.cancelledById ? invoices.get(inv.cancelledById) : undefined
      if (storno)
        out.push({
          kind: "invoiceCancelled", at: stampOf(`issued:${storno.id}`, storno.issuedAt ?? storno.invoiceDate), ...base,
          gross: storno.totals.grossTotal, cancellationId: storno.id, cancellationNumber: storno.number,
        })
    }
    for (const o of offers.values()) {
      if (o.status === "draft" || !concerns(o)) continue
      const base = { customerId, offerId: o.id, number: o.number, title: o.title, offerDate: o.offerDate, gross: o.totals.grossTotal }
      out.push({ kind: "offerCreated", at: stampOf(`offerCreated:${o.id}`, o.createdAt), ...base })
      if (o.status === "accepted") out.push({ kind: "offerAccepted", at: stampOf(`offerAccepted:${o.id}`, o.acceptedAt ?? o.offerDate), ...base })
      if (o.status === "rejected") out.push({ kind: "offerRejected", at: stampOf(`offerRejected:${o.id}`, o.offerDate), ...base })
    }
    const sourceId = (e: TimelineEntry) =>
      e.kind === "note" ? e.noteId : e.kind === "change" ? e.changeId : "invoiceId" in e ? e.invoiceId : e.offerId
    // Wie im Core: Zeit absteigend, dann Art, dann Quell-ID; der Cursor ist der Schlüssel des
    // letzten Eintrags der vorigen Seite (exklusiv).
    type Key = [number, string, string]
    const keyOf = (e: TimelineEntry): Key => [Date.parse(e.at), e.kind, sourceId(e)]
    const cmp = (x: string, y: string) => (x < y ? -1 : x > y ? 1 : 0)
    const order = (a: Key, b: Key) => b[0] - a[0] || cmp(a[1], b[1]) || cmp(a[2], b[2])
    let after: Key | null = null
    if (cursor) {
      const [at, kind, src, ...rest] = cursor.split("|")
      if (!src || rest.length || Number.isNaN(Date.parse(at))) throw invalid("cursor", "Ungültiger Seitenzeiger")
      after = [Date.parse(at), kind, src]
    }
    const max = Math.min(200, Math.max(1, limit))
    const sorted = out.filter((e) => !after || order(after, keyOf(e)) < 0).sort((a, b) => order(keyOf(a), keyOf(b)))
    const entries = sorted.slice(0, max)
    const last = entries.at(-1)
    const nextCursor = sorted.length > max && last ? `${last.at}|${last.kind}|${sourceId(last)}` : null
    return { entries, nextCursor }
  }

  const api = {
    async crmStatuses(model: CrmModel): Promise<CrmStatus[]> {
      return ofModel(model).map(strip)
    },
    async crmStatusCreate(model: CrmModel, label: string, color: CrmColor): Promise<CrmStatus> {
      const l = cleanLabel(label)
      if (ofModel(model).some((s) => fold(s.label) === fold(l))) throw invalid("label", "Status gibt es bereits")
      return strip(insertStatus(model, l, color))
    },
    async crmStatusUpdate(statusId: string, label: string, color: CrmColor): Promise<CrmStatus> {
      const l = cleanLabel(label)
      const s = status(statusId)
      if (ofModel(s.model).some((x) => x.id !== s.id && fold(x.label) === fold(l))) throw invalid("label", "Status gibt es bereits")
      Object.assign(s, { label: l, color })
      return strip(s)
    },
    async crmStatusesReorder(model: CrmModel, ids: string[]): Promise<void> {
      const current = ofModel(model).map((s) => s.id)
      if (ids.length !== current.length || new Set(ids).size !== ids.length || !current.every((x) => ids.includes(x)))
        throw invalid("ids", "Die Reihenfolge muss alle Status des Modells genau einmal enthalten")
      ids.forEach((x, i) => (status(x).position = i + 1))
    },
    async crmStatusArchive(statusId: string): Promise<CrmStatus> {
      const s = status(statusId)
      if (s.archived) return strip(s)
      ensureOtherActive(s)
      s.archived = true
      return strip(s)
    },
    async crmStatusUnarchive(statusId: string): Promise<CrmStatus> {
      const s = status(statusId)
      s.archived = false
      return strip(s)
    },
    async crmStatusDelete(statusId: string): Promise<void> {
      const s = status(statusId)
      const used = [...customers.values()].filter((c) => c.statusId === s.id && !deleted.has(c.id)).length
      if (used > 0)
        throw invalid("id", `Status „${s.label}“ wird noch von ${used} Datensätzen verwendet – erst umstellen oder archivieren`)
      if (!s.archived) ensureOtherActive(s)
      const replacement = ofModel(s.model).find((x) => !x.archived && x.id !== s.id)?.id ?? null
      for (const c of customers.values()) if (c.statusId === s.id) c.statusId = replacement
      if (after[s.model] === s.id) after[s.model] = null
      statuses.delete(s.id)
    },
    async crmStatusAfterFirstInvoice(model: CrmModel): Promise<string | null> {
      return after[model]
    },
    async crmStatusSetAfterFirstInvoice(model: CrmModel, statusId: string | null): Promise<void> {
      if (statusId && statuses.get(statusId)?.model !== model) throw invalid("statusId", "Status gehört nicht zu diesem Modell")
      after[model] = statusId
    },
    async tagsList(): Promise<Tag[]> {
      return [...tags.values()].sort((a, b) => fold(a.label).localeCompare(fold(b.label))).map((t) => structuredClone(t))
    },
    async tagCreate(label: string, color: CrmColor): Promise<Tag> {
      const l = cleanLabel(label)
      if ([...tags.values()].some((t) => fold(t.label) === fold(l))) throw invalid("label", "Tag gibt es bereits")
      const t: Tag = { id: id(), label: l, color, archived: false }
      tags.set(t.id, t)
      return structuredClone(t)
    },
    async tagUpdate(tagId: string, label: string, color: CrmColor): Promise<Tag> {
      const l = cleanLabel(label)
      const t = tag(tagId)
      if ([...tags.values()].some((x) => x.id !== t.id && fold(x.label) === fold(l))) throw invalid("label", "Tag gibt es bereits")
      Object.assign(t, { label: l, color })
      for (const c of customers.values()) c.tagIds = sortedTagIds(c.tagIds)
      return structuredClone(t)
    },
    async tagArchive(tagId: string): Promise<Tag> {
      const t = tag(tagId)
      t.archived = true
      return structuredClone(t)
    },
    async tagUnarchive(tagId: string): Promise<Tag> {
      const t = tag(tagId)
      t.archived = false
      return structuredClone(t)
    },
    async customersSetTags(customerId: string, tagIds: string[]): Promise<Customer> {
      const before = customers.get(customerId)
      if (!before) throw notFound()
      const wanted: string[] = []
      for (const t of tagIds) {
        if (wanted.includes(t)) continue
        const found = tags.get(t)
        if (!found) throw invalid("tagIds", "Tag nicht gefunden")
        if (found.archived && !before.tagIds.includes(t)) throw invalid("tagIds", `Tag „${found.label}“ ist archiviert`)
        wanted.push(t)
      }
      const next = { ...before, tagIds: sortedTagIds(wanted) }
      customers.set(customerId, next)
      recordChanges(before, next, "manual")
      return structuredClone(next)
    },
    async customersSetStatus(customerId: string, statusId: string): Promise<Customer> {
      const before = customers.get(customerId)
      if (!before) throw notFound()
      const status = settleStatus(before.kind, statusId, before.statusId)
      if (status === before.statusId) return structuredClone(before)
      const next = { ...before, statusId: status }
      customers.set(customerId, next)
      recordChanges(before, next, "manual")
      return structuredClone(next)
    },
    async customersChanges(customerId: string): Promise<Change[]> {
      return changes.filter((c) => c.customerId === customerId).reverse().map((c) => structuredClone(c))
    },
    async notesList(filter: { entity?: NoteLink | null; query?: string | null }): Promise<Note[]> {
      const q = filter.query?.trim() ? fold(filter.query.trim()) : null
      return [...notes.values()]
        .filter((n) => !n.deleted)
        .filter((n) => !filter.entity || n.links.some((l) => l.entity === filter.entity!.entity && l.entityId === filter.entity!.entityId))
        .filter((n) => !q || fold(n.title).includes(q) || fold(n.body).includes(q))
        .sort((a, b) => Date.parse(b.notedAt) - Date.parse(a.notedAt) || b.id.localeCompare(a.id))
        .map(view)
    },
    async notesGet(noteId: string): Promise<Note> {
      return view(note(noteId))
    },
    async notesCreate(input: NoteInput): Promise<Note> {
      const links = validateNote(input, [])
      const t = tick()
      const n = { id: id(), title: input.title.trim(), body: input.body, notedAt: input.notedAt ?? t, links, custom: {}, createdAt: t, updatedAt: t, deleted: false }
      custom.write("note", n.id, input.custom, true)
      notes.set(n.id, n)
      return view(n)
    },
    async notesUpdate(noteId: string, input: NoteInput): Promise<Note> {
      const n = note(noteId)
      const links = validateNote(input, n.links)
      custom.write("note", n.id, input.custom, true)
      Object.assign(n, { title: input.title.trim(), body: input.body, notedAt: input.notedAt ?? n.notedAt, links, updatedAt: tick() })
      return view(n)
    },
    async notesDelete(noteId: string): Promise<void> {
      note(noteId).deleted = true
    },
    async timelineForCustomer(customerId: string, includeContacts: boolean, limit?: number, cursor?: string | null): Promise<TimelinePage> {
      return structuredClone(timeline(customerId, includeContacts, limit, cursor))
    },
    async savedViews(list: string): Promise<SavedView[]> {
      if (!LIST_MODEL[list]) throw invalid("list", "Unbekannte Liste")
      return [...views.values()].filter((v) => v.list === list).sort((a, b) => a.position - b.position).map((v) => structuredClone(v))
    },
    async savedViewSave(viewId: string | null, input: SavedViewInput): Promise<SavedView> {
      const model = LIST_MODEL[input.list]
      if (!model) throw invalid("list", "Unbekannte Liste")
      if (viewId) {
        const v = views.get(viewId)
        if (!v) throw notFound()
        if (v.list !== input.list) throw invalid("list", "Ansicht gehört zu einer anderen Liste")
      }
      const name = viewName(input.list, input.name, viewId)
      checkViewFilters(model, input.filters)
      const position = viewId ? views.get(viewId)!.position : Math.max(0, ...[...views.values()].filter((v) => v.list === input.list).map((v) => v.position)) + 1
      const v: SavedView = { id: viewId ?? id(), list: input.list, name, columns: [...input.columns], sort: input.sort, filters: structuredClone(input.filters), position }
      views.set(v.id, v)
      return structuredClone(v)
    },
    async savedViewRename(viewId: string, name: string): Promise<SavedView> {
      const v = views.get(viewId)
      if (!v) throw notFound()
      v.name = viewName(v.list, name, viewId)
      return structuredClone(v)
    },
    async savedViewDelete(viewId: string): Promise<void> {
      if (!views.delete(viewId)) throw notFound()
    },
    async customListFilter(model: CustomModel, filters: ListFilter[]): Promise<string[]> {
      const crm = crmFilterIds(model, filters)
      const fieldFilters = filters.flatMap((f) => (f.kind === "field" ? [f.value] : []))
      const ids = await custom.api.customFilter(model, fieldFilters)
      return crm ? ids.filter((x) => crm.has(x)) : ids
    },
  }

  return {
    api,
    settleStatus,
    sortedTagIds,
    recordChanges,
    recordCustomChanges,
    applyFirstInvoice,
    checkProjectContacts,
    dropProjectContact,
    /** Ereigniszeit an einem Dokument merken (`issued:<id>`, `offerCreated:<id>` …). */
    stamp: (key: string) => void stamps.set(key, tick()),
    after,
    /** Notiz-Verknüpfungen auf ein gelöschtes Projekt entfernen. */
    dropProjectLinks: (projectId: string) => {
      for (const n of notes.values()) n.links = n.links.filter((l) => !(l.entity === "project" && l.entityId === projectId))
    },
    noteIds: () => [...notes.values()].filter((n) => !n.deleted).map((n) => n.id),
    savedViewUsage: (fieldId: string) =>
      [...views.values()].filter((v) => v.columns.includes(fieldId) || v.filters.some((f) => f.kind === "field" && f.value.fieldId === fieldId)).length,
  }
}

export type CrmStore = ReturnType<typeof createCrmStore>
