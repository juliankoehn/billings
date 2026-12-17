import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { type FakeApi, issuedInvoice, projectInput, seedProjects } from "./projectFixtures"

function start(hash: string, api: FakeApi) {
  window.location.hash = hash
  render(App, { props: { api } })
}

test("shows billed against budget", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch", { budgetAmount: "20000", budgetHours: "120" }))
  await issuedInvoice(api, acme.id, p.id, "96", "129.1667")
  start(`#/projects/${p.id}`, api)
  expect(await screen.findByRole("heading", { level: 1, name: "Relaunch" })).toBeInTheDocument()
  expect(await screen.findByText("12.400,00 € von 20.000,00 €")).toBeInTheDocument()
  expect(screen.getByText("96 h von 120 h")).toBeInTheDocument()
})

test("assigns an issued invoice", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  const inv = await issuedInvoice(api, acme.id, null, "2")
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Rechnungen zuordnen" }))
  const dialog = await screen.findByRole("dialog", { name: "Rechnungen zuordnen" })
  await user.click(within(dialog).getByRole("checkbox", { name: new RegExp(inv.number!) }))
  await user.click(within(dialog).getByRole("button", { name: "Zuordnen" }))
  const table = await screen.findByRole("table", { name: "Rechnungen von Relaunch" })
  expect(await within(table).findByText(inv.number!)).toBeInTheDocument()
  expect(api.calls.invoicesSetProject[0]).toEqual([inv.id, p.id])
})

test("new invoice opens editor with project", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const main = await screen.findByRole("main")
  await user.click(await within(main).findByRole("button", { name: "Neue Rechnung" }))
  await vi.waitFor(() => expect(window.location.hash).toMatch(/^#\/invoices\//))
  const id = window.location.hash.split("/")[2]
  expect((await api.invoicesGet(id)).projectId).toBe(p.id)
})

test("close and reopen project", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Abschließen" }))
  expect(await screen.findByText("abgeschlossen")).toBeInTheDocument()
  expect((await api.projectsGet(p.id)).status).toBe("closed")
  await user.click(screen.getByRole("button", { name: "Wieder öffnen" }))
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).status).toBe("active"))
})

test("customer page lists projects", async () => {
  const { api, acme } = await seedProjects()
  await api.projectsCreate(projectInput(acme.id, "Relaunch", { budgetAmount: "5000" }))
  start(`#/companies/${acme.id}`, api)
  await userEvent.click(await screen.findByRole("tab", { name: "Projekte" }))
  const region = await screen.findByRole("region", { name: "Projekte" })
  expect(await within(region).findByRole("link", { name: /Relaunch/ })).toBeInTheDocument()
  expect(within(region).getByRole("button", { name: "Neues Projekt" })).toBeInTheDocument()
})

test("links the recipient by kind", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  await screen.findByRole("heading", { level: 1, name: "Relaunch" })
  await vi.waitFor(() => expect(screen.getByRole("link", { name: "ACME GmbH" })).toHaveAttribute("href", `#/companies/${acme.id}`))
})

const personInput = (firstName: string, lastName: string, companyId: string | null) => ({
  customerNumber: "", companyName: "", contactName: `${firstName} ${lastName}`, street: "", postalCode: "", city: "", country: "DE",
  email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const, paymentDays: null, paymentMethodIds: null,
  eInvoiceFormat: "zugferd" as const, kind: "person" as const, companyId, firstName, lastName, position: "", phone: "", mobile: "",
})

test("project contacts: add only contacts of the recipient company, set role, reorder, remove", async () => {
  const { api, acme } = await seedProjects()
  const [, other] = await api.customersList()
  const erika = await api.customersCreate(personInput("Erika", "Beispiel", acme.id))
  const hans = await api.customersCreate(personInput("Hans", "Huber", acme.id))
  await api.customersCreate(personInput("Fremd", "Person", other.id))
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  const section = await screen.findByRole("region", { name: "Ansprechpersonen" })
  expect(within(section).getByText("Noch keine Ansprechpersonen.")).toBeInTheDocument()

  const add = within(section).getByRole("combobox", { name: "Ansprechperson hinzufügen" })
  await user.click(add)
  const offered = (await screen.findAllByRole("option")).map((o) => o.textContent?.trim())
  expect(offered).toEqual(["Erika Beispiel", "Hans Huber"])
  await user.click(screen.getByRole("option", { name: "Erika Beispiel" }))
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).contacts.map((c) => c.personId)).toEqual([erika.id]))

  await user.type(add, "Hans")
  await user.click(await screen.findByRole("option", { name: "Hans Huber" }))
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).contacts.map((c) => c.personId)).toEqual([erika.id, hans.id]))
  const list = within(section).getByRole("list", { name: "Ansprechpersonen" })
  expect(within(list).getByRole("link", { name: "Hans Huber" })).toHaveAttribute("href", `#/contacts/${hans.id}`)

  const role = within(list).getByRole("textbox", { name: "Rolle von Hans Huber" })
  await user.type(role, "Technik{Enter}")
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).contacts[1]).toMatchObject({ personId: hans.id, role: "Technik" }))

  await user.click(within(list).getByRole("button", { name: "Hans Huber nach oben" }))
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).contacts.map((c) => [c.personId, c.role])).toEqual([[hans.id, "Technik"], [erika.id, ""]]))
  expect(within(list).getAllByRole("listitem")[0]).toHaveTextContent("Hans Huber")
  expect(within(list).getByRole("button", { name: "Hans Huber nach oben" })).toBeDisabled()

  await user.click(within(list).getByRole("button", { name: "Erika Beispiel entfernen" }))
  await vi.waitFor(async () => expect((await api.projectsGet(p.id)).contacts.map((c) => c.personId)).toEqual([hans.id]))
})

test("project contacts are hidden with a hint for a private recipient", async () => {
  const { api } = await seedProjects()
  const max = await api.customersCreate(personInput("Max", "Muster", null))
  const p = await api.projectsCreate(projectInput(max.id, "Garten"))
  start(`#/projects/${p.id}`, api)
  const section = await screen.findByRole("region", { name: "Ansprechpersonen" })
  expect(await within(section).findByText(/nur bei Firmen/)).toBeInTheDocument()
  expect(within(section).queryByRole("combobox")).not.toBeInTheDocument()
})

test("editing a project sends its current contacts", async () => {
  const { api, acme } = await seedProjects()
  const erika = await api.customersCreate(personInput("Erika", "Beispiel", acme.id))
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch", { contacts: [{ personId: erika.id, role: "Technik" }] }))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  expect(within(dialog).queryByText(/Ansprechpersonen werden beim Speichern entfernt/)).not.toBeInTheDocument()
  await user.type(within(dialog).getByRole("textbox", { name: "Name" }), " 2")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.projectsUpdate).toHaveLength(1))
  expect(api.calls.projectsUpdate[0][1]).toMatchObject({ name: "Relaunch 2", contacts: [{ personId: erika.id, role: "Technik" }] })
  expect((await api.projectsGet(p.id)).contacts.map((c) => c.personId)).toEqual([erika.id])
})

test("changing the recipient warns that project contacts are removed", async () => {
  const { api, acme } = await seedProjects()
  const erika = await api.customersCreate(personInput("Erika", "Beispiel", acme.id))
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch", { contacts: [{ personId: erika.id, role: "" }] }))
  start(`#/projects/${p.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Bearbeiten" }))
  const dialog = await screen.findByRole("dialog", { name: "Projekt bearbeiten" })
  const recipient = within(dialog).getByRole("combobox", { name: "Empfänger" })
  await user.clear(recipient)
  await user.type(recipient, "Andere")
  await user.click(await screen.findByRole("option", { name: "Andere AG" }))
  expect(await within(dialog).findByText(/Ansprechpersonen werden beim Speichern entfernt/)).toBeInTheDocument()
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.projectsUpdate).toHaveLength(1))
  expect(api.calls.projectsUpdate[0][1]).toMatchObject({ contacts: [] })
  const saved = await api.projectsGet(p.id)
  expect(saved.contacts).toEqual([])
  expect(saved.customerId).not.toBe(acme.id)
})
