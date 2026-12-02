import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { issuedInvoice, projectInput, seedProjects } from "./projectFixtures"

test("an issued invoice can be assigned to a project from its view", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  const inv = await issuedInvoice(api, acme.id, null, "2")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const select = await screen.findByRole("combobox", { name: "Projekt" })
  expect(select).toBeEnabled()
  await user.click(select)
  await user.click(await screen.findByRole("option", { name: "Relaunch" }))
  await vi.waitFor(() => expect(api.calls.invoicesSetProject?.[0]).toEqual([inv.id, p.id]))
  expect(await screen.findByText("Projekt zugeordnet")).toBeInTheDocument()
  expect(api.calls.invoicesUpdateDraft?.length ?? 0).toBe(1)
})
