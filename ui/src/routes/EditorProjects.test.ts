import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { projectInput, seedProjects } from "./projectFixtures"

test("editor offers projects of the customer", async () => {
  const { api, acme } = await seedProjects()
  const other = (await api.customersList())[1]
  const mine = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  await api.projectsCreate(projectInput(other.id, "Fremdprojekt"))
  const draft = await api.invoicesCreateDraft(acme.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("combobox", { name: "Projekt" }))
  expect(screen.queryByRole("option", { name: "Fremdprojekt" })).not.toBeInTheDocument()
  await user.click(await screen.findByRole("option", { name: "Relaunch" }))
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft?.at(-1)?.[1]).toMatchObject({ projectId: mine.id }))
})

test("customer change clears project", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  const draft = await api.invoicesCreateDraft(acme.id)
  await api.invoicesUpdateDraft(draft.id, { ...draft, projectId: p.id })
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Projekt" })).toHaveTextContent("Relaunch"))
  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await user.clear(box)
  await user.type(box, "Andere")
  await user.click(await screen.findByRole("option", { name: "Andere AG" }))
  await vi.waitFor(() => expect(api.calls.invoicesUpdateDraft.at(-1)?.[1]).toMatchObject({ projectId: null }))
})

test("project field stays hidden for customers without projects", async () => {
  const { api, acme } = await seedProjects()
  const draft = await api.invoicesCreateDraft(acme.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("combobox", { name: "Empfänger" })
  expect(screen.queryByRole("combobox", { name: "Projekt" })).not.toBeInTheDocument()
})

test("customer change in an offer clears the project", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  const draft = await api.offersCreateDraft(acme.id)
  await api.offersUpdateDraft(draft.id, { ...draft, expectedUpdatedAt: draft.updatedAt, projectId: p.id })
  window.location.hash = `#/offers/${draft.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Projekt" })).toHaveTextContent("Relaunch"))
  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await user.clear(box)
  await user.type(box, "Andere")
  await user.click(await screen.findByRole("option", { name: "Andere AG" }))
  await vi.waitFor(() => expect(api.calls.offersUpdateDraft.at(-1)?.[1]).toMatchObject({ projectId: null }), { timeout: 3000 })
})

async function offerWithClosedProject() {
  const { api, acme } = await seedProjects()
  const old = await api.projectsCreate(projectInput(acme.id, "Altprojekt"))
  const draft = await api.offersCreateDraft(acme.id)
  await api.offersUpdateDraft(draft.id, { ...draft, expectedUpdatedAt: draft.updatedAt, projectId: old.id })
  await api.projectsUpdate(old.id, projectInput(acme.id, "Altprojekt", { status: "closed" }))
  await api.projectsCreate(projectInput(acme.id, "Archiviert", { status: "closed" }))
  await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  window.location.hash = `#/offers/${draft.id}`
  render(App, { props: { api } })
  return { api, draft, old }
}

test("offer keeps showing its closed project, other closed projects are not offered", async () => {
  await offerWithClosedProject()
  const user = userEvent.setup()
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Projekt" })).toHaveTextContent("Altprojekt (abgeschlossen)"))
  await user.click(screen.getByRole("combobox", { name: "Projekt" }))
  expect(await screen.findByRole("option", { name: "Relaunch" })).toBeInTheDocument()
  expect(screen.getByRole("option", { name: "Altprojekt (abgeschlossen)" })).toBeInTheDocument()
  expect(screen.queryByRole("option", { name: /Archiviert/ })).not.toBeInTheDocument()
})

test("saving an offer keeps its closed project", async () => {
  const { api, old } = await offerWithClosedProject()
  const user = userEvent.setup()
  await user.type(await screen.findByLabelText("Titel / Betreff"), "Neu")
  await vi.waitFor(() => expect(api.calls.offersUpdateDraft.at(-1)?.[1]).toMatchObject({ title: "Neu", projectId: old.id }), { timeout: 3000 })
})
