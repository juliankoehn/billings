import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { offerInputOf } from "../lib/documents"
import { type FakeApi, offerItem, offerWith, seedOffers } from "./offerFixtures"
import { seedPeople } from "./recipientFixtures"

function start(hash: string, api: FakeApi) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("editor saves heading text and optional lines", async () => {
  const { api, acme } = await seedOffers()
  const o = await api.offersCreateDraft(acme.id)
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 1, name: /Angebotsentwurf/ })
  await user.click(screen.getByRole("button", { name: "Überschrift" }))
  await user.type(screen.getByRole("textbox", { name: "Überschrift 1 Text" }), "Phase 1")
  await user.click(screen.getByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Konzept")
  await user.type(screen.getByRole("textbox", { name: "Einzelpreis Position 1" }), "800")
  await user.click(screen.getByRole("checkbox", { name: "Position 1 optional" }))
  await vi.waitFor(
    () =>
      expect(api.calls.offersUpdateDraft?.at(-1)?.[1]).toMatchObject({
        lines: [{ kind: "heading", title: "Phase 1" }, { kind: "item", title: "Konzept", unitPrice: "800", optional: true }],
      }),
    { timeout: 3000 },
  )
})

test("finalize assigns a number", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")])
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Angebot abschließen" }))
  expect(await screen.findByRole("heading", { level: 1, name: /Angebot AN-2026-0001/ })).toBeInTheDocument()
})

test("accept with optional selection", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Basis", "1", "1000"), offerItem("Extra", "1", "200", { optional: true })])
  await api.offersFinalize(o.id)
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Angenommen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Angebot angenommen" })
  await user.click(within(dialog).getByRole("checkbox", { name: /Extra/ }))
  await user.click(within(dialog).getByRole("button", { name: "Als angenommen markieren" }))
  await vi.waitFor(() => expect(api.calls.offersAccept?.[0]?.[1]).toHaveLength(1))
  expect(await screen.findByText("angenommen")).toBeInTheDocument()
})

test("confirmation creates numbered document", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Basis", "1", "1000")])
  await api.offersFinalize(o.id)
  await api.offersAccept(o.id, [])
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Auftragsbestätigung…" }))
  const dialog = await screen.findByRole("dialog", { name: "Auftragsbestätigung erstellen" })
  expect(within(dialog).getByRole("textbox", { name: "Einleitungstext" })).toHaveValue(
    "Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.",
  )
  await user.click(within(dialog).getByRole("button", { name: "Auftragsbestätigung erstellen" }))
  const section = await screen.findByRole("region", { name: "Auftragsbestätigungen" })
  expect(await within(section).findByText("AB-2026-0001")).toBeInTheDocument()
})

test("create invoice opens editor with offer lines", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Basis", "2", "500")])
  await api.offersFinalize(o.id)
  await api.offersAccept(o.id, [])
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Rechnung erstellen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  expect(await screen.findByDisplayValue("Basis")).toBeInTheDocument()
  const inv = await api.invoicesGet(window.location.hash.split("/")[2])
  expect(inv.offerId).toBe(o.id)
})

test("draft can be deleted after confirmation", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")])
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Entwurf löschen" }))
  const dialog = await screen.findByRole("alertdialog", { name: "Entwurf löschen?" })
  await user.click(within(dialog).getByRole("button", { name: "Löschen" }))
  await vi.waitFor(() => expect(window.location.hash).toBe("#/offers"))
  await expect(api.offersGet(o.id)).rejects.toBeTruthy()
})

test("pending edits are saved before the accept dialog opens", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Basis", "1", "1000"), offerItem("Extra", "1", "200", { optional: true })])
  await api.offersFinalize(o.id)
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.type(await screen.findByRole("textbox", { name: "Bezeichnung Position 2" }), " Plus")
  await user.click(screen.getByRole("button", { name: "Angenommen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Angebot angenommen" })
  expect(api.calls.offersUpdateDraft?.at(-1)?.[1]).toMatchObject({ lines: [{ title: "Basis" }, { title: "Extra Plus" }] })
  expect(within(dialog).getByRole("checkbox", { name: /Extra Plus/ })).toBeInTheDocument()
})

test("fake bills positions and reports progress", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100"), offerItem("Lizenz", "1", "500")])
  await api.offersFinalize(o.id)
  const accepted = await api.offersAccept(o.id, [])
  const inv = await api.offersBillPositions(o.id, [{ offerLineId: accepted.lines[0].id, quantity: "4" }])
  expect(inv.lines).toMatchObject([{ title: "Konzept", quantity: "4", offerLineId: accepted.lines[0].id }])
  const after = await api.offersGet(o.id)
  expect(after.billing[0]).toMatchObject({ offered: "10", billed: "4", open: "6", over: false })
  expect(after.state).toBe("partiallyBilled")
  expect(after.billingMode).toBe("positions")
  await expect(api.offersCreateInvoice(o.id)).rejects.toThrow("Zu diesem Angebot gibt es bereits eine Rechnung")
})

async function acceptedTwoLines() {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100"), offerItem("Lizenz", "1", "500", { unitCode: "C62" })])
  await api.offersFinalize(o.id)
  const accepted = await api.offersAccept(o.id, [])
  return { api, offer: accepted }
}

test("bill positions creates a draft with chosen quantities", async () => {
  const { api, offer } = await acceptedTwoLines()
  start(`#/offers/${offer.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Positionen abrechnen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Positionen abrechnen" })
  const konzept = within(dialog).getByRole("textbox", { name: "Jetzt abrechnen Konzept" })
  expect(konzept).toHaveValue("10")
  await user.clear(konzept)
  await user.type(konzept, "4")
  await user.clear(within(dialog).getByRole("textbox", { name: "Jetzt abrechnen Lizenz" }))
  await user.click(within(dialog).getByRole("button", { name: "Rechnungsentwurf erstellen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  const inv = await api.invoicesGet(window.location.hash.split("/")[2])
  expect(inv.lines).toMatchObject([{ title: "Konzept", quantity: "4", offerLineId: offer.lines[0].id }])
})

test("over quantity shows a warning", async () => {
  const { api, offer } = await acceptedTwoLines()
  start(`#/offers/${offer.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Positionen abrechnen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Positionen abrechnen" })
  const konzept = within(dialog).getByRole("textbox", { name: "Jetzt abrechnen Konzept" })
  await user.clear(konzept)
  await user.type(konzept, "12")
  expect(within(dialog).getByText("Mehrmenge +2")).toBeInTheDocument()
})

test("billing section shows progress and numbered invoices", async () => {
  const { api, offer } = await acceptedTwoLines()
  const inv = await api.offersBillPositions(offer.id, [{ offerLineId: offer.lines[0].id, quantity: "4" }])
  const issued = await api.invoicesIssue(inv.id)
  start(`#/offers/${offer.id}`, api)
  const section = await screen.findByRole("region", { name: "Abrechnung" })
  expect(within(section).getByRole("link", { name: `Rechnung ${issued.number}` })).toBeInTheDocument()
  const table = within(section).getByRole("table", { name: "Abrechnungsstand" })
  const row = within(table).getByRole("row", { name: /Konzept/ })
  expect(within(row).getAllByRole("cell").map((c) => c.textContent?.trim())).toEqual(["Konzept", "10", "4", "6"])
  expect(screen.getByText("teilweise abgerechnet")).toBeInTheDocument()
})

test("full invoice hides bill positions", async () => {
  const { api, offer } = await acceptedTwoLines()
  await api.offersCreateInvoice(offer.id)
  start(`#/offers/${offer.id}`, api)
  await screen.findByRole("region", { name: "Abrechnung" })
  expect(screen.queryByRole("button", { name: "Positionen abrechnen…" })).not.toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Rechnung erstellen" })).not.toBeInTheDocument()
  expect(screen.getByRole("link", { name: "Rechnungsentwurf" })).toBeInTheDocument()
})

test("fake: cancelling a partial invoice frees its quantities", async () => {
  const { api, offer } = await acceptedTwoLines()
  const inv = await api.offersBillPositions(offer.id, [{ offerLineId: offer.lines[0].id, quantity: "4" }])
  await api.invoicesIssue(inv.id)
  await api.invoicesCancel(inv.id)
  const after = await api.offersGet(offer.id)
  expect(after.billing[0]).toMatchObject({ billed: "0", open: "10" })
  expect(after.state).toBe("accepted")
})

test("fake: duplicating a partial invoice stays linked to the offer", async () => {
  const { api, offer } = await acceptedTwoLines()
  const inv = await api.offersBillPositions(offer.id, [{ offerLineId: offer.lines[0].id, quantity: "4" }])
  await api.invoicesIssue(inv.id)
  const copy = await api.invoicesDuplicate(inv.id)
  expect(copy.offerId).toBe(offer.id)
  expect((await api.offersGet(offer.id)).billing[0].billed).toBe("8")
})

test("fake: duplicating a full offer invoice is unlinked", async () => {
  const { api, offer } = await acceptedTwoLines()
  const inv = await api.offersCreateInvoice(offer.id)
  await api.invoicesIssue(inv.id)
  const copy = await api.invoicesDuplicate(inv.id)
  expect(copy.offerId).toBeNull()
  expect(copy.lines.every((l) => !l.offerLineId)).toBe(true)
})

test("unparsable quantity shows a field error instead of dropping the line", async () => {
  const { api, offer } = await acceptedTwoLines()
  start(`#/offers/${offer.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Positionen abrechnen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Positionen abrechnen" })
  const konzept = within(dialog).getByRole("textbox", { name: "Jetzt abrechnen Konzept" })
  await user.clear(konzept)
  await user.type(konzept, "10h")
  await user.click(within(dialog).getByRole("button", { name: "Rechnungsentwurf erstellen" }))
  expect(await within(dialog).findByText("Ungültige Menge")).toBeInTheDocument()
  expect(api.calls.offersBillPositions).toBeUndefined()
})

test("fake installments and final invoice", async () => {
  const { api, acme } = await seedOffers()
  const draft = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersUpdateDraft(draft.id, {
    customerId: acme.id, projectId: null, offerDate: draft.offerDate, validUntil: draft.validUntil, title: "",
    introText: "", closingText: "", lines: [offerItem("Konzept", "10", "100")],
    paymentPlan: [{ label: "bei Auftrag", percent: "30" }, { label: "bei Abnahme", percent: "70" }],
  })
  await api.offersFinalize(draft.id)
  const offer = await api.offersAccept(draft.id, [])
  expect(offer.paymentPlan).toHaveLength(2)
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "bei Auftrag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  expect(inst.kind).toBe("installment")
  expect(inst.lines[0].title).toBe(`Abschlag 1 – bei Auftrag gemäß Angebot ${offer.number} (30 %)`)
  await expect(api.offersCreateFinalInvoice(offer.id)).rejects.toThrow("Abschlag im Entwurf – erst stellen oder löschen")
  const issued = await api.invoicesIssue(inst.id)
  await expect(api.offersCreateFinalInvoice(offer.id)).rejects.toThrow(`Abschlag ${issued.number} ist noch offen`)
  await api.invoicesMarkPaid(inst.id, "2026-12-03")
  const fin = await api.offersCreateFinalInvoice(offer.id)
  expect(fin.kind).toBe("final")
  expect(fin.deductions).toHaveLength(1)
  expect(fin.amountDue).toBe("833.00")
  let state = await api.offersGet(offer.id)
  expect(state.state).toBe("partiallyBilled")
  expect(state.remainingNet).toBe("700.00")
  await api.invoicesIssue(fin.id)
  state = await api.offersGet(offer.id)
  expect(state.state).toBe("billed")
  await expect(api.invoicesMarkUnpaid(inst.id)).rejects.toThrow("Abschlag ist in Schlussrechnung")
  await expect(api.invoicesCancel(inst.id)).rejects.toThrow("Erst die Schlussrechnung stornieren")
  const list = await api.invoicesList()
  expect(list.find((i) => i.id === fin.id)?.grossTotal).toBe("833.00")
})

async function acceptedWithPlan() {
  const { api, acme } = await seedOffers()
  const draft = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersUpdateDraft(draft.id, {
    customerId: acme.id, projectId: null, offerDate: draft.offerDate, validUntil: draft.validUntil, title: "",
    introText: "", closingText: "", lines: [offerItem("Konzept", "10", "100")],
    paymentPlan: [{ label: "bei Auftrag", percent: "30" }, { label: "bei Abnahme", percent: "70" }],
  })
  await api.offersFinalize(draft.id)
  return { api, offer: await api.offersAccept(draft.id, []) }
}

test("payment plan rows are saved", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Abschlag hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Abschlag 1" }), "bei Auftrag")
  await user.type(screen.getByRole("textbox", { name: "Prozent Abschlag 1" }), "30")
  expect(screen.getByText("Summe 30 % · 300,00 €")).toBeInTheDocument()
  await vi.waitFor(
    () => expect(api.calls.offersUpdateDraft?.at(-1)?.[1]).toMatchObject({ paymentPlan: [{ label: "bei Auftrag", percent: "30" }] }),
    { timeout: 3000 },
  )
})

test("installment dialog creates an installment from the plan", async () => {
  const { api, offer } = await acceptedWithPlan()
  start(`#/offers/${offer.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Abschlag erstellen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Abschlag erstellen" })
  expect(within(dialog).getByRole("radio", { name: "bei Auftrag (30 %)" })).toBeChecked()
  expect(within(dialog).getByText("Netto 300,00 €")).toBeInTheDocument()
  await user.click(within(dialog).getByRole("radio", { name: "bei Abnahme (70 %)" }))
  expect(within(dialog).getByText("Netto 700,00 €")).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Abschlagsrechnung erstellen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  expect(await screen.findByRole("heading", { level: 1, name: /Abschlagsrechnungsentwurf/ })).toBeInTheDocument()
  const inv = await api.invoicesGet(window.location.hash.split("/")[2])
  expect(inv.lines[0].title).toBe(`Abschlag 1 – bei Abnahme gemäß Angebot ${offer.number} (70 %)`)
})

test("final invoice button shows open installments", async () => {
  const { api, offer } = await acceptedWithPlan()
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "bei Auftrag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  const issued = await api.invoicesIssue(inst.id)
  start(`#/offers/${offer.id}`, api)
  const user = userEvent.setup()
  expect(await screen.findByText("Noch nicht in Abschlägen: 700,00 €")).toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Rechnung erstellen" })).not.toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Positionen abrechnen…" })).not.toBeInTheDocument()
  expect(screen.getByRole("link", { name: `Abschlagsrechnung ${issued.number}` })).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Schlussrechnung erstellen" }))
  expect(await screen.findByText(`Abschlag ${issued.number} ist noch offen – als bezahlt markieren oder stornieren`)).toBeInTheDocument()
})

test("no further installment once a final invoice exists", async () => {
  const { api, offer } = await acceptedWithPlan()
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "bei Auftrag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  await api.invoicesIssue(inst.id)
  await api.invoicesMarkPaid(inst.id, "2026-12-03")
  await expect(
    api.offersCreateInstallment(offer.id, { label: "Abschlag", percent: "80", net: null, serviceTime: { type: "date", date: "2026-12-02" } }),
  ).rejects.toThrow("Übersteigt den offenen Betrag von 700,00 €")
  const fin = await api.offersCreateFinalInvoice(offer.id)
  await expect(
    api.offersCreateInstallment(offer.id, { label: "Abschlag", percent: "10", net: null, serviceTime: { type: "date", date: "2026-12-02" } }),
  ).rejects.toThrow("Erst den Entwurf der Schlussrechnung löschen")
  await expect(api.invoicesCancel(inst.id)).rejects.toThrow("Erst den Entwurf der Schlussrechnung löschen")
  start(`#/offers/${offer.id}`, api)
  await screen.findByRole("link", { name: "Schlussrechnungsentwurf" })
  expect(screen.queryByRole("button", { name: "Abschlag erstellen…" })).not.toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Schlussrechnung erstellen" })).not.toBeInTheDocument()
  void fin
})

test("fully settled final invoice is paid on issue", async () => {
  const { api, offer } = await acceptedWithPlan()
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "Abschlag", percent: "100", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  await api.invoicesIssue(inst.id)
  await api.invoicesMarkPaid(inst.id, "2026-12-03")
  const fin = await api.offersCreateFinalInvoice(offer.id)
  const issued = await api.invoicesIssue(fin.id)
  expect(issued.status).toBe("paid")
})

test("offer_custom_values_editable_while_open_and_readonly_once_accepted", async () => {
  const { api, acme } = await seedOffers()
  const ref = await api.customFieldCreate("offer", {
    label: "Ausschreibung", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false,
  })
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "100")])
  await api.offersFinalize(o.id)
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  await user.type(within(own).getByRole("textbox", { name: "Ausschreibung" }), "A-7")
  await vi.waitFor(async () => expect(await api.customValues("offer", o.id)).toEqual({ [ref.id]: { type: "text", value: "A-7" } }), { timeout: 3000 })
  await user.click(screen.getByRole("button", { name: "Angenommen…" }))
  const dialog = await screen.findByRole("dialog")
  await user.click(within(dialog).getByRole("button", { name: "Als angenommen markieren" }))
  await vi.waitFor(() => expect(within(screen.getByRole("region", { name: "Weitere Angaben" })).queryByRole("textbox")).not.toBeInTheDocument())
  expect(within(screen.getByRole("region", { name: "Weitere Angaben" })).getByText("A-7")).toBeInTheDocument()
})

test("accept shows missing required offer fields at the field", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Basis", "1", "1000")])
  await api.offersFinalize(o.id)
  // Nach dem Abschließen angelegt: muss vor der Annahme gefüllt sein.
  await api.customFieldCreate("offer", {
    label: "Freigabe", key: null, fieldType: "text", required: true, options: [], linkModel: null, showOnDocuments: false,
  })
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Angenommen…" }))
  const dialog = await screen.findByRole("dialog", { name: "Angebot angenommen" })
  await user.click(within(dialog).getByRole("button", { name: "Als angenommen markieren" }))
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  expect(await within(own).findByText("Pflichtfeld „Freigabe“ fehlt")).toBeInTheDocument()
  expect((await api.offersGet(o.id)).status).toBe("open")
})

test("offer_keeps_attention_and_switches_recipient_by_person", async () => {
  const { api, acme, andere, max, lena } = await seedPeople()
  const draft = await api.offersCreateDraft(acme.id)
  await api.offersUpdateDraft(draft.id, { ...offerInputOf(draft), attentionId: max.id })
  start(`#/offers/${draft.id}`, api)
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 1, name: /Angebotsentwurf/ })
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Ansprechpartner" })).toHaveTextContent("Max Mustermann"))
  await user.type(screen.getByRole("textbox", { name: "Titel / Betreff" }), "Relaunch")
  await vi.waitFor(() => expect(api.calls.offersUpdateDraft.at(-1)?.[1]).toMatchObject({ title: "Relaunch", attentionId: max.id }), { timeout: 3000 })

  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await user.clear(box)
  await user.type(box, "Lena")
  await user.click(await screen.findByRole("option", { name: "Lena Lange – Andere AG" }))
  await vi.waitFor(() => expect(api.calls.offersUpdateDraft.at(-1)?.[1]).toMatchObject({ customerId: andere.id, attentionId: lena.id }), { timeout: 3000 })
})

test("offer_attention_hidden_for_private_recipient", async () => {
  const { api, erika } = await seedPeople()
  const draft = await api.offersCreateDraft(erika.id)
  start(`#/offers/${draft.id}`, api)
  await screen.findByRole("heading", { level: 1, name: /Angebotsentwurf/ })
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Empfänger" })).toHaveValue("Erika Muster"))
  expect(screen.queryByRole("combobox", { name: "Ansprechpartner" })).not.toBeInTheDocument()
})

test("offer_attention_read_only_when_accepted", async () => {
  const { api, acme, max } = await seedPeople()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")])
  await api.offersUpdateDraft(o.id, { ...offerInputOf(o), attentionId: max.id })
  await api.offersFinalize(o.id)
  await api.offersAccept(o.id, [])
  start(`#/offers/${o.id}`, api)
  const attention = await screen.findByRole("combobox", { name: "Ansprechpartner" })
  await vi.waitFor(() => expect(attention).toHaveTextContent("Max Mustermann"))
  expect(attention).toBeDisabled()
})

test("creates a project from the offer and selects it", async () => {
  const { api, acme } = await seedOffers()
  const o = await api.offersCreateDraft(acme.id)
  start(`#/offers/${o.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neues Projekt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neues Projekt" })
  expect(within(dialog).queryByRole("combobox", { name: "Empfänger" })).not.toBeInTheDocument()
  await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Relaunch")
  await user.click(within(dialog).getByRole("button", { name: "Projekt anlegen" }))
  await vi.waitFor(() => expect(api.calls.projectsCreate?.[0]?.[0]).toMatchObject({ customerId: acme.id, name: "Relaunch" }))
  const [project] = await api.projectsList(acme.id, false)
  await vi.waitFor(() => expect(api.calls.offersUpdateDraft?.at(-1)?.[1]).toMatchObject({ projectId: project.id }), { timeout: 3000 })
  expect(screen.getByRole("combobox", { name: "Projekt" })).toHaveTextContent("Relaunch")
})

test("no new project for an offer that can no longer be edited", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")])
  await api.offersFinalize(o.id)
  await api.offersReject(o.id)
  start(`#/offers/${o.id}`, api)
  await screen.findByRole("heading", { level: 1, name: /Angebot AN-/ })
  expect(screen.queryByRole("button", { name: "Neues Projekt" })).not.toBeInTheDocument()
})
