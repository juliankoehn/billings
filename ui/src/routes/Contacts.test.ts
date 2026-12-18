import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { Contact } from "../lib/api/generated/Contact"
import type { CustomerInput } from "../lib/api/generated/CustomerInput"

type Api = ReturnType<typeof createFakeApi>

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
  return api
}

const person = (firstName: string, lastName: string, companyId: string | null, extra: Partial<CustomerInput> = {}): CustomerInput => ({
  customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "DE",
  email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null,
  eInvoiceFormat: "zugferd", kind: "person", companyId, firstName, lastName, position: "", phone: "", mobile: "", ...extra,
})

async function seeded(seed: Parameters<typeof createFakeApi>[0] = {}) {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], ...seed })
  const [acme] = await api.customersList()
  const erika = await api.customersCreate(person("Erika", "Beispiel", acme.id, { position: "Buchhaltung", email: "erika@acme.de", phone: "030 1234" }))
  const max = await api.customersCreate(person("Max", "Muster", null, { street: "Privatweg 1", postalCode: "24105", city: "Kiel" }))
  return { api, acme, erika, max }
}

test("contact list shows name, company link, position, email and phone", async () => {
  const { api, acme } = await seeded()
  start("#/contacts", api)
  expect(await screen.findByRole("heading", { level: 1, name: "Kontakte" })).toBeInTheDocument()
  const table = await screen.findByRole("table", { name: "Kontakte" })
  const row = (await within(table).findByRole("link", { name: "Erika Beispiel" })).closest("tr")!
  expect(within(row).getByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`)
  expect(within(row).getByText("Buchhaltung")).toBeInTheDocument()
  expect(within(row).getByText("erika@acme.de")).toBeInTheDocument()
  expect(within(row).getByText("030 1234")).toBeInTheDocument()
  expect(within(table).queryByRole("link", { name: /^ACME GmbH$/ })).toBeInTheDocument()
  expect(within(table).getByRole("link", { name: "Max Muster" })).toBeInTheDocument()
  expect(screen.getByRole("navigation", { name: "Hauptnavigation" }).querySelector('[aria-current="true"]')).toHaveTextContent("CRM")
})

test("filter shows only contacts without company", async () => {
  const { api } = await seeded()
  start("#/contacts", api)
  const user = userEvent.setup()
  const table = await screen.findByRole("table", { name: "Kontakte" })
  await within(table).findByText("Erika Beispiel")
  await user.click(screen.getByRole("switch", { name: "Nur ohne Firma" }))
  await vi.waitFor(() => expect(within(table).queryByText("Erika Beispiel")).not.toBeInTheDocument())
  expect(within(table).getByText("Max Muster")).toBeInTheDocument()
})

test("empty list without address book links to the integrations settings", async () => {
  start("#/contacts", createFakeApi())
  const link = await screen.findByRole("link", { name: "Adressbuch verbinden" })
  expect(link).toHaveAttribute("href", "#/settings/integrations")
  const user = userEvent.setup()
  await user.click(link)
  const nav = await screen.findByRole("navigation", { name: "Einstellungen" })
  expect(within(nav).getByRole("link", { name: "Integrationen" })).toHaveAttribute("aria-current", "page")
  expect(await screen.findByText("Kontakte übernehmen aus")).toBeInTheDocument()
})

test("empty list with an address book offers to import instead", async () => {
  const card: Contact = {
    reference: { source: "fake-contacts", externalId: "c-1" }, givenName: "Erika", familyName: "Beispiel", organization: "",
    addresses: [], emails: [], phones: [], isCompany: false,
  }
  start("#/contacts", createFakeApi({ contacts: [card] }))
  expect(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" })).toBeInTheDocument()
  expect(await screen.findByText(/Noch keine Kontakte/)).toBeInTheDocument()
  expect(screen.queryByRole("link", { name: "Adressbuch verbinden" })).not.toBeInTheDocument()
})

test("creates a private contact with billing fields", async () => {
  const api = start("#/contacts", createFakeApi())
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neuer Kontakt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kontakt" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Vorname" }), "Petra")
  await user.type(within(dialog).getByRole("textbox", { name: "Nachname" }), "Privat")
  expect(within(dialog).getByText("Zahlungsziel in Tagen")).toBeInTheDocument()
  for (const name of ["USt-IdNr.", "Leitweg-ID"]) expect(within(dialog).queryByRole("textbox", { name })).not.toBeInTheDocument()
  expect(within(dialog).queryByRole("radio", { name: /Reverse Charge/ })).not.toBeInTheDocument()
  expect(within(dialog).queryByRole("radio", { name: /XRechnung/ })).not.toBeInTheDocument()
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Kiel")
  await user.click(within(dialog).getByRole("button", { name: "Kontakt anlegen" }))
  const table = await screen.findByRole("table", { name: "Kontakte" })
  expect(await within(table).findByRole("link", { name: "Petra Privat" })).toBeInTheDocument()
  expect(api.calls.customersCreate[0][0]).toMatchObject({ kind: "person", companyId: null, firstName: "Petra", lastName: "Privat", city: "Kiel" })
})

test("contact with company: detail links the company and hides billing", async () => {
  const { api, acme, erika } = await seeded()
  start(`#/contacts/${erika.id}`, api)
  expect(await screen.findByRole("heading", { level: 1, name: "Erika Beispiel" })).toBeInTheDocument()
  for (const link of await screen.findAllByRole("link", { name: "ACME GmbH" })) expect(link).toHaveAttribute("href", `#/companies/${acme.id}`)
  expect(screen.queryByText("Umsatzsteuer")).not.toBeInTheDocument()
  expect(within(screen.getByRole("main")).queryByRole("button", { name: "Neue Rechnung" })).not.toBeInTheDocument()
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt bearbeiten" })
  expect(await within(dialog).findByRole("textbox", { name: "Vorname" })).toHaveValue("Erika")
  expect(within(dialog).queryByRole("textbox", { name: "USt-IdNr." })).not.toBeInTheDocument()
})

test("private contact detail shows billing data and invoices", async () => {
  const { api, max } = await seeded()
  await api.invoicesCreateDraft(max.id)
  start(`#/contacts/${max.id}`, api)
  expect(await screen.findByRole("heading", { level: 1, name: "Max Muster" })).toBeInTheDocument()
  expect(screen.getByText("Umsatzsteuer")).toBeInTheDocument()
  expect(screen.getByText(max.customerNumber)).toBeInTheDocument()
  expect(await screen.findByRole("region", { name: "Übersicht" })).toBeInTheDocument()
  expect(within(screen.getByRole("main")).getByRole("button", { name: "Neue Rechnung" })).toBeInTheDocument()
})

test("moving a contact to a company in the dialog", async () => {
  const { api, acme, max } = await seeded()
  start(`#/contacts/${max.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt bearbeiten" })
  await user.click(await within(dialog).findByRole("combobox", { name: "Firma" }))
  await user.click(await screen.findByRole("option", { name: "ACME GmbH" }))
  await vi.waitFor(() => expect(within(dialog).queryByRole("textbox", { name: "USt-IdNr." })).not.toBeInTheDocument())
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.customersGet(max.id)).companyId).toBe(acme.id))
})

test("deleting a contact asks first and returns to the list", async () => {
  const { api, erika } = await seeded()
  start(`#/contacts/${erika.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt bearbeiten" })
  await user.click(await within(dialog).findByRole("button", { name: "Kontakt löschen" }))
  const confirm = await screen.findByRole("alertdialog", { name: "Kontakt löschen?" })
  await user.click(within(confirm).getByRole("button", { name: "Löschen" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Kontakte" })).toBeInTheDocument()
  expect(api.calls.customersDelete[0]).toEqual([erika.id])
})

test("custom columns respect the kind a field applies to", async () => {
  const { api, erika } = await seeded()
  const both = await api.customFieldCreate("customer", { label: "Region", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, appliesTo: "person" })
  const firmOnly = await api.customFieldCreate("customer", { label: "Branche", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, appliesTo: "company" })
  await api.customersUpdate(erika.id, { ...erika, custom: { [both.id]: { type: "text", value: "Nord" } } })
  await api.listViewSave("contacts", { columns: [both.id, firmOnly.id], sort: null })
  start("#/contacts", api)
  const table = await screen.findByRole("table", { name: "Kontakte" })
  expect(await within(table).findByRole("columnheader", { name: /Region/ })).toBeInTheDocument()
  expect(within(table).queryByRole("columnheader", { name: /Branche/ })).not.toBeInTheDocument()
  expect(await within(table).findByText("Nord")).toBeInTheDocument()
})

test("no Kunde wording on contact pages", async () => {
  const { api, max } = await seeded()
  start("#/contacts", api)
  await screen.findByText("Max Muster")
  expect(document.body.textContent).not.toMatch(/Kunde(?!nn)/)
  window.location.hash = `#/contacts/${max.id}`
  await screen.findByRole("heading", { level: 1, name: "Max Muster" })
  expect(document.body.textContent).not.toMatch(/Kunde(?!nn)/)
})

test("new contact: typing an unknown company offers to create it and selects the new company", async () => {
  const api = start("#/contacts", createFakeApi())
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neuer Kontakt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kontakt" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Vorname" }), "Max")
  await user.type(within(dialog).getByRole("textbox", { name: "Nachname" }), "Muster")
  await user.type(within(dialog).getByRole("combobox", { name: "Firma" }), "Neu GmbH")
  await user.click(await screen.findByRole("option", { name: /Firma „Neu GmbH“ anlegen/ }))
  const company = await screen.findByRole("dialog", { name: "Neue Firma" })
  expect(within(company).getByRole("textbox", { name: "Firmenname" })).toHaveValue("Neu GmbH")
  await user.click(within(company).getByRole("button", { name: "Firma anlegen" }))
  await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Neue Firma" })).not.toBeInTheDocument())
  expect(within(dialog).getByRole("combobox", { name: "Firma" })).toHaveValue("Neu GmbH")
  expect(within(dialog).queryByRole("textbox", { name: "USt-IdNr." })).not.toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Kontakt anlegen" }))
  await vi.waitFor(() => expect(api.calls.customersCreate).toHaveLength(2))
  const [created] = await api.customersListFiltered({ kind: "company", billableOnly: false })
  expect(created.companyName).toBe("Neu GmbH")
  expect(api.calls.customersCreate[1][0]).toMatchObject({ kind: "person", companyId: created.id, firstName: "Max" })
})

test("contact dialog: a press outside closes it only while nothing has changed", async () => {
  start("#/contacts", createFakeApi())
  const user = userEvent.setup()
  const outside = () => document.querySelector<HTMLElement>('[data-slot="dialog-backdrop"]') ?? document.body
  await user.click(await screen.findByRole("button", { name: "Neuer Kontakt" }))
  await within(await screen.findByRole("dialog", { name: "Neuer Kontakt" })).findByRole("textbox", { name: "Vorname" })
  await user.click(outside())
  await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Neuer Kontakt" })).not.toBeInTheDocument())

  await user.click(screen.getByRole("button", { name: "Neuer Kontakt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kontakt" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Vorname" }), "Max")
  await user.click(outside())
  await new Promise((r) => setTimeout(r, 50))
  expect(screen.getByRole("dialog", { name: "Neuer Kontakt" })).toBeInTheDocument()
  expect(within(dialog).getByRole("textbox", { name: "Vorname" })).toHaveValue("Max")
})
