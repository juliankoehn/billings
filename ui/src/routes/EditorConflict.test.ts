import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

test("a draft changed elsewhere is reloaded instead of overwritten", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [c] = await api.customersList()
  const draft = await api.invoicesCreateDraft(c.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  const user = userEvent.setup()

  // Zum Beispiel „Stunden abrechnen“ in einen bestehenden Entwurf, während der Editor offen ist.
  await api.invoicesUpdateDraft(draft.id, {
    ...draft,
    lines: [{ articleId: null, title: "Von außen", description: "", quantity: "1", unitCode: "HUR", unitPrice: "50", taxRate: "19", timeEntryIds: [] }],
  })

  await user.type(screen.getByRole("textbox", { name: "Einleitungstext" }), "Hallo")
  expect(await screen.findByText("Der Entwurf wurde inzwischen geändert – neu geladen", {}, { timeout: 3000 })).toBeInTheDocument()
  expect(await screen.findByDisplayValue("Von außen")).toBeInTheDocument()
  expect((await api.invoicesGet(draft.id)).lines[0].title).toBe("Von außen")
})

test("autosave sends the version it is based on", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [c] = await api.customersList()
  const draft = await api.invoicesCreateDraft(c.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf/ })
  const user = userEvent.setup()
  await user.type(screen.getByRole("textbox", { name: "Einleitungstext" }), "A")
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft?.length).toBe(1), { timeout: 3000 })
  expect(api.calls.invoicesUpdateDraft[0][1]).toMatchObject({ expectedUpdatedAt: draft.updatedAt })
  await user.type(screen.getByRole("textbox", { name: "Einleitungstext" }), "B")
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft.length).toBe(2), { timeout: 3000 })
  expect(api.calls.invoicesUpdateDraft[1][1]).not.toMatchObject({ expectedUpdatedAt: draft.updatedAt })
  expect((await api.invoicesGet(draft.id)).introText).toBe("AB")
})
