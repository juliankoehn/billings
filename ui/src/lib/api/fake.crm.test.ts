import { describe, expect, it } from "vitest"
import { createFakeApi } from "./fake"
import type { CustomerInput } from "./generated/CustomerInput"
import type { ProjectInput } from "./generated/ProjectInput"

const company = (name: string, over: Partial<CustomerInput> = {}): CustomerInput => ({
  customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin",
  country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null,
  paymentMethodIds: null, eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "",
  position: "", phone: "", mobile: "", ...over,
})
const person = (first: string, last: string, companyId: string | null, over: Partial<CustomerInput> = {}) =>
  company("", { kind: "person", firstName: first, lastName: last, companyId, ...over })

/** Aktivität mit Typ „Anruf“ (Vorgabe) zum Datum `dueDate`. */
async function activity(api: ReturnType<typeof createFakeApi>, subject: string, over: Record<string, unknown> = {}) {
  const call = (await api.activityTypesList()).find((t) => t.systemKey === "call")!
  return api.activitiesCreate({ typeId: call.id, subject, description: "", dueDate: "2026-12-01", done: false, links: [], ...over })
}

const project = (customerId: string, over: Partial<ProjectInput> = {}): ProjectInput => ({
  customerId, name: "Relaunch", number: "", status: "active", notes: "", budgetAmount: null, budgetHours: null,
  billingIncrementMinutes: 15, billable: true, startDate: null, endDate: null, color: "", includeTimeReport: false,
  rates: [], ...over,
})

async function issued(api: ReturnType<typeof createFakeApi>, customerId: string) {
  const draft = await api.invoicesCreateDraft(customerId)
  await api.invoicesUpdateDraft(draft.id, {
    ...draft, customerId, lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100.00", taxRate: "19", timeEntryIds: [], offerLineId: null }],
  } as never)
  return api.invoicesIssue(draft.id)
}

describe("fake crm statuses", () => {
  it("has default statuses per model and gives new records the first one", async () => {
    const api = createFakeApi()
    const statuses = await api.crmStatuses("company")
    expect(statuses.map((s) => [s.label, s.color, s.position, s.archived])).toEqual([
      ["Lead", "gray", 1, false], ["Interessent", "blue", 2, false], ["Kunde", "green", 3, false], ["Inaktiv", "red", 4, false],
    ])
    const people = await api.crmStatuses("person")
    expect(people.map((s) => s.label)).toEqual(["Lead", "Interessent", "Kunde", "Inaktiv"])
    expect(people[0].id).not.toBe(statuses[0].id)
    const acme = await api.customersCreate(company("ACME"))
    expect(acme.statusId).toBe(statuses[0].id)
    const kunde = statuses[2]
    expect(await api.crmStatusAfterFirstInvoice("company")).toBe(kunde.id)
    expect((await api.settingsGet()).statusAfterFirstInvoiceCompany).toBe(kunde.id)
  })

  it("rejects statuses of another model or archived ones, keeps an archived current one", async () => {
    const api = createFakeApi()
    const [lead, interested] = await api.crmStatuses("company")
    const personLead = (await api.crmStatuses("person"))[0]
    await expect(api.customersCreate(company("ACME", { statusId: personLead.id }))).rejects.toMatchObject({
      issues: [{ field: "statusId", message: "Status ist nicht wählbar" }],
    })
    const acme = await api.customersCreate(company("ACME", { statusId: interested.id }))
    expect(acme.statusId).toBe(interested.id)
    await api.crmStatusArchive(interested.id)
    const again = await api.customersUpdate(acme.id, company("ACME AG", { customerNumber: acme.customerNumber, statusId: interested.id }))
    expect(again.statusId).toBe(interested.id)
    await expect(api.customersCreate(company("Other", { statusId: interested.id }))).rejects.toMatchObject({ code: "validation" })
    expect((await api.customersCreate(company("Third"))).statusId).toBe(lead.id)
  })

  it("renames, reorders, archives and refuses deleting a used status", async () => {
    const api = createFakeApi()
    const [lead, interested, kunde, inactive] = await api.crmStatuses("company")
    await expect(api.crmStatusUpdate(lead.id, "kunde", "teal")).rejects.toMatchObject({ issues: [{ field: "label", message: "Status gibt es bereits" }] })
    expect(await api.crmStatusUpdate(lead.id, "Neu", "teal")).toMatchObject({ label: "Neu", color: "teal" })
    await expect(api.crmStatusesReorder("company", [lead.id])).rejects.toMatchObject({ code: "validation" })
    await api.crmStatusesReorder("company", [interested.id, lead.id, kunde.id, inactive.id])
    expect((await api.crmStatuses("company")).map((s) => [s.label, s.position])).toEqual([["Interessent", 1], ["Neu", 2], ["Kunde", 3], ["Inaktiv", 4]])
    await api.customersCreate(company("ACME"))
    await expect(api.crmStatusDelete(interested.id)).rejects.toMatchObject({
      message: "Status „Interessent“ wird noch von 1 Datensätzen verwendet – erst umstellen oder archivieren",
    })
    await api.crmStatusDelete(kunde.id)
    expect(await api.crmStatusAfterFirstInvoice("company")).toBeNull()
    const extra = await api.crmStatusCreate("company", "Partner", "purple")
    expect(extra.position).toBe(5)
    expect((await api.crmStatusArchive(extra.id)).archived).toBe(true)
    expect((await api.crmStatusUnarchive(extra.id)).archived).toBe(false)
  })

  it("keeps at least one selectable status", async () => {
    const api = createFakeApi()
    const all = await api.crmStatuses("person")
    for (const s of all.slice(1)) await api.crmStatusArchive(s.id)
    await expect(api.crmStatusArchive(all[0].id)).rejects.toMatchObject({ message: "Mindestens ein Status muss wählbar bleiben" })
  })

  it("moves the recipient to the status after the first invoice, but never backwards", async () => {
    const api = createFakeApi()
    const [, , kunde, inactive] = await api.crmStatuses("company")
    const acme = await api.customersCreate(company("ACME"))
    const sleepy = await api.customersCreate(company("Sleepy", { statusId: inactive.id }))
    await issued(api, acme.id)
    await issued(api, sleepy.id)
    expect((await api.customersGet(acme.id)).statusId).toBe(kunde.id)
    expect((await api.customersGet(sleepy.id)).statusId).toBe(inactive.id)
    expect((await api.customersChanges(acme.id))[0]).toMatchObject({ field: "status", oldValue: "Lead", newValue: "Kunde", source: "system" })
    await api.crmStatusSetAfterFirstInvoice("company", null)
    const other = await api.customersCreate(company("Other"))
    await issued(api, other.id)
    expect((await api.customersGet(other.id)).statusId).not.toBe(kunde.id)
    await expect(api.crmStatusSetAfterFirstInvoice("company", (await api.crmStatuses("person"))[0].id)).rejects.toMatchObject({ code: "validation" })
  })
})

describe("fake crm tags and change log", () => {
  it("manages tags and logs created, field, status and tag changes", async () => {
    const api = createFakeApi()
    const vip = await api.tagCreate("VIP", "purple")
    const b2b = await api.tagCreate(" B2B ", "blue")
    await expect(api.tagCreate("vip", "red")).rejects.toMatchObject({ issues: [{ field: "label", message: "Tag gibt es bereits" }] })
    expect((await api.tagsList()).map((t) => t.label)).toEqual(["B2B", "VIP"])
    const [, interested] = await api.crmStatuses("company")
    const acme = await api.customersCreate(company("ACME"))
    await api.customersUpdate(acme.id, company("ACME GmbH", { customerNumber: acme.customerNumber, city: "Köln", statusId: interested.id }))
    const tagged = await api.customersSetTags(acme.id, [vip.id, b2b.id])
    expect(tagged.tagIds).toEqual([b2b.id, vip.id])
    await api.tagArchive(vip.id)
    await expect(api.customersSetTags((await api.customersCreate(company("X"))).id, [vip.id])).rejects.toMatchObject({
      issues: [{ field: "tagIds", message: "Tag „VIP“ ist archiviert" }],
    })
    expect((await api.customersSetTags(acme.id, [vip.id])).tagIds).toEqual([vip.id])
    const log = (await api.customersChanges(acme.id)).map((c) => [c.field, c.oldValue, c.newValue, c.source])
    expect(log).toEqual([
      ["tags", "B2B, VIP", "VIP", "manual"],
      ["tags", "", "B2B, VIP", "manual"],
      ["status", "Lead", "Interessent", "manual"],
      ["city", "Berlin", "Köln", "manual"],
      ["companyName", "ACME", "ACME GmbH", "manual"],
      ["created", "", "ACME", "manual"],
    ])
    expect((await api.tagUpdate(b2b.id, "Geschäftskunde", "green")).label).toBe("Geschäftskunde")
  })

  it("sets only the status and logs it", async () => {
    const api = createFakeApi()
    const [, interested] = await api.crmStatuses("company")
    const [personLead] = await api.crmStatuses("person")
    const acme = await api.customersCreate(company("ACME"))
    await api.customersUpdate(acme.id, company("ACME", { customerNumber: acme.customerNumber, city: "Köln" }))
    const after = await api.customersSetStatus(acme.id, interested.id)
    expect(after).toMatchObject({ statusId: interested.id, city: "Köln" })
    await api.customersSetStatus(acme.id, interested.id)
    const log = (await api.customersChanges(acme.id)).map((c) => [c.field, c.oldValue, c.newValue, c.source])
    expect(log.slice(0, 2)).toEqual([
      ["status", "Lead", "Interessent", "manual"],
      ["city", "Berlin", "Köln", "manual"],
    ])
    await expect(api.customersSetStatus(acme.id, personLead.id)).rejects.toMatchObject({ code: "validation" })
    await expect(api.customersSetStatus("nope", interested.id)).rejects.toMatchObject({ code: "notFound" })
  })

  it("equal timestamps survive paging with the cursor", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    for (const t of ["a", "b", "c", "d", "e"])
      await activity(api, t, { done: true, doneAt: "2020-01-01T12:00:00Z", links: [{ entity: "customer", entityId: acme.id }] })
    const all = (await api.timelineForCustomer(acme.id, false)).entries
    const paged = []
    let cursor: string | null | undefined
    do {
      const p = await api.timelineForCustomer(acme.id, false, 2, cursor)
      paged.push(...p.entries)
      cursor = p.nextCursor
    } while (cursor)
    expect(paged).toEqual(all)
  })

  it("filters customers by status and tags", async () => {
    const api = createFakeApi()
    const [lead, interested] = await api.crmStatuses("company")
    const vip = await api.tagCreate("VIP", "purple")
    const a = await api.customersCreate(company("A"))
    const b = await api.customersCreate(company("B", { statusId: interested.id }))
    await api.customersSetTags(b.id, [vip.id])
    const names = async (f: { statusIds?: string[]; tagIds?: string[] }) =>
      (await api.customersListFiltered({ billableOnly: false, ...f })).map((c) => c.companyName)
    expect(await names({ statusIds: [lead.id] })).toEqual(["A"])
    expect(await names({ tagIds: [vip.id] })).toEqual(["B"])
    expect(await names({ statusIds: [], tagIds: [] })).toEqual(["A", "B"])
    expect(await api.customListFilter("company", [{ kind: "status", value: [interested.id] }])).toEqual([b.id])
    expect(await api.customListFilter("company", [{ kind: "tags", value: [vip.id] }, { kind: "status", value: [lead.id] }])).toEqual([])
    await expect(api.customListFilter("article", [{ kind: "tags", value: [vip.id] }])).rejects.toMatchObject({ code: "validation" })
    expect(a.id).toBeTruthy()
  })
})

describe("fake activities and timeline", () => {
  it("has the default types; Notiz is archived without migrated notes", async () => {
    const api = createFakeApi()
    const types = await api.activityTypesList()
    expect(types.map((t) => [t.name, t.icon, t.color, t.archived])).toEqual([
      ["Anruf", "phone", "blue", false],
      ["Termin", "calendar", "purple", false],
      ["Aufgabe", "check-square", "green", false],
      ["E-Mail", "mail", "teal", false],
      ["Frist", "flag", "red", false],
      ["Notiz", "sticky-note", "yellow", true],
    ])
    await expect(api.activityTypeCreate({ name: "anruf", icon: "x", color: "blue" })).rejects.toMatchObject({ issues: [{ field: "name" }] })
    const own = await api.activityTypeCreate({ name: "Besuch", icon: "car", color: "gray" })
    await api.activityTypesReorder([own.id, ...types.map((t) => t.id)])
    expect((await api.activityTypesList())[0].id).toBe(own.id)
    await activity(api, "x", { typeId: own.id })
    await expect(api.activityTypeDelete(own.id)).rejects.toMatchObject({ code: "validation" })
    expect(await api.activityTypeArchive(own.id)).toMatchObject({ archived: true })
  })

  it("validates, defaults the subject and soft-deletes", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    await expect(api.activitiesCreate({ subject: "", description: "", done: false, links: [] })).rejects.toMatchObject({
      issues: [{ field: "typeId" }, { field: "dueDate" }],
    })
    await expect(activity(api, "X", { dueTime: "9:00" })).rejects.toMatchObject({ issues: [{ field: "dueTime" }] })
    await expect(activity(api, "X", { links: [{ entity: "project", entityId: acme.id }] })).rejects.toMatchObject({
      issues: [{ field: "links", message: "Projekt nicht gefunden" }],
    })
    const a = await activity(api, "  ", { links: [{ entity: "customer", entityId: acme.id }, { entity: "customer", entityId: acme.id }] })
    expect(a).toMatchObject({ subject: "Anruf", dueTime: null, doneAt: null, links: [{ entity: "customer", entityId: acme.id }] })
    await api.activitiesDelete(a.id)
    await expect(api.activitiesGet(a.id)).rejects.toMatchObject({ code: "notFound" })
  })

  it("filters buckets against now, sorts, counts and reminds", async () => {
    const api = createFakeApi({ today: "2026-12-01", now: "2026-12-01T10:00" })
    const acme = await api.customersCreate(company("ACME"))
    const anna = await api.customersCreate(person("Anna", "Muster", acme.id))
    const late = await activity(api, "Gestern", { dueDate: "2026-11-30" })
    const early = await activity(api, "Heute früh", { dueTime: "08:00", remindOffsetMinutes: 15 })
    const later = await activity(api, "Heute später", { dueTime: "16:00", remindOffsetMinutes: 0, links: [{ entity: "customer", entityId: anna.id }] })
    const week = await activity(api, "Freitag", { dueDate: "2026-12-04" })
    const far = await activity(api, "Januar", { dueDate: "2027-01-10" })
    const done = await activity(api, "Erledigt", { done: true, doneAt: "2026-11-20T10:00:00Z" })
    const ids = async (bucket: "overdue" | "today" | "week" | "planned" | "done") => (await api.activitiesList({ bucket })).map((a) => a.id)
    expect(await ids("overdue")).toEqual([late.id, early.id])
    expect(await ids("today")).toEqual([early.id, later.id])
    expect(await ids("week")).toEqual([early.id, later.id, week.id])
    expect(await ids("planned")).toEqual([late.id, early.id, later.id, week.id, far.id])
    expect(await ids("done")).toEqual([done.id])
    expect(await api.activitiesCounts()).toEqual({ overdue: 2, today: 2 })
    expect((await api.activitiesFocus({ entity: "customer", entityId: acme.id })).map((a) => a.id)).toEqual([later.id])
    expect((await api.activitiesDueReminders()).reminders.map((a) => a.id)).toEqual([early.id])
    await api.activitiesMarkReminded(early.id)
    expect(await api.activitiesDueReminders()).toEqual({ reminders: [], skippedStale: 0 })
    const moved = await api.activitiesReschedule(early.id, "2026-12-02", null)
    expect(moved).toMatchObject({ dueDate: "2026-12-02", dueTime: null, remindedAt: null })
    const checked = await api.activitiesSetDone(late.id, true)
    expect(checked.doneAt).toEqual(expect.any(String))
    expect((await api.activitiesSetDone(late.id, false)).doneAt).toBeNull()
  })

  it("marks reminders older than 24 hours silently and counts them", async () => {
    const api = createFakeApi({ today: "2026-12-18", now: "2026-12-18T10:00" })
    const old = await activity(api, "Vor Tagen", { dueDate: "2026-12-15", dueTime: "10:00", remindOffsetMinutes: 0 })
    await activity(api, "Knapp zu alt", { dueDate: "2026-12-17", dueTime: "09:59", remindOffsetMinutes: 0 })
    const edge = await activity(api, "Genau 24 h", { dueDate: "2026-12-17", dueTime: "10:00", remindOffsetMinutes: 0 })
    const first = await api.activitiesDueReminders()
    expect(first.reminders.map((a) => a.id)).toEqual([edge.id])
    expect(first.skippedStale).toBe(2)
    expect((await api.activitiesGet(old.id)).remindedAt).not.toBeNull()
    expect(await api.activitiesDueReminders()).toMatchObject({ skippedStale: 0, reminders: [{ id: edge.id }] })
  })

  it("updates one customer field and reports issues under its key", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    expect(await api.customersUpdateField(acme.id, "email", "info@acme.de")).toMatchObject({ email: "info@acme.de", city: "Berlin" })
    expect(await api.customersUpdateField(acme.id, "address", { city: "Köln" })).toMatchObject({ street: "Hauptstraße 1", city: "Köln" })
    await expect(api.customersUpdateField(acme.id, "companyName", "")).rejects.toMatchObject({ issues: [{ field: "companyName" }] })
    expect((await api.customersChanges(acme.id))[0]).toMatchObject({ field: "city", newValue: "Köln", source: "manual" })
    const summary = await api.customersSummary(acme.id)
    expect(summary).toEqual({ revenueYear: "0.00", openAmount: "0.00", lastInvoice: null, openOffers: 0, openOffersAmount: "0.00" })
  })

  it("composes done activities, invoices, offers and changes, newest first", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    const anna = await api.customersCreate(person("Anna", "Muster", acme.id))
    const talk = await activity(api, "Erstgespräch", { done: true, links: [{ entity: "customer", entityId: anna.id }] })
    await activity(api, "Offen", { links: [{ entity: "customer", entityId: acme.id }] })
    const gone = await activity(api, "Weg", { done: true, links: [{ entity: "customer", entityId: acme.id }] })
    await api.activitiesDelete(gone.id)
    const inv = await issued(api, acme.id)
    await api.invoicesMarkPaid(inv.id, "2026-12-01")
    const second = await issued(api, acme.id)
    const storno = await api.invoicesCancel(second.id)
    const offer = await api.offersCreateDraft(acme.id)
    await api.offersUpdateDraft(offer.id, {
      ...offer, lines: [{ kind: "item", articleId: null, title: "Paket", description: "", quantity: "1", unitCode: "C62", unitPrice: "500.00", taxRate: "19", optional: false }],
    } as never)
    await api.offersFinalize(offer.id)
    await api.offersAccept(offer.id, [])

    const own = (await api.timelineForCustomer(acme.id, false)).entries
    const kinds = own.map((e) => e.kind)
    expect(kinds).not.toContain("activity")
    expect(kinds).toEqual(expect.arrayContaining(["invoiceIssued", "invoicePaid", "invoiceCancelled", "offerCreated", "offerAccepted", "change"]))
    expect(kinds.filter((k) => k === "invoiceIssued")).toHaveLength(2)
    const cancelled = own.find((e) => e.kind === "invoiceCancelled")!
    expect(cancelled).toMatchObject({ invoiceId: second.id, cancellationId: storno.id, cancellationNumber: storno.number })
    const ats = own.map((e) => e.at)
    expect([...ats].sort().reverse()).toEqual(ats)

    const all = (await api.timelineForCustomer(acme.id, true)).entries
    const n = all.find((e) => e.kind === "activity")!
    expect(n).toMatchObject({ activityId: talk.id, customerId: anna.id, subject: "Erstgespräch" })
    expect(all.some((e) => e.kind === "change" && e.customerId === anna.id)).toBe(true)

    const page = await api.timelineForCustomer(acme.id, true, 2)
    expect(page.entries).toEqual(all.slice(0, 2))
    expect(page.nextCursor).toEqual(expect.any(String))
    const next = await api.timelineForCustomer(acme.id, true, 50, page.nextCursor)
    expect(next.entries).toEqual(all.slice(2))
    expect(next.nextCursor).toBeNull()
  })

  it("shows documents to a contact person who is the attention", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    const anna = await api.customersCreate(person("Anna", "Muster", acme.id))
    const draft = await api.invoicesCreateDraft(acme.id)
    await api.invoicesUpdateDraft(draft.id, {
      ...draft, attentionId: anna.id,
      lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100.00", taxRate: "19", timeEntryIds: [], offerLineId: null }],
    } as never)
    await api.invoicesIssue(draft.id)
    const { entries } = await api.timelineForCustomer(anna.id, false)
    expect(entries.find((e) => e.kind === "invoiceIssued")).toMatchObject({ invoiceId: draft.id, customerId: anna.id })
  })
})

describe("fake saved views and project contacts", () => {
  it("saves, renames and deletes views with unique names per list", async () => {
    const api = createFakeApi()
    const [lead] = await api.crmStatuses("company")
    const personLead = (await api.crmStatuses("person"))[0]
    const v = await api.savedViewSave(null, { list: "customers", name: "Leads", columns: [], sort: null, filters: [{ kind: "status", value: [lead.id] }] })
    expect(v.position).toBe(1)
    await expect(api.savedViewSave(null, { list: "customers", name: "leads", columns: [], sort: null, filters: [] })).rejects.toMatchObject({
      issues: [{ field: "name", message: "Ansicht gibt es bereits" }],
    })
    await expect(api.savedViewSave(null, { list: "customers", name: "P", columns: [], sort: null, filters: [{ kind: "status", value: [personLead.id] }] })).rejects.toMatchObject({ code: "validation" })
    const w = await api.savedViewSave(null, { list: "contacts", name: "Leads", columns: [], sort: null, filters: [] })
    expect(w.position).toBe(1)
    expect((await api.savedViewRename(v.id, "Neue")).name).toBe("Neue")
    expect((await api.savedViewSave(v.id, { list: "customers", name: "Neue", columns: ["city"], sort: null, filters: [] })).columns).toEqual(["city"])
    await expect(api.savedViewSave(v.id, { list: "contacts", name: "X", columns: [], sort: null, filters: [] })).rejects.toMatchObject({ code: "validation" })
    await api.savedViewDelete(v.id)
    expect(await api.savedViews("customers")).toEqual([])
    expect((await api.savedViews("contacts")).map((x) => x.name)).toEqual(["Leads"])
  })

  it("validates project contacts and drops people who leave the company", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME"))
    const other = await api.customersCreate(company("Other"))
    const anna = await api.customersCreate(person("Anna", "Muster", acme.id))
    const bob = await api.customersCreate(person("Bob", "Bau", other.id))
    const solo = await api.customersCreate(person("Solo", "Selbst", null))
    await expect(api.projectsCreate(project(acme.id, { contacts: [{ personId: bob.id, role: "" }] }))).rejects.toMatchObject({
      issues: [{ field: "contacts", message: "Ansprechperson gehört nicht zur Firma des Projekts" }],
    })
    await expect(api.projectsCreate(project(solo.id, { contacts: [{ personId: anna.id, role: "" }] }))).rejects.toMatchObject({
      issues: [{ field: "contacts", message: "Ansprechpersonen gibt es nur bei Firmen als Empfänger" }],
    })
    await expect(api.projectsCreate(project(acme.id, { contacts: [{ personId: anna.id, role: "" }, { personId: anna.id, role: "" }] }))).rejects.toMatchObject({
      issues: [{ field: "contacts", message: "Ansprechperson ist doppelt" }],
    })
    const p = await api.projectsCreate(project(acme.id, { contacts: [{ personId: anna.id, role: " Technik " }] }))
    expect(p.contacts).toEqual([{ personId: anna.id, role: "Technik", position: 0 }])
    await api.customersUpdate(anna.id, person("Anna", "Muster", other.id))
    expect((await api.projectsGet(p.id)).contacts).toEqual([])
  })
})

describe("fake split data models", () => {
  it("keeps company and person fields apart and shows both under customer", async () => {
    const api = createFakeApi()
    const field = { key: null, fieldType: "text" as const, required: false, options: [], linkModel: null, showOnDocuments: false }
    const branch = await api.customFieldCreate("company", { ...field, label: "Branche" })
    const ext = await api.customFieldCreate("person", { ...field, label: "Branche" })
    expect(branch).toMatchObject({ model: "company", appliesTo: "company", key: "branche" })
    expect(ext).toMatchObject({ model: "person", appliesTo: "person", key: "branche" })
    expect((await api.customFields("company")).map((f) => f.id)).toEqual([branch.id])
    expect((await api.customFields("person")).map((f) => f.id)).toEqual([ext.id])
    expect((await api.customFields("customer")).map((f) => f.id).sort()).toEqual([branch.id, ext.id].sort())
    const acme = await api.customersCreate(company("ACME", { custom: { [branch.id]: { type: "text", value: "Bau" } } }))
    expect(await api.customValues("company", acme.id)).toEqual({ [branch.id]: { type: "text", value: "Bau" } })
    expect(await api.customValues("customer", acme.id)).toEqual({ [branch.id]: { type: "text", value: "Bau" } })
    expect((await api.customersChanges(acme.id)).map((c) => c.field)).toEqual(["created"])
    await api.customersUpdate(acme.id, company("ACME", { customerNumber: acme.customerNumber, custom: { [branch.id]: { type: "text", value: "Handel" } } }))
    expect((await api.customersChanges(acme.id))[0]).toMatchObject({ field: `custom:${branch.id}`, oldValue: "Bau", newValue: "Handel" })
  })
})
