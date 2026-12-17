import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { CustomerInput } from "../lib/api/generated/CustomerInput"

type Api = ReturnType<typeof createFakeApi>

const company = (name: string): CustomerInput => ({
  customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin",
  country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null,
  paymentMethodIds: null, eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "",
  position: "", phone: "", mobile: "",
})

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("CRM menu has Notizen", async () => {
  start("#/notes", createFakeApi())
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "CRM" }))
  expect(await screen.findByRole("link", { name: "Notizen" })).toHaveAttribute("href", "#/notes")
})

test("notes list shows title, linked records and date, and searches", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  await api.notesCreate({ title: "Telefonat", body: "Rückruf", notedAt: "2026-11-20T10:00:00Z", links: [{ entity: "customer", entityId: acme.id }] })
  await api.notesCreate({ title: "", body: "Lose Idee für später", links: [] })
  start("#/notes", api)
  const user = userEvent.setup()
  const table = await screen.findByRole("table", { name: "Notizen" })
  const row = (await within(table).findByRole("link", { name: "Telefonat" })).closest("tr")!
  expect(within(row).getByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`)
  expect(row).toHaveTextContent("20.11.2026")
  expect(within(table).getByRole("link", { name: "Lose Idee für später" })).toBeInTheDocument()
  await user.type(screen.getByRole("searchbox", { name: "Notizen durchsuchen" }), "idee")
  await vi.waitFor(() => expect(within(table).queryByRole("link", { name: "Telefonat" })).not.toBeInTheDocument())
  expect(within(table).getByRole("link", { name: "Lose Idee für später" })).toBeInTheDocument()
})

test("new note with a link and a custom field, then edit links and delete", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  const project = await api.projectsCreate({
    customerId: acme.id, name: "Relaunch", number: "", status: "active", notes: "", budgetAmount: null, budgetHours: null,
    billingIncrementMinutes: 15, billable: true, startDate: null, endDate: null, color: "", includeTimeReport: false, rates: [],
  })
  const field = await api.customFieldCreate("note", { label: "Kanal", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false })
  start("#/notes/new", api)
  const user = userEvent.setup()
  await user.type(await screen.findByRole("textbox", { name: "Titel" }), "Kickoff")
  await user.type(screen.getByRole("textbox", { name: "Text" }), "Alles besprochen")
  await user.type(screen.getByRole("combobox", { name: "Verknüpfung hinzufügen" }), "ACME")
  await user.click(await screen.findByRole("option", { name: "ACME GmbH (Firma)" }))
  await user.type(screen.getByRole("combobox", { name: "Verknüpfung hinzufügen" }), "Rel")
  await user.click(await screen.findByRole("option", { name: "Relaunch (Projekt)" }))
  await user.type(await screen.findByRole("textbox", { name: "Kanal" }), "Telefon")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/notes\/0/))
  const [note] = await api.notesList({})
  expect(note.title).toBe("Kickoff")
  expect(note.links).toEqual([{ entity: "customer", entityId: acme.id }, { entity: "project", entityId: project.id }])
  expect(note.custom[field.id]).toEqual({ type: "text", value: "Telefon" })

  const links = await screen.findByRole("list", { name: "Verknüpfungen" })
  expect(within(links).getByRole("link", { name: "Relaunch" })).toHaveAttribute("href", `#/projects/${project.id}`)
  await user.click(within(links).getByRole("button", { name: "Verknüpfung Relaunch entfernen" }))
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.notesGet(note.id)).links).toEqual([{ entity: "customer", entityId: acme.id }]))

  await user.click(screen.getByRole("button", { name: "Löschen" }))
  await user.click(await screen.findByRole("button", { name: "Notiz löschen" }))
  await vi.waitFor(() => expect(window.location.hash).toBe("#/notes"))
  expect(await api.notesList({})).toHaveLength(0)
})

test("note detail shows the body as plain text in the editor", async () => {
  const api = createFakeApi()
  const n = await api.notesCreate({ title: "X", body: "<script>window.__z=1</script>", links: [] })
  start(`#/notes/${n.id}`, api)
  expect(await screen.findByRole("textbox", { name: "Text" })).toHaveValue("<script>window.__z=1</script>")
  expect(document.querySelector("main script")).toBeNull()
})
