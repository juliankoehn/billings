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
