import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

async function open(hash: string) {
  window.location.hash = hash
  render(App, { props: { api: createFakeApi() } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  return screen.getByRole("navigation", { name: "Einstellungen" })
}

const GROUPS = {
  Allgemein: ["Unternehmen", "Zahlung", "Steuer"],
  Dokumente: ["Rechnungen", "Angebote", "E-Mail-Versand", "Nummernkreise", "Design"],
  CRM: ["Datenmodell", "Tags", "Aktivitätstypen"],
  System: ["Daten", "Integrationen", "Info"],
}

test("nav_lists_groups_and_entries", async () => {
  const nav = await open("#/settings")
  for (const [group, entries] of Object.entries(GROUPS)) {
    const list = within(nav).getByRole("list", { name: group })
    expect(within(list).getAllByRole("link").map((a) => a.textContent?.trim())).toEqual(entries)
  }
  expect(within(nav).getByRole("link", { name: "Integrationen" })).toHaveAttribute("href", "#/settings/integrations")
  expect(screen.queryByRole("tablist")).toBeNull()
  expect(screen.queryByRole("tab")).toBeNull()
})

test("settings_without_section_opens_company", async () => {
  const nav = await open("#/settings")
  expect(within(nav).getByRole("link", { name: "Unternehmen" })).toHaveAttribute("aria-current", "page")
  expect(await screen.findByRole("textbox", { name: "Firmenname" })).toBeInTheDocument()
  expect(within(nav).getAllByRole("link").filter((a) => a.hasAttribute("aria-current"))).toHaveLength(1)
})

test("deep_link_opens_integrations", async () => {
  const nav = await open("#/settings/integrations")
  expect(within(nav).getByRole("link", { name: "Integrationen" })).toHaveAttribute("aria-current", "page")
  expect(await screen.findByText("Kontakte übernehmen aus")).toBeInTheDocument()
  expect(screen.queryByRole("textbox", { name: "Firmenname" })).toBeNull()
})

test("clicking_an_entry_navigates_and_marks_it_current", async () => {
  const nav = await open("#/settings")
  const user = userEvent.setup()
  await user.click(within(nav).getByRole("link", { name: "Steuer" }))
  expect(await screen.findByRole("textbox", { name: "Steuernummer" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/tax")
  expect(within(nav).getByRole("link", { name: "Steuer" })).toHaveAttribute("aria-current", "page")
  expect(within(nav).getByRole("link", { name: "Unternehmen" })).not.toHaveAttribute("aria-current")
})

test("narrow_select_switches_section", async () => {
  await open("#/settings")
  const user = userEvent.setup()
  const select = screen.getByRole("combobox", { name: "Bereich" })
  expect(select).toHaveTextContent("Unternehmen")
  await user.click(select)
  await user.click(await screen.findByRole("option", { name: "Info" }))
  expect(await screen.findByText(/Version/)).toBeInTheDocument()
  expect(window.location.hash).toBe("#/settings/info")
})

test("unsaved_changes_survive_switching_sections", async () => {
  const nav = await open("#/settings")
  const user = userEvent.setup()
  const name = await screen.findByRole("textbox", { name: "Firmenname" })
  await user.clear(name)
  await user.type(name, "Neu GmbH")
  await user.click(within(nav).getByRole("link", { name: "Steuer" }))
  await user.click(within(nav).getByRole("link", { name: "Unternehmen" }))
  expect(await screen.findByRole("textbox", { name: "Firmenname" })).toHaveValue("Neu GmbH")
})

test("unknown_section_is_rewritten_to_company", async () => {
  const length = history.length
  const nav = await open("#/settings/foo")
  await vi.waitFor(() => expect(window.location.hash).toBe("#/settings/company"))
  expect(history.length).toBe(length + 1)
  expect(within(nav).getByRole("link", { name: "Unternehmen" })).toHaveAttribute("aria-current", "page")
})
