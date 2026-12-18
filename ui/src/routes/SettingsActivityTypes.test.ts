import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

async function open() {
  const api = createFakeApi()
  window.location.hash = "#/settings/activity-types"
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  return api
}

const list = () => screen.findByRole("list", { name: "Aktivitätstypen" })
const names = (l: HTMLElement) => within(l).getAllByRole("textbox").map((i) => (i as HTMLInputElement).value)

test("settings nav lists Aktivitätstypen under CRM", async () => {
  await open()
  const nav = screen.getByRole("navigation", { name: "Einstellungen" })
  expect(within(nav).getByRole("link", { name: "Aktivitätstypen" })).toHaveAttribute("href", "#/settings/activity-types")
  expect(await screen.findByRole("heading", { name: "Aktivitätstypen" })).toBeInTheDocument()
})

test("lists the default types with Notiz archived", async () => {
  await open()
  const l = await list()
  await vi.waitFor(() => expect(names(l)).toEqual(["Anruf", "Termin", "Aufgabe", "E-Mail", "Frist", "Notiz"]))
  const note = within(l).getByRole("textbox", { name: "Name von Notiz" }).closest("li")!
  expect(note).toHaveAttribute("data-archived")
  expect(within(note).getByRole("button", { name: "Notiz wiederherstellen" })).toBeInTheDocument()
})

test("renames, changes icon and color", async () => {
  const api = await open()
  const user = userEvent.setup()
  const l = await list()
  const call = await within(l).findByRole("textbox", { name: "Name von Anruf" })
  await user.clear(call)
  await user.type(call, "Telefonat{Enter}")
  await vi.waitFor(async () => expect((await api.activityTypesList())[0].name).toBe("Telefonat"))

  await user.click(within(l).getByRole("combobox", { name: "Symbol von Termin" }))
  await user.click(await screen.findByRole("option", { name: "Video" }))
  await vi.waitFor(async () => expect((await api.activityTypesList())[1].icon).toBe("video"))

  await user.click(within(l).getByRole("combobox", { name: "Farbe von Termin" }))
  await user.click(await screen.findByRole("option", { name: "Rot" }))
  await vi.waitFor(async () => expect((await api.activityTypesList())[1].color).toBe("red"))
})

test("reorders, archives and restores", async () => {
  const api = await open()
  const user = userEvent.setup()
  const l = await list()
  await within(l).findByRole("textbox", { name: "Name von Anruf" })
  expect(within(l).getByRole("button", { name: "Anruf nach oben" })).toBeDisabled()
  await user.click(within(l).getByRole("button", { name: "Termin nach oben" }))
  await vi.waitFor(async () => expect((await api.activityTypesList()).map((t) => t.name).slice(0, 2)).toEqual(["Termin", "Anruf"]))
  await vi.waitFor(() => expect(names(l).slice(0, 2)).toEqual(["Termin", "Anruf"]))

  await user.click(within(l).getByRole("button", { name: "Frist archivieren" }))
  await vi.waitFor(async () => expect((await api.activityTypesList()).find((t) => t.name === "Frist")?.archived).toBe(true))
  await user.click(await within(l).findByRole("button", { name: "Notiz wiederherstellen" }))
  await vi.waitFor(async () => expect((await api.activityTypesList()).find((t) => t.name === "Notiz")?.archived).toBe(false))
})

test("adds a type, shows errors and deletes an unused one", async () => {
  const api = await open()
  const user = userEvent.setup()
  await list()
  const name = screen.getByRole("textbox", { name: "Neuer Typ" })
  await user.type(name, "Anruf")
  await user.click(screen.getByRole("button", { name: "Typ hinzufügen" }))
  expect(await screen.findByText("Diesen Typ gibt es schon")).toHaveAttribute("role", "alert")
  await user.clear(name)
  await user.type(name, "Workshop")
  await user.click(screen.getByRole("button", { name: "Typ hinzufügen" }))
  const l = await list()
  expect(await within(l).findByRole("textbox", { name: "Name von Workshop" })).toBeInTheDocument()
  expect((await api.activityTypesList()).at(-1)).toMatchObject({ name: "Workshop", archived: false })
  await user.click(within(l).getByRole("button", { name: "Workshop löschen" }))
  await vi.waitFor(async () => expect((await api.activityTypesList()).some((t) => t.name === "Workshop")).toBe(false))
})
