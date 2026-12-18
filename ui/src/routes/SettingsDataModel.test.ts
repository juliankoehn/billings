import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { FieldInput } from "../lib/api/generated/FieldInput"
import SYSTEM from "../lib/api/generated/systemFields.json"

type Api = ReturnType<typeof createFakeApi>

const textField = (label: string, extra: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...extra,
})

async function start(hash: string, setup?: (api: Api) => Promise<void>) {
  const api = createFakeApi()
  await setup?.(api)
  window.location.hash = hash
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  return api
}

async function open(setup?: (api: Api) => Promise<void>, model = "company") {
  const api = await start(`#/settings/datamodel/${model}`, setup)
  await screen.findByRole("table", { name: "Felder" })
  await screen.findByRole("rowgroup", { name: "Systemfelder" })
  return api
}

const ownFields = () => screen.getByRole("rowgroup", { name: "Eigene Felder" })
const systemFields = () => screen.getByRole("rowgroup", { name: "Systemfelder" })
const rowOf = (group: HTMLElement, name: string) => within(group).getByText(name, { selector: "td *, td" }).closest("tr")!
const fieldPage = () => screen.findByRole("form", { name: /Feld (hinzufügen|bearbeiten)/ })

test("overview_lists_seven_models_with_counts", async () => {
  await start("#/settings/datamodel", async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
    await api.customFieldCreate("company", textField("Größe"))
    const old = await api.customFieldCreate("company", textField("Alt"))
    await api.customFieldArchive(old.id)
    await api.customFieldCreate("article", textField("EAN"))
  })
  const table = await screen.findByRole("table", { name: "Modelle" })
  const rows = within(table).getAllByRole("row").slice(1)
  expect(rows.map((r) => within(r).getAllByRole("cell")[0].textContent?.trim())).toEqual([
    "Firma", "Kontakt", "Aktivität", "Projekt", "Angebot", "Rechnung", "Artikel",
  ])
  const company = SYSTEM.company.length
  await vi.waitFor(() => expect(within(rows[0]).getAllByRole("cell")[1]).toHaveTextContent(`${company + 2} (2 eigene)`))
  expect(within(rows[6]).getAllByRole("cell")[1]).toHaveTextContent(`${SYSTEM.article.length + 1} (1 eigene)`)
  expect(within(rows[1]).getAllByRole("cell")[1].textContent?.trim()).toBe(`${SYSTEM.person.length}`)
  expect(within(rows[0]).getAllByRole("cell")[2]).toHaveTextContent("Standard")
  expect(within(rows[0]).getByRole("link", { name: "Firma" })).toHaveAttribute("href", "#/settings/datamodel/company")
  const nav = screen.getByRole("navigation", { name: "Einstellungen" })
  expect(within(nav).getByRole("link", { name: "Datenmodell" })).toHaveAttribute("aria-current", "page")
  expect(screen.queryByRole("tablist")).toBeNull()
})

test("overview_row_opens_model_page", async () => {
  await start("#/settings/datamodel")
  const user = userEvent.setup()
  await user.click(within(await screen.findByRole("table", { name: "Modelle" })).getByRole("link", { name: "Artikel" }))
  expect(await screen.findByRole("heading", { name: "Artikel" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/article")
  expect(rowOf(await screen.findByRole("rowgroup", { name: "Systemfelder" }), "Bezeichnung")).toBeTruthy()
  await user.click(screen.getByRole("link", { name: "Datenmodell", current: false }))
  expect(await screen.findByRole("table", { name: "Modelle" })).toBeInTheDocument()
})

test("model_page_puts_add_button_before_table", async () => {
  await open()
  const add = screen.getByRole("button", { name: "Feld hinzufügen" })
  const table = screen.getByRole("table", { name: "Felder" })
  expect(add.compareDocumentPosition(table) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  expect(screen.getByRole("button", { name: "Verlauf" })).toBeInTheDocument()
  const heads = within(table).getAllByRole("columnheader").map((h) => h.textContent?.trim())
  expect(heads.slice(0, 5)).toEqual(["Name", "Typ", "Pflicht", "Auf Dokumenten", "Herkunft"])
  expect(screen.queryByRole("tablist")).toBeNull()
})

test("system_fields_are_locked_except_status", async () => {
  await open()
  const system = systemFields()
  const name = rowOf(system, "Name")
  expect(within(name).getByText("System")).toBeInTheDocument()
  expect(within(name).getByText("gesperrt")).toBeInTheDocument()
  expect(within(name).queryByRole("link")).toBeNull()
  expect(within(name).queryByRole("button")).toBeNull()
  const status = rowOf(system, "Status")
  expect(within(status).getByText("Auswahl")).toBeInTheDocument()
  expect(within(status).getByRole("link", { name: "Status" })).toHaveAttribute("href", "#/settings/datamodel/company/status")
  expect(within(system).getAllByRole("link")).toHaveLength(1)
})

test("article_has_no_status_and_no_documents_switch", async () => {
  await open(undefined, "article")
  const user = userEvent.setup()
  expect(within(systemFields()).queryByText("Status")).toBeNull()
  expect(within(systemFields()).queryAllByRole("link")).toHaveLength(0)
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  expect(within(form).queryByRole("switch", { name: "Auf Dokumenten zeigen" })).toBeNull()
  expect(within(form).getByRole("switch", { name: "Pflichtfeld" })).toBeInTheDocument()
})

test("status_row_opens_status_page", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(within(systemFields()).getByRole("link", { name: "Status" }))
  expect(window.location.hash).toBe("#/settings/datamodel/company/status")
  expect(await screen.findByRole("list", { name: "Status" })).toBeInTheDocument()
  expect(screen.queryByRole("table", { name: "Felder" })).toBeNull()
  await user.click(screen.getByRole("link", { name: "Firma" }))
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
})

test("adds_field_with_suggested_key_and_returns", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  expect(window.location.hash).toBe("#/settings/datamodel/company/new")
  expect(screen.queryByRole("dialog")).toBeNull()
  await user.type(within(form).getByRole("textbox", { name: "Beschriftung" }), "Größe (cm)")
  const key = within(form).getByRole("textbox", { name: "Schlüssel" })
  expect(key).toHaveValue("groesse_cm")

  await user.clear(key)
  await user.type(key, "masse")
  await user.type(within(form).getByRole("textbox", { name: "Beschriftung" }), " innen")
  expect(key).toHaveValue("masse")

  await user.click(within(form).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByText("Größe (cm) innen")).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/company")
  const [field] = await api.customFields("company")
  expect(field).toMatchObject({ label: "Größe (cm) innen", key: "masse", fieldType: "text" })
  const row = rowOf(ownFields(), "Größe (cm) innen")
  expect(within(row).getByText("Eigen")).toBeInTheDocument()
})

test("cancel_on_field_page_returns_to_model", async () => {
  await open(undefined, "person")
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  await user.click(within(form).getByRole("button", { name: "Abbrechen" }))
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/person")
})

test("edits_field_on_its_page", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
  })
  const user = userEvent.setup()
  const [f] = await api.customFields("company")
  await user.click(within(ownFields()).getByRole("link", { name: "Branche" }))
  expect(window.location.hash).toBe(`#/settings/datamodel/company/${f.id}`)
  const form = await fieldPage()
  const label = within(form).getByRole("textbox", { name: "Beschriftung" })
  await vi.waitFor(() => expect(label).toHaveValue("Branche"))
  await user.clear(label)
  await user.type(label, "Sektor")
  await user.click(within(form).getByRole("switch", { name: "Pflichtfeld" }))
  await user.click(within(form).getByRole("button", { name: "Speichern" }))
  expect(await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByText("Sektor")).toBeInTheDocument()
  expect((await api.customFields("company"))[0]).toMatchObject({ label: "Sektor", required: true })
  expect(within(rowOf(ownFields(), "Sektor")).getAllByRole("cell")[2]).toHaveTextContent("Ja")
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
  await vi.waitFor(() => expect(within(ownFields()).queryByText("Branche")).toBeNull())
})

test("archive_from_field_page_returns_to_model", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("link", { name: "Branche" }))
  const form = await fieldPage()
  await user.click(within(form).getByRole("button", { name: "Archivieren…" }))
  const ask = await screen.findByRole("alertdialog", { name: "Feld „Branche“ archivieren?" })
  await user.click(within(ask).getByRole("button", { name: "Archivieren" }))
  await vi.waitFor(async () => expect((await api.customFields("company"))[0].status).toBe("archived"))
  expect(await screen.findByRole("button", { name: "Archiviert (1)" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/company")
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

  const toggle = screen.getByRole("button", { name: "Archiviert (1)" })
  expect(toggle.compareDocumentPosition(screen.getByRole("table", { name: "Felder" })) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy()
  await user.click(toggle)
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
  await user.click(within(ownFields()).getByRole("link", { name: "Mitarbeiter" }))
  const form = await fieldPage()
  expect(within(form).queryByRole("combobox", { name: "Typ" })).toBeNull()
  expect(await within(form).findByText("Text")).toBeInTheDocument()

  await user.click(within(form).getByRole("button", { name: "Typ ändern…" }))
  await user.click(within(form).getByRole("combobox", { name: "Neuer Typ" }))
  await user.click(await screen.findByRole("option", { name: "Zahl" }))
  expect(await within(form).findByText("3 Werte lassen sich nicht umwandeln: viele, ca. 5, ?")).toBeInTheDocument()
  expect(within(form).getByText(/Vorher wird eine Sicherung angelegt\./)).toBeInTheDocument()
  await user.click(within(form).getByRole("button", { name: "Typ ändern" }))

  await vi.waitFor(async () => expect((await api.customFields("customer"))[0].fieldType).toBe("number"))
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
})

test("history_opens_in_a_drawer_filtered_to_the_model", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
    await api.customFieldCreate("article", textField("EAN"))
  })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Verlauf" }))
  const drawer = await screen.findByRole("dialog", { name: "Verlauf" })
  const history = within(drawer).getByRole("list", { name: "Verlauf" })
  expect(within(history).queryByText("Feld „EAN“ angelegt")).toBeNull()
  const created = within(history).getByText("Feld „Branche“ angelegt").closest("li")!
  await user.click(within(created).getByRole("button", { name: "Zurücknehmen" }))

  expect(await within(history).findByText("Feld „Branche“ archiviert")).toBeInTheDocument()
  expect((await api.customFields("customer"))[0].status).toBe("archived")
  await vi.waitFor(() => expect(within(ownFields()).queryByText("Branche")).toBeNull())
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
    expect(within(ownFields()).getAllByRole("row").map((r) => r.querySelector(".label")?.textContent)).toEqual(["Zweites", "Erstes"]),
  )
})

test("validation_error_shown_on_field_page", async () => {
  await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  await user.type(within(form).getByRole("textbox", { name: "Beschriftung" }), "Branche")
  await user.click(within(form).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(form).findByText("Schlüssel ist bereits vergeben")).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/company/new")
})

test("damaged_field_is_read_only_with_badge", async () => {
  await open(async (api) => {
    const f = await api.customFieldCreate("customer", textField("Kaputt"))
    // Der Fake kennt keinen beschädigten Zustand; die UI liest ihn nur aus der Liste.
    const list = api.customFields.bind(api)
    api.customFields = async (model) => (await list(model)).map((x) => (x.id === f.id ? { ...x, status: "damaged" as const } : x))
  })
  const row = rowOf(ownFields(), "Kaputt")
  expect(within(row).getByText("Beschädigt")).toBeInTheDocument()
  expect(within(row).getByText(/Spalte fehlt/)).toBeInTheDocument()
  expect(within(row).queryByRole("link", { name: "Kaputt" })).toBeNull()
  expect(within(row).queryByRole("button", { name: "Kaputt archivieren" })).toBeNull()
})

test("key_change_survives_saving_other_settings_section", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("customer", textField("Branche"))
    const s = await api.settingsGet()
    await api.settingsSave({ ...s, introText: "Branche {kunde.branche}", offerIntroText: "Für {kunde.branche}" })
  })
  const user = userEvent.setup()
  await user.click(await within(ownFields()).findByRole("link", { name: "Branche" }))
  const form = await fieldPage()
  const key = within(form).getByRole("textbox", { name: "Schlüssel" })
  await vi.waitFor(() => expect(key).toHaveValue("branche"))
  await user.clear(key)
  await user.type(key, "sektor")
  await user.click(within(form).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).introText).toBe("Branche {kunde.sektor}"))
  await screen.findByRole("table", { name: "Felder" })

  await user.click(within(screen.getByRole("navigation", { name: "Einstellungen" })).getByRole("link", { name: "Rechnungen" }))
  expect(await screen.findByRole("textbox", { name: "Einleitungstext" })).toHaveValue("Branche {kunde.sektor}")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.settingsSave?.length).toBe(2))
  const saved = await api.settingsGet()
  expect(saved.introText).toBe("Branche {kunde.sektor}")
  expect(saved.offerIntroText).toBe("Für {kunde.sektor}")
})

test("contact_fields_live_in_their_own_model", async () => {
  const api = await open(async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
  }, "person")
  const user = userEvent.setup()
  expect(within(ownFields()).queryByText("Branche")).toBeNull()
  expect(within(systemFields()).getByText("Vorname")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  expect(within(form).queryByText("Gilt für")).toBeNull()
  await user.type(within(form).getByRole("textbox", { name: "Beschriftung" }), "Durchwahl")
  await user.click(within(form).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByText("Durchwahl")).toBeInTheDocument()
  expect((await api.customFields("person")).map((f) => f.label)).toEqual(["Durchwahl"])
  expect((await api.customFields("company")).map((f) => f.label)).toEqual(["Branche"])
})

test("unknown_model_falls_back_to_overview", async () => {
  await start("#/settings/datamodel/unknown")
  expect(await screen.findByRole("table", { name: "Modelle" })).toBeInTheDocument()
})

test("system_field_flags_and_hints_come_from_the_core", async () => {
  await open()
  const pflicht = (name: string) => within(rowOf(systemFields(), name)).getAllByRole("cell")[2]
  expect(pflicht("Name")).toHaveTextContent("Ja")
  expect(pflicht("USt-IdNr.")).toHaveTextContent("Pflicht bei Reverse Charge")
  expect(pflicht("Straße")).toHaveTextContent("Pflicht beim Versand")
  expect(pflicht("Steuermodus")).toHaveTextContent("–")
})

test("focus_moves_to_the_new_page_heading", async () => {
  await start("#/settings/datamodel")
  const user = userEvent.setup()
  await user.click(within(await screen.findByRole("table", { name: "Modelle" })).getByRole("link", { name: "Artikel" }))
  const heading = await screen.findByRole("heading", { level: 2, name: "Artikel" })
  await vi.waitFor(() => expect(heading).toHaveFocus())
  await screen.findByRole("rowgroup", { name: "Systemfelder" })
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const fieldHeading = await screen.findByRole("heading", { level: 2, name: "Feld hinzufügen" })
  await vi.waitFor(() => expect(fieldHeading).toHaveFocus())
  await user.click(within(await fieldPage()).getByRole("button", { name: "Abbrechen" }))
  const back = await screen.findByRole("heading", { level: 2, name: "Artikel" })
  await vi.waitFor(() => expect(back).toHaveFocus())
  await user.click(screen.getByRole("link", { name: "Datenmodell", current: false }))
  const overview = await screen.findByRole("heading", { level: 2, name: "Datenmodell" })
  await vi.waitFor(() => expect(overview).toHaveFocus())
})

test("focus_returns_to_the_edited_row", async () => {
  await open(async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("link", { name: "Branche" }))
  const form = await fieldPage()
  const label = within(form).getByRole("textbox", { name: "Beschriftung" })
  await vi.waitFor(() => expect(label).toHaveValue("Branche"))
  await user.clear(label)
  await user.type(label, "Sektor")
  await user.click(within(form).getByRole("button", { name: "Speichern" }))
  const link = await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByRole("link", { name: "Sektor" })
  await vi.waitFor(() => expect(link).toHaveFocus())

  await user.click(link)
  await fieldPage()
  await user.click(screen.getByRole("link", { name: "Firma" }))
  const again = await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByRole("link", { name: "Sektor" })
  await vi.waitFor(() => expect(again).toHaveFocus())
})

test("focus_after_archive_from_field_page_goes_to_heading", async () => {
  await open(async (api) => {
    await api.customFieldCreate("company", textField("Branche"))
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("link", { name: "Branche" }))
  await user.click(within(await fieldPage()).getByRole("button", { name: "Archivieren…" }))
  const ask = await screen.findByRole("alertdialog", { name: "Feld „Branche“ archivieren?" })
  await user.click(within(ask).getByRole("button", { name: "Archivieren" }))
  await screen.findByRole("button", { name: "Archiviert (1)" })
  await vi.waitFor(() => expect(screen.getByRole("heading", { level: 2, name: "Firma" })).toHaveFocus())
})

async function dirtyNewField() {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Feld hinzufügen" }))
  const form = await fieldPage()
  await user.type(within(form).getByRole("textbox", { name: "Beschriftung" }), "Halb fertig")
  return { user, form }
}

test("unsaved_field_asks_before_leaving_via_settings_nav", async () => {
  const { user, form } = await dirtyNewField()
  const nav = screen.getByRole("navigation", { name: "Einstellungen" })
  await user.click(within(nav).getByRole("link", { name: "Rechnungen" }))
  let ask = await screen.findByRole("alertdialog", { name: "Änderungen verwerfen?" })
  await user.click(within(ask).getByRole("button", { name: "Weiter bearbeiten" }))
  await vi.waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  expect(within(form).getByRole("textbox", { name: "Beschriftung" })).toHaveValue("Halb fertig")
  expect(window.location.hash).toBe("#/settings/datamodel/company/new")

  await user.click(within(nav).getByRole("link", { name: "Rechnungen" }))
  ask = await screen.findByRole("alertdialog", { name: "Änderungen verwerfen?" })
  await user.click(within(ask).getByRole("button", { name: "Verwerfen" }))
  expect(await screen.findByRole("textbox", { name: "Einleitungstext" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/invoice")
})

test("unsaved_field_asks_before_back_link_and_browser_back", async () => {
  const { user } = await dirtyNewField()
  await user.click(screen.getByRole("link", { name: "Firma" }))
  let ask = await screen.findByRole("alertdialog", { name: "Änderungen verwerfen?" })
  await user.click(within(ask).getByRole("button", { name: "Weiter bearbeiten" }))
  await vi.waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  expect(window.location.hash).toBe("#/settings/datamodel/company/new")
  expect(await fieldPage()).toBeInTheDocument()

  window.location.hash = "#/settings/datamodel/company"
  ask = await screen.findByRole("alertdialog", { name: "Änderungen verwerfen?" })
  expect(window.location.hash).toBe("#/settings/datamodel/company/new")
  await user.click(within(ask).getByRole("button", { name: "Verwerfen" }))
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/datamodel/company")
})

test("saved_field_does_not_ask_and_replaces_history_entry", async () => {
  const { user, form } = await dirtyNewField()
  const length = history.length
  await user.click(within(form).getByRole("button", { name: "Feld anlegen" }))
  expect(await within(await screen.findByRole("rowgroup", { name: "Eigene Felder" })).findByText("Halb fertig")).toBeInTheDocument()
  expect(screen.queryByRole("alertdialog")).toBeNull()
  expect(window.location.hash).toBe("#/settings/datamodel/company")
  expect(history.length).toBe(length)
})

test("load_error_is_not_reported_as_missing_field", async () => {
  await start("#/settings/datamodel/company/abc", async (api) => {
    api.customFields = async () => {
      throw { kind: "io", message: "Datenbank gesperrt", issues: [] }
    }
  })
  expect(await screen.findByText("Das Feld ließ sich nicht laden.")).toBeInTheDocument()
  expect(screen.queryByText("Dieses Feld gibt es nicht mehr.")).toBeNull()
})

test("status_of_model_without_status_redirects_to_model", async () => {
  await start("#/settings/datamodel/article/status")
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
  await vi.waitFor(() => expect(window.location.hash).toBe("#/settings/datamodel/article"))
  expect(screen.queryByText("Dieses Feld gibt es nicht mehr.")).toBeNull()
})

test("archive_from_table_sets_page_busy", async () => {
  let finish = () => {}
  await open(async (api) => {
    await api.customFieldCreate("company", textField("Erstes"))
    await api.customFieldCreate("company", textField("Zweites"))
    const archive = api.customFieldArchive.bind(api)
    api.customFieldArchive = (id) => new Promise((resolve) => { finish = () => resolve(archive(id)) })
  })
  const user = userEvent.setup()
  await user.click(within(ownFields()).getByRole("button", { name: "Erstes archivieren" }))
  const ask = await screen.findByRole("alertdialog", { name: "Feld „Erstes“ archivieren?" })
  await user.click(within(ask).getByRole("button", { name: "Archivieren" }))
  await vi.waitFor(() => expect(within(ownFields()).getByRole("button", { name: "Zweites nach oben" })).toBeDisabled())
  expect(within(ownFields()).getByRole("button", { name: "Zweites archivieren" })).toBeDisabled()
  finish()
  await vi.waitFor(() => expect(within(ownFields()).queryByText("Erstes")).toBeNull())
  expect(within(ownFields()).getByRole("button", { name: "Zweites archivieren" })).toBeEnabled()
})

test("history_marks_revisions_of_the_shared_customer_model", async () => {
  await open(async (api) => {
    const old = await api.customFieldCreate("company", textField("Branche"))
    await api.customFieldCreate("company", textField("Größe"))
    // Vor der Trennung schrieb der Core Firmen- und Kontaktfelder unter dem Modell `customer`.
    const list = api.customRevisions.bind(api)
    api.customRevisions = async () => (await list()).map((r) => (r.fieldId === old.id ? { ...r, model: "customer" as const } : r))
  })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Verlauf" }))
  const history = within(await screen.findByRole("dialog", { name: "Verlauf" })).getByRole("list", { name: "Verlauf" })
  const old = within(history).getByText("Feld „Branche“ angelegt").closest("li")!
  expect(within(old).getByText("gemeinsames Kundenmodell (vor der Trennung)")).toBeInTheDocument()
  const current = within(history).getByText("Feld „Größe“ angelegt").closest("li")!
  expect(within(current).queryByText(/gemeinsames Kundenmodell/)).toBeNull()
})
