import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../../App.svelte"
import { createFakeApi } from "../../lib/api/fake"
import type { FieldInput } from "../../lib/api/generated/FieldInput"

type Api = ReturnType<typeof createFakeApi>

const field = (label: string, extra: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...extra,
})

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

const section = async (scope: HTMLElement) => within(scope).findByRole("region", { name: "Weitere Angaben" })

async function newCustomerDialog(api: Api) {
  start("#/companies/new", api)
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  const user = userEvent.setup()
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "Neu GmbH")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "50667")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Köln")
  return { dialog, user }
}

async function editCustomerDialog(api: Api, customerId: string) {
  start(`#/companies/${customerId}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Weitere Aktionen" }))
  await user.click(await screen.findByRole("menuitem", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Firma bearbeiten" })
  return { dialog, user }
}

test("renders_fields_in_order_and_marks_required", async () => {
  const api = createFakeApi()
  const cost = await api.customFieldCreate("customer", field("Kostenstelle", { required: true }))
  const branch = await api.customFieldCreate("customer", field("Branche"))
  const old = await api.customFieldCreate("customer", field("Alt"))
  await api.customFieldsReorder("customer", [branch.id, cost.id, old.id])
  await api.customFieldArchive(old.id)
  const { dialog } = await newCustomerDialog(api)
  const own = await section(dialog)
  expect(within(own).getAllByRole("textbox")).toEqual([
    within(own).getByRole("textbox", { name: "Branche" }),
    within(own).getByRole("textbox", { name: "Kostenstelle" }),
  ])
  expect(within(own).getByRole("textbox", { name: "Kostenstelle" })).toBeRequired()
  expect(within(own).getByRole("textbox", { name: "Branche" })).not.toBeRequired()
  expect(within(own).queryByRole("textbox", { name: "Alt" })).not.toBeInTheDocument()
})

test("german_decimal_input", async () => {
  const api = createFakeApi()
  const area = await api.customFieldCreate("customer", field("Fläche", { fieldType: "number" }))
  const volume = await api.customFieldCreate("customer", field("Volumen", { fieldType: "amount" }))
  const create = vi.spyOn(api, "customersCreate")
  const { dialog, user } = await newCustomerDialog(api)
  const own = await section(dialog)
  await user.type(within(own).getByRole("textbox", { name: "Fläche" }), "1,5")
  await user.type(within(own).getByRole("textbox", { name: "Volumen" }), "1.234,50")
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  await vi.waitFor(() => expect(create).toHaveBeenCalledOnce())
  expect(create.mock.calls[0][0].custom).toEqual({
    [area.id]: { type: "number", value: "1.5" },
    [volume.id]: { type: "number", value: "1234.50" },
  })
})

test("missing_required_on_old_record_is_marked", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [acme] = await api.customersList()
  await api.customFieldCreate("customer", field("Kostenstelle", { required: true }))
  const { dialog } = await editCustomerDialog(api, acme.id)
  const own = await section(dialog)
  const input = within(own).getByRole("textbox", { name: "Kostenstelle" })
  expect(within(input.closest("[data-slot=field]") as HTMLElement).getByText("fehlt")).toBeInTheDocument()
})

test("new_record_does_not_mark_required_as_missing", async () => {
  const api = createFakeApi()
  await api.customFieldCreate("customer", field("Kostenstelle", { required: true }))
  const { dialog } = await newCustomerDialog(api)
  const own = await section(dialog)
  expect(within(own).queryByText("fehlt")).not.toBeInTheDocument()
})

test("customer_save_without_section_keeps_values", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const cost = await api.customFieldCreate("customer", field("Kostenstelle"))
  const [acme] = await api.customersList()
  await api.customersUpdate(acme.id, { ...acme, custom: { [cost.id]: { type: "text", value: "KS-1" } } })
  const realValues = api.customValues
  api.customValues = () => new Promise(() => {})
  const update = vi.spyOn(api, "customersUpdate")
  const { dialog, user } = await editCustomerDialog(api, acme.id)
  await user.click(await within(dialog).findByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(update).toHaveBeenCalledOnce())
  expect(update.mock.calls[0][1].custom).toBeUndefined()
  expect(await realValues("customer", acme.id)).toEqual({ [cost.id]: { type: "text", value: "KS-1" } })
})

test("edits_custom_values_and_shows_core_errors_at_the_field", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const mail = await api.customFieldCreate("customer", field("Rechnungsmail", { fieldType: "email" }))
  const [acme] = await api.customersList()
  const { dialog, user } = await editCustomerDialog(api, acme.id)
  const own = await section(dialog)
  const input = within(own).getByRole("textbox", { name: "Rechnungsmail" })
  await user.type(input, "kein-mail")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  expect(await within(input.closest("[data-slot=field]") as HTMLElement).findByText("„Rechnungsmail“ ist keine gültige E-Mail-Adresse")).toBeInTheDocument()
  await user.clear(input)
  await user.type(input, "rechnung@acme.de")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect(await api.customValues("customer", acme.id)).toEqual({ [mail.id]: { type: "text", value: "rechnung@acme.de" } }))
})

test("link_field_searches_target_records", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Partner AG" }] })
  const partner = await api.customFieldCreate("customer", field("Vermittelt durch", { fieldType: "link", linkModel: "customer" }))
  const [acme, other] = await api.customersList()
  const { dialog, user } = await editCustomerDialog(api, acme.id)
  const own = await section(dialog)
  await user.type(within(own).getByRole("combobox", { name: "Vermittelt durch" }), "Part")
  await user.click(await screen.findByRole("option", { name: "Partner AG" }))
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect(await api.customValues("customer", acme.id)).toEqual({ [partner.id]: { type: "link", value: other.id } }))
})

test("required_boolean_can_be_saved_as_no", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [acme] = await api.customersList()
  const ok = await api.customFieldCreate("customer", field("Freigegeben", { fieldType: "boolean", required: true }))
  // Bestehender Datensatz ohne Wert: „Nein“ ist eine gültige Antwort, nicht „fehlt“.
  const { dialog, user } = await editCustomerDialog(api, acme.id)
  const own = await section(dialog)
  expect(within(own).getByRole("switch", { name: /Freigegeben/ })).not.toBeChecked()
  expect(within(own).queryByText("fehlt")).not.toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect(await api.customValues("customer", acme.id)).toEqual({ [ok.id]: { type: "bool", value: false } }))
})

test("new_record_saves_untouched_required_boolean_as_no", async () => {
  const api = createFakeApi()
  const ok = await api.customFieldCreate("customer", field("Freigegeben", { fieldType: "boolean", required: true }))
  const create = vi.spyOn(api, "customersCreate")
  const { dialog, user } = await newCustomerDialog(api)
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  await vi.waitFor(() => expect(create).toHaveBeenCalledOnce())
  expect(create.mock.calls[0][0].custom).toEqual({ [ok.id]: { type: "bool", value: false } })
  await vi.waitFor(async () => expect(await api.customersList()).toHaveLength(1))
})
