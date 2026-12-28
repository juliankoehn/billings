import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { ActivityInput } from "../lib/api/generated/ActivityInput"
import type { Contact } from "../lib/api/generated/Contact"
import { todayIso } from "../lib/format"
import { emptyCustomer } from "../lib/people"

type Api = ReturnType<typeof createFakeApi>

const today = todayIso()
const shift = (days: number) => {
  const d = new Date(`${today}T00:00:00Z`)
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}
const fake = (seed: Parameters<typeof createFakeApi>[0] = {}) => createFakeApi({ today, ...seed })

async function acmeOf(api: Api) {
  return api.customersCreate({ ...emptyCustomer("company"), companyName: "ACME GmbH", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin", email: "info@acme.example" })
}

async function plan(api: Api, input: Partial<ActivityInput>) {
  const call = (await api.activityTypesList()).find((t) => t.systemKey === "call")!
  return api.activitiesCreate({ typeId: call.id, subject: "", description: "", dueDate: today, done: false, links: [], ...input })
}

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

const details = () => screen.findByRole("region", { name: "Details" })
const focus = () => screen.findByRole("list", { name: "Fokus" })
const history = () => screen.findByRole("list", { name: "Verlauf" })
const entries = async () => within(await history()).queryAllByRole("listitem")

beforeEach(() => localStorage.clear())

test("inline edit saves with Enter and with blur, only the edited field", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const card = await details()
  await user.click(await within(card).findByRole("button", { name: /^E-Mail: .*, bearbeiten$/ }))
  const email = within(card).getByRole("textbox", { name: "E-Mail" })
  expect(email).toHaveFocus()
  await user.clear(email)
  await user.type(email, "kontakt@acme.example{Enter}")
  await vi.waitFor(() => expect(api.calls.customersUpdateField).toEqual([[acme.id, "email", "kontakt@acme.example"]]))
  expect(await within(card).findByRole("button", { name: "E-Mail: kontakt@acme.example, bearbeiten" })).toBeInTheDocument()

  await user.click(within(card).getByRole("button", { name: /^Telefon: .*, bearbeiten$/ }))
  await user.type(within(card).getByRole("textbox", { name: "Telefon" }), "030 1234")
  await user.click(document.body)
  await vi.waitFor(() => expect(api.calls.customersUpdateField.at(-1)).toEqual([acme.id, "phone", "030 1234"]))
  expect((await api.customersGet(acme.id)).phone).toBe("030 1234")
})

test("inline edit: Esc discards, unchanged value sends nothing", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const card = await details()
  await user.click(await within(card).findByRole("button", { name: /^E-Mail: .*, bearbeiten$/ }))
  await user.type(within(card).getByRole("textbox", { name: "E-Mail" }), "xyz{Escape}")
  expect(within(card).queryByRole("textbox", { name: "E-Mail" })).toBeNull()
  expect(within(card).getByRole("button", { name: /^E-Mail: .*, bearbeiten$/ })).toHaveTextContent("info@acme.example")
  await user.click(within(card).getByRole("button", { name: /^E-Mail: .*, bearbeiten$/ }))
  await user.keyboard("{Enter}")
  expect(api.calls.customersUpdateField ?? []).toEqual([])
})

test("inline edit shows the error at the field and keeps the input", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const card = await details()
  await user.click(await within(card).findByRole("button", { name: /^Zahlungsziel: .*, bearbeiten$/ }))
  await user.type(within(card).getByRole("textbox", { name: "Zahlungsziel" }), "viel{Enter}")
  expect(await within(card).findByText("Zahlungsziel muss eine Zahl sein")).toBeInTheDocument()
  expect(within(card).getByRole("textbox", { name: "Zahlungsziel" })).toHaveValue("viel")
  await user.keyboard("{Escape}")
  expect(within(card).queryByText("Zahlungsziel muss eine Zahl sein")).toBeNull()
})

test("address edits as one group", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const card = await details()
  await user.click(await within(card).findByRole("button", { name: /^Adresse: .*, bearbeiten$/ }))
  const city = within(card).getByRole("textbox", { name: "Ort" })
  await user.clear(city)
  await user.type(city, "Köln{Enter}")
  await vi.waitFor(() =>
    expect(api.calls.customersUpdateField).toEqual([[acme.id, "address", { street: "Hauptstraße 1", postalCode: "10115", city: "Köln", country: "DE" }]]),
  )
})

test("fields from the address book are locked", async () => {
  const contact: Contact = {
    reference: { source: "fake-contacts", externalId: "c-1" }, givenName: "Erika", familyName: "Beispiel", organization: "",
    addresses: [{ label: "work", street: "Werkstraße 2", postalCode: "24103", city: "Kiel", country: "DE" }],
    emails: [{ label: "work", address: "erika@example.org" }], phones: [], isCompany: false,
  }
  const api = fake({ contacts: [contact] })
  const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, {
    vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
  })
  start(`#/contacts/${c.id}`, api)
  const card = await details()
  expect(await within(card).findByText("erika@example.org")).toBeInTheDocument()
  expect(within(card).queryByRole("button", { name: /^E-Mail: .*, bearbeiten$/ })).toBeNull()
  expect(within(card).queryByRole("button", { name: /^Adresse: .*, bearbeiten$/ })).toBeNull()
  expect(within(card).getAllByRole("button", { name: "Aus dem Adressbuch" }).length).toBeGreaterThanOrEqual(3)
  expect(within(card).getByRole("button", { name: /^Position: .*, bearbeiten$/ })).toBeInTheDocument()
})

test("empty inline fields read as leer", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const card = await details()
  expect(await within(card).findByRole("button", { name: "Telefon: leer, bearbeiten" })).toBeInTheDocument()
  expect(within(card).getByRole("button", { name: /^Adresse: Hauptstraße 1.*Berlin, bearbeiten$/ })).toBeInTheDocument()
})

test("Fokus reloads every minute", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  try {
    const api = fake()
    const acme = await acmeOf(api)
    start(`#/companies/${acme.id}`, api)
    const list = await focus()
    await plan(api, { subject: "Von außen", dueDate: shift(1), links: [{ entity: "customer", entityId: acme.id }] })
    await vi.advanceTimersByTimeAsync(60_000)
    await vi.waitFor(() => expect(list).toHaveTextContent("Von außen"))
  } finally {
    vi.useRealTimers()
  }
})

test("cards collapse and remember it", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const trigger = await screen.findByRole("button", { name: "Details" })
  expect(trigger).toHaveAttribute("aria-expanded", "true")
  await user.click(trigger)
  expect(trigger).toHaveAttribute("aria-expanded", "false")
  expect(JSON.parse(localStorage.getItem("billings.detailCards") ?? "{}")).toMatchObject({ details: false })
})

test("company page: no tabs, contacts, overview and header menu", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  const max = await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Max", lastName: "Muster" })
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  expect(await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })).toBeInTheDocument()
  expect(screen.queryByRole("tablist")).toBeNull()
  const people = await screen.findByRole("region", { name: "Kontakte" })
  expect(await within(people).findByRole("link", { name: "Max Muster" })).toHaveAttribute("href", `#/contacts/${max.id}`)
  const overview = await screen.findByRole("region", { name: "Übersicht" })
  expect(await within(overview).findByText("Umsatz dieses Jahr")).toBeInTheDocument()
  const head = screen.getByRole("heading", { level: 1, name: "ACME GmbH" }).closest("header")!
  expect(within(head).getByRole("button", { name: "Neue Rechnung" })).toBeInTheDocument()
  expect(within(head).getByRole("button", { name: "Neues Angebot" })).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  expect(await screen.findByRole("dialog", { name: "Firma bearbeiten" })).toBeInTheDocument()
})

test("delete from the header menu after confirming", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Löschen" }))
  await user.click(await screen.findByRole("button", { name: "Endgültig löschen" }))
  await vi.waitFor(() => expect(window.location.hash).toBe("#/companies"))
  expect(api.calls.customersDelete).toEqual([[acme.id]])
})

test("plan an activity from the quick form; it shows up in Fokus", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Aktivität planen" })
  await user.click(within(form).getByRole("radio", { name: "Termin" }))
  await user.type(within(form).getByRole("textbox", { name: "Betreff" }), "Kickoff")
  await user.click(within(form).getByRole("button", { name: "Planen" }))
  await vi.waitFor(async () => expect(within(await focus()).getByText("Kickoff")).toBeInTheDocument())
  const [a] = await api.activitiesList({})
  expect(a).toMatchObject({ subject: "Kickoff", dueDate: today, links: [{ entity: "customer", entityId: acme.id }] })
  expect(within(form).getByRole("textbox", { name: "Betreff" })).toHaveValue("")

  await user.type(within(form).getByRole("textbox", { name: "Betreff" }), "Angebot nachfassen")
  await user.click(within(form).getByRole("button", { name: "Mehr" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Aktivität" })
  expect(within(dialog).getByRole("textbox", { name: "Betreff" })).toHaveValue("Angebot nachfassen")
  expect(within(dialog).getByRole("list", { name: "Verknüpfungen" })).toHaveTextContent("ACME GmbH")
})

test("Fokus marks overdue red, checking off moves it to the Verlauf", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  const max = await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Max", lastName: "Muster" })
  await plan(api, { subject: "Später", dueDate: shift(2), links: [{ entity: "customer", entityId: acme.id }] })
  await plan(api, { subject: "Rückruf Max", dueDate: shift(-1), links: [{ entity: "customer", entityId: max.id }] })
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const list = await focus()
  await vi.waitFor(() => expect(within(list).getAllByRole("listitem").map((li) => li.querySelector(".subject")?.textContent)).toEqual(["Rückruf Max", "Später"]))
  const [first, second] = within(list).getAllByRole("listitem")
  expect(first).toHaveAttribute("data-overdue")
  expect(second).not.toHaveAttribute("data-overdue")
  await user.click(within(first).getByRole("checkbox", { name: "Rückruf Max erledigt" }))
  await vi.waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1))
  await vi.waitFor(async () => expect((await entries()).some((e) => e.textContent?.includes("Rückruf Max"))).toBe(true))
  expect(await screen.findByText("Folgeaktivität planen?")).toBeInTheDocument()
})

test("Verlauf chips filter activities, invoices, offers and changes", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  const draft = await api.invoicesCreateDraft(acme.id)
  await api.invoicesUpdateDraft(draft.id, {
    ...draft, customerId: acme.id,
    lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100.00", taxRate: "19", timeEntryIds: [], offerLineId: null }],
  } as never)
  const invoice = await api.invoicesIssue(draft.id)
  const offer = await api.offersCreateDraft(acme.id)
  await plan(api, { subject: "Besuch", done: true, links: [{ entity: "customer", entityId: acme.id }] })
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const chips = await screen.findByRole("radiogroup", { name: "Verlauf filtern" })
  expect(within(chips).getAllByRole("radio").map((r) => r.textContent?.trim())).toEqual(["Alle", "Aktivitäten", "Rechnungen", "Angebote", "Änderungen"])
  await user.click(within(chips).getByRole("radio", { name: "Aktivitäten" }))
  await vi.waitFor(async () => expect((await entries()).map((e) => e.textContent)).toEqual([expect.stringContaining("Besuch")]))
  await user.click(within(chips).getByRole("radio", { name: "Rechnungen" }))
  await vi.waitFor(async () => {
    const list = await entries()
    expect(list).toHaveLength(1)
    expect(within(list[0]).getByRole("link", { name: `Rechnung ${invoice.number}` })).toHaveAttribute("href", `#/invoices/${invoice.id}`)
  })
  await user.click(within(chips).getByRole("radio", { name: "Angebote" }))
  await vi.waitFor(async () => {
    const list = await entries()
    for (const e of list) expect(e.querySelector("[data-kind^='offer']")).not.toBeNull()
    expect(list.every((e) => !e.textContent?.includes(offer.id))).toBe(true)
  })
  await user.click(within(chips).getByRole("radio", { name: "Änderungen" }))
  await vi.waitFor(async () => {
    const list = await entries()
    expect(list.length).toBeGreaterThan(0)
    for (const e of list) expect(e.querySelector("[data-kind='change']")).not.toBeNull()
  })
})

test("contact page shows its company card and plans activities linked to the contact", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  const max = await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Max", lastName: "Muster" })
  start(`#/contacts/${max.id}`, api)
  const user = userEvent.setup()
  const card = await screen.findByRole("region", { name: "Firmen" })
  expect(await within(card).findByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`)
  const form = await screen.findByRole("form", { name: "Aktivität planen" })
  await user.type(within(form).getByRole("textbox", { name: "Betreff" }), "Rückruf")
  await user.click(within(form).getByRole("button", { name: "Planen" }))
  await vi.waitFor(async () => expect((await api.activitiesList({}))[0]?.links).toEqual([{ entity: "customer", entityId: max.id }]))
})

test("project detail plans activities and shows its Fokus", async () => {
  const api = fake()
  const acme = await acmeOf(api)
  const project = await api.projectsCreate({
    customerId: acme.id, name: "Relaunch", number: "", status: "active", notes: "", budgetAmount: null, budgetHours: null,
    billingIncrementMinutes: 15, billable: true, startDate: null, endDate: null, color: "", includeTimeReport: true, rates: [],
  })
  await plan(api, { subject: "Abnahme", dueDate: shift(-1), links: [{ entity: "project", entityId: project.id }] })
  start(`#/projects/${project.id}`, api)
  const user = userEvent.setup()
  const list = await focus()
  await vi.waitFor(() => expect(within(list).getByText("Abnahme")).toBeInTheDocument())
  const form = await screen.findByRole("form", { name: "Aktivität planen" })
  await user.type(within(form).getByRole("textbox", { name: "Betreff" }), "Review")
  await user.click(within(form).getByRole("button", { name: "Planen" }))
  await vi.waitFor(() => expect(within(list).getByText("Review")).toBeInTheDocument())
  expect((await api.activitiesList({ bucket: "planned" })).find((a) => a.subject === "Review")?.links).toEqual([{ entity: "project", entityId: project.id }])
})
