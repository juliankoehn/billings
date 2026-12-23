import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { RecurringInput } from "../lib/api/generated/RecurringInput"

async function seed() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], today: "2026-12-02" })
  const [acme] = await api.customersList()
  return { api, acme }
}

function template(customerId: string, extra: Partial<RecurringInput> = {}): RecurringInput {
  return {
    name: "Wartung", customerId, lines: [{ articleId: null, title: "Wartung {Monat}", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100", taxRate: "19", timeEntryIds: [], offerLineId: null }],
    introText: "", closingText: "", paymentDays: 14, paymentMethodIds: [], buyerReference: "", orderReference: "",
    intervalMonths: 1, day: 1, nextDate: "2027-01-01", endDate: null, active: true, periodMode: "previous", ...extra,
  }
}

function start(hash: string, api: ReturnType<typeof createFakeApi>) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("lists templates and pauses and deletes them", async () => {
  const { api, acme } = await seed()
  await api.recurringCreate(template(acme.id, { intervalMonths: 3 }))
  start("#/recurring", api)
  const table = await screen.findByRole("table", { name: "Vorlagen" })
  const row = (await within(table).findByRole("link", { name: "Wartung" })).closest("tr")!
  expect(row).toHaveTextContent("ACME GmbH")
  expect(row).toHaveTextContent("Alle 3 Monate")
  expect(row).toHaveTextContent("01.01.2027")
  const user = userEvent.setup()
  await user.click(within(row).getByRole("button", { name: "Wartung pausieren" }))
  await vi.waitFor(() => expect(row).toHaveTextContent("Pausiert"))
  expect(api.calls.recurringUpdate.at(-1)![1]).toMatchObject({ active: false })
  await user.click(within(row).getByRole("button", { name: "Wartung löschen" }))
  await user.click(await screen.findByRole("button", { name: "Löschen" }))
  await vi.waitFor(() => expect(api.calls.recurringDelete).toHaveLength(1))
  expect(await screen.findByText(/Noch keine Vorlagen/)).toBeInTheDocument()
})

test("creates a template", async () => {
  const { api, acme } = await seed()
  start("#/recurring/new", api)
  const user = userEvent.setup()
  await user.type(await screen.findByRole("textbox", { name: "Name" }), "Hosting")
  await user.type(screen.getByRole("combobox", { name: "Empfänger" }), "ACME")
  await user.click(await screen.findByRole("option", { name: "ACME GmbH" }))
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Hosting {{Monat}")
  await user.type(screen.getByRole("textbox", { name: "Einzelpreis Position 1" }), "49,50")
  await user.click(screen.getByRole("combobox", { name: "Tag" }))
  await user.click(await screen.findByRole("option", { name: "Monatsletzter" }))
  await user.click(screen.getByRole("button", { name: "Vorlage speichern" }))
  await vi.waitFor(() => expect(api.calls.recurringCreate).toHaveLength(1))
  expect(api.calls.recurringCreate[0][0]).toMatchObject({
    name: "Hosting", customerId: acme.id, intervalMonths: 1, day: null, periodMode: "previous", active: true,
    lines: [{ title: "Hosting {Monat}", unitPrice: "49.50" }],
  })
  expect(await screen.findByRole("table", { name: "Vorlagen" })).toBeInTheDocument()
})

test("edits an interval given in years", async () => {
  const { api, acme } = await seed()
  const r = await api.recurringCreate(template(acme.id, { intervalMonths: 24 }))
  start(`#/recurring/${r.id}`, api)
  const count = await screen.findByRole("textbox", { name: "Alle" })
  await vi.waitFor(() => expect(count).toHaveValue("2"))
  const user = userEvent.setup()
  await user.clear(count)
  await user.type(count, "1")
  await user.click(screen.getByRole("button", { name: "Vorlage speichern" }))
  await vi.waitFor(() => expect(api.calls.recurringUpdate).toHaveLength(1))
  expect(api.calls.recurringUpdate[0][1]).toMatchObject({ intervalMonths: 12 })
})

test("due templates become drafts flagged in the invoice list", async () => {
  const { api, acme } = await seed()
  await api.recurringCreate(template(acme.id, { day: 1, nextDate: "2026-12-01" }))
  start("#/invoices", api)
  expect(await screen.findByText("1 wiederkehrende Rechnung als Entwurf angelegt")).toBeInTheDocument()
  const table = await screen.findByRole("table", { name: "Vorgänge" })
  const row = (await within(table).findByRole("link", { name: "Rechnung Entwurf öffnen" })).closest("tr")!
  expect(within(row).getByText("Fällig")).toBeInTheDocument()
})

test("takes an invoice over as a template", async () => {
  const { api, acme } = await seed()
  const draft = await api.invoicesCreateDraft(acme.id)
  await api.invoicesUpdateDraft(draft.id, {
    customerId: acme.id, invoiceDate: draft.invoiceDate, serviceTime: draft.serviceTime, paymentDays: 7,
    buyerReference: "", orderReference: "", introText: "Für {Monat}", closingText: "", paymentMethodIds: [], projectId: null, timeReport: false,
    lines: template(acme.id).lines,
  })
  start(`#/invoices/${draft.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Als Vorlage übernehmen" }))
  const name = await screen.findByRole("textbox", { name: "Name" })
  await vi.waitFor(() => expect(name).toHaveValue("ACME GmbH"))
  expect(screen.getByRole("textbox", { name: "Bezeichnung Position 1" })).toHaveValue("Wartung {Monat}")
  await user.click(screen.getByRole("button", { name: "Vorlage speichern" }))
  await vi.waitFor(() => expect(api.calls.recurringCreate?.[0]?.[0]).toMatchObject({ paymentDays: 7, introText: "Für {Monat}" }))
})
