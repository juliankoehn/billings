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
  expect(named()).toEqual(expect.arrayContaining(["Empfänger", "Ansprechpartner", "Rechnungsdatum", "Rechnung stellen"]))
})

test("every control on the project list, project page and project dialog has a name", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [c] = await api.customersList()
  const p = await api.projectsCreate({
    customerId: c.id, name: "Relaunch", number: "", status: "active", notes: "", budgetAmount: "1000", budgetHours: "10",
    billingIncrementMinutes: 1, billable: true, startDate: null, endDate: null, color: "", includeTimeReport: true, rates: [],
  })

  window.location.hash = "#/projects"
  const view = render(App, { props: { api } })
  await screen.findByRole("table", { name: "Projekte" })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Neues Projekt", "Status", "Kunde", "Sortieren nach", "Budget Relaunch"]))
  view.unmount()

  window.location.hash = `#/projects/${p.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Relaunch" })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Bearbeiten", "Rechnungen zuordnen", "Abschließen"]))
  const result = await agent.act({ steps: [{ ref: "Bearbeiten", action: "click" }] })
  expect(result.ok, result.error?.message).toBe(true)
  await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Name", "Abrechnungstakt", "Aus Katalog übernehmen", "Speichern"]))
})

test("every control on the offer list and offer editor has a name", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  const [c] = await api.customersList()
  const o = await api.offersCreateDraft(c.id)

  window.location.hash = "#/offers"
  const view = render(App, { props: { api } })
  await screen.findByRole("table", { name: "Angebote" })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Neues Angebot", "Angebote filtern"]))
  view.unmount()

  window.location.hash = `#/offers/${o.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Angebotsentwurf/ })
  await tick()
  expect(named()).toEqual(expect.arrayContaining(["Empfänger", "Ansprechpartner", "Angebotsdatum", "Gültig bis", "Überschrift", "Angebot abschließen"]))
})
