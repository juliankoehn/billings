import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../../App.svelte"
import { createFakeApi } from "../../lib/api/fake"
import type { FieldInput } from "../../lib/api/generated/FieldInput"
import { compareCells, formatCell } from "../../lib/customColumns"

type Api = ReturnType<typeof createFakeApi>

const field = (label: string, extra: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...extra,
})

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

async function customersWith(names: string[]) {
  const api = createFakeApi({ customers: names.map((companyName) => ({ companyName })) })
  const list = await api.customersList()
  const byName = (n: string) => list.find((c) => c.companyName === n)!
  return { api, byName }
}

const table = () => screen.findByRole("table", { name: "Firmen" })
const rowNames = (t: HTMLElement) =>
  within(t).getAllByRole("row").slice(1).map((r) => within(r).getAllByRole("cell")[0].textContent?.trim() ?? "")

test("pick_column_shows_values_and_persists", async () => {
  const { api, byName } = await customersWith(["ACME GmbH", "Beta AG"])
  const branch = await api.customFieldCreate("customer", field("Branche"))
  const acme = byName("ACME GmbH")
  await api.customersUpdate(acme.id, { ...acme, custom: { [branch.id]: { type: "text", value: "Maschinenbau" } } })
  const save = vi.spyOn(api, "listViewSave")
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "ACME GmbH" })
  expect(within(t).queryByRole("columnheader", { name: "Branche" })).not.toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "Spalten" }))
  const dialog = await screen.findByRole("dialog", { name: "Spalten" })
  await user.click(within(dialog).getByRole("checkbox", { name: "Branche" }))

  const header = await within(t).findByRole("columnheader", { name: "Branche" })
  expect(header).toBeInTheDocument()
  const acmeRow = within(t).getByRole("link", { name: "ACME GmbH" }).closest("tr")!
  expect(within(acmeRow).getByRole("cell", { name: "Maschinenbau" })).toBeInTheDocument()
  const betaRow = within(t).getByRole("link", { name: "Beta AG" }).closest("tr")!
  expect(within(betaRow).getAllByRole("cell").at(-1)).toHaveTextContent("–")
  await vi.waitFor(() => expect(save).toHaveBeenCalled())
  expect(save.mock.calls.at(-1)).toEqual(["customers", { columns: [branch.id], sort: null }])
  expect(await api.listViewGet("customers")).toEqual({ columns: [branch.id], sort: null })
})

test("sort_by_number_column_numeric", async () => {
  const { api, byName } = await customersWith(["A", "B", "C", "D"])
  const size = await api.customFieldCreate("customer", field("Mitarbeiter", { fieldType: "number" }))
  const set = async (name: string, value: string) => {
    const c = byName(name)
    await api.customersUpdate(c.id, { ...c, custom: { [size.id]: { type: "number", value } } })
  }
  await set("A", "10")
  await set("B", "9")
  await set("C", "100")
  await api.listViewSave("customers", { columns: [size.id], sort: null })
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  const header = await within(t).findByRole("columnheader", { name: /Mitarbeiter/ })

  await user.click(within(header).getByRole("button"))
  await vi.waitFor(() => expect(rowNames(t)).toEqual(["B", "A", "C", "D"]))
  expect(header).toHaveAttribute("aria-sort", "ascending")

  await user.click(within(header).getByRole("button"))
  await vi.waitFor(() => expect(rowNames(t)).toEqual(["C", "A", "B", "D"]))
  expect(header).toHaveAttribute("aria-sort", "descending")
  expect(await api.listViewGet("customers")).toEqual({ columns: [size.id], sort: { column: size.id, descending: true } })
})

test("filter_chip_filters_and_clears", async () => {
  const { api, byName } = await customersWith(["ACME GmbH", "Beta AG", "Gamma KG"])
  const branch = await api.customFieldCreate("customer", field("Branche"))
  for (const [name, value] of [["ACME GmbH", "Maschinenbau"], ["Beta AG", "Handel"]]) {
    const c = byName(name)
    await api.customersUpdate(c.id, { ...c, custom: { [branch.id]: { type: "text", value } } })
  }
  const filter = vi.spyOn(api, "customListFilter")
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "Gamma KG" })

  await user.click(screen.getByRole("button", { name: "Filter" }))
  const dialog = await screen.findByRole("dialog", { name: "Filter hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "enthält" }), "maschinen")
  await user.click(within(dialog).getByRole("button", { name: "Filter anwenden" }))

  const chips = await screen.findByRole("list", { name: "Aktive Filter" })
  expect(within(chips).getByText("Branche enthält „maschinen“")).toBeInTheDocument()
  expect(filter).toHaveBeenLastCalledWith("company", [{ kind: "field", value: { fieldId: branch.id, op: { op: "contains", value: "maschinen" } } }])
  await vi.waitFor(() => expect(rowNames(t)).toEqual(["ACME GmbH"]))

  await user.click(within(chips).getByRole("button", { name: "Filter entfernen: Branche enthält „maschinen“" }))
  await vi.waitFor(() => expect(rowNames(t)).toEqual(["ACME GmbH", "Beta AG", "Gamma KG"]))
  expect(screen.queryByRole("list", { name: "Aktive Filter" })).not.toBeInTheDocument()
})

test("range_filter_reads_german_numbers", async () => {
  const { api, byName } = await customersWith(["A", "B"])
  const area = await api.customFieldCreate("customer", field("Fläche", { fieldType: "number" }))
  for (const [name, value] of [["A", "1234.5"], ["B", "2"]]) {
    const c = byName(name)
    await api.customersUpdate(c.id, { ...c, custom: { [area.id]: { type: "number", value } } })
  }
  const filter = vi.spyOn(api, "customListFilter")
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("link", { name: "B" })
  await user.click(screen.getByRole("button", { name: "Filter" }))
  const dialog = await screen.findByRole("dialog", { name: "Filter hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "von" }), "1.000,5")
  await user.click(within(dialog).getByRole("button", { name: "Filter anwenden" }))
  expect(filter).toHaveBeenLastCalledWith("company", [{ kind: "field", value: { fieldId: area.id, op: { op: "range", value: { from: "1000.5", to: null } } } }])
  await vi.waitFor(() => expect(rowNames(t)).toEqual(["A"]))
  expect(screen.getByText("Fläche ab 1.000,5")).toBeInTheDocument()
})

test("archived_field_column_disappears", async () => {
  const { api } = await customersWith(["ACME GmbH"])
  const branch = await api.customFieldCreate("customer", field("Branche"))
  const region = await api.customFieldCreate("customer", field("Region"))
  await api.listViewSave("customers", { columns: [branch.id, region.id], sort: { column: branch.id, descending: false } })
  await api.customFieldArchive(branch.id)
  start("#/companies", api)
  const user = userEvent.setup()
  const t = await table()
  await within(t).findByRole("columnheader", { name: /Region/ })
  expect(within(t).queryByRole("columnheader", { name: /Branche/ })).not.toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "Spalten" }))
  const dialog = await screen.findByRole("dialog", { name: "Spalten" })
  expect(within(dialog).queryByRole("checkbox", { name: "Branche" })).not.toBeInTheDocument()
  expect(within(dialog).getByRole("checkbox", { name: "Region" })).toBeChecked()
})

test.each([
  ["article", "articles", "#/products", "Produkte"],
  ["project", "projects", "#/projects", "Projekte"],
  ["offer", "offers", "#/offers", "Angebote"],
  ["invoice", "invoices", "#/invoices", "Vorgänge"],
] as const)("other_lists_offer_columns: %s", async (model, list, hash, name) => {
  const api = createFakeApi()
  const cost = await api.customFieldCreate(model, field("Kostenstelle"))
  await api.listViewSave(list, { columns: [cost.id], sort: null })
  start(hash, api)
  const t = await screen.findByRole("table", { name })
  expect(await within(t).findByRole("columnheader", { name: /Kostenstelle/ })).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Spalten" })).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Filter" })).toBeInTheDocument()
})

describe("formatCell", () => {
  const base = { id: "f", model: "customer", column: "f_x", key: "x", label: "X", required: false, linkModel: null, showOnDocuments: false, position: 0, status: "active", createdAt: "", updatedAt: "", appliesTo: null } as const
  test("formats_by_type", () => {
    expect(formatCell({ ...base, fieldType: "number", options: [] }, { type: "number", value: "1234.5" }, {})).toBe("1.234,5")
    expect(formatCell({ ...base, fieldType: "date", options: [] }, { type: "date", value: "2026-12-17" }, {})).toBe("17.12.2026")
    expect(formatCell({ ...base, fieldType: "boolean", options: [] }, { type: "bool", value: false }, {})).toBe("Nein")
    expect(formatCell({ ...base, fieldType: "text", options: [] }, undefined, {})).toBe("–")
    const link = { ...base, fieldType: "link" as const, options: [], linkModel: "customer" as const }
    expect(formatCell(link, { type: "link", value: "c1" }, { customer: [{ value: "c1", label: "ACME" }] })).toBe("ACME")
    expect(formatCell(link, { type: "link", value: "gone" }, { customer: [] })).toBe("(gelöscht)")
  })
  test("compares_numbers_and_dates", () => {
    const num = { ...base, fieldType: "number" as const, options: [] }
    expect(compareCells(num, { type: "number", value: "9" }, { type: "number", value: "10" })).toBeLessThan(0)
    expect(compareCells(num, undefined, { type: "number", value: "10" })).toBeGreaterThan(0)
    const date = { ...base, fieldType: "date" as const, options: [] }
    expect(compareCells(date, { type: "date", value: "2026-01-02" }, { type: "date", value: "2025-12-31" })).toBeGreaterThan(0)
  })
})
