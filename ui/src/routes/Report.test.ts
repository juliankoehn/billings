import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { ReportFilter } from "../lib/api/generated/ReportFilter"

export async function seedReport() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Beta AG" }], today: "2026-12-10" })
  const [acme, beta] = await api.customersList()
  const consulting = await api.articlesCreate({ title: "Beratung", description: "", unitCode: "HUR", unitPrice: "100", taxRate: "19" })
  const issue = async (customerId: string, date: string, lines: { title: string; quantity: string; unitPrice: string; unitCode?: string; articleId?: string | null }[]) => {
    const draft = await api.invoicesCreateDraft(customerId)
    await api.invoicesUpdateDraft(draft.id, {
      ...draft,
      invoiceDate: date,
      lines: lines.map((l) => ({ articleId: l.articleId ?? null, title: l.title, description: "", quantity: l.quantity, unitCode: l.unitCode ?? "HUR", unitPrice: l.unitPrice, taxRate: "19", timeEntryIds: [] })),
    })
    return api.invoicesIssue(draft.id)
  }
  return { api, acme, beta, consulting, issue }
}

export const year = (y: number, extra: Partial<ReportFilter> = {}): ReportFilter => ({
  from: `${y}-01-01`, to: `${y}-12-31`, basis: "invoiceDate", articleIds: [], customerIds: [], projectIds: [], ...extra,
})

test("fake report counts and cancels like core", async () => {
  const { api, acme, consulting, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "2", unitPrice: "100", articleId: consulting.id }])
  const gone = await issue(acme.id, "2026-11-03", [{ title: "Sonst", quantity: "1", unitPrice: "50", unitCode: "C62" }])
  await api.invoicesCancel(gone.id)
  const r = await api.reportsRun(year(2026))
  expect(r.totals).toMatchObject({ net: "200", invoices: 1, hours: "2", tax: "38", gross: "238" })
  expect(r.byService.map((g) => [g.label, g.net])).toEqual([
    ["Beratung", "200"],
    ["Ohne Produkt", "0"],
  ])
  const filtered = await api.reportsRun(year(2026, { articleIds: [consulting.id] }))
  expect(filtered.totals).toMatchObject({ net: "200", tax: null, gross: null })
})

type FakeApi = Awaited<ReturnType<typeof seedReport>>["api"]

function start(api: FakeApi, hash = "#/report") {
  window.location.hash = hash
  render(App, { props: { api } })
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] })
  vi.setSystemTime(new Date("2026-12-10T10:00:00"))
})
afterEach(() => vi.useRealTimers())

const tile = (label: string) => screen.getByRole("group", { name: label })

test("shows totals for the current year", async () => {
  const { api, acme, consulting, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "2", unitPrice: "100", articleId: consulting.id }])
  start(api)
  await screen.findByRole("heading", { level: 1, name: "Auswertung" })
  await vi.waitFor(() => expect(tile("Netto")).toHaveTextContent("200,00"))
  expect(tile("Rechnungen")).toHaveTextContent("1")
  expect(tile("Stunden")).toHaveTextContent("2")
  expect(api.calls.reportsRun.at(-1)![0]).toMatchObject({ from: "2026-01-01", to: "2026-12-31", basis: "invoiceDate" })
})

test("payment basis switches the query", async () => {
  const { api } = await seedReport()
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("radio", { name: "Zahlungseingang" }))
  await vi.waitFor(() => expect(api.calls.reportsRun.at(-1)![0]).toMatchObject({ basis: "paymentDate" }))
})

test("service filter hides tax and gross", async () => {
  const { api, acme, consulting, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "2", unitPrice: "100", articleId: consulting.id }])
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("combobox", { name: "Leistung" }))
  await user.click(await screen.findByRole("option", { name: "Beratung" }))
  await user.keyboard("{Escape}")
  await vi.waitFor(() => expect(api.calls.reportsRun.at(-1)![0]).toMatchObject({ articleIds: [consulting.id] }))
  expect(await screen.findByText("USt und Brutto nur ohne Leistungsfilter")).toBeInTheDocument()
  expect(tile("Brutto")).toHaveTextContent("–")
})

test("groups switch to customers", async () => {
  const { api, acme, beta, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "A", quantity: "1", unitPrice: "100" }])
  await issue(beta.id, "2026-11-03", [{ title: "B", quantity: "1", unitPrice: "300" }])
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("radio", { name: "Kunde" }))
  const groups = screen.getByRole("table", { name: "Gruppen" })
  const rows = within(groups).getAllByRole("row").slice(1)
  expect(rows.map((r) => within(r).getAllByRole("cell")[0].textContent)).toEqual(["Beta AG", "ACME GmbH"])
})

test("bookings link to their invoice", async () => {
  const { api, acme, issue } = await seedReport()
  const inv = await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "1", unitPrice: "100" }])
  start(api)
  const table = await screen.findByRole("table", { name: "Buchungen" })
  expect(await within(table).findByRole("link", { name: inv.number! })).toHaveAttribute("href", `#/invoices/${inv.id}`)
})

test("export csv calls save as", async () => {
  const { api } = await seedReport()
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Exportieren…" }))
  await user.click(await screen.findByRole("menuitem", { name: "CSV" }))
  await vi.waitFor(() => expect(api.calls.reportsSaveAs?.[0]?.[1]).toBe("csv"))
})

test("print passes grouping and bookings option", async () => {
  const { api, acme, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "1", unitPrice: "100" }])
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("radio", { name: "Monat" }))
  await user.click(screen.getByRole("checkbox", { name: "Buchungen mitdrucken" }))
  await user.click(screen.getByRole("button", { name: "Drucken / als PDF…" }))
  await vi.waitFor(() =>
    expect(api.calls.reportsSaveAs?.[0]).toEqual([expect.anything(), "pdf", { groupBy: "month", withBookings: true }]),
  )
})

test("empty period shows the empty state", async () => {
  const { api } = await seedReport()
  start(api)
  expect(await screen.findByText("Keine Buchungen in diesem Zeitraum")).toBeInTheDocument()
})

test("previous period moves one year back", async () => {
  const { api } = await seedReport()
  start(api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Vorheriger Zeitraum" }))
  await vi.waitFor(() => expect(api.calls.reportsRun.at(-1)![0]).toMatchObject({ from: "2025-01-01", to: "2025-12-31" }))
  expect(screen.getByText("2025")).toBeInTheDocument()
})

