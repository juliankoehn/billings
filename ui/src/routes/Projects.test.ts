import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { type FakeApi, issuedInvoice, projectInput, seedProjects } from "./projectFixtures"
import { seedPeople } from "./recipientFixtures"

function start(hash: string, api: FakeApi) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("lists projects sorted by budget use", async () => {
  const { api, acme } = await seedProjects()
  const low = await api.projectsCreate(projectInput(acme.id, "Wenig", { budgetAmount: "10000" }))
  const high = await api.projectsCreate(projectInput(acme.id, "Viel", { budgetAmount: "1000" }))
  await issuedInvoice(api, acme.id, low.id, "10")
  await issuedInvoice(api, acme.id, high.id, "9")
  start("#/projects", api)
  const table = await screen.findByRole("table", { name: "Projekte" })
  await within(table).findByText("Viel")
  const names = within(table).getAllByRole("link").map((a) => a.textContent?.trim())
  expect(names.indexOf("Viel")).toBeLessThan(names.indexOf("Wenig"))
})

test("budget bar warns at 80 percent", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Knapp", { budgetAmount: "1000" }))
  await issuedInvoice(api, acme.id, p.id, "9")
  start("#/projects", api)
  const meter = await screen.findByRole("meter", { name: "Budget Knapp" })
  expect(meter.closest("[data-level]")).toHaveAttribute("data-level", "warn")
})

async function choose(user: ReturnType<typeof userEvent.setup>, filter: string, option: string) {
  await user.click(screen.getByRole("combobox", { name: filter }))
  await user.click(await screen.findByRole("option", { name: option }))
}

const projectNames = (table: HTMLElement) =>
  within(table).getAllByRole("row").slice(1).map((r) => r.querySelector("td a")?.textContent?.trim())

test("filters by status, active by default", async () => {
  const { api, acme } = await seedProjects()
  await api.projectsCreate(projectInput(acme.id, "Laufend"))
  await api.projectsCreate(projectInput(acme.id, "Fertig", { status: "closed" }))
  start("#/projects", api)
  const table = await screen.findByRole("table", { name: "Projekte" })
  await within(table).findByText("Laufend")
  expect(projectNames(table)).toEqual(["Laufend"])
  const user = userEvent.setup()
  await choose(user, "Status", "Abgeschlossen")
  await vi.waitFor(() => expect(projectNames(table)).toEqual(["Fertig"]))
  await choose(user, "Status", "Alle")
  await vi.waitFor(() => expect(projectNames(table).sort()).toEqual(["Fertig", "Laufend"]))
})

test("filters by customer", async () => {
  const { api, acme } = await seedProjects()
  const other = (await api.customersList())[1]
  await api.projectsCreate(projectInput(acme.id, "Für ACME"))
  await api.projectsCreate(projectInput(other.id, "Für Andere"))
  start("#/projects", api)
  const table = await screen.findByRole("table", { name: "Projekte" })
  await within(table).findByText("Für Andere")
  const user = userEvent.setup()
  await choose(user, "Kunde", "Andere AG")
  await vi.waitFor(() => expect(projectNames(table)).toEqual(["Für Andere"]))
  await choose(user, "Kunde", "Alle Kunden")
  await vi.waitFor(() => expect(projectNames(table)).toHaveLength(2))
})

test("sorts by name, customer, end date and open amount", async () => {
  const { api, acme } = await seedProjects()
  const other = (await api.customersList())[1]
  await api.projectsCreate(projectInput(other.id, "Alpha"))
  await api.projectsCreate(projectInput(acme.id, "Gamma", { endDate: "2027-03-01" }))
  const beta = await api.projectsCreate(projectInput(acme.id, "Beta", { endDate: "2027-01-01" }))
  await issuedInvoice(api, acme.id, beta.id, "1")
  start("#/projects", api)
  const table = await screen.findByRole("table", { name: "Projekte" })
  await within(table).findByText("Alpha")
  const user = userEvent.setup()
  const expectOrder = async (option: string, names: string[]) => {
    await choose(user, "Sortieren nach", option)
    await vi.waitFor(() => expect(projectNames(table)).toEqual(names))
  }
  await expectOrder("Name", ["Alpha", "Beta", "Gamma"])
  await expectOrder("Kunde", ["Beta", "Gamma", "Alpha"])
  await expectOrder("Enddatum", ["Beta", "Gamma", "Alpha"])
  await expectOrder("Name", ["Alpha", "Beta", "Gamma"])
  await expectOrder("Offener Betrag", ["Beta", "Alpha", "Gamma"])
})

test("shows overdue end date", async () => {
  const { api, acme } = await seedProjects()
  await api.projectsCreate(projectInput(acme.id, "Spät", { endDate: "2026-11-30" }))
  start("#/projects", api)
  expect(await screen.findByText("30.11.2026 · überschritten")).toBeInTheDocument()
})

test("creates a project", async () => {
  const { api } = await seedProjects()
  start("#/projects", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neues Projekt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neues Projekt" })
  await user.type(within(dialog).getByRole("combobox", { name: "Empfänger" }), "ACME")
  await user.click(await screen.findByRole("option", { name: "ACME GmbH" }))
  await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Relaunch")
  await user.type(within(dialog).getByRole("textbox", { name: "Budget netto (€)" }), "20.000")
  await user.click(within(dialog).getByRole("button", { name: "Projekt anlegen" }))
  const table = await screen.findByRole("table", { name: "Projekte" })
  expect(await within(table).findByText("Relaunch")).toBeInTheDocument()
  expect(api.calls.projectsCreate[0][0]).toMatchObject({ name: "Relaunch", budgetAmount: "20000" })
})

test("adds a service from the catalog with own rate", async () => {
  const { api, acme } = await seedProjects()
  await api.articlesCreate({ title: "Entwicklung", description: "", unitCode: "HUR", unitPrice: "95", taxRate: "19" })
  await api.articlesCreate({ title: "Workshop-Tag", description: "", unitCode: "DAY", unitPrice: "800", taxRate: "19" })
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  const pick = within(dialog).getByRole("combobox", { name: "Aus Katalog übernehmen" })
  await user.click(pick)
  // Auch Produkte mit anderer Einheit (Tag, Pauschale, Menge) sind als Leistung wählbar.
  expect(screen.getByRole("option", { name: /Workshop-Tag · .*\/Tag/ })).toBeInTheDocument()
  await user.click(await screen.findByRole("option", { name: /Entwicklung/ }))
  await user.type(within(dialog).getByRole("textbox", { name: "Projektpreis Entwicklung" }), "120")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.projectsUpdate).toHaveLength(1))
  expect(api.calls.projectsUpdate[0][1]).toMatchObject({ rates: [{ hourlyRate: "120" }] })
})

test("creates a new service into the catalog", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  await user.click(within(dialog).getByRole("button", { name: "Neue Leistung" }))
  await user.type(within(dialog).getByRole("textbox", { name: "Bezeichnung der Leistung" }), "Beratung")
  await user.type(within(dialog).getByRole("textbox", { name: "Stundensatz" }), "110")
  await user.click(within(dialog).getByRole("button", { name: "Leistung anlegen" }))
  await within(dialog).findByText("Beratung")
  expect((await api.articlesList()).map((a) => [a.title, a.unitCode])).toEqual([["Beratung", "HUR"]])
})

test("project recipient from a person of a company is the company", async () => {
  const { api, acme } = await seedPeople()
  start("#/projects", api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Neues Projekt" }))
  const dialog = await screen.findByRole("dialog", { name: "Neues Projekt" })
  expect(dialog.textContent).not.toMatch(/Kunde/)
  await user.type(within(dialog).getByRole("combobox", { name: "Empfänger" }), "Max")
  await user.click(await screen.findByRole("option", { name: "Max Mustermann – ACME GmbH" }))
  await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Relaunch")
  await user.click(within(dialog).getByRole("button", { name: "Projekt anlegen" }))
  await vi.waitFor(() => expect(api.calls.projectsCreate?.[0]?.[0]).toMatchObject({ customerId: acme.id, name: "Relaunch" }))
  const table = await screen.findByRole("table", { name: "Projekte" })
  expect(within(table).getByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`)
})

test("project of a private contact links to the contact", async () => {
  const { api, erika } = await seedPeople()
  await api.projectsCreate(projectInput(erika.id, "Garten"))
  start("#/projects", api)
  const table = await screen.findByRole("table", { name: "Projekte" })
  await vi.waitFor(() => expect(within(table).getByRole("link", { name: "Erika Muster" })).toHaveAttribute("href", `#/contacts/${erika.id}`))
})

async function offerProject() {
  const { api, acme } = await seedProjects()
  const other = (await api.customersList()).find((c) => c.companyName === "Andere AG")!
  const project = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  const draft = await api.offersCreateDraft(acme.id)
  await api.offersUpdateDraft(draft.id, {
    ...draft, expectedUpdatedAt: draft.updatedAt, projectId: project.id,
    lines: [{ kind: "item", articleId: null, title: "Basis", description: "", quantity: "1", unitCode: "HUR", unitPrice: "500", taxRate: "19", optional: false }],
  })
  const offer = await api.offersFinalize(draft.id)
  return { api, acme, other, project, offer }
}

async function changeRecipient(api: FakeApi, projectId: string) {
  start(`#/projects/${projectId}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  const box = within(dialog).getByRole("combobox", { name: "Empfänger" })
  await user.clear(box)
  await user.type(box, "Andere")
  await user.click(await screen.findByRole("option", { name: "Andere AG" }))
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  return { user, dialog }
}

test("moving a project with offers asks before saving", async () => {
  const { api, other, project, offer } = await offerProject()
  const { user, dialog } = await changeRecipient(api, project.id)
  expect(await within(dialog).findByText(`1 Angebot wird mit zu Andere AG verschoben: ${offer.number}.`)).toBeInTheDocument()
  expect(api.calls.projectsUpdate ?? []).toHaveLength(0)
  await user.click(within(dialog).getByRole("button", { name: "Mit Angeboten verschieben" }))
  await vi.waitFor(() => expect(api.calls.projectsUpdate?.at(-1)?.[1]).toMatchObject({ customerId: other.id, moveOffers: true }))
  expect((await api.offersGet(offer.id)).customerId).toBe(other.id)
})

test("a project with an accepted offer cannot be moved and says why", async () => {
  const { api, acme, project, offer } = await offerProject()
  await api.offersAccept(offer.id, [])
  const { dialog } = await changeRecipient(api, project.id)
  expect(await within(dialog).findByText("Projekt hat angenommene Angebote – Kunde kann nicht mehr geändert werden")).toBeInTheDocument()
  expect(within(dialog).queryByRole("button", { name: "Mit Angeboten verschieben" })).not.toBeInTheDocument()
  expect((await api.projectsGet(project.id)).customerId).toBe(acme.id)
})
