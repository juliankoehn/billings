import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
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
