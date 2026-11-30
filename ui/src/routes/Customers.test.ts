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

test("creates a customer and returns to the list", async () => {
  const api = start("#/customers")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("link", { name: "Neuer Kunde" }))
  await user.type(await screen.findByRole("textbox", { name: "Firmenname" }), "Neu GmbH")
  await user.type(screen.getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(screen.getByRole("textbox", { name: "PLZ" }), "50667")
  await user.type(screen.getByRole("textbox", { name: "Ort" }), "Köln")
  await user.click(screen.getByRole("button", { name: "Kunde anlegen" }))
  const table = await screen.findByRole("table", { name: "Kunden" })
  expect(await within(table).findByText("Neu GmbH")).toBeInTheDocument()
  expect(api.calls.customersCreate[0][0]).toMatchObject({ companyName: "Neu GmbH", country: "DE", taxMode: "domestic" })
})

test("reverse charge without VAT id shows the error at the field", async () => {
  start("#/customers/new")
  const user = userEvent.setup()
  await user.type(await screen.findByRole("textbox", { name: "Firmenname" }), "EU Ltd")
  await user.type(screen.getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(screen.getByRole("textbox", { name: "PLZ" }), "1010")
  await user.type(screen.getByRole("textbox", { name: "Ort" }), "Wien")
  await user.click(screen.getByRole("radio", { name: "EU-Unternehmen (Reverse Charge)" }))
  await user.click(screen.getByRole("button", { name: "Kunde anlegen" }))
  const vat = screen.getByRole("textbox", { name: "USt-IdNr." })
  expect(await within(vat.closest("[data-slot=field]") as HTMLElement).findByText("USt-IdNr. ist bei Reverse Charge Pflicht")).toBeInTheDocument()
})
