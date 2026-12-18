import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { type FakeApi, offerItem, offerWith, seedOffers } from "./offerFixtures"
import { seedPeople } from "./recipientFixtures"

function start(hash: string, api: FakeApi) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("creates an offer from the list", async () => {
  const { api } = await seedOffers()
  start("#/offers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neues Angebot" }))
  const dialog = await screen.findByRole("dialog", { name: "Neues Angebot" })
  await user.type(within(dialog).getByRole("combobox", { name: "Empfänger" }), "ACME")
  await user.click(await screen.findByRole("option", { name: "ACME GmbH" }))
  await user.click(within(dialog).getByRole("button", { name: "Angebot anlegen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/offers\/.+/))
  expect(api.calls.offersCreateDraft).toHaveLength(1)
})

test("lists offers with expired badge", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")], { validUntil: "2026-11-30", title: "Website" })
  await api.offersFinalize(o.id)
  start("#/offers", api)
  const table = await screen.findByRole("table", { name: "Angebote" })
  const row = (await within(table).findByText("Website")).closest("tr")!
  expect(within(row).getByText("abgelaufen")).toBeInTheDocument()
  expect(within(row).getByText(/AN-2026-0001/)).toBeInTheDocument()
})

test("switches between invoices and offers", async () => {
  const { api } = await seedOffers()
  start("#/invoices", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("link", { name: "Angebote" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Angebote" })).toBeInTheDocument()
  await user.click(screen.getByRole("link", { name: "Rechnungen" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Vorgänge" })).toBeInTheDocument()
})

test("customer page shows offers in the Verlauf", async () => {
  const { api, acme } = await seedOffers()
  const offer = await offerWith(api, acme.id, [offerItem("Konzept", "1", "800")], { title: "Website" })
  await api.offersFinalize(offer.id)
  start(`#/companies/${acme.id}`, api)
  await userEvent.click(await screen.findByRole("radio", { name: "Angebote" }))
  const history = await screen.findByRole("list", { name: "Verlauf" })
  await vi.waitFor(() => expect(within(history).getByText(/Website/)).toBeInTheDocument())
  const head = (await screen.findByRole("heading", { level: 1, name: "ACME GmbH" })).closest("header")!
  expect(within(head).getByRole("button", { name: "Neues Angebot" })).toBeInTheDocument()
})

test("new offer for a person of a company sets recipient and attention", async () => {
  const { api, acme, max } = await seedPeople()
  start("#/offers", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neues Angebot" }))
  const dialog = await screen.findByRole("dialog", { name: "Neues Angebot" })
  expect(dialog.textContent).not.toMatch(/Kunde/)
  await user.type(within(dialog).getByRole("combobox", { name: "Empfänger" }), "Max")
  await user.click(await screen.findByRole("option", { name: "Max Mustermann – ACME GmbH" }))
  await user.click(within(dialog).getByRole("button", { name: "Angebot anlegen" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/offers\/.+/))
  expect(await api.offersGet(window.location.hash.split("/")[2])).toMatchObject({ customerId: acme.id, attentionId: max.id })
})
