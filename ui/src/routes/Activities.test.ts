import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { ActivityInput } from "../lib/api/generated/ActivityInput"
import { emptyCustomer } from "../lib/people"
import { todayIso } from "../lib/format"

type Api = ReturnType<typeof createFakeApi>

const today = todayIso()
const shift = (days: number) => {
  const d = new Date(`${today}T00:00:00Z`)
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}

/** Fake mit „jetzt“ = heute 09:00, damit die vorbelegten Daten der Oberfläche passen. */
const fake = () => createFakeApi({ today })

async function typeId(api: Api, key: string) {
  return (await api.activityTypesList()).find((t) => t.systemKey === key)!.id
}

async function plan(api: Api, input: Partial<ActivityInput>) {
  return api.activitiesCreate({ typeId: await typeId(api, "call"), subject: "", description: "", dueDate: today, done: false, links: [], ...input })
}

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

const table = () => screen.findByRole("table", { name: "Aktivitäten" })
const subjects = async () => within(await table()).queryAllByRole("button", { name: /^Aktivität / }).map((b) => b.textContent?.trim())

test("CRM menu has Aktivitäten", async () => {
  start("#/activities", fake())
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "CRM" }))
  expect(await screen.findByRole("link", { name: "Aktivitäten" })).toHaveAttribute("href", "#/activities")
})

test("old note links open the activities", async () => {
  start("#/notes/abc", fake())
  expect(await screen.findByRole("heading", { name: "Aktivitäten" })).toBeInTheDocument()
  expect(await table()).toBeInTheDocument()
})

test("list opens on Heute and switches buckets", async () => {
  const api = fake()
  await plan(api, { subject: "Rückruf Müller", dueTime: "15:00" })
  await plan(api, { subject: "Angebot nachfassen", dueDate: shift(3) })
  await plan(api, { subject: "Alt", dueDate: shift(-2) })
  await plan(api, { subject: "Erledigt schon", done: true })
  start("#/activities", api)
  const user = userEvent.setup()
  expect(await screen.findByRole("radio", { name: "Heute" })).toBeChecked()
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Rückruf Müller"]))
  await user.click(screen.getByRole("radio", { name: "Diese Woche" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Rückruf Müller", "Angebot nachfassen"]))
  await user.click(screen.getByRole("radio", { name: "Überfällig" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Alt"]))
  const row = within(await table()).getByRole("button", { name: "Aktivität Alt" }).closest("tr")!
  expect(row.querySelector("[data-overdue]")).not.toBeNull()
  await user.click(screen.getByRole("radio", { name: "Geplant" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Alt", "Rückruf Müller", "Angebot nachfassen"]))
  await user.click(screen.getByRole("radio", { name: "Erledigt" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Erledigt schon"]))
})

test("list falls back to Überfällig when nothing is due today", async () => {
  const api = fake()
  await plan(api, { subject: "Liegengeblieben", dueDate: shift(-1) })
  start("#/activities", api)
  expect(await screen.findByRole("radio", { name: "Überfällig" })).toBeChecked()
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Liegengeblieben"]))
})

test("type filter and search narrow the list", async () => {
  const api = fake()
  await plan(api, { subject: "Rückruf Müller" })
  await plan(api, { subject: "Termin vor Ort", typeId: await typeId(api, "meeting") })
  start("#/activities", api)
  const user = userEvent.setup()
  await vi.waitFor(async () => expect(await subjects()).toHaveLength(2))
  await user.click(screen.getByRole("button", { name: "Typ filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Termin" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Termin vor Ort"]))
  await user.keyboard("{Escape}")
  await user.click(screen.getByRole("button", { name: "Typ filtern (1)" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Termin" }))
  await user.keyboard("{Escape}")
  await user.type(screen.getByRole("searchbox", { name: "Aktivitäten suchen" }), "müller")
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Rückruf Müller"]))
})

test("checking off removes the row, offers a follow-up and updates the badge", async () => {
  const api = fake()
  const acme = await api.customersCreate({ ...emptyCustomer("company"), companyName: "ACME GmbH" })
  await plan(api, { subject: "Rückruf Müller", links: [{ entity: "customer", entityId: acme.id }], dueDate: shift(-1) })
  start("#/activities", api)
  const user = userEvent.setup()
  const crm = await screen.findByRole("button", { name: /^CRM/ })
  await vi.waitFor(() => expect(crm.querySelector("[data-overdue-badge]")).toHaveTextContent("1"))
  const list = await table()
  await vi.waitFor(() => expect(within(list).getByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`))
  await user.click(within(list).getByRole("checkbox", { name: "Rückruf Müller erledigt" }))
  await vi.waitFor(async () => expect(await subjects()).toEqual([]))
  expect((await api.activitiesList({ bucket: "done" })).map((a) => a.subject)).toEqual(["Rückruf Müller"])
  await vi.waitFor(() => expect(crm.querySelector("[data-overdue-badge]")).toBeNull())
  expect(await screen.findByText("Folgeaktivität planen?")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Folgeaktivität planen" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Aktivität" })
  expect(within(dialog).getByRole("list", { name: "Verknüpfungen" })).toHaveTextContent("ACME GmbH")
})

test("badge counts overdue activities on CRM and the Aktivitäten entry", async () => {
  const api = fake()
  await plan(api, { subject: "A", dueDate: shift(-1) })
  await plan(api, { subject: "B", dueDate: shift(-3) })
  await plan(api, { subject: "C", dueDate: shift(1) })
  start("#/invoices", api)
  const user = userEvent.setup()
  const crm = await screen.findByRole("button", { name: /^CRM/ })
  await vi.waitFor(() => expect(crm.querySelector("[data-overdue-badge]")).toHaveTextContent("2"))
  await user.click(crm)
  expect(await screen.findByRole("link", { name: "Aktivitäten, 2 überfällig" })).toHaveAttribute("href", "#/activities")
})

test("dialog creates an activity with type, time, duration and reminder", async () => {
  const api = fake()
  const acme = await api.customersCreate({ ...emptyCustomer("company"), companyName: "ACME GmbH" })
  start("#/activities", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neue Aktivität" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Aktivität" })
  const types = within(dialog).getByRole("radiogroup", { name: "Typ" })
  expect(within(types).queryByRole("radio", { name: "Notiz" })).toBeNull()
  await user.click(within(types).getByRole("radio", { name: "Termin" }))
  await user.type(within(dialog).getByRole("textbox", { name: "Betreff" }), "Workshop")
  await user.click(within(dialog).getByRole("combobox", { name: "Erinnerung" }))
  await user.click(await screen.findByRole("option", { name: "15 Min. vorher" }))
  await user.click(within(dialog).getByRole("combobox", { name: "Dauer" }))
  await user.click(await screen.findByRole("option", { name: "1 Std." }))
  await user.type(within(dialog).getByRole("textbox", { name: "Beschreibung" }), "Agenda folgt")
  await user.click(within(dialog).getByRole("combobox", { name: "Verknüpfung hinzufügen" }))
  await user.click(await screen.findByRole("option", { name: "ACME GmbH" }))
  expect(within(dialog).getByRole("list", { name: "Verknüpfungen" })).toHaveTextContent("ACME GmbH")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Neue Aktivität" })).not.toBeInTheDocument())
  const [a] = await api.activitiesList({})
  expect(a).toMatchObject({
    typeId: await typeId(api, "meeting"), subject: "Workshop", description: "Agenda folgt", dueDate: today,
    durationMinutes: 60, remindOffsetMinutes: 15, links: [{ entity: "customer", entityId: acme.id }], doneAt: null,
  })
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Workshop"]))
})

test("dialog edits an activity and changes its reminder", async () => {
  const api = fake()
  const a = await plan(api, { subject: "Rückruf", remindOffsetMinutes: 0 })
  start("#/activities", api)
  const user = userEvent.setup()
  await user.click(await within(await table()).findByRole("button", { name: "Aktivität Rückruf" }))
  const dialog = await screen.findByRole("dialog", { name: "Aktivität bearbeiten" })
  expect(within(dialog).getByRole("textbox", { name: "Betreff" })).toHaveValue("Rückruf")
  expect(within(dialog).getByRole("radio", { name: "Anruf" })).toBeChecked()
  const reminder = within(dialog).getByRole("combobox", { name: "Erinnerung" })
  expect(reminder).toHaveTextContent("Zur Fälligkeit")
  await user.click(reminder)
  await user.click(await screen.findByRole("option", { name: "1 Tag vorher" }))
  const subject = within(dialog).getByRole("textbox", { name: "Betreff" })
  await user.clear(subject)
  await user.type(subject, "Rückruf Müller")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect(await api.activitiesGet(a.id)).toMatchObject({ subject: "Rückruf Müller", remindOffsetMinutes: 1440 }))
  await user.click(await within(await table()).findByRole("button", { name: "Aktivität Rückruf Müller" }))
  const again = await screen.findByRole("dialog", { name: "Aktivität bearbeiten" })
  await user.click(within(again).getByRole("combobox", { name: "Erinnerung" }))
  await user.click(await screen.findByRole("option", { name: "Keine" }))
  await user.click(within(again).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.activitiesGet(a.id)).remindOffsetMinutes).toBeNull())
})

test("dialog shows errors at the field and deletes after confirming", async () => {
  const api = fake()
  const a = await plan(api, { subject: "Rückruf" })
  const update = api.activitiesUpdate
  api.activitiesUpdate = async () => {
    const { ApiError } = await import("../lib/api/client")
    throw new ApiError({ code: "validation", message: "Eingaben ungültig", issues: [{ field: "dueTime", message: "Uhrzeit im Format HH:MM angeben" }] })
  }
  start("#/activities", api)
  const user = userEvent.setup()
  await user.click(await within(await table()).findByRole("button", { name: "Aktivität Rückruf" }))
  const dialog = await screen.findByRole("dialog", { name: "Aktivität bearbeiten" })
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  expect(await within(dialog).findByText("Uhrzeit im Format HH:MM angeben")).toBeInTheDocument()
  api.activitiesUpdate = update
  await user.click(within(dialog).getByRole("button", { name: "Löschen" }))
  await user.click(await screen.findByRole("button", { name: "Endgültig löschen" }))
  await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Aktivität bearbeiten" })).not.toBeInTheDocument())
  await expect(api.activitiesGet(a.id)).rejects.toThrow()
})

test("list falls back to Heute when the counts fail", async () => {
  const api = fake()
  await plan(api, { subject: "Rückruf Müller", dueTime: "15:00" })
  api.activitiesCounts = async () => {
    throw new Error("weg")
  }
  start("#/activities", api)
  expect(await screen.findByRole("radio", { name: "Heute" })).toBeChecked()
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Rückruf Müller"]))
})

test("list reloads every minute with the badge", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  try {
    const api = fake()
    start("#/activities", api)
    await vi.waitFor(async () => expect(await subjects()).toEqual([]))
    // Von außen angelegt (ohne `center.changed`), z. B. in einem anderen Fenster.
    await plan(api, { subject: "Neu von außen", dueTime: "15:00" })
    await vi.advanceTimersByTimeAsync(60_000)
    await vi.waitFor(async () => expect(await subjects()).toEqual(["Neu von außen"]))
  } finally {
    vi.useRealTimers()
  }
})

test("an older response for another type filter does not overwrite the newer one", async () => {
  const api = fake()
  await plan(api, { subject: "Anruf heute", dueTime: "15:00" })
  await plan(api, { subject: "Mail heute", dueTime: "16:00", typeId: await typeId(api, "email") })
  start("#/activities", api)
  const user = userEvent.setup()
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Anruf heute", "Mail heute"]))
  const list = api.activitiesList.bind(api)
  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  api.activitiesList = async (filter) => {
    const result = await list(filter)
    if (filter.typeIds?.length) await gate
    return result
  }
  await user.click(screen.getByRole("button", { name: /^Typ filtern/ }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Anruf" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Anruf" }))
  await user.keyboard("{Escape}")
  await vi.waitFor(async () => expect(await subjects()).toEqual(["Anruf heute", "Mail heute"]))
  release()
  await new Promise((r) => setTimeout(r, 20))
  expect(await subjects()).toEqual(["Anruf heute", "Mail heute"])
})

test("CRM badge has a text alternative", async () => {
  const api = fake()
  await plan(api, { subject: "A", dueDate: shift(-1) })
  start("#/invoices", api)
  expect(await screen.findByRole("button", { name: "CRM, 1 überfällig" })).toBeInTheDocument()
})
