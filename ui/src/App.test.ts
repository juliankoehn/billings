import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "./App.svelte"
import { createFakeApi } from "./lib/api/fake"

test("navigates between sections", async () => {
  window.location.hash = ""
  render(App, { props: { api: createFakeApi() } })
  expect(await screen.findByRole("heading", { level: 1, name: "Rechnungen" })).toBeInTheDocument()
  await userEvent.click(screen.getByRole("link", { name: "Kunden" }))
  expect(await screen.findByRole("heading", { level: 1, name: "Kunden" })).toBeInTheDocument()
  expect(screen.getByRole("link", { name: "Kunden" })).toHaveAttribute("aria-current", "page")
  expect(screen.getByRole("link", { name: "Rechnungen" })).not.toHaveAttribute("aria-current")
})
