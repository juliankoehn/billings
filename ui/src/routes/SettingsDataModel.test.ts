import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { FieldInput } from "../lib/api/generated/FieldInput"

type Api = ReturnType<typeof createFakeApi>

const textField = (label: string, extra: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...extra,
})

async function open(setup?: (api: Api) => Promise<void>) {
  const api = createFakeApi()
  await setup?.(api)
  window.location.hash = "#/settings/datamodel"
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  await screen.findByRole("list", { name: "Systemfelder" })
  return api
}

const ownFields = () => screen.getByRole("list", { name: "Eigene Felder" })

test("route_opens_datamodel_tab_between_data_and_integrations", async () => {
  await open()
  expect(screen.getByRole("tab", { name: "Datenmodell" })).toHaveAttribute("aria-selected", "true")
  const tabs = screen.getAllByRole("tab").map((t) => t.textContent)
  expect(tabs.indexOf("Datenmodell")).toBe(tabs.indexOf("Daten") + 1)
  expect(tabs.indexOf("Integrationen")).toBe(tabs.indexOf("Datenmodell") + 1)
})

test("adds_field_with_suggested_key", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "Beschriftung" }), "Größe (cm)")
  const key = within(dialog).getByRole("textbox", { name: "Schlüssel" })
  expect(key).toHaveValue("groesse_cm")

  await user.clear(key)
  await user.type(key, "masse")
  await user.type(within(dialog).getByRole("textbox", { name: "Beschriftung" }), " innen")
  expect(key).toHaveValue("masse")

  await user.click(within(dialog).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(ownFields()).findByText("Größe (cm) innen")).toBeInTheDocument()
  expect(screen.queryByRole("dialog", { name: "Feld hinzufügen" })).toBeNull()
  const [field] = await api.customFields("customer")
  expect(field).toMatchObject({ label: "Größe (cm) innen", key: "masse", fieldType: "text" })
})

test("system_fields_are_locked", async () => {
  await open()
  const user = userEvent.setup()
  const system = screen.getByRole("list", { name: "Systemfelder" })
  const firma = within(system).getByText("Firma").closest("li")!
  expect(within(firma).getByText("gesperrt")).toBeInTheDocument()
  expect(within(system).queryAllByRole("button")).toHaveLength(0)

  await user.click(screen.getByRole("tab", { name: "Artikel" }))
  expect(await within(screen.getByRole("list", { name: "Systemfelder" })).findByText("Bezeichnung")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld hinzufügen" })
  expect(within(dialog).queryByRole("switch", { name: "Auf Dokumenten zeigen" })).toBeNull()
  expect(within(dialog).getByRole("switch", { name: "Pflichtfeld" })).toBeInTheDocument()
})

test("archive_shows_usage", async () => {
  const api = await open(async (api) => {
    const f = await api.customFieldCreate("customer", textField("Branche"))
    await api.customersCreate({
      customerNumber: "", companyName: "ACME GmbH", contactName: "", street: "Hauptstraße 1", postalCode: "10115",
      city: "Berlin", country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic",
      paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
      kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
      custom: { [f.id]: { type: "text", value: "Handel" } },
    })
    await api.listViewSave("customers", { columns: [f.id], sort: null })
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("button", { name: "Branche archivieren" }))
  const ask = await screen.findByRole("alertdialog", { name: "Feld „Branche“ archivieren?" })
  expect(within(ask).getByText(/Wird in 1 Datensatz und 1 Listenansicht verwendet\./)).toBeInTheDocument()
  await user.click(within(ask).getByRole("button", { name: "Archivieren" }))

  await vi.waitFor(async () => expect((await api.customFields("customer"))[0].status).toBe("archived"))
  expect(within(ownFields()).queryByText("Branche")).toBeNull()
})

test("delete_only_from_archived_with_backup_hint", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Aktiv"))
    const old = await api.customFieldCreate("customer", textField("Alt"))
    await api.customFieldArchive(old.id)
  })
  const user = userEvent.setup()
  expect(within(ownFields()).getByText("Aktiv")).toBeInTheDocument()
  expect(screen.queryByRole("button", { name: /Endgültig löschen/ })).toBeNull()

  await user.click(screen.getByRole("button", { name: "Archivierte Felder (1)" }))
  const archived = await screen.findByRole("list", { name: "Archivierte Felder" })
  expect(within(archived).getByRole("button", { name: "Alt wiederherstellen" })).toBeInTheDocument()
  await user.click(within(archived).getByRole("button", { name: "Alt endgültig löschen…" }))
  const ask = await screen.findByRole("alertdialog", { name: "Feld „Alt“ endgültig löschen?" })
  expect(within(ask).getByText("Die Werte werden gelöscht. Vorher wird eine Sicherung angelegt.")).toBeInTheDocument()
  await user.click(within(ask).getByRole("button", { name: "Endgültig löschen" }))

  await vi.waitFor(async () => expect((await api.customFields("customer")).map((f) => f.label)).toEqual(["Aktiv"]))
  expect(await screen.findByText(/Sicherung vor-feldaenderung-\d{8}-\d{6}\.sqlite3/)).toBeInTheDocument()
})

test("type_change_shows_failures", async () => {
  const api = await open(async (api) => {
    const f = await api.customFieldCreate("customer", textField("Mitarbeiter"))
    for (const [name, value] of [["A", "12"], ["B", "viele"], ["C", "ca. 5"], ["D", "?"]]) {
      await api.customersCreate({
        customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115",
        city: "Berlin", country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic",
        paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
        kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
        custom: { [f.id]: { type: "text", value } },
      })
    }
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("button", { name: "Mitarbeiter bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld bearbeiten" })
  expect(within(dialog).queryByRole("combobox", { name: "Typ" })).toBeNull()
  expect(within(dialog).getByText("Text")).toBeInTheDocument()

  await user.click(within(dialog).getByRole("button", { name: "Typ ändern…" }))
  await user.click(within(dialog).getByRole("combobox", { name: "Neuer Typ" }))
  await user.click(await screen.findByRole("option", { name: "Zahl" }))
  expect(await within(dialog).findByText("3 Werte lassen sich nicht umwandeln: viele, ca. 5, ?")).toBeInTheDocument()
  expect(within(dialog).getByText(/Vorher wird eine Sicherung angelegt\./)).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Typ ändern" }))

  await vi.waitFor(async () => expect((await api.customFields("customer"))[0].fieldType).toBe("number"))
  expect(screen.queryByRole("dialog", { name: "Feld bearbeiten" })).toBeNull()
})

test("undo_from_history", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Verlauf" }))
  const history = await screen.findByRole("list", { name: "Verlauf" })
  const created = within(history).getByText("Feld „Branche“ angelegt").closest("li")!
  expect(within(created).getByText("Firma / Kontakt")).toBeInTheDocument()
  await user.click(within(created).getByRole("button", { name: "Zurücknehmen" }))

  expect(await within(history).findByText("Feld „Branche“ archiviert")).toBeInTheDocument()
  expect((await api.customFields("customer"))[0].status).toBe("archived")
  expect(within(ownFields()).queryByText("Branche")).toBeNull()
})

test("reorders_with_move_buttons", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Erstes"))
    await api.customFieldCreate("customer", textField("Zweites"))
  })
  const user = userEvent.setup()
  expect(within(ownFields()).getByRole("button", { name: "Erstes nach oben" })).toBeDisabled()
  await user.click(within(ownFields()).getByRole("button", { name: "Zweites nach oben" }))
  await vi.waitFor(async () => expect((await api.customFields("customer")).map((f) => f.label)).toEqual(["Zweites", "Erstes"]))
  await vi.waitFor(() =>
    expect(within(ownFields()).getAllByRole("listitem").map((li) => li.querySelector(".label")?.textContent)).toEqual(["Zweites", "Erstes"]),
  )
})

test("validation_error_shown_in_dialog", async () => {
  await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "Beschriftung" }), "Branche")
  await user.click(within(dialog).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(dialog).findByText("Schlüssel ist bereits vergeben")).toBeInTheDocument()
  expect(screen.getByRole("dialog", { name: "Feld hinzufügen" })).toBeInTheDocument()
})

test("damaged_field_is_read_only_with_badge", async () => {
  await open(async (api) => {
    const f = await api.customFieldCreate("customer", textField("Kaputt"))
    // Der Fake kennt keinen beschädigten Zustand; die UI liest ihn nur aus der Liste.
    const list = api.customFields.bind(api)
    api.customFields = async (model) => (await list(model)).map((x) => (x.id === f.id ? { ...x, status: "damaged" as const } : x))
  })
  const row = within(ownFields()).getByText("Kaputt").closest("li")!
  expect(within(row).getByText("Beschädigt")).toBeInTheDocument()
  expect(within(row).getByText(/Spalte fehlt/)).toBeInTheDocument()
  expect(within(row).queryByRole("button", { name: "Kaputt bearbeiten" })).toBeNull()
  expect(within(row).queryByRole("button", { name: "Kaputt archivieren" })).toBeNull()
})

test("key_change_survives_saving_other_settings_tab", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
    const s = await api.settingsGet()
    await api.settingsSave({ ...s, introText: "Branche {kunde.branche}", offerIntroText: "Für {kunde.branche}" })
  })
  const user = userEvent.setup()
  await user.click(await within(ownFields()).findByRole("button", { name: "Branche bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld bearbeiten" })
  const key = within(dialog).getByRole("textbox", { name: "Schlüssel" })
  await user.clear(key)
  await user.type(key, "sektor")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).introText).toBe("Branche {kunde.sektor}"))
  await vi.waitFor(() => expect(screen.queryByRole("dialog", { name: "Feld bearbeiten" })).toBeNull())

  await user.click(within(screen.getByRole("tablist", { name: "Bereiche der Einstellungen" })).getByRole("tab", { name: "Rechnung" }))
  expect(await screen.findByRole("textbox", { name: "Einleitungstext" })).toHaveValue("Branche {kunde.sektor}")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.settingsSave?.length).toBe(2))
  const saved = await api.settingsGet()
  expect(saved.introText).toBe("Branche {kunde.sektor}")
  expect(saved.offerIntroText).toBe("Für {kunde.sektor}")
})

test("customer_model_is_labelled_company_or_contact", async () => {
  await open()
  expect(screen.getByRole("tab", { name: "Firma / Kontakt" })).toHaveAttribute("aria-selected", "true")
})

test("customer_field_applies_to_on_create_and_edit", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  let dialog = await screen.findByRole("dialog", { name: "Feld hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "Beschriftung" }), "Durchwahl")
  const applies = within(dialog).getByRole("combobox", { name: "Gilt für" })
  expect(applies).toHaveTextContent("Firmen und Kontakte")
  await user.click(applies)
  const listbox = await screen.findByRole("listbox")
  expect(within(listbox).getAllByRole("option").map((o) => o.textContent)).toEqual(["Firmen", "Kontakte", "Firmen und Kontakte"])
  await user.click(within(listbox).getByRole("option", { name: "Kontakte" }))
  await user.click(within(dialog).getByRole("button", { name: "Feld anlegen" }))
  await vi.waitFor(async () => expect((await api.customFields("customer"))[0]).toMatchObject({ label: "Durchwahl", appliesTo: "person" }))
  const row = (await within(ownFields()).findByText("Durchwahl")).closest("li")!
  expect(within(row).getByText(/nur Kontakte/)).toBeInTheDocument()

  await user.click(within(row).getByRole("button", { name: "Durchwahl bearbeiten" }))
  dialog = await screen.findByRole("dialog", { name: "Feld bearbeiten" })
  const edit = within(dialog).getByRole("combobox", { name: "Gilt für" })
  expect(edit).toHaveTextContent("Kontakte")
  await user.click(edit)
  await user.click(within(await screen.findByRole("listbox")).getByRole("option", { name: "Firmen" }))
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.customFields("customer"))[0].appliesTo).toBe("company"))
})

test("applies_to_only_for_customer_model", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Projekt" }))
  await user.click(await screen.findByRole("button", { name: "Feld hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Feld hinzufügen" })
  expect(within(dialog).queryByRole("combobox", { name: "Gilt für" })).not.toBeInTheDocument()
})
