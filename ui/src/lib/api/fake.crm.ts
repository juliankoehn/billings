import { companyIdsOf } from "../people"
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
import type { Activity } from "./generated/Activity"
import type { ActivityBucket } from "./generated/ActivityBucket"
import type { ActivityCounts } from "./generated/ActivityCounts"
import type { ActivityFilter } from "./generated/ActivityFilter"
import type { ActivityInput } from "./generated/ActivityInput"
import type { ActivityLink } from "./generated/ActivityLink"
import type { ActivityType } from "./generated/ActivityType"
import type { ActivityTypeInput } from "./generated/ActivityTypeInput"
import type { DueReminders } from "./generated/DueReminders"
import type { Offer } from "./generated/Offer"
import type { Project } from "./generated/Project"
import type { ProjectContactInput } from "./generated/ProjectContactInput"
import type { SavedView } from "./generated/SavedView"
import type { SavedViewInput } from "./generated/SavedViewInput"
import type { Settings } from "./generated/Settings"
import type { Tag } from "./generated/Tag"
import type { TimelineEntry } from "./generated/TimelineEntry"
import type { TimelinePage } from "./generated/TimelinePage"

// In-memory Nachbildung von Status, Tags, Protokoll, Aktivitäten, Zeitleiste und gespeicherten
// Ansichten des Core, nur für UI-Tests. Fehlertexte wie im Core.

/** Vorgabetypen wie Migration 014: Schlüssel, Name, Symbol, Farbe. */
export const DEFAULT_ACTIVITY_TYPES: [string, string, string, CrmColor][] = [
  ["call", "Anruf", "phone", "blue"],
  ["meeting", "Termin", "calendar", "purple"],
  ["task", "Aufgabe", "check-square", "green"],
  ["email", "E-Mail", "mail", "teal"],
  ["deadline", "Frist", "flag", "red"],
  ["note", "Notiz", "sticky-note", "yellow"],
]

export const DEFAULT_STATUSES: [string, CrmColor][] = [["Lead", "gray"], ["Interessent", "blue"], ["Kunde", "green"], ["Inaktiv", "red"]]
const LIST_MODEL: Record<string, CustomModel> = {
  customers: "company", contacts: "person", articles: "article", projects: "project", offers: "offer", invoices: "invoice", activities: "activity",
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
  /** Lokale Wanduhrzeit „jetzt“ (`YYYY-MM-DDTHH:MM`) für Fälligkeiten. */
  now: () => string
}

export function createCrmStore({ id, today, customers, deleted, invoices, offers, projects, custom, settings, now }: CrmDeps) {
  const statuses = new Map<string, CrmStatus & { order: number }>()
  const tags = new Map<string, Tag>()
  const changes: Change[] = []
  const activityTypes = new Map<string, ActivityType & { order: number }>()
  const activities = new Map<string, Activity & { deleted: boolean }>()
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
    ["otherCompanies", [...(c.mainCompanyDetails ? [c.mainCompanyDetails] : []), ...c.otherCompanies].map((l) => {
      const details = [l.position, l.email, l.phone].filter(Boolean).join(", ")
      const name = customers.get(l.companyId)?.companyName ?? ""
      return details ? `${name} (${details})` : name
    }).join(", ")],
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
      if (!p || p.kind !== "person" || deleted.has(p.id) || !companyIdsOf(p).includes(customerId))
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

  // --- Aktivitäten ---------------------------------------------------------------------
  const typesSorted = () => [...activityTypes.values()].sort((a, b) => a.position - b.position || a.order - b.order)
  const stripType = ({ order: _, ...t }: ActivityType & { order: number }): ActivityType => structuredClone(t)
  DEFAULT_ACTIVITY_TYPES.forEach(([key, name, icon, color], i) => {
    // Ohne übernommene Notizen ist „Notiz“ archiviert (wie Migration 014 auf leerer Datenbank).
    const t = { id: id(), name, icon, color, position: i + 1, archived: key === "note", systemKey: key, order: ++order }
    activityTypes.set(t.id, t)
  })
  const activityType = (typeId: string) => {
    const t = activityTypes.get(typeId)
    if (!t) throw notFound()
    return t
  }
  const cleanType = (input: ActivityTypeInput, except: string | null): ActivityTypeInput => {
    const name = input.name.trim()
    const icon = input.icon.trim()
    const issues: { field: string; message: string }[] = []
    if (!name) issues.push({ field: "name", message: "Name fehlt" })
    else if (typesSorted().some((t) => t.id !== except && fold(t.name) === fold(name))) issues.push({ field: "name", message: "Diesen Typ gibt es schon" })
    if (!icon) issues.push({ field: "icon", message: "Symbol fehlt" })
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
    return { name, icon, color: input.color }
  }
  const lastActive = (t: ActivityType) => !typesSorted().some((x) => x.id !== t.id && !x.archived)

  const targetLive = (l: ActivityLink) => (l.entity === "customer" ? live(l.entityId) : projects.has(l.entityId))
  const activity = (activityId: string) => {
    const a = activities.get(activityId)
    if (!a || a.deleted) throw notFound()
    return a
  }
  const viewActivity = (a: Activity & { deleted: boolean }): Activity => {
    const { deleted: _, ...rest } = a
    return structuredClone({ ...rest, custom: custom.snapshot("activity", a.id) })
  }
  const dueAt = (a: Pick<Activity, "dueDate" | "dueTime">) => `${a.dueDate}T${a.dueTime ?? "09:00"}`
  const plusDays = (date: string, days: number) => {
    const d = new Date(`${date}T00:00:00Z`)
    d.setUTCDate(d.getUTCDate() + days)
    return d.toISOString().slice(0, 10)
  }
  const inBucket = (a: Activity, bucket: ActivityBucket, at: string) => {
    const day = at.slice(0, 10)
    const open = a.doneAt === null
    switch (bucket) {
      case "overdue":
        return open && dueAt(a) < at
      case "today":
        return open && a.dueDate === day
      case "week":
        return open && a.dueDate >= day && a.dueDate <= plusDays(day, 6)
      case "planned":
        return open
      case "done":
        return !open
    }
  }
  const sortActivities = (list: Activity[]) =>
    list.sort((a, b) => {
      if (a.doneAt === null && b.doneAt === null) return dueAt(a).localeCompare(dueAt(b)) || a.createdAt.localeCompare(b.createdAt) || a.id.localeCompare(b.id)
      if (a.doneAt === null) return -1
      if (b.doneAt === null) return 1
      return b.doneAt.localeCompare(a.doneAt) || b.id.localeCompare(a.id)
    })
  const cleanTime = (t: string | null | undefined) => {
    const v = t?.trim()
    if (!v) return null
    const m = /^(\d{2}):(\d{2})$/.exec(v)
    if (!m || Number(m[1]) > 23 || Number(m[2]) > 59) throw invalid("dueTime", "Uhrzeit im Format HH:MM angeben")
    return v
  }
  /** Wie `validate` im Core: Pflichtfelder, Typ wählbar, Uhrzeit, Verknüpfungen. */
  const validateActivity = (input: ActivityInput, current: Activity | null) => {
    const issues: { field: string; message: string }[] = []
    if (!input.typeId) issues.push({ field: "typeId", message: "Typ fehlt" })
    if (!input.dueDate) issues.push({ field: "dueDate", message: "Fälligkeit fehlt" })
    let typeName = ""
    if (input.typeId) {
      const t = activityTypes.get(input.typeId)
      if (!t) issues.push({ field: "typeId", message: "Typ nicht gefunden" })
      else if (t.archived && current?.typeId !== t.id) issues.push({ field: "typeId", message: "Typ ist archiviert" })
      else typeName = t.name
    }
    let dueTime: string | null = null
    try {
      dueTime = cleanTime(input.dueTime)
    } catch (e) {
      issues.push(...(e as ApiError).issues)
    }
    const same = (a: ActivityLink, b: ActivityLink) => a.entity === b.entity && a.entityId === b.entityId
    const links: ActivityLink[] = []
    for (const l of input.links ?? []) {
      if (links.some((x) => same(x, l))) continue
      if (!current?.links.some((x) => same(x, l)) && !targetLive(l)) {
        issues.push({ field: "links", message: l.entity === "customer" ? "Firma oder Kontakt nicht gefunden" : "Projekt nicht gefunden" })
        continue
      }
      links.push({ entity: l.entity, entityId: l.entityId })
    }
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
    return { typeId: input.typeId!, subject: input.subject?.trim() || typeName, dueDate: input.dueDate!, dueTime, links }
  }
  /** Kunden-IDs einer Verknüpfung: Datensatz und – bei Firmen – ihre Kontakte. */
  const membersOf = (customerId: string) => [
    customerId,
    ...[...customers.values()].filter((c) => companyIdsOf(c).includes(customerId) && !deleted.has(c.id)).map((c) => c.id),
  ]
  const queryActivities = (filter: ActivityFilter) => {
    const q = filter.query?.trim() ? fold(filter.query.trim()) : null
    const ids = filter.entity ? (filter.entity.entity === "customer" ? membersOf(filter.entity.entityId) : [filter.entity.entityId]) : null
    return [...activities.values()]
      .filter((a) => !a.deleted)
      .filter((a) => !filter.typeIds?.length || filter.typeIds.includes(a.typeId))
      .filter((a) => !ids || a.links.some((l) => l.entity === filter.entity!.entity && ids.includes(l.entityId)))
      .filter((a) => !q || fold(a.subject).includes(q) || fold(a.description).includes(q))
      .map(viewActivity)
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
      members.push(...[...customers.values()].filter((c) => companyIdsOf(c).includes(customerId) && !deleted.has(c.id)).map((c) => c.id).sort())
    const out: TimelineEntry[] = []
    for (const a of activities.values()) {
      if (a.deleted || a.doneAt === null) continue
      const linked = members.filter((m) => a.links.some((l) => l.entity === "customer" && l.entityId === m))
      if (!linked.length) continue
      out.push({
        kind: "activity", at: a.doneAt, customerId: linked[0], activityId: a.id, typeId: a.typeId, subject: a.subject,
        description: a.description, dueDate: a.dueDate, dueTime: a.dueTime,
      })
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
      e.kind === "activity" ? e.activityId : e.kind === "change" ? e.changeId : "invoiceId" in e ? e.invoiceId : e.offerId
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
    async activitiesList(filter: ActivityFilter): Promise<Activity[]> {
      const at = now()
      return sortActivities(queryActivities(filter).filter((a) => !filter.bucket || inBucket(a, filter.bucket, at)))
    },
    async activitiesGet(activityId: string): Promise<Activity> {
      return viewActivity(activity(activityId))
    },
    async activitiesCreate(input: ActivityInput): Promise<Activity> {
      const v = validateActivity(input, null)
      const t = tick()
      const a = {
        id: id(), ...v, description: input.description ?? "", durationMinutes: input.durationMinutes ?? null,
        doneAt: input.done ? (input.doneAt ?? t) : null, remindOffsetMinutes: input.remindOffsetMinutes ?? null, remindedAt: null,
        custom: {}, createdAt: t, updatedAt: t, deleted: false,
      }
      custom.write("activity", a.id, input.custom, true)
      activities.set(a.id, a)
      return viewActivity(a)
    },
    async activitiesUpdate(activityId: string, input: ActivityInput): Promise<Activity> {
      const a = activity(activityId)
      const v = validateActivity(input, a)
      const remindOffsetMinutes = input.remindOffsetMinutes ?? null
      const keep = v.dueDate === a.dueDate && v.dueTime === a.dueTime && remindOffsetMinutes === a.remindOffsetMinutes
      custom.write("activity", a.id, input.custom, true)
      const t = tick()
      Object.assign(a, {
        ...v, description: input.description ?? "", durationMinutes: input.durationMinutes ?? null,
        doneAt: input.done ? (input.doneAt ?? a.doneAt ?? t) : null, remindOffsetMinutes, remindedAt: keep ? a.remindedAt : null, updatedAt: t,
      })
      return viewActivity(a)
    },
    async activitiesSetDone(activityId: string, done: boolean): Promise<Activity> {
      const a = activity(activityId)
      if ((a.doneAt !== null) !== done) Object.assign(a, { doneAt: done ? tick() : null, updatedAt: tick() })
      return viewActivity(a)
    },
    async activitiesReschedule(activityId: string, dueDate: string, dueTime: string | null): Promise<Activity> {
      const a = activity(activityId)
      const time = cleanTime(dueTime)
      if (a.dueDate !== dueDate || a.dueTime !== time) Object.assign(a, { dueDate, dueTime: time, remindedAt: null, updatedAt: tick() })
      return viewActivity(a)
    },
    async activitiesDelete(activityId: string): Promise<void> {
      activity(activityId).deleted = true
    },
    async activitiesCounts(): Promise<ActivityCounts> {
      const at = now()
      const open = queryActivities({}).filter((a) => a.doneAt === null)
      return { overdue: open.filter((a) => inBucket(a, "overdue", at)).length, today: open.filter((a) => inBucket(a, "today", at)).length }
    },
    async activitiesDueReminders(): Promise<DueReminders> {
      const at = Date.parse(`${now()}:00Z`)
      const staleBefore = at - 24 * 3_600_000
      const pending = [...activities.values()].filter(
        (a) => !a.deleted && a.doneAt === null && a.remindedAt === null && a.remindOffsetMinutes !== null,
      )
      const remindAt = (a: Activity) => Date.parse(`${dueAt(a)}:00Z`) - (a.remindOffsetMinutes ?? 0) * 60_000
      const stale = pending.filter((a) => remindAt(a) < staleBefore)
      for (const a of stale) a.remindedAt = tick()
      const due = pending.filter((a) => remindAt(a) >= staleBefore && remindAt(a) <= at)
      return { reminders: sortActivities(due.map(viewActivity)), skippedStale: stale.length }
    },
    async activitiesMarkReminded(activityId: string): Promise<void> {
      activity(activityId).remindedAt = tick()
    },
    async activitiesFocus(entity: ActivityLink): Promise<Activity[]> {
      return api.activitiesList({ bucket: "planned", entity })
    },
    async activityTypesList(): Promise<ActivityType[]> {
      return typesSorted().map(stripType)
    },
    async activityTypeCreate(input: ActivityTypeInput): Promise<ActivityType> {
      const clean = cleanType(input, null)
      const position = Math.max(0, ...typesSorted().map((t) => t.position)) + 1
      const t = { id: id(), ...clean, position, archived: false, systemKey: null, order: ++order }
      activityTypes.set(t.id, t)
      return stripType(t)
    },
    async activityTypeUpdate(typeId: string, input: ActivityTypeInput): Promise<ActivityType> {
      const t = activityType(typeId)
      Object.assign(t, cleanType(input, typeId))
      return stripType(t)
    },
    async activityTypesReorder(ids: string[]): Promise<void> {
      const current = typesSorted().map((t) => t.id)
      if (ids.length !== current.length || new Set(ids).size !== ids.length || !current.every((x) => ids.includes(x)))
        throw invalid("ids", "Die Reihenfolge muss alle Typen genau einmal enthalten")
      ids.forEach((x, i) => (activityType(x).position = i + 1))
    },
    async activityTypeArchive(typeId: string): Promise<ActivityType> {
      const t = activityType(typeId)
      if (t.archived) return stripType(t)
      if (lastActive(t)) throw invalid("id", "Mindestens ein Typ muss wählbar bleiben")
      t.archived = true
      return stripType(t)
    },
    async activityTypeRestore(typeId: string): Promise<ActivityType> {
      const t = activityType(typeId)
      t.archived = false
      return stripType(t)
    },
    async activityTypeDelete(typeId: string): Promise<void> {
      const t = activityType(typeId)
      if ([...activities.values()].some((a) => a.typeId === typeId)) throw invalid("id", "Typ wird verwendet – archivieren statt löschen")
      if (!t.archived && lastActive(t)) throw invalid("id", "Mindestens ein Typ muss wählbar bleiben")
      activityTypes.delete(typeId)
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
    /** Aktivitäts-Verknüpfungen auf ein gelöschtes Projekt entfernen. */
    dropProjectLinks: (projectId: string) => {
      for (const a of activities.values()) a.links = a.links.filter((l) => !(l.entity === "project" && l.entityId === projectId))
    },
    activityIds: () => [...activities.values()].filter((a) => !a.deleted).map((a) => a.id),
    savedViewUsage: (fieldId: string) =>
      [...views.values()].filter((v) => v.columns.includes(fieldId) || v.filters.some((f) => f.kind === "field" && f.value.fieldId === fieldId)).length,
  }
}

export type CrmStore = ReturnType<typeof createCrmStore>
