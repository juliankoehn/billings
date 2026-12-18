import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { recordHref } from "../lib/people"
import { ApiError } from "../lib/api/client"
import { createFakeApi, type FakeSeed } from "../lib/api/fake"
import type { Contact } from "../lib/api/generated/Contact"

const card = (id: string, org: string, source: string): Contact => ({
  reference: { source, externalId: id },
  givenName: "",
  familyName: "",
  organization: org,
  addresses: [{ label: "work", street: "Werkstraße 2", postalCode: "24103", city: "Kiel", country: "DE" }],
  emails: [{ label: "work", address: `${id}@example.org` }],
  phones: [],
  isCompany: true,
})

const extras = {
  vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const,
  paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" as const,
}
const choice = { addressIndex: 0, emailIndex: 0 }
const icloud = { provider: "iCloud" as const, serverUrl: "https://contacts.icloud.com/", username: "max@icloud.com", addressbookUrl: "https://contacts.icloud.com/addressbooks/kontakte/" }

async function open(seed: FakeSeed = {}, hash = "#/settings/integrations") {
  const api = createFakeApi(seed)
  window.location.hash = hash
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  await screen.findByText("Kontakte übernehmen aus")
  return api
}

const mac = () => screen.queryByRole("radio", { name: "Kontakte-App dieses Macs" })

test("route_opens_integrations_section", async () => {
  await open()
  const system = within(screen.getByRole("navigation", { name: "Einstellungen" })).getByRole("list", { name: "System" })
  expect(within(system).getByRole("link", { name: "Integrationen" })).toHaveAttribute("aria-current", "page")
  const links = within(system).getAllByRole("link").map((a) => a.textContent?.trim())
  expect(links.indexOf("Info")).toBe(links.indexOf("Integrationen") + 1)
})

test("shows_mac_option_only_when_available", async () => {
  await open({ macAvailable: false })
  expect(mac()).toBeNull()
  expect(screen.getByRole("radio", { name: "iCloud" })).toBeInTheDocument()
  expect(screen.getByRole("radio", { name: "Keine" })).toBeInTheDocument()
})

test("shows_mac_option_when_available", async () => {
  await open({ macAvailable: true })
  expect(mac()).toBeInTheDocument()
})

test("icloud_test_success_shows_count", async () => {
  await open({ carddavContacts: [card("a", "A", "carddav"), card("b", "B", "carddav")] })
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.type(screen.getByRole("textbox", { name: "Apple-ID" }), "max@icloud.com")
  await user.type(screen.getByLabelText("App-Passwort"), "richtig")
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(await screen.findByText("Verbunden – Adressbuch „Kontakte“, 2 Kontakte")).toBeInTheDocument()
})

test("wrong_password_shows_auth_message", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.type(screen.getByRole("textbox", { name: "Apple-ID" }), "max@icloud.com")
  await user.type(screen.getByLabelText("App-Passwort"), "falsch")
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(
    await screen.findByText(
      "Anmeldung fehlgeschlagen. Erzeuge ein neues App-Passwort – nach einer Änderung des Apple-ID-Passworts werden alle App-Passwörter ungültig.",
    ),
  ).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Speichern" })).toBeDisabled()
})

test("save_clears_password_field", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.type(screen.getByRole("textbox", { name: "Apple-ID" }), "max@icloud.com")
  const pw = screen.getByLabelText("App-Passwort")
  await user.type(pw, "richtig")
  expect(screen.getByRole("button", { name: "Speichern" })).toBeDisabled()
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  await screen.findByText(/^Verbunden/)
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  expect(await screen.findByText(/gespeichert im Schlüsselbund/)).toBeInTheDocument()
  expect(screen.getByLabelText("App-Passwort")).toHaveValue("")
  expect((await api.integrationsContactsGet()).active).toBe("carddav")
})

test("save_with_single_book_stores_its_url", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.type(screen.getByRole("textbox", { name: "Apple-ID" }), "max@icloud.com")
  await user.type(screen.getByLabelText("App-Passwort"), "richtig")
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  await screen.findByText(/^Verbunden/)
  // Nur ein Adressbuch: keine Auswahl, aber dessen Adresse wird gespeichert.
  expect(screen.queryByText("Adressbuch", { selector: "label" })).toBeNull()
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await screen.findByText(/gespeichert im Schlüsselbund/)
  expect((await api.integrationsContactsGet()).carddav?.addressbookUrl).toBe(
    "https://contacts.icloud.com/addressbooks/kontakte/",
  )
})

test("identity_fields_readonly_when_saved", async () => {
  const api = createFakeApi()
  await api.integrationsCarddavSave({ ...icloud, provider: "generic", serverUrl: "https://dav.example.org", username: "max" }, "richtig")
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Anderer CardDAV-Server" }))
  expect(screen.getByRole("textbox", { name: "Server-URL" })).toBeDisabled()
  expect(screen.getByRole("textbox", { name: "Benutzername" })).toBeDisabled()
  expect(screen.getByRole("textbox", { name: "Benutzername" })).toHaveValue("max")
  expect(screen.getByRole("radio", { name: "iCloud" })).toBeDisabled()
})

test("switch_with_links_asks_and_reports", async () => {
  const api = createFakeApi({
    macAvailable: true,
    contactsActive: "mac-contacts",
    macContacts: [card("a:ABPerson", "A", "mac-contacts"), card("b:ABPerson", "B", "mac-contacts")],
    carddavContacts: [card("a", "A", "carddav")],
  })
  await api.contactsCreateCustomer("mac-contacts", "a:ABPerson", choice, extras)
  const b = await api.contactsCreateCustomer("mac-contacts", "b:ABPerson", choice, extras)
  await api.integrationsCarddavSave(icloud, "richtig")
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  await screen.findByText(/^Verbunden/)
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const dialog = await screen.findByRole("alertdialog")
  expect(
    within(dialog).getByText("2 Kontakte sind mit der Kontakte-App verknüpft. Billings ordnet sie iCloud zu; nicht eindeutig zuordenbare werden entsperrt."),
  ).toBeInTheDocument()
  expect((await api.integrationsContactsGet()).active).toBe("mac-contacts")
  await user.click(within(dialog).getByRole("button", { name: "Wechseln" }))
  expect(await screen.findByText(/1 von 2 Kontakten neu verknüpft/)).toBeInTheDocument()
  expect(within(screen.getByRole("region", { name: "Ergebnis des Wechsels" })).getByRole("link", { name: "B" })).toHaveAttribute("href", recordHref(b))
  expect(screen.getByRole("region", { name: "Ergebnis des Wechsels" }).textContent).not.toMatch(/Kunde/)
  expect((await api.integrationsContactsGet()).active).toBe("carddav")
})

test("switch_cancel_keeps_source", async () => {
  const api = createFakeApi({ macAvailable: true, contactsActive: "mac-contacts", macContacts: [card("a", "A", "mac-contacts")] })
  await api.contactsCreateCustomer("mac-contacts", "a", choice, extras)
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Keine" }))
  const dialog = await screen.findByRole("alertdialog")
  await user.click(within(dialog).getByRole("button", { name: "Abbrechen" }))
  expect((await api.integrationsContactsGet()).active).toBe("mac-contacts")
  expect(screen.getByRole("radio", { name: "Kontakte-App dieses Macs" })).toBeChecked()
})

test("disconnect_asks_first", async () => {
  const api = createFakeApi()
  await api.integrationsCarddavSave(icloud, "richtig")
  await api.contactsSwitchSource("carddav")
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Verbindung trennen" }))
  const dialog = await screen.findByRole("alertdialog")
  expect((await api.integrationsContactsGet()).carddav).not.toBeNull()
  await user.click(within(dialog).getByRole("button", { name: "Abbrechen" }))
  expect((await api.integrationsContactsGet()).carddav).not.toBeNull()
  await user.click(screen.getByRole("button", { name: "Verbindung trennen" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Trennen" }))
  await screen.findByRole("radio", { name: "Keine" })
  const s = await api.integrationsContactsGet()
  expect(s.carddav).toBeNull()
  expect(s.active).toBeNull()
  expect(screen.queryByRole("button", { name: "Verbindung trennen" })).toBeNull()
})

test("generic_server_requires_url", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Anderer CardDAV-Server" }))
  await user.type(screen.getByRole("textbox", { name: "Benutzername" }), "max")
  await user.type(screen.getByLabelText("Passwort"), "richtig")
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(await screen.findByText("Server-URL fehlt")).toBeInTheDocument()
  expect(screen.queryByText(/^Verbunden/)).toBeNull()
})

test("http_url_shows_insecure_message", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Anderer CardDAV-Server" }))
  await user.type(screen.getByRole("textbox", { name: "Server-URL" }), "http://dav.example.org")
  await user.type(screen.getByRole("textbox", { name: "Benutzername" }), "max")
  await user.type(screen.getByLabelText("Passwort"), "richtig")
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(await screen.findByText("Nur verschlüsselte Verbindungen (https) sind erlaubt")).toBeInTheDocument()
})

test("apple_account_link_opens_via_api", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.click(screen.getByRole("button", { name: "App-spezifisches Passwort bei account.apple.com erzeugen" }))
  expect(api.calls.integrationsOpenAppleAccount).toHaveLength(1)
})

async function fillIcloud(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("radio", { name: "iCloud" }))
  await user.type(screen.getByRole("textbox", { name: "Apple-ID" }), "max@icloud.com")
  await user.type(screen.getByLabelText("App-Passwort"), "richtig")
}

test("network_error_shows_message", async () => {
  const api = await open()
  api.integrationsCarddavTest = async () => {
    throw new ApiError({ code: "contacts", message: "network:timeout", issues: [] })
  }
  const user = userEvent.setup()
  await fillIcloud(user)
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(await screen.findByText("Server nicht erreichbar")).toBeInTheDocument()
})

test("no_addressbook_error_shows_message", async () => {
  const api = await open()
  api.integrationsCarddavTest = async () => {
    throw new ApiError({ code: "contacts", message: "noAddressbook:leer", issues: [] })
  }
  const user = userEvent.setup()
  await fillIcloud(user)
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  expect(await screen.findByText("Unter dieser Adresse wurde kein Adressbuch gefunden")).toBeInTheDocument()
})

test("failed_switch_shows_section_error", async () => {
  const api = createFakeApi({ macAvailable: true, contactsActive: "mac-contacts", macContacts: [] })
  api.contactsSwitchSource = async () => {
    throw new ApiError({ code: "contacts", message: "network:Quelle nicht erreichbar", issues: [] })
  }
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Keine" }))
  expect(await screen.findByText(/Die Quelle konnte nicht gewechselt werden: Server nicht erreichbar/)).toBeInTheDocument()
  expect(screen.getByRole("radio", { name: "Kontakte-App dieses Macs" })).toBeChecked()
})

test("failed_switch_after_save_shows_section_error_not_save_error", async () => {
  const api = await open()
  api.contactsSwitchSource = async () => {
    throw new ApiError({ code: "contacts", message: "network:x", issues: [] })
  }
  const user = userEvent.setup()
  await fillIcloud(user)
  await user.click(screen.getByRole("button", { name: "Verbindung testen" }))
  await screen.findByText(/^Verbunden/)
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  expect(await screen.findByText(/Die Quelle konnte nicht gewechselt werden/)).toBeInTheDocument()
  expect((await api.integrationsContactsGet()).carddav).not.toBeNull()
})

test("link_count_failure_aborts_switch", async () => {
  const api = createFakeApi({ macAvailable: true, contactsActive: "mac-contacts", macContacts: [] })
  api.contactsCountLinks = async () => {
    throw new ApiError({ code: "unknown", message: "kaputt", issues: [] })
  }
  window.location.hash = "#/settings/integrations"
  render(App, { props: { api } })
  await screen.findByText("Kontakte übernehmen aus")
  const user = userEvent.setup()
  await user.click(screen.getByRole("radio", { name: "Keine" }))
  expect(await screen.findByText(/Verknüpfungen konnten nicht geprüft werden/)).toBeInTheDocument()
  expect(screen.queryByRole("alertdialog")).toBeNull()
  expect((await api.integrationsContactsGet()).active).toBe("mac-contacts")
  expect(screen.getByRole("radio", { name: "Kontakte-App dieses Macs" })).toBeChecked()
})
