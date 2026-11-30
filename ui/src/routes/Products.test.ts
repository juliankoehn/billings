import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

test("creates a product with German price input", async () => {
  const api = createFakeApi()
  window.location.hash = "#/products"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 1, name: "Produkte" })
  await user.click(screen.getByRole("button", { name: "Neues Produkt" }))
  await screen.findByRole("dialog", { name: "Neues Produkt" })
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung" }), "Beratung / Softwareentwicklung")
  await user.type(screen.getByRole("textbox", { name: "Preis netto" }), "180,00")
  await user.click(screen.getByRole("button", { name: "Produkt anlegen" }))
  const table = await screen.findByRole("table", { name: "Produkte" })
  expect(await within(table).findByText("Beratung / Softwareentwicklung")).toBeInTheDocument()
  expect(within(table).getByText("180,00 €")).toBeInTheDocument()
  expect(api.calls.articlesCreate[0][0]).toMatchObject({ unitPrice: "180.00", unitCode: "HUR", taxRate: "19" })
})

test("adds a product to an invoice draft", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  await api.articlesCreate({ title: "Beirat", description: "", unitCode: "LS", unitPrice: "1500", taxRate: "19" })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  await user.click(screen.getByRole("button", { name: "Produkt hinzufügen" }))
  await user.click(await screen.findByRole("menuitem", { name: /Beirat/ }))
  expect(screen.getByRole("textbox", { name: "Bezeichnung Position 1" })).toHaveValue("Beirat")
  expect(screen.getByRole("textbox", { name: "Einzelpreis Position 1" })).toHaveValue("1500")
})
