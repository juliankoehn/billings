import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { Contact } from "../lib/api/generated/Contact"

const contact: Contact = {
  reference: { source: "fake-contacts", externalId: "c-1" },
  givenName: "Erika",
  familyName: "Beispiel",
  organization: "Beispiel GmbH",
  addresses: [{ label: "work", street: "Werkstraße 2", postalCode: "24103", city: "Kiel", country: "DE" }],
  emails: [{ label: "work", address: "büro@example.org" }],
  phones: [],
  isCompany: false,
}
const extras = {
  vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const,
  paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" as const,
}

async function start() {
  const api = createFakeApi({ contacts: [contact] })
  const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
  window.location.hash = `#/contacts/${c.id}`
  render(App, { props: { api } })
  return { api, c }
}

test("linked contact shows the badge and locked fields", async () => {
  await start()
  const user = userEvent.setup()
  expect(await screen.findByText("Mit Adressbuch verknüpft")).toBeInTheDocument()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt bearbeiten" })
  expect(await within(dialog).findByRole("textbox", { name: "Ort" })).toBeDisabled()
  expect(within(dialog).getByRole("textbox", { name: "Kundennummer" })).toBeEnabled()
})

test("edit in address book opens the contact", async () => {
  const { api } = await start()
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Im Adressbuch öffnen" }))
  expect(api.calls.contactsOpen[0]).toEqual(["c-1"])
})

test("unlink unlocks the fields after confirming", async () => {
  await start()
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Verknüpfung lösen" }))
  await user.click(await screen.findByRole("button", { name: "Lösen" }))
  await vi.waitFor(() => expect(screen.queryByText("Mit Adressbuch verknüpft")).not.toBeInTheDocument())
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt bearbeiten" })
  expect(await within(dialog).findByRole("textbox", { name: "Ort" })).toBeEnabled()
})

test("open_button_hidden_when_cannot_open", async () => {
  const api = createFakeApi({ contacts: [contact] })
  const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
  const sources = await api.contactsSources()
  api.contactsSources = async () => sources.map((s) => ({ ...s, canOpen: false }))
  window.location.hash = `#/contacts/${c.id}`
  render(App, { props: { api } })
  expect(await screen.findByText("Mit Adressbuch verknüpft")).toBeInTheDocument()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Weitere Aktionen" }))
  await screen.findByRole("menuitem", { name: "Bearbeiten" })
  expect(screen.queryByRole("menuitem", { name: "Im Adressbuch öffnen" })).not.toBeInTheDocument()
  await user.keyboard("{Escape}")
  expect(screen.getByRole("button", { name: "Verknüpfung lösen" })).toBeInTheDocument()
})
