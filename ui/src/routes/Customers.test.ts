import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

function start(hash: string, api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { contactName: "Wladimir Petrov" }] })) {
  window.location.hash = hash
  render(App, { props: { api } })
  return api
}

test("search filters the customer list", async () => {
  start("#/customers")
  const user = userEvent.setup()
  const table = await screen.findByRole("table", { name: "Kunden" })
  expect(await within(table).findByText("ACME GmbH")).toBeInTheDocument()
  await user.type(screen.getByRole("searchbox", { name: "Kunden suchen" }), "wlad")
  await vi.waitFor(() => expect(within(table).queryByText("ACME GmbH")).not.toBeInTheDocument())
  expect(within(table).getByText("Wladimir Petrov")).toBeInTheDocument()
})

test("creates a customer in a dialog", async () => {
  const api = start("#/customers")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neuer Kunde" }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kunde" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "Neu GmbH")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "50667")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Köln")
  await user.click(within(dialog).getByRole("button", { name: "Kunde anlegen" }))
  const table = await screen.findByRole("table", { name: "Kunden" })
  expect(await within(table).findByText("Neu GmbH")).toBeInTheDocument()
  expect(api.calls.customersCreate[0][0]).toMatchObject({ companyName: "Neu GmbH", country: "DE", taxMode: "domestic" })
})

test("reverse charge without VAT id shows the error at the field", async () => {
  start("#/customers/new")
  const user = userEvent.setup()
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kunde" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "EU Ltd")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "1010")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Wien")
  await user.click(within(dialog).getByRole("radio", { name: "EU-Unternehmen (Reverse Charge)" }))
  await user.click(within(dialog).getByRole("button", { name: "Kunde anlegen" }))
  const vat = within(dialog).getByRole("textbox", { name: "USt-IdNr." })
  expect(await within(vat.closest("[data-slot=field]") as HTMLElement).findByText("USt-IdNr. ist bei Reverse Charge Pflicht")).toBeInTheDocument()
})

test("customer dashboard shows the customer's invoices and money", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { contactName: "Wladimir Petrov" }] })
  const [acme, wlad] = await api.customersList()
  const a = await api.invoicesCreateDraft(acme.id)
  await api.invoicesUpdateDraft(a.id, { ...a, lines: [{ articleId: null, title: "Beirat", description: "", quantity: "1", unitCode: "LS", unitPrice: "1000", taxRate: "19", timeEntryIds: [] }] })
  await api.invoicesCreateDraft(wlad.id)
  start("#/customers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("link", { name: "ACME GmbH" }))
  expect(await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })).toBeInTheDocument()
  const table = await screen.findByRole("table", { name: "Vorgänge von ACME GmbH" })
  await vi.waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(2))
  expect(screen.getByRole("region", { name: "Kundenübersicht" })).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Bearbeiten" }))
  expect(await screen.findByRole("dialog", { name: "Kunde bearbeiten" })).toBeInTheDocument()
})

test("deleting a customer from the edit dialog asks first", async () => {
  const api = start("#/customers")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("link", { name: "ACME GmbH" }))
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kunde bearbeiten" })
  await user.click(await within(dialog).findByRole("button", { name: "Kunde löschen" }))
  const confirm = await screen.findByRole("alertdialog", { name: "Kunde löschen?" })
  await user.click(within(confirm).getByRole("button", { name: "Löschen" }))
  await vi.waitFor(async () => expect((await api.customersList()).map((c) => c.companyName)).not.toContain("ACME GmbH"))
})
