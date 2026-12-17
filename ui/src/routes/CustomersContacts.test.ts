import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import { ApiError } from "../lib/api/client"
import type { Contact } from "../lib/api/generated/Contact"

const contact = (id: string, org: string, city: string, extraAddress = false): Contact => ({
  reference: { source: "fake-contacts", externalId: id },
  givenName: "Erika",
  familyName: "Beispiel",
  organization: org,
  addresses: [
    { label: "work", street: "Werkstraße 2", postalCode: "24103", city, country: "DE" },
    ...(extraAddress ? [{ label: "home", street: "Privatweg 1", postalCode: "24105", city: "Kiel", country: "DE" }] : []),
  ],
  emails: [{ label: "work", address: "büro@example.org" }],
  phones: [],
  isCompany: false,
})

const asCompany = (c: Contact): Contact => ({ ...c, givenName: "", familyName: "", isCompany: true })

function start(hash: string, api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })) {
  window.location.hash = hash
  render(App, { props: { api } })
  return api
}

const extras = {
  vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const,
  paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" as const,
}

test("picker creates a customer from a search result", async () => {
  const api = start("#/customers", createFakeApi({ contacts: [asCompany(contact("c-1", "Beispiel GmbH", "Kiel"))] }))
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  await user.type(await within(dialog).findByRole("searchbox", { name: "Kontakte suchen" }), "beispiel")
  await user.click(await within(dialog).findByRole("button", { name: /Beispiel GmbH/ }))
  await user.click(await within(dialog).findByRole("button", { name: "Kunden anlegen" }))
  const table = await screen.findByRole("table", { name: "Kunden" })
  expect(await within(table).findByText("Beispiel GmbH")).toBeInTheDocument()
  expect(api.calls.contactsCreateCustomer[0][0]).toBe("c-1")
})

test("picker asks for the address when the contact has two", async () => {
  const api = start("#/customers", createFakeApi({ contacts: [contact("c-2", "Zwei AG", "Kiel", true)] }))
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  await user.click(await within(dialog).findByRole("button", { name: /Zwei AG/ }))
  await user.click(await within(dialog).findByRole("radio", { name: /Privatweg 1/ }))
  await user.click(within(dialog).getByRole("button", { name: "Kunden anlegen" }))
  await screen.findByRole("table", { name: "Kunden" })
  await vi.waitFor(() => expect(api.calls.contactsCreateCustomer[0][1]).toMatchObject({ addressIndex: 1 }))
})

test("no contact ui without a source", async () => {
  start("#/customers", createFakeApi({ customers: [{ companyName: "ACME GmbH" }] }))
  await screen.findByRole("table", { name: "Kunden" })
  expect(screen.queryByRole("button", { name: "Aus Adressbuch übernehmen" })).not.toBeInTheDocument()
})

test("denied access shows a hint", async () => {
  start("#/customers", createFakeApi({ contacts: [], contactsAvailability: "denied" }))
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  expect(await screen.findByText(/in den Systemeinstellungen/)).toBeInTheDocument()
})

async function linkedApi(change?: Contact) {
  const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
  const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
  if (change) api.setContact(change)
  return { api, c }
}

test("changes dialog applies a taken field", async () => {
  const { api, c } = await linkedApi(contact("c-1", "Beispiel GmbH", "Hamburg"))
  start("#/customers", api)
  const user = userEvent.setup()
  expect(await screen.findByText("Ich habe neue Kontaktdaten gefunden (1)")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Ansehen" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Kontaktdaten" })
  expect(within(dialog).getByText(/Kiel/)).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Anwenden" }))
  await vi.waitFor(async () => expect((await api.customersGet(c.id)).city).toBe("Hamburg"))
  await vi.waitFor(() => expect(screen.queryByText(/Ich habe neue Kontaktdaten/)).not.toBeInTheDocument())
})

test("changes dialog keeps a field when unchecked", async () => {
  const { api, c } = await linkedApi(contact("c-1", "Beispiel GmbH", "Hamburg"))
  start("#/customers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Ansehen" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Kontaktdaten" })
  await user.click(within(dialog).getByRole("checkbox", { name: /Ort/ }))
  await user.click(within(dialog).getByRole("button", { name: "Anwenden" }))
  await vi.waitFor(() => expect(screen.queryByText(/Ich habe neue Kontaktdaten/)).not.toBeInTheDocument())
  expect((await api.customersGet(c.id)).city).toBe("Kiel")
})

test("picker passes tax mode and vat id to the new customer", async () => {
  const api = start("#/customers")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  await user.click(await within(dialog).findByRole("button", { name: /Beispiel GmbH/ }))
  await user.click(await within(dialog).findByRole("radio", { name: "EU-Unternehmen (Reverse Charge)" }))
  await user.type(within(dialog).getByRole("textbox", { name: "USt-IdNr." }), "ATU12345678")
  await user.click(within(dialog).getByRole("button", { name: "Kunden anlegen" }))
  await screen.findByRole("table", { name: "Kunden" })
  await vi.waitFor(() =>
    expect(api.calls.contactsCreateCustomer[0][2]).toMatchObject({ taxMode: "euReverseCharge", vatId: "ATU12345678" }),
  )
})

test("picker shows the field error when reverse charge has no vat id", async () => {
  start("#/customers")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  await user.click(await within(dialog).findByRole("button", { name: /Beispiel GmbH/ }))
  await user.click(await within(dialog).findByRole("radio", { name: "EU-Unternehmen (Reverse Charge)" }))
  await user.click(within(dialog).getByRole("button", { name: "Kunden anlegen" }))
  expect(await within(dialog).findByRole("alert")).toHaveTextContent(/USt-IdNr/)
})

test("a missing contact can be kept and disappears from the list", async () => {
  const { api } = await linkedApi()
  api.removeContact("c-1")
  start("#/customers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Ansehen" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Kontaktdaten" })
  await user.click(within(dialog).getByRole("button", { name: "Behalten" }))
  await vi.waitFor(() => expect(screen.queryByText(/Ich habe neue Kontaktdaten/)).not.toBeInTheDocument())
})

test("a failing check does not break the customer list", async () => {
  const { api } = await linkedApi()
  api.contactsCheck = async () => {
    throw new Error("boom")
  }
  start("#/customers", api)
  expect(await screen.findByRole("table", { name: "Kunden" })).toBeInTheDocument()
  expect(screen.queryByText(/Ich habe neue Kontaktdaten/)).not.toBeInTheDocument()
})

async function openPicker(api: ReturnType<typeof createFakeApi>, name: RegExp) {
  start("#/customers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  await user.click(await within(dialog).findByRole("button", { name }))
  return { user, dialog }
}

test("picker_offers_existing_customer", async () => {
  const api = createFakeApi({
    contacts: [contact("c-1", "Beispiel GmbH", "Hamburg")],
    customers: [{ companyName: "Beispiel GmbH", customerNumber: "K-0012", email: "BÜRO@example.org", city: "Kiel" }],
  })
  const { user, dialog } = await openPicker(api, /Beispiel GmbH/)
  expect(await within(dialog).findByText("Diesen Kontakt gibt es vielleicht schon:")).toBeInTheDocument()
  const existing = within(dialog).getByRole("radio", { name: "Beispiel GmbH · K-0012 · gleiche E-Mail" })
  expect(existing).toBeChecked()
  expect(within(dialog).getByRole("radio", { name: "Neu anlegen" })).not.toBeChecked()
  await user.click(within(dialog).getByRole("button", { name: "Weiter" }))
  await vi.waitFor(() => expect(api.calls.contactsLinkKeeping[0][1]).toBe("c-1"))
  expect(api.calls.contactsCreateCustomer).toBeUndefined()
  const notice = await screen.findByText("Ich habe neue Kontaktdaten gefunden (1)")
  expect(notice).toBeInTheDocument()
  const changes = await screen.findByRole("dialog", { name: "Neue Kontaktdaten" })
  expect(within(changes).getByText(/Hamburg/)).toBeInTheDocument()
})

test("picker_new_choice_goes_to_form", async () => {
  const api = createFakeApi({
    contacts: [contact("c-1", "Beispiel GmbH", "Kiel")],
    customers: [{ companyName: "Beispiel GmbH", customerNumber: "K-0012", email: "büro@example.org" }],
  })
  const { user, dialog } = await openPicker(api, /Beispiel GmbH/)
  await user.click(await within(dialog).findByRole("radio", { name: "Neu anlegen" }))
  await user.click(within(dialog).getByRole("button", { name: "Weiter" }))
  await user.click(await within(dialog).findByRole("button", { name: "Kunden anlegen" }))
  await vi.waitFor(() => expect(api.calls.contactsCreateCustomer[0][0]).toBe("c-1"))
  expect(api.calls.contactsLinkKeeping).toBeUndefined()
})

test("picker_without_matches_goes_to_form", async () => {
  const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")], customers: [{ companyName: "Andere AG" }] })
  const { dialog } = await openPicker(api, /Beispiel GmbH/)
  expect(await within(dialog).findByRole("button", { name: "Kunden anlegen" })).toBeInTheDocument()
  expect(within(dialog).queryByText("Diesen Kontakt gibt es vielleicht schon:")).not.toBeInTheDocument()
})

test("picker_shows_validation_for_contact_without_country", async () => {
  const noCountry = asCompany(contact("c-1", "Beispiel GmbH", "Kiel"))
  noCountry.addresses[0].country = ""
  const { user, dialog } = await openPicker(createFakeApi({ contacts: [noCountry] }), /Beispiel GmbH/)
  await user.click(await within(dialog).findByRole("button", { name: "Kunden anlegen" }))
  expect(await within(dialog).findByRole("alert")).toHaveTextContent("Land fehlt")
  expect(screen.getByRole("dialog", { name: "Kontakt aus Adressbuch" })).toBeInTheDocument()
})

test("expired_login_hint_links_to_settings", async () => {
  const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
  const available = await api.contactsSources()
  let denied = false
  api.contactsSources = async () =>
    available.map((s) => ({ ...s, id: "carddav", name: "iCloud-Kontakte", canOpen: true, availability: denied ? ("denied" as const) : s.availability }))
  api.contactsCheck = async () => {
    denied = true
    throw new ApiError({ code: "contacts", message: "denied:Anmeldung abgelaufen", issues: [] })
  }
  start("#/customers", api)
  const link = await screen.findByRole("link", { name: "in den Einstellungen erneuern" })
  expect(link).toHaveAttribute("href", "#/settings/integrations")
  expect(link.closest("p")).toHaveTextContent("iCloud-Anmeldung abgelaufen – in den Einstellungen erneuern")
})

/** CardDAV-Quelle mit abgelaufener Anmeldung; `canOpen` nur bei iCloud. */
function deniedCarddav(icloud: boolean) {
  const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
  let availability: "denied" | "available" = "denied"
  const name = icloud ? "iCloud-Kontakte" : "CardDAV (dav.example.org)"
  api.contactsSources = async () => [{ id: "carddav", name, availability, canOpen: icloud }]
  const asked: string[] = []
  api.contactsRequestAccess = async (source) => {
    asked.push(source)
    availability = "available"
    return availability
  }
  return { api, asked }
}

test("expired_login_hint_names_generic_server", async () => {
  start("#/customers", deniedCarddav(false).api)
  const link = await screen.findByRole("link", { name: "in den Einstellungen erneuern" })
  expect(link.closest("p")).toHaveTextContent("Anmeldung am CardDAV-Server abgelaufen – in den Einstellungen erneuern")
  expect(screen.queryByText(/iCloud-Anmeldung/)).not.toBeInTheDocument()
})

test("expired_login_retry_requests_access_again", async () => {
  const { api, asked } = deniedCarddav(true)
  start("#/customers", api)
  const user = userEvent.setup()
  await screen.findByText(/iCloud-Anmeldung abgelaufen/)
  await user.click(screen.getByRole("button", { name: "Erneut versuchen" }))
  expect(asked).toEqual(["carddav"])
  await vi.waitFor(() => expect(screen.queryByText(/Anmeldung abgelaufen/)).not.toBeInTheDocument())
  expect(screen.getByRole("button", { name: "Abgleichen" })).toBeInTheDocument()
})

test("picker_expired_login_names_server_and_retries", async () => {
  const { api, asked } = deniedCarddav(false)
  start("#/customers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Aus Adressbuch übernehmen" }))
  const dialog = await screen.findByRole("dialog", { name: "Kontakt aus Adressbuch" })
  expect(within(dialog).getByText(/Anmeldung am CardDAV-Server abgelaufen/)).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Erneut versuchen" }))
  expect(asked).toEqual(["carddav"])
  expect(await within(dialog).findByRole("searchbox", { name: "Kontakte suchen" })).toBeInTheDocument()
})
