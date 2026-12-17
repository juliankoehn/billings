import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import { formatDate } from "../lib/format"
import { seedPeople } from "./recipientFixtures"

const complete = { company: { ...createFakeApiSettings().company, taxNumber: "215/5555/1234" } }

function createFakeApiSettings() {
  return { company: { name: "Julian", ownerName: "", legalForm: "", street: "", postalCode: "", city: "", country: "DE", phone: "", email: "", website: "", taxNumber: "", vatId: "", registerCourt: "", registerNumber: "", managingDirectors: "" } }
}

async function openDraft(settings = {}, customer = {}) {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH", ...customer }], nextNumber: 43, settings })
  const [acme] = await api.customersList()
  const draft = await api.invoicesCreateDraft(acme.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  return { api, draft }
}

async function addLine(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Entwicklung")
  await user.clear(screen.getByRole("textbox", { name: "Menge Position 1" }))
  await user.type(screen.getByRole("textbox", { name: "Menge Position 1" }), "1,5")
  await user.type(screen.getByRole("textbox", { name: "Einzelpreis Position 1" }), "95,00")
}

test("autosave computes totals from German input", async () => {
  const { api } = await openDraft()
  const user = userEvent.setup()
  await addLine(user)
  const total = await screen.findByRole("status", { name: "Gesamtbetrag" }, { timeout: 3000 })
  await vi.waitFor(() => expect(total).toHaveTextContent("169,58"), { timeout: 3000 })
  const saved = api.calls.invoicesUpdateDraft.at(-1)![1] as { lines: { quantity: string; unitPrice: string }[] }
  expect(saved.lines[0]).toMatchObject({ quantity: "1.5", unitPrice: "95.00" })
})

test("invalid number blocks saving and shows an error", async () => {
  await openDraft()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.clear(screen.getByRole("textbox", { name: "Menge Position 1" }))
  await user.type(screen.getByRole("textbox", { name: "Menge Position 1" }), "abc")
  expect(await screen.findByText("Keine gültige Zahl")).toBeInTheDocument()
})

test("issuing with missing tax number lists the problem", async () => {
  await openDraft()
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  const dialog = await screen.findByRole("alertdialog")
  expect(within(dialog).getByText("Steuernummer oder USt-IdNr. fehlt in den Einstellungen")).toBeInTheDocument()
  expect(within(dialog).queryByRole("button", { name: "Jetzt stellen" })).not.toBeInTheDocument()
})

test("issuing for a company without address names the company", async () => {
  await openDraft(complete, { street: "", postalCode: "", city: "" })
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  const dialog = await screen.findByRole("alertdialog")
  expect(within(dialog).getByText(/Adresse von ACME GmbH fehlt/)).toBeInTheDocument()
  expect(within(dialog).queryByRole("button", { name: "Jetzt stellen" })).not.toBeInTheDocument()
})

test("issuing locks the editor", async () => {
  const { api } = await openDraft(complete)
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  const dialog = await screen.findByRole("alertdialog")
  await user.click(within(dialog).getByRole("button", { name: "Jetzt stellen" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Rechnung 2026-0043" })).toBeInTheDocument()
  expect(screen.getByRole("textbox", { name: "Menge Position 1" })).toBeDisabled()
  expect(api.calls.invoicesIssue).toHaveLength(1)
})

test("duplicate from the list opens a new draft", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  window.location.hash = "#/invoices"
  render(App, { props: { api } })
  const user = userEvent.setup()
  const table = await screen.findByRole("table", { name: "Vorgänge" })
  await user.click(await within(table).findByRole("button", { name: "Aktionen für Entwurf ACME GmbH" }))
  await user.click(await screen.findByRole("menuitem", { name: "Duplizieren" }))
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  expect(window.location.hash).toMatch(/^#\/invoices\//)
  expect(window.location.hash).not.toBe(`#/invoices/${draft.id}`)
})

test("a rejected save stops issuing", async () => {
  const { api } = await openDraft(complete)
  const user = userEvent.setup()
  await addLine(user)
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft?.length).toBeGreaterThan(0), { timeout: 3000 })
  const price = screen.getByRole("textbox", { name: "Einzelpreis Position 1" })
  await user.clear(price)
  await user.type(price, "12,34567")
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  expect(await screen.findByText("höchstens 4 Nachkommastellen")).toBeInTheDocument()
  expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument()
  expect(api.calls.invoicesIssueCheck ?? []).toHaveLength(0)
})

test("duplicating a draft saves pending edits first", async () => {
  const { api } = await openDraft()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Frisch getippt")
  await user.type(screen.getByRole("textbox", { name: "Einzelpreis Position 1" }), "10")
  await user.click(screen.getByRole("button", { name: "Duplizieren" }))
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  const saved = api.calls.invoicesUpdateDraft.at(-1)![1] as { lines: { title: string }[] }
  expect(saved.lines[0].title).toBe("Frisch getippt")
})

test("marking as paid asks for the payment date", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], settings: complete, today: "2026-01-02" })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Jetzt stellen" }))
  await user.click(await screen.findByRole("button", { name: "Als bezahlt markieren" }))
  const dialog = await screen.findByRole("dialog", { name: "Zahlungseingang erfassen" })
  const date = within(dialog).getByRole("group", { name: "Zahlungsdatum" })
  expect(date).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Gestern" }))
  await user.click(within(dialog).getByRole("button", { name: "Als bezahlt speichern" }))
  const y = new Date()
  y.setDate(y.getDate() - 1)
  const iso = `${y.getFullYear()}-${String(y.getMonth() + 1).padStart(2, "0")}-${String(y.getDate()).padStart(2, "0")}`
  expect(api.calls.invoicesMarkPaid[0][1]).toBe(iso)
  expect(await screen.findByText(`Bezahlt am ${formatDate(iso)}`)).toBeInTheDocument()
})

test("an empty price is an error, not a 0 € line", async () => {
  const { api } = await openDraft()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Ohne Preis")
  expect(await screen.findByText("Preis fehlt")).toBeInTheDocument()
  await new Promise((r) => setTimeout(r, 800))
  expect(api.calls.invoicesUpdateDraft ?? []).toHaveLength(0)
})

test("line totals follow their line when reordering", async () => {
  const { api, draft } = await openDraftWithLines()
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Position 2 nach oben" }))
  const rows = within(screen.getByRole("table", { name: "Positionen" })).getAllByRole("row").slice(1)
  expect(within(rows[0]).getByRole("textbox", { name: "Bezeichnung Position 1" })).toHaveValue("Zwei")
  expect(rows[0]).toHaveTextContent("200,00")
  expect(rows[1]).toHaveTextContent("100,00")
  void api
  void draft
})

test("a deleted customer stays visible on its draft", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Other AG" }] })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  await api.customersDelete(customer.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Empfänger" })).toHaveValue("ACME GmbH"))
})

async function openDraftWithLines() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  const l = (title: string, price: string) => ({ articleId: null, title, description: "", quantity: "1", unitCode: "HUR", unitPrice: price, taxRate: "19", timeEntryIds: [] })
  await api.invoicesUpdateDraft(draft.id, { ...draft, lines: [l("Eins", "100"), l("Zwei", "200")] })
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  await screen.findByDisplayValue("Zwei")
  return { api, draft }
}

test("cancelling links invoice and cancellation both ways", async () => {
  const { api } = await openDraft(complete)
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Jetzt stellen" }))
  await screen.findByRole("heading", { level: 1, name: "Rechnung 2026-0043" })
  await user.click(screen.getByRole("button", { name: "Stornieren" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Stornieren" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Stornorechnung 2026-0044" })).toBeInTheDocument()
  await user.click(screen.getByRole("link", { name: /Storno zu Rechnung 2026-0043/ }))
  expect(await screen.findByRole("heading", { level: 1, name: "Rechnung 2026-0043" })).toBeInTheDocument()
  expect(screen.getByRole("link", { name: /Storniert durch Stornorechnung 2026-0044/ })).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Storno-PDF öffnen" }))
  expect(api.calls.invoicesOpenPdf.at(-1)![0]).not.toBe(api.calls.invoicesIssue[0][0])
  window.location.hash = "#/invoices"
  const table = await screen.findByRole("table", { name: "Vorgänge" })
  expect(await within(table).findByText(/storniert durch 2026-0044/)).toBeInTheDocument()
})

test("the list can be filtered to cancellations", async () => {
  const { api } = await openDraft(complete)
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Jetzt stellen" }))
  await screen.findByRole("heading", { level: 1, name: "Rechnung 2026-0043" })
  await api.invoicesCancel(api.calls.invoicesIssue[0][0] as string)
  window.location.hash = "#/invoices"
  const table = await screen.findByRole("table", { name: "Vorgänge" })
  await user.click(screen.getByRole("radio", { name: "Stornos" }))
  await vi.waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(2))
  expect(within(table).getByText(/Storno zu 2026-0043/)).toBeInTheDocument()
})

test("an issued invoice can be saved as PDF from editor and list", async () => {
  const { api } = await openDraft(complete)
  const user = userEvent.setup()
  await addLine(user)
  await user.click(screen.getByRole("button", { name: "Rechnung stellen" }))
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Jetzt stellen" }))
  await user.click(await screen.findByRole("button", { name: "PDF speichern unter…" }))
  expect(await screen.findByText("PDF gespeichert")).toBeInTheDocument()
  window.location.hash = "#/invoices"
  const table = await screen.findByRole("table", { name: "Vorgänge" })
  await user.click(await within(table).findByRole("button", { name: "Aktionen für 2026-0043 ACME GmbH" }))
  await user.click(await screen.findByRole("menuitem", { name: "PDF speichern unter…" }))
  await vi.waitFor(() => expect(api.calls.invoicesSavePdfAs).toHaveLength(2))
})

test("open filter includes installments and final invoices", async () => {
  const { seedOffers, offerItem, offerWith } = await import("./offerFixtures")
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersFinalize(o.id)
  const offer = await api.offersAccept(o.id, [])
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "Abschlag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  const issued = await api.invoicesIssue(inst.id)
  window.location.hash = "#/invoices"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 1, name: "Vorgänge" })
  await user.click(screen.getByRole("radio", { name: "Offen" }))
  expect(await screen.findByRole("link", { name: `Abschlagsrechnung ${issued.number} öffnen` })).toBeInTheDocument()
})

test("new invoice for a person of a company sets recipient and attention", async () => {
  const { api, acme, max } = await seedPeople()
  window.location.hash = "#/invoices"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neue Rechnung" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Rechnung" })
  expect(dialog.textContent).not.toMatch(/Kunde/)
  await user.type(within(dialog).getByRole("combobox", { name: "Empfänger" }), "Max")
  await user.click(await screen.findByRole("option", { name: "Max Mustermann – ACME GmbH" }))
  expect(await within(dialog).findByText("z. Hd. Max Mustermann")).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Entwurf anlegen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\/.+/))
  const created = await api.invoicesGet(window.location.hash.split("/")[2])
  expect(created).toMatchObject({ customerId: acme.id, attentionId: max.id })
})

test("new invoice dialog without recipients points to companies and contacts", async () => {
  const api = createFakeApi()
  window.location.hash = "#/invoices"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neue Rechnung" }))
  const dialog = await screen.findByRole("dialog", { name: "Neue Rechnung" })
  expect(dialog.textContent).not.toMatch(/Kunde/)
  expect(within(dialog).getByRole("link", { name: "Neue Firma" })).toHaveAttribute("href", "#/companies/new")
})
