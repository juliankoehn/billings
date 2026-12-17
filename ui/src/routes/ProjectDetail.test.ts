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
