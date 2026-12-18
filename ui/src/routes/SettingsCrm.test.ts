import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

type Api = ReturnType<typeof createFakeApi>

async function open(setup?: (api: Api) => Promise<void>, hash = "#/settings/datamodel/company/status") {
  const api = createFakeApi()
  await setup?.(api)
  window.location.hash = hash
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  return api
}

const statusList = () => screen.findByRole("list", { name: "Status" })
const labels = (list: HTMLElement) =>
  within(list).getAllByRole("textbox").map((i) => (i as HTMLInputElement).value)

test("status_page_only_for_company_and_contact", async () => {
  await open()
  expect(await screen.findByRole("heading", { name: "Status" })).toBeInTheDocument()
  expect(labels(await statusList())).toEqual(["Lead", "Interessent", "Kunde", "Inaktiv"])
  window.location.hash = "#/settings/datamodel/person/status"
  window.dispatchEvent(new HashChangeEvent("hashchange"))
  expect(await screen.findByRole("link", { name: "Kontakt" })).toHaveAttribute("href", "#/settings/datamodel/person")
  expect(labels(await statusList())).toEqual(["Lead", "Interessent", "Kunde", "Inaktiv"])
  window.location.hash = "#/settings/datamodel/project/status"
  window.dispatchEvent(new HashChangeEvent("hashchange"))
  expect(await screen.findByRole("table", { name: "Felder" })).toBeInTheDocument()
  expect(screen.queryByRole("list", { name: "Status" })).toBeNull()
})

test("renames_and_recolors_a_status", async () => {
  const api = await open()
  const user = userEvent.setup()
  const list = await statusList()
  const lead = within(list).getByRole("textbox", { name: "Bezeichnung von Lead" })
  await user.clear(lead)
  await user.type(lead, "Neu{Enter}")
  await vi.waitFor(async () => expect((await api.crmStatuses("company"))[0].label).toBe("Neu"))

  const color = within(list).getByRole("combobox", { name: "Farbe von Interessent" })
  expect(color).toHaveTextContent("Blau")
  await user.click(color)
  await user.click(await screen.findByRole("option", { name: "Lila" }))
  await vi.waitFor(async () => expect((await api.crmStatuses("company"))[1].color).toBe("purple"))
  expect((await api.crmStatuses("person"))[1].color).toBe("blue")
})

test("reorders_statuses_with_buttons", async () => {
  const api = await open()
  const user = userEvent.setup()
  const list = await statusList()
  expect(within(list).getByRole("button", { name: "Lead nach oben" })).toBeDisabled()
  await user.click(within(list).getByRole("button", { name: "Interessent nach oben" }))
  await vi.waitFor(async () => expect((await api.crmStatuses("company")).map((s) => s.label)).toEqual(["Interessent", "Lead", "Kunde", "Inaktiv"]))
  await vi.waitFor(() => expect(labels(list)).toEqual(["Interessent", "Lead", "Kunde", "Inaktiv"]))
})

test("archives_restores_and_adds_statuses", async () => {
  const api = await open()
  const user = userEvent.setup()
  const list = await statusList()
  await user.click(within(list).getByRole("button", { name: "Inaktiv archivieren" }))
  await vi.waitFor(async () => expect((await api.crmStatuses("company"))[3].archived).toBe(true))
  const restore = await within(list).findByRole("button", { name: "Inaktiv wiederherstellen" })
  expect(within(list).getByText("archiviert")).toBeInTheDocument()
  await user.click(restore)
  await vi.waitFor(async () => expect((await api.crmStatuses("company"))[3].archived).toBe(false))

  await user.type(screen.getByRole("textbox", { name: "Neuer Status" }), "Partner")
  await user.click(screen.getByRole("button", { name: "Status hinzufügen" }))
  await vi.waitFor(async () => expect((await api.crmStatuses("company")).map((s) => s.label)).toContain("Partner"))
  await vi.waitFor(() => expect(labels(list)).toEqual(["Lead", "Interessent", "Kunde", "Inaktiv", "Partner"]))
  expect(screen.getByRole("textbox", { name: "Neuer Status" })).toHaveValue("")
})

test("deleting_a_used_status_shows_the_core_message", async () => {
  const api = await open(async (api) => {
    await api.customersCreate({
      customerNumber: "", companyName: "ACME GmbH", contactName: "", street: "Hauptstraße 1", postalCode: "10115",
      city: "Berlin", country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic",
      paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
      kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
    })
  })
  const user = userEvent.setup()
  const list = await statusList()
  await user.click(within(list).getByRole("button", { name: "Lead löschen" }))
  const section = screen.getByRole("region", { name: "Status" })
  expect(await within(section).findByRole("alert")).toHaveTextContent(
    "Status „Lead“ wird noch von 1 Datensätzen verwendet – erst umstellen oder archivieren",
  )
  expect((await api.crmStatuses("company")).map((s) => s.label)).toContain("Lead")

  await user.click(within(list).getByRole("button", { name: "Inaktiv löschen" }))
  await vi.waitFor(async () => expect((await api.crmStatuses("company")).map((s) => s.label)).toEqual(["Lead", "Interessent", "Kunde"]))
  await vi.waitFor(() => expect(within(section).queryByRole("alert")).toBeNull())
})

test("status_after_first_invoice", async () => {
  const api = await open()
  const user = userEvent.setup()
  const select = await screen.findByRole("combobox", { name: "Nach erster Rechnung" })
  expect(select).toHaveTextContent("Kunde")
  await user.click(select)
  const options = within(await screen.findByRole("listbox")).getAllByRole("option").map((o) => o.textContent)
  expect(options).toEqual(["nicht ändern", "Lead", "Interessent", "Kunde", "Inaktiv"])
  await user.click(screen.getByRole("option", { name: "nicht ändern" }))
  await vi.waitFor(async () => expect(await api.crmStatusAfterFirstInvoice("company")).toBeNull())

  window.location.hash = "#/settings/datamodel/person/status"
  window.dispatchEvent(new HashChangeEvent("hashchange"))
  await screen.findByRole("link", { name: "Kontakt" })
  const person = await screen.findByRole("combobox", { name: "Nach erster Rechnung" })
  await vi.waitFor(() => expect(person).toHaveTextContent("Kunde"))
  await user.click(person)
  await user.click(await screen.findByRole("option", { name: "Interessent" }))
  const interested = (await api.crmStatuses("person"))[1]
  await vi.waitFor(async () => expect(await api.crmStatusAfterFirstInvoice("person")).toBe(interested.id))
})

test("manages_tags_on_their_own_page", async () => {
  const api = await open(async (api) => {
    await api.tagCreate("VIP", "purple")
  }, "#/settings/tags")
  const user = userEvent.setup()
  const nav = screen.getByRole("navigation", { name: "Einstellungen" })
  expect(within(nav).getByRole("link", { name: "Tags" })).toHaveAttribute("aria-current", "page")
  expect(await screen.findByRole("heading", { name: "Tags" })).toBeInTheDocument()
  expect(screen.queryByRole("table", { name: "Felder" })).toBeNull()
  const list = await screen.findByRole("list", { name: "Tags" })
  expect(labels(list)).toEqual(["VIP"])

  await user.type(screen.getByRole("textbox", { name: "Neuer Tag" }), "B2B")
  await user.click(screen.getByRole("button", { name: "Tag hinzufügen" }))
  await vi.waitFor(() => expect(labels(list)).toEqual(["B2B", "VIP"]))

  const vip = within(list).getByRole("textbox", { name: "Bezeichnung von VIP" })
  await user.clear(vip)
  await user.type(vip, "Top")
  await user.tab()
  await vi.waitFor(async () => expect((await api.tagsList()).map((t) => t.label)).toEqual(["B2B", "Top"]))

  await user.click(within(list).getByRole("combobox", { name: "Farbe von B2B" }))
  await user.click(await screen.findByRole("option", { name: "Grün" }))
  await vi.waitFor(async () => expect((await api.tagsList())[0].color).toBe("green"))

  await user.click(await within(list).findByRole("button", { name: "Top archivieren" }))
  await vi.waitFor(async () => expect((await api.tagsList())[1].archived).toBe(true))
  await user.click(await within(list).findByRole("button", { name: "Top wiederherstellen" }))
  await vi.waitFor(async () => expect((await api.tagsList())[1].archived).toBe(false))

  await user.click(screen.getByRole("button", { name: "Tag hinzufügen" }))
  expect(await within(screen.getByRole("region", { name: "Tags" })).findByRole("alert")).toHaveTextContent("Bezeichnung fehlt")
})
