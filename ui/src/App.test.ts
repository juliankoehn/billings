import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "./App.svelte"
import { createFakeApi } from "./lib/api/fake"

test("navigates between sections", async () => {
  window.location.hash = ""
  render(App, { props: { api: createFakeApi() } })
  expect(await screen.findByRole("heading", { level: 1, name: "Vorgänge" })).toBeInTheDocument()
  await userEvent.click(screen.getByRole("button", { name: "CRM" }))
  await userEvent.click(await screen.findByRole("link", { name: "Firmen" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Firmen" })).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "CRM" })).toHaveAttribute("aria-current", "true")
  expect(screen.getByRole("button", { name: "Vorgänge" })).not.toHaveAttribute("aria-current")
})

test("opens Angebote from the Vorgänge menu", async () => {
  window.location.hash = "#/companies"
  render(App, { props: { api: createFakeApi() } })
  const user = userEvent.setup()
  const nav = screen.getByRole("navigation", { name: "Hauptnavigation" })
  const trigger = within(nav).getByRole("button", { name: "Vorgänge" })
  expect(trigger).toHaveAttribute("aria-expanded", "false")
  await user.click(trigger)
  expect(trigger).toHaveAttribute("aria-expanded", "true")
  await user.click(within(nav).getByRole("link", { name: "Angebote" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Angebote" })).toBeInTheDocument()
  expect(window.location.hash).toBe("#/offers")
  expect(trigger).toHaveAttribute("aria-expanded", "false")
  expect(trigger).toHaveAttribute("aria-current", "true")
})

test("reaches Rechnungen in the Vorgänge menu by keyboard", async () => {
  window.location.hash = "#/offers"
  render(App, { props: { api: createFakeApi() } })
  const user = userEvent.setup()
  const nav = screen.getByRole("navigation", { name: "Hauptnavigation" })
  const trigger = within(nav).getByRole("button", { name: "Vorgänge" })
  trigger.focus()
  await user.keyboard("{ArrowDown}")
  expect(trigger).toHaveAttribute("aria-expanded", "true")
  expect(within(nav).getByRole("link", { name: "Rechnungen" })).toHaveFocus()
  expect(within(nav).getByRole("link", { name: "Angebote" })).toHaveAttribute("aria-current", "page")
  await user.keyboard("{Escape}")
  expect(trigger).toHaveAttribute("aria-expanded", "false")
  expect(trigger).toHaveFocus()
})
