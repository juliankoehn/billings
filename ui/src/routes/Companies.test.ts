import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { CustomerInput } from "../lib/api/generated/CustomerInput"

type Api = ReturnType<typeof createFakeApi>

function start(hash: string, api: Api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Beta AG", city: "Köln" }] })) {
  window.location.hash = hash
  render(App, { props: { api } })
  return api
}

const person = (firstName: string, lastName: string, companyId: string | null, extra: Partial<CustomerInput> = {}): CustomerInput => ({
  customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "DE",
  email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null,
  eInvoiceFormat: "zugferd", kind: "person", companyId, firstName, lastName, position: "", phone: "", mobile: "", ...extra,
})

async function withContacts() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Beta AG" }] })
  const [acme, beta] = await api.customersList()
  await api.customersCreate(person("Erika", "Beispiel", acme.id))
  await api.customersCreate(person("Hans", "Huber", acme.id))
  await api.customersCreate(person("Max", "Muster", null))
  return { api, acme, beta }
}

test("navigation groups Firmen and Kontakte in the CRM menu", async () => {
  start("#/companies")
  const nav = screen.getByRole("navigation", { name: "Hauptnavigation" })
  const trigger = within(nav).getByRole("button", { name: "CRM" })
  expect(trigger).toHaveAttribute("aria-current", "true")
  expect(within(nav).queryByRole("link", { name: "Kunden" })).not.toBeInTheDocument()
  await userEvent.click(trigger)
  expect(await within(nav).findByRole("link", { name: "Firmen" })).toHaveAttribute("aria-current", "page")
  expect(within(nav).getByRole("link", { name: "Kontakte" })).toBeInTheDocument()
  expect(await screen.findByRole("heading", { level: 1, name: "Firmen" })).toBeInTheDocument()
})

test("old customer list route leads to the companies", async () => {
  start("#/customers")
  expect(await screen.findByRole("heading", { level: 1, name: "Firmen" })).toBeInTheDocument()
  await vi.waitFor(() => expect(window.location.hash).toBe("#/companies"))
})

test("old customer detail route redirects by kind", async () => {
  const { api, acme } = await withContacts()
  const [max] = await api.customersListFiltered({ query: "Muster", billableOnly: false })
  start(`#/customers/${acme.id}`, api)
  expect(await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })).toBeInTheDocument()
  expect(window.location.hash).toBe(`#/companies/${acme.id}`)
  window.location.hash = `#/customers/${max.id}`
  expect(await screen.findByRole("heading", { level: 1, name: "Max Muster" })).toBeInTheDocument()
  expect(window.location.hash).toBe(`#/contacts/${max.id}`)
})

test("company list shows only companies with their number of contacts", async () => {
  const { api } = await withContacts()
  start("#/companies", api)
  const table = await screen.findByRole("table", { name: "Firmen" })
  const acmeRow = (await within(table).findByRole("link", { name: "ACME GmbH" })).closest("tr")!
  expect(within(acmeRow).getByText("2")).toBeInTheDocument()
  expect(within(table).queryByText("Max Muster")).not.toBeInTheDocument()
  expect(within(table).getAllByRole("columnheader").map((h) => h.textContent)).toEqual(expect.arrayContaining(["Name", "Ort", "Kontakte"]))
})

test("search filters the company list", async () => {
  start("#/companies")
  const user = userEvent.setup()
  const table = await screen.findByRole("table", { name: "Firmen" })
  expect(await within(table).findByText("ACME GmbH")).toBeInTheDocument()
  await user.type(screen.getByRole("searchbox", { name: "Firmen suchen" }), "köln")
  await vi.waitFor(() => expect(within(table).queryByText("ACME GmbH")).not.toBeInTheDocument())
  expect(within(table).getByText("Beta AG")).toBeInTheDocument()
})

test("creates a company in a dialog", async () => {
  const api = start("#/companies")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neue Firma" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "Neu GmbH")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "50667")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Köln")
  expect(within(dialog).queryByRole("textbox", { name: "Ansprechpartner" })).not.toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  const table = await screen.findByRole("table", { name: "Firmen" })
  expect(await within(table).findByText("Neu GmbH")).toBeInTheDocument()
  expect(api.calls.customersCreate[0][0]).toMatchObject({ kind: "company", companyName: "Neu GmbH", country: "DE", taxMode: "domestic" })
})

test("creates a company without address; the address is not required when saving", async () => {
  const api = start("#/companies")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neue Firma" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  expect(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" })).not.toBeRequired()
  expect(within(dialog).getByText(/Anschrift ist erst nötig, wenn/)).toBeInTheDocument()
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "Ohne Adresse GmbH")
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  const table = await screen.findByRole("table", { name: "Firmen" })
  expect(await within(table).findByText("Ohne Adresse GmbH")).toBeInTheDocument()
  expect(api.calls.customersCreate[0][0]).toMatchObject({ kind: "company", street: "", country: "DE" })
})

test("new company route opens the dialog; reverse charge without VAT id shows the error", async () => {
  start("#/companies/new")
  const user = userEvent.setup()
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "EU Ltd")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "1010")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Wien")
  await user.click(within(dialog).getByRole("radio", { name: "EU-Unternehmen (Reverse Charge)" }))
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  const vat = within(dialog).getByRole("textbox", { name: "USt-IdNr." })
  expect(await within(vat.closest("[data-slot=field]") as HTMLElement).findByText("USt-IdNr. ist bei Reverse Charge Pflicht")).toBeInTheDocument()
})

test("company detail shows the Übersicht and offers new invoices from the header", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Beta AG" }] })
  const [acme] = await api.customersList()
  start("#/companies", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("link", { name: "ACME GmbH" }))
  const heading = await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })
  expect(screen.queryByRole("tablist")).toBeNull()
  expect(await screen.findByRole("region", { name: "Übersicht" })).toBeInTheDocument()
  await user.click(within(heading.closest("header")!).getByRole("button", { name: "Neue Rechnung" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\/.+/))
  expect((await api.invoicesList()).map((i) => i.customerId)).toEqual([acme.id])
})

test("contacts card lists the company's contacts and adds one with the company preset", async () => {
  const { api, acme } = await withContacts()
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const table = await screen.findByRole("list", { name: "Kontakte von ACME GmbH" })
  expect(await within(table).findByRole("link", { name: "Erika Beispiel" })).toHaveAttribute("href", expect.stringMatching(/^#\/contacts\//))
  expect(within(table).queryByText("Max Muster")).not.toBeInTheDocument()
  await user.type(screen.getByRole("combobox", { name: "Kontakt hinzufügen" }), "Petra Neu")
  await user.click(await screen.findByRole("option", { name: /Kontakt „Petra Neu“ anlegen/ }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kontakt" })
  expect(await within(dialog).findByRole("textbox", { name: "Vorname" })).toHaveValue("Petra")
  expect(within(dialog).getByRole("textbox", { name: "Nachname" })).toHaveValue("Neu")
  await user.type(within(dialog).getByRole("textbox", { name: "Position" }), "Einkauf")
  expect(within(dialog).queryByRole("textbox", { name: "USt-IdNr." })).not.toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Kontakt anlegen" }))
  expect(await within(table).findByRole("link", { name: "Petra Neu" })).toBeInTheDocument()
  expect(api.calls.customersCreate.at(-1)![0]).toMatchObject({ kind: "person", companyId: acme.id, firstName: "Petra", lastName: "Neu", position: "Einkauf" })
})

test("deleting a company says how many contacts are detached", async () => {
  const { api, acme } = await withContacts()
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Firma bearbeiten" })
  await user.click(await within(dialog).findByRole("button", { name: "Firma löschen" }))
  const confirm = await screen.findByRole("alertdialog", { name: "Firma löschen?" })
  expect(within(confirm).getByText(/2 Kontakte werden von der Firma gelöst/)).toBeInTheDocument()
  await user.click(within(confirm).getByRole("button", { name: "Löschen" }))
  await vi.waitFor(async () => expect((await api.customersListFiltered({ kind: "company", billableOnly: false })).map((c) => c.companyName)).toEqual(["Beta AG"]))
  expect(await screen.findByRole("heading", { level: 1, name: "Firmen" })).toBeInTheDocument()
  expect((await api.customersListFiltered({ kind: "person", billableOnly: false })).every((p) => p.companyId === null)).toBe(true)
})

test("no Kunde wording on company pages", async () => {
  const { api, acme } = await withContacts()
  start("#/companies", api)
  await screen.findByRole("table", { name: "Firmen" })
  await screen.findByText("ACME GmbH")
  expect(document.body.textContent).not.toMatch(/Kunde(?!nnr)/)
  window.location.hash = `#/companies/${acme.id}`
  await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })
  expect(document.body.textContent).not.toMatch(/Kunde(?!nn)/)
})

test("contacts card assigns an existing contact to the company", async () => {
  const { api, acme } = await withContacts()
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const list = await screen.findByRole("list", { name: "Kontakte von ACME GmbH" })
  await user.type(screen.getByRole("combobox", { name: "Kontakt hinzufügen" }), "Max")
  await user.click(await screen.findByRole("option", { name: "Max Muster" }))
  expect(await within(list).findByRole("link", { name: "Max Muster" })).toBeInTheDocument()
  expect(api.calls.customersUpdateField.at(-1)).toEqual([expect.any(String), "companyId", acme.id])
})
