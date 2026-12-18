import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { type FakeApi, projectInput, seedProjects } from "./projectFixtures"

function start(hash: string, api: FakeApi) {
  window.location.hash = hash
  render(App, { props: { api } })
}

async function projectWithService() {
  const { api, acme } = await seedProjects()
  const dev = await api.articlesCreate({ title: "Entwicklung", description: "", unitCode: "HUR", unitPrice: "95", taxRate: "19" })
  const consult = await api.articlesCreate({ title: "Beratung", description: "", unitCode: "HUR", unitPrice: "110", taxRate: "19" })
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch", {
    rates: [{ articleId: dev.id, hourlyRate: null }, { articleId: consult.id, hourlyRate: null }],
  }))
  return { api, p, dev, consult }
}

test("records time", async () => {
  const { api, p } = await projectWithService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Zeit erfassen" })
  await user.type(within(form).getByRole("textbox", { name: "Dauer" }), "1:30")
  await user.type(within(form).getByRole("textbox", { name: "Notiz" }), "Startseite")
  await user.click(within(form).getByRole("button", { name: "Erfassen" }))
  const table = await screen.findByRole("table", { name: "Zeiteinträge" })
  expect(await within(table).findByText("Startseite")).toBeInTheDocument()
  expect(within(table).getByText("1:30 h")).toBeInTheDocument()
  expect(api.calls.timeCreate[0][0]).toMatchObject({ minutes: 90, note: "Startseite", billable: true })
})

test("records time on a service", async () => {
  const { api, p, consult } = await projectWithService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Zeit erfassen" })
  await user.click(within(form).getByRole("combobox", { name: "Leistung" }))
  await user.click(await screen.findByRole("option", { name: "Beratung" }))
  await user.type(within(form).getByRole("textbox", { name: "Dauer" }), "45m")
  await user.click(within(form).getByRole("button", { name: "Erfassen" }))
  await vi.waitFor(() => expect(api.calls.timeCreate?.[0]?.[0]).toMatchObject({ minutes: 45, articleId: consult.id }))
})

test("rejects invalid duration", async () => {
  const { api, p } = await projectWithService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Zeit erfassen" })
  await user.type(within(form).getByRole("textbox", { name: "Dauer" }), "viel")
  await user.click(within(form).getByRole("button", { name: "Erfassen" }))
  expect(await within(form).findByText("Dauer z. B. 1:30, 1,5 oder 90m")).toBeInTheDocument()
  expect(api.calls.timeCreate).toBeUndefined()
})

test("starts and stops timer", async () => {
  const { api, p } = await projectWithService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Timer starten" }))
  const badge = await screen.findByRole("link", { name: /Timer läuft: Relaunch/ })
  expect(badge).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Timer stoppen" }))
  await vi.waitFor(() => expect(screen.queryByRole("link", { name: /Timer läuft/ })).not.toBeInTheDocument())
  expect(api.calls.timeStop).toHaveLength(1)
})

test("bills hours into a new draft", async () => {
  const { api, p } = await projectWithService()
  await api.timeCreate({ projectId: p.id, date: "2026-11-03", minutes: 90, note: "A", articleId: null, billable: true })
  await api.timeCreate({ projectId: p.id, date: "2026-11-04", minutes: 30, note: "B", articleId: null, billable: true })
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Buchungen abrechnen" }))
  const dialog = await screen.findByRole("dialog", { name: "Buchungen abrechnen" })
  expect(within(dialog).getAllByRole("checkbox", { checked: true })).toHaveLength(2)
  await user.click(within(dialog).getByRole("radio", { name: "Eine Position" }))
  await user.click(within(dialog).getByRole("button", { name: "Abrechnen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  expect(api.calls.timeBill[0][0]).toMatchObject({ grouping: "single", draftId: null, timeReport: true })
})

test("nonbillable entry is not offered for billing", async () => {
  const { api, p } = await projectWithService()
  await api.timeCreate({ projectId: p.id, date: "2026-11-03", minutes: 90, note: "Intern", articleId: null, billable: false })
  await api.timeCreate({ projectId: p.id, date: "2026-11-04", minutes: 30, note: "Kunde", articleId: null, billable: true })
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Buchungen abrechnen" }))
  const dialog = await screen.findByRole("dialog", { name: "Buchungen abrechnen" })
  expect(within(dialog).getAllByRole("checkbox")).toHaveLength(1)
  expect(within(dialog).queryByText(/Intern/)).not.toBeInTheDocument()
})

test("billed entry is locked", async () => {
  const { api, p } = await projectWithService()
  const e = await api.timeCreate({ projectId: p.id, date: "2026-11-03", minutes: 90, note: "Fertig", articleId: null, billable: true })
  const inv = await api.timeBill({ projectId: p.id, entryIds: [e.id], grouping: "single", draftId: null, title: null, unitPrice: null, taxRate: null, timeReport: false })
  await api.invoicesIssue(inv.id)
  start(`#/projects/${p.id}`, api)
  const table = await screen.findByRole("table", { name: "Zeiteinträge" })
  const row = (await within(table).findByText("Fertig")).closest("tr")!
  expect(within(row).getByRole("link", { name: /2026-/ })).toBeInTheDocument()
  expect(within(row).queryByRole("button", { name: /löschen/ })).not.toBeInTheDocument()
})

test("hour lines keep quantity read-only and links on save", async () => {
  const { api, p } = await projectWithService()
  const e = await api.timeCreate({ projectId: p.id, date: "2026-11-03", minutes: 90, note: "", articleId: null, billable: true })
  const inv = await api.timeBill({ projectId: p.id, entryIds: [e.id], grouping: "single", draftId: null, title: null, unitPrice: null, taxRate: null, timeReport: true })
  start(`#/invoices/${inv.id}`, api)
  const user = userEvent.setup()
  const qty = await screen.findByRole("textbox", { name: "Menge Position 1" })
  expect(qty).toHaveAttribute("readonly")
  expect(screen.getByText("aus Buchungen")).toBeInTheDocument()
  expect(screen.getByRole("switch", { name: "Stundennachweis anhängen" })).toBeChecked()
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), " Phase 1")
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft.at(-1)?.[1]).toMatchObject({
    timeReport: true,
    lines: [{ title: "Entwicklung Phase 1", timeEntryIds: [e.id] }],
  }))
})

test("week chart summarises hours", async () => {
  const { api, p } = await projectWithService()
  await api.timeCreate({ projectId: p.id, date: "2026-11-30", minutes: 120, note: "", articleId: null, billable: true })
  start(`#/projects/${p.id}`, api)
  const chart = await screen.findByRole("img", { name: /Stunden je Woche/ })
  expect(chart.getAttribute("aria-label")).toContain("2 h")
})

async function projectWithDayService() {
  const { api, acme } = await seedProjects()
  const day = await api.articlesCreate({ title: "Workshop", description: "", unitCode: "DAY", unitPrice: "800", taxRate: "19" })
  const p = await api.projectsCreate(projectInput(acme.id, "Schulung", { rates: [{ articleId: day.id, hourlyRate: null }] }))
  return { api, p, day }
}

test("records days for a day service as a quantity", async () => {
  const { api, p, day } = await projectWithDayService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Zeit erfassen" })
  await user.type(await within(form).findByRole("textbox", { name: "Menge (Tag)" }), "1,5")
  await user.click(within(form).getByRole("button", { name: "Erfassen" }))
  await vi.waitFor(() => expect(api.calls.timeCreate?.[0]?.[0]).toMatchObject({ articleId: day.id, quantity: "1.5", minutes: 0 }))
  const table = await screen.findByRole("table", { name: "Zeiteinträge" })
  expect(await within(table).findByText("1,5 Tag")).toBeInTheDocument()
})

test("rejects an invalid quantity", async () => {
  const { api, p } = await projectWithDayService()
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const form = await screen.findByRole("form", { name: "Zeit erfassen" })
  await user.type(await within(form).findByRole("textbox", { name: "Menge (Tag)" }), "0")
  await user.click(within(form).getByRole("button", { name: "Erfassen" }))
  expect(await within(form).findByText("Menge z. B. 1, 0,5 oder 2,5")).toBeInTheDocument()
  expect(api.calls.timeCreate).toBeUndefined()
})

test("bills days with the service unit and lets the position be overridden", async () => {
  const { api, p, day } = await projectWithDayService()
  await api.timeCreate({ projectId: p.id, date: "2026-11-03", minutes: 0, quantity: "2", note: "", articleId: day.id, billable: true })
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Buchungen abrechnen" }))
  const dialog = await screen.findByRole("dialog", { name: "Buchungen abrechnen" })
  await user.click(within(dialog).getByRole("radio", { name: "Eine Position" }))
  await user.click(within(dialog).getByText("Positionen anpassen (Einheit, Menge, Preis)"))
  await user.type(await within(dialog).findByRole("textbox", { name: "Menge" }), "1")
  await user.type(within(dialog).getByRole("textbox", { name: "Preis netto" }), "1500")
  await user.click(within(dialog).getByRole("button", { name: "Abrechnen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  expect(api.calls.timeBill[0][0]).toMatchObject({ overrides: [{ articleId: day.id, quantity: "1", unitPrice: "1500", unitCode: null }] })
})
