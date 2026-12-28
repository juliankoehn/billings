import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import { emptyCustomer } from "../lib/people"

async function seed() {
  const api = createFakeApi()
  const firm = (companyName: string) => api.customersCreate({ ...emptyCustomer("company"), companyName, street: "Weg 1", postalCode: "10115", city: "Berlin" })
  const acme = await firm("ACME")
  const beta = await firm("Beta")
  const nina = await api.customersCreate({
    ...emptyCustomer("person", acme.id), firstName: "Nina", lastName: "Nord", position: "Geschäftsführerin", email: "nina@acme.example",
  })
  return { api, acme, beta, nina }
}

function start(hash: string, api: ReturnType<typeof createFakeApi>) {
  window.location.hash = hash
  render(App, { props: { api } })
  return userEvent.setup()
}

const firms = () => screen.findByRole("list", { name: "Firmen von Nina Nord" })

test("a contact gets a second company with its own position and email", async () => {
  const { api, beta, nina } = await seed()
  const user = start(`#/contacts/${nina.id}`, api)
  await user.type(await screen.findByRole("combobox", { name: "Firma hinzufügen" }), "Bet")
  await user.click(await screen.findByRole("option", { name: "Beta" }))
  await vi.waitFor(async () => expect(within(await firms()).getByRole("link", { name: "Beta" })).toBeInTheDocument())
  const list = within(await firms())
  expect(list.getByRole("link", { name: "ACME" })).toBeInTheDocument()
  expect(list.getByText("Hauptfirma")).toBeInTheDocument()
  expect(list.getByText("nina@acme.example (vom Kontakt)")).toBeInTheDocument()

  await user.click(list.getByRole("button", { name: /Position/ }))
  await user.type(list.getByRole("textbox", { name: /Position/ }), "Beirätin{Enter}")
  await vi.waitFor(async () => expect((await api.customersContactsOf(beta.id))[0].position).toBe("Beirätin"))
  expect((await api.customersGet(nina.id)).position).toBe("Geschäftsführerin")
})

test("adding an existing contact on the company page keeps its other company", async () => {
  const { api, acme, beta, nina } = await seed()
  const user = start(`#/companies/${beta.id}`, api)
  await user.type(await screen.findByRole("combobox", { name: "Kontakt hinzufügen" }), "Nina")
  await user.click(await screen.findByRole("option", { name: "Nina Nord · ACME" }))
  expect(await screen.findByRole("list", { name: "Kontakte von Beta" })).toHaveTextContent("Nina Nord")
  expect((await api.customersContactsOf(acme.id)).map((p) => p.id)).toEqual([nina.id])
})

test("removing the main company moves the other one up", async () => {
  const { api, beta, nina } = await seed()
  await api.customersAddCompany(nina.id, beta.id)
  await api.customersUpdateCompanyLink(nina.id, beta.id, { position: "Beirätin", email: "nina@beta.example", phone: "" })
  const user = start(`#/contacts/${nina.id}`, api)
  await user.click(within(await firms()).getByRole("button", { name: "ACME entfernen" }))
  await vi.waitFor(async () => expect(within(await firms()).queryByRole("link", { name: "ACME" })).not.toBeInTheDocument())
  expect(await api.customersGet(nina.id)).toMatchObject({ companyId: beta.id, position: "Beirätin", email: "nina@beta.example", otherCompanies: [] })
})

test("the contact can be chosen as attention at the second company", async () => {
  const { api, acme, beta, nina } = await seed()
  await api.customersAddCompany(nina.id, beta.id)
  const inv = await api.invoicesCreateDraft(acme.id)
  const user = start(`#/invoices/${inv.id}`, api)
  const box = await screen.findByRole("combobox", { name: "Empfänger" })
  await vi.waitFor(() => expect(box).toHaveValue("ACME"))
  await user.clear(box)
  await user.type(box, "Nina")
  expect(await screen.findByRole("option", { name: "Nina Nord – ACME" })).toBeInTheDocument()
  await user.click(screen.getByRole("option", { name: "Nina Nord – Beta" }))
  await vi.waitFor(async () => expect(await api.invoicesGet(inv.id)).toMatchObject({ customerId: beta.id, attentionId: nina.id }), { timeout: 3000 })
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Ansprechpartner" })).toHaveTextContent("Nina Nord"))
})

test("the edit dialog keeps the other companies", async () => {
  const { api, beta, nina } = await seed()
  await api.customersAddCompany(nina.id, beta.id)
  const user = start(`#/contacts/${nina.id}`, api)
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = within(await screen.findByRole("dialog", { name: "Kontakt bearbeiten" }))
  await vi.waitFor(() => expect(dialog.getByRole("combobox", { name: "Hauptfirma" })).toHaveValue("ACME"))
  await user.type(dialog.getByRole("textbox", { name: "Mobil" }), "0170")
  await user.click(dialog.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect(await api.customersGet(nina.id)).toMatchObject({ mobile: "0170", otherCompanies: [{ companyId: beta.id }] }))
})

test("moving up keeps the email used at a third company", async () => {
  const { api, acme, beta, nina } = await seed()
  const gamma = await api.customersCreate({ ...emptyCustomer("company"), companyName: "Gamma", street: "Weg 1", postalCode: "10115", city: "Berlin" })
  await api.customersAddCompany(nina.id, beta.id)
  await api.customersUpdateCompanyLink(nina.id, beta.id, { position: "", email: "nina@beta.example", phone: "" })
  await api.customersAddCompany(nina.id, gamma.id)
  await api.customersRemoveCompany(nina.id, acme.id)
  expect((await api.customersGet(nina.id)).email).toBe("nina@beta.example")
  expect((await api.customersContactsOf(gamma.id))[0].email).toBe("nina@acme.example")
})

test("the company list counts contacts of further companies", async () => {
  const { api, beta, nina } = await seed()
  await api.customersAddCompany(nina.id, beta.id)
  start("#/companies", api)
  const row = (await screen.findByRole("link", { name: "Beta" })).closest("tr, [role=row]") as HTMLElement
  await vi.waitFor(() => expect(within(row).getByText("1")).toBeInTheDocument())
})
