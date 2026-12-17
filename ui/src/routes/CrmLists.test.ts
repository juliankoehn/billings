import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { CustomerInput } from "../lib/api/generated/CustomerInput"
import type { FieldInput } from "../lib/api/generated/FieldInput"
import { LIST_MODEL } from "../lib/customColumns"

type Api = ReturnType<typeof createFakeApi>

const company = (name: string, over: Partial<CustomerInput> = {}): CustomerInput => ({
  customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin",
  country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null,
  paymentMethodIds: null, eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "",
  position: "", phone: "", mobile: "", ...over,
})
const person = (first: string, last: string, companyId: string | null, over: Partial<CustomerInput> = {}) =>
  company("", { kind: "person", firstName: first, lastName: last, contactName: `${first} ${last}`, companyId, street: "", postalCode: "", city: "", ...over })
const field = (label: string, extra: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...extra,
})

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

/** ACME (Kunde, VIP), Beta (Lead, Partner), Gamma (Interessent, VIP + Partner). */
async function seed() {
  const api = createFakeApi()
  const [lead, interested, customer] = await api.crmStatuses("company")
  const vip = await api.tagCreate("VIP", "purple")
  const partner = await api.tagCreate("Partner", "teal")
  const acme = await api.customersCreate(company("ACME GmbH", { statusId: customer.id }))
  const beta = await api.customersCreate(company("Beta AG", { statusId: lead.id }))
  const gamma = await api.customersCreate(company("Gamma KG", { statusId: interested.id }))
  await api.customersSetTags(acme.id, [vip.id])
  await api.customersSetTags(beta.id, [partner.id])
  await api.customersSetTags(gamma.id, [vip.id, partner.id])
  return { api, acme, beta, gamma, vip, partner, lead, interested, customer }
}

const table = (name = "Firmen") => screen.findByRole("table", { name })
const names = (t: HTMLElement) =>
  within(t).getAllByRole("row").slice(1).map((r) => within(r).getAllByRole("cell")[0].textContent?.trim() ?? "")
const rowOf = (t: HTMLElement, name: string) => within(t).getByRole("link", { name }).closest("tr")!

test("list models: companies and contacts lists use the split models", () => {
  expect(LIST_MODEL.customers).toBe("company")
  expect(LIST_MODEL.contacts).toBe("person")
  expect(LIST_MODEL.notes).toBe("note")
})

test("companies list shows status with color and tags as chips", async () => {
  const { api } = await seed()
  start("#/companies", api)
  const t = await table()
  expect(within(t).getByRole("columnheader", { name: "Status" })).toBeInTheDocument()
  expect(within(t).getByRole("columnheader", { name: "Tags" })).toBeInTheDocument()
  await within(t).findByRole("link", { name: "ACME GmbH" })
  const acme = rowOf(t, "ACME GmbH")
  await vi.waitFor(() => expect(within(acme).getByText("Kunde")).toBeInTheDocument())
  expect(within(acme).getByText("Kunde").closest("td")!.querySelector(".crm-dot")).toHaveAttribute("data-crm-color", "green")
  const gammaTags = within(within(rowOf(t, "Gamma KG")).getByRole("list", { name: "Tags" })).getAllByRole("listitem")
  expect(gammaTags.map((li) => li.textContent?.trim())).toEqual(["Partner", "VIP"])
})

test("filter by several statuses and tags", async () => {
  const { api } = await seed()
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "Gamma KG" })

  await user.click(screen.getByRole("button", { name: "Status filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Kunde" }))
  await vi.waitFor(() => expect(names(t)).toEqual(["ACME GmbH"]))
  await user.click(screen.getByRole("menuitemcheckbox", { name: "Interessent" }))
  await vi.waitFor(() => expect(names(t).sort()).toEqual(["ACME GmbH", "Gamma KG"]))
  await user.keyboard("{Escape}")
  const chips = screen.getByRole("list", { name: "Aktive Filter" })
  expect(within(chips).getByText("Status ist Interessent oder Kunde")).toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "Tags filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Partner" }))
  await vi.waitFor(() => expect(names(t)).toEqual(["Gamma KG"]))
  await user.keyboard("{Escape}")

  await user.click(screen.getByRole("button", { name: "Filter entfernen: Status ist Interessent oder Kunde" }))
  await vi.waitFor(() => expect(names(t).sort()).toEqual(["Beta AG", "Gamma KG"]))
})

test("status filter combines with a custom field filter through the core list filter", async () => {
  const { api, acme, gamma, customer, interested } = await seed()
  const branch = await api.customFieldCreate("company", field("Branche"))
  await api.customersUpdate(acme.id, { ...acme, statusId: customer.id, custom: { [branch.id]: { type: "text", value: "Bau" } } })
  await api.customersUpdate(gamma.id, { ...gamma, statusId: interested.id, custom: { [branch.id]: { type: "text", value: "Handel" } } })
  const filter = vi.spyOn(api, "customListFilter")
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "Gamma KG" })
  await user.click(screen.getByRole("button", { name: "Status filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Kunde" }))
  await user.click(screen.getByRole("menuitemcheckbox", { name: "Interessent" }))
  await user.keyboard("{Escape}")
  await user.click(screen.getByRole("button", { name: "Filter" }))
  const dialog = await screen.findByRole("dialog", { name: "Filter hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "enthält" }), "bau")
  await user.click(within(dialog).getByRole("button", { name: "Filter anwenden" }))
  await vi.waitFor(() => expect(names(t)).toEqual(["ACME GmbH"]))
  expect(filter).toHaveBeenLastCalledWith("company", [
    { kind: "field", value: { fieldId: branch.id, op: { op: "contains", value: "bau" } } },
    { kind: "status", value: [customer.id, interested.id] },
  ])
})

test("save a view, switch to standard and back, rename and delete it", async () => {
  const { api } = await seed()
  const branch = await api.customFieldCreate("company", field("Branche"))
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "Gamma KG" })

  await user.click(screen.getByRole("button", { name: "Tags filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "VIP" }))
  await user.keyboard("{Escape}")
  await vi.waitFor(() => expect(names(t).sort()).toEqual(["ACME GmbH", "Gamma KG"]))

  await user.click(screen.getByRole("button", { name: "Ansicht: Standard" }))
  await user.click(await screen.findByRole("menuitem", { name: "Ansicht speichern…" }))
  const save = await screen.findByRole("dialog", { name: "Ansicht speichern" })
  await user.type(within(save).getByRole("textbox", { name: "Name" }), "Wichtige")
  await user.click(within(save).getByRole("button", { name: "Speichern" }))
  expect(await screen.findByRole("button", { name: "Ansicht: Wichtige" })).toBeInTheDocument()

  // Spalten wandern in die aktive gespeicherte Ansicht, nicht in die Standardansicht.
  await user.click(screen.getByRole("button", { name: "Spalten" }))
  const cols = await screen.findByRole("dialog", { name: "Spalten" })
  await user.click(within(cols).getByRole("checkbox", { name: "Branche" }))
  await user.click(within(cols).getByRole("button", { name: "Fertig" }))
  await vi.waitFor(async () =>
    expect((await api.savedViews("customers"))[0]).toMatchObject({ name: "Wichtige", columns: [branch.id], filters: [{ kind: "tags", value: [expect.any(String)] }] }),
  )
  expect(await api.listViewGet("customers")).toBeNull()

  await user.click(screen.getByRole("button", { name: "Ansicht: Wichtige" }))
  await user.click(await screen.findByRole("menuitemradio", { name: "Standard" }))
  await vi.waitFor(() => expect(names(t)).toHaveLength(3))
  expect(screen.queryByRole("list", { name: "Aktive Filter" })).not.toBeInTheDocument()
  expect(within(t).queryByRole("columnheader", { name: "Branche" })).not.toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "Ansicht: Standard" }))
  await user.click(await screen.findByRole("menuitemradio", { name: "Wichtige" }))
  await vi.waitFor(() => expect(names(t).sort()).toEqual(["ACME GmbH", "Gamma KG"]))
  expect(within(t).getByRole("columnheader", { name: "Branche" })).toBeInTheDocument()
  expect(within(screen.getByRole("list", { name: "Aktive Filter" })).getByText("Tags: VIP")).toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "Ansicht: Wichtige" }))
  await user.click(await screen.findByRole("menuitem", { name: "Umbenennen…" }))
  const rename = await screen.findByRole("dialog", { name: "Ansicht umbenennen" })
  const input = within(rename).getByRole("textbox", { name: "Name" })
  await user.clear(input)
  await user.type(input, "VIP-Firmen")
  await user.click(within(rename).getByRole("button", { name: "Speichern" }))
  expect(await screen.findByRole("button", { name: "Ansicht: VIP-Firmen" })).toBeInTheDocument()
  expect((await api.savedViews("customers"))[0].name).toBe("VIP-Firmen")

  await user.click(screen.getByRole("button", { name: "Ansicht: VIP-Firmen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Löschen…" }))
  const confirm = await screen.findByRole("alertdialog", { name: "Ansicht löschen?" })
  await user.click(within(confirm).getByRole("button", { name: "Ansicht löschen" }))
  expect(await screen.findByRole("button", { name: "Ansicht: Standard" })).toBeInTheDocument()
  expect(await api.savedViews("customers")).toEqual([])
  await vi.waitFor(() => expect(names(t)).toHaveLength(3))
})

test("saving a view with a taken name shows the core message", async () => {
  const { api } = await seed()
  await api.savedViewSave(null, { list: "customers", name: "Leads", columns: [], sort: null, filters: [] })
  start("#/companies", api)
  const user = userEvent.setup()
  await within(await table()).findByRole("link", { name: "Gamma KG" })
  await user.click(screen.getByRole("button", { name: "Ansicht: Standard" }))
  await user.click(await screen.findByRole("menuitem", { name: "Ansicht speichern…" }))
  const save = await screen.findByRole("dialog", { name: "Ansicht speichern" })
  await user.type(within(save).getByRole("textbox", { name: "Name" }), "leads")
  await user.click(within(save).getByRole("button", { name: "Speichern" }))
  expect(await within(save).findByRole("alert")).toHaveTextContent(/.+/)
  expect(await api.savedViews("customers")).toHaveLength(1)
})

test("changing the filters of a saved view can be saved into it", async () => {
  const { api, vip, partner } = await seed()
  await api.savedViewSave(null, { list: "customers", name: "VIP", columns: [], sort: null, filters: [{ kind: "tags", value: [vip.id] }] })
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "Gamma KG" })
  await user.click(screen.getByRole("button", { name: "Ansicht: Standard" }))
  await user.click(await screen.findByRole("menuitemradio", { name: "VIP" }))
  await vi.waitFor(() => expect(names(t)).toHaveLength(2))
  await user.click(screen.getByRole("button", { name: "Tags filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Partner" }))
  await user.keyboard("{Escape}")
  await user.click(screen.getByRole("button", { name: "Ansicht: VIP (geändert)" }))
  await user.click(await screen.findByRole("menuitem", { name: "Änderungen in „VIP“ speichern" }))
  await vi.waitFor(async () => expect((await api.savedViews("customers"))[0].filters).toEqual([{ kind: "tags", value: [vip.id, partner.id] }]))
  expect(await screen.findByRole("button", { name: "Ansicht: VIP" })).toBeInTheDocument()
})

test("contacts list shows person statuses and filters by them", async () => {
  const { api, acme } = await seed()
  const [lead, interested] = await api.crmStatuses("person")
  await api.customersCreate(person("Erika", "Beispiel", acme.id, { statusId: interested.id }))
  await api.customersCreate(person("Max", "Muster", null, { statusId: lead.id }))
  start("#/contacts", api)
  const user = userEvent.setup()
  const t = await table("Kontakte")
  await within(t).findByRole("link", { name: "Erika Beispiel" })
  await vi.waitFor(() => expect(within(rowOf(t, "Erika Beispiel")).getByText("Interessent")).toBeInTheDocument())
  await user.click(screen.getByRole("button", { name: "Status filtern" }))
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "Lead" }))
  await vi.waitFor(() => expect(names(t)).toEqual(["Max Muster"]))
  expect(screen.getByRole("button", { name: "Ansicht: Standard" })).toBeInTheDocument()
})

test("notes list offers custom columns of the note model", async () => {
  const api = createFakeApi()
  const channel = await api.customFieldCreate("note", field("Kanal"))
  await api.notesCreate({ title: "Anruf", body: "", notedAt: null, links: [], custom: { [channel.id]: { type: "text", value: "Telefon" } } })
  await api.listViewSave("notes", { columns: [channel.id], sort: null })
  start("#/notes", api)
  const t = await table("Notizen")
  expect(await within(t).findByRole("columnheader", { name: "Kanal" })).toBeInTheDocument()
  await vi.waitFor(() => expect(within(rowOf(t, "Anruf")).getByRole("cell", { name: "Telefon" })).toBeInTheDocument())
})

test("company dialog edits company fields of the company model", async () => {
  const { api, acme } = await seed()
  await api.customFieldCreate("company", field("Branche"))
  await api.customFieldCreate("person", field("Hobby"))
  const fields = vi.spyOn(api, "customFields")
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog")
  expect(await within(dialog).findByRole("textbox", { name: "Branche" })).toBeInTheDocument()
  expect(within(dialog).queryByRole("textbox", { name: "Hobby" })).not.toBeInTheDocument()
  expect(fields).not.toHaveBeenCalledWith("customer")
})

test("field usage counts saved views like the core", async () => {
  const { api } = await seed()
  const branch = await api.customFieldCreate("company", field("Branche"))
  expect((await api.customFieldUsage(branch.id)).listViews).toBe(0)
  await api.savedViewSave(null, { list: "customers", name: "Mit Spalte", columns: [branch.id], sort: null, filters: [] })
  await api.savedViewSave(null, {
    list: "customers", name: "Mit Filter", columns: [], sort: null,
    filters: [{ kind: "field", value: { fieldId: branch.id, op: { op: "empty", value: false } } }],
  })
  expect((await api.customFieldUsage(branch.id)).listViews).toBe(2)
})
