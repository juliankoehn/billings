import { render, screen } from "@testing-library/svelte"
import { createAgent } from "@ui-sdk/svelte/agent"
import { tick } from "svelte"
import App from "./App.svelte"
import { createFakeApi } from "./lib/api/fake"

const agent = createAgent()

function named() {
  const entries = agent.snapshot().filter((e) => !e.offPage && e.component !== "more" && e.component !== "closed")
  for (const e of entries) expect(e.label, `${e.component} ${e.ref} has no name`).toBeTruthy()
  return entries.map((e) => e.label)
}

test("every control on settings, customers and the editor has a name", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [c] = await api.customersList()
  const draft = await api.invoicesCreateDraft(c.id)

  window.location.hash = "#/settings"
  const view = render(App, { props: { api } })
  await screen.findByRole("textbox", { name: "Firmenname" })
  expect(named()).toEqual(expect.arrayContaining(["Firmenname", "Speichern"]))

  const result = await agent.act({ steps: [{ ref: "Firmenname", action: "setValue", args: ["Julian Köhn Software"] }] })
  expect(result.ok, result.error?.message).toBe(true)
  view.unmount()

  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Kunde", "Rechnungsdatum", "Rechnung stellen"]))
})
