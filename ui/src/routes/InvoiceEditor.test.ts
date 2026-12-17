import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import type { DraftInput } from "../lib/api/generated/DraftInput"
import { offerItem, offerWith, seedOffers } from "./offerFixtures"

test("invoice editor keeps the offer line link", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersFinalize(o.id)
  const offer = await api.offersAccept(o.id, [])
  const inv = await api.offersBillPositions(offer.id, [{ offerLineId: offer.lines[0].id, quantity: "4" }])
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const qty = await screen.findByRole("textbox", { name: "Menge Position 1" })
  await user.clear(qty)
  await user.type(qty, "5")
  await vi.waitFor(
    () =>
      expect(api.calls.invoicesUpdateDraft?.at(-1)?.[1]).toMatchObject({
        lines: [{ quantity: "5", offerLineId: offer.lines[0].id }],
      }),
    { timeout: 3000 },
  )
})

test("final invoice shows deductions and amount due", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersFinalize(o.id)
  const offer = await api.offersAccept(o.id, [])
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "Abschlag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  const issued = await api.invoicesIssue(inst.id)
  await api.invoicesMarkPaid(inst.id, "2026-12-03")
  const fin = await api.offersCreateFinalInvoice(offer.id)
  window.location.hash = `#/invoices/${fin.id}`
  render(App, { props: { api } })
  expect(await screen.findByRole("heading", { level: 1, name: /Schlussrechnungsentwurf/ })).toBeInTheDocument()
  expect(screen.getByText(`Abzüglich Abschlag ${issued.number}`)).toBeInTheDocument()
  expect(screen.getByRole("status", { name: "Zahlbetrag" })).toHaveTextContent("833,00")
})

type Api = Awaited<ReturnType<typeof seedOffers>>["api"]
const lastDraft = (api: Api) => api.calls.invoicesUpdateDraft?.at(-1)?.[1] as DraftInput | undefined

async function invoiceWithFields(introText = "") {
  const { api, acme } = await seedOffers()
  const cost = await api.customFieldCreate("invoice", {
    label: "Kostenstelle", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false,
  })
  const branch = await api.customFieldCreate("customer", {
    label: "Branche", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false,
  })
  const draft = await api.invoicesCreateDraft(acme.id)
  const inv = await api.invoicesUpdateDraft(draft.id, {
    ...draft, introText,
    lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100", taxRate: "19", timeEntryIds: [], offerLineId: null }],
    custom: { [cost.id]: { type: "text", value: "KS-1" } },
  })
  return { api, inv, cost, branch }
}

test("draft_saves_custom_values", async () => {
  const { api, inv, cost } = await invoiceWithFields()
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  const input = within(own).getByRole("textbox", { name: "Kostenstelle" })
  expect(input).toHaveValue("KS-1")
  await user.type(input, "2")
  await vi.waitFor(
    () => expect(lastDraft(api)?.custom).toEqual({ [cost.id]: { type: "text", value: "KS-12" } }),
    { timeout: 3000 },
  )
})

test("readonly_for_issued_invoice", async () => {
  const { api, inv } = await invoiceWithFields()
  await api.invoicesIssue(inv.id)
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  expect(await within(own).findByText("KS-1")).toBeInTheDocument()
  expect(within(own).getByText("Kostenstelle")).toBeInTheDocument()
  expect(within(own).queryByRole("textbox")).not.toBeInTheDocument()
})

test("placeholder_menu_inserts_token", async () => {
  const { api, inv } = await invoiceWithFields("Hallo\nDanke")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const intro = (await screen.findByRole("textbox", { name: "Einleitungstext" })) as HTMLTextAreaElement
  await user.click(intro)
  intro.setSelectionRange(5, 5)
  await user.click(await screen.findByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  const menu = await screen.findByRole("menu")
  expect(within(menu).queryByRole("menuitem", { name: /angebot\./ })).not.toBeInTheDocument()
  await user.click(within(menu).getByRole("menuitem", { name: /Branche/ }))
  await vi.waitFor(() => expect(intro).toHaveValue("Hallo{kunde.branche}\nDanke"))
  await user.click(screen.getByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: /Kostenstelle/ }))
  await vi.waitFor(() => expect(intro).toHaveValue("Hallo{kunde.branche}{rechnung.kostenstelle}\nDanke"))
  await vi.waitFor(
    () => expect(lastDraft(api)?.introText).toBe("Hallo{kunde.branche}{rechnung.kostenstelle}\nDanke"),
    { timeout: 3000 },
  )
})

test("unknown_placeholder_hint", async () => {
  const { api, inv } = await invoiceWithFields("Ihre Kostenstelle: {kunde.tippfehler}\nProjekt {angebot.kostenstelle}")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  expect(await screen.findByText("Unbekannte Felder: {kunde.tippfehler}, {angebot.kostenstelle}")).toBeInTheDocument()
  const user = userEvent.setup()
  const intro = screen.getByRole("textbox", { name: "Einleitungstext" })
  await user.clear(intro)
  await user.type(intro, "{{rechnung.kostenstelle}")
  await vi.waitFor(() => expect(screen.queryByText(/Unbekannte/)).not.toBeInTheDocument())
})
