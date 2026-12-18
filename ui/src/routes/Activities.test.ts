import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

function start(hash: string) {
  window.location.hash = hash
  render(App, { props: { api: createFakeApi() } })
}

test("CRM menu has Aktivitäten", async () => {
  start("#/activities")
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "CRM" }))
  expect(await screen.findByRole("link", { name: "Aktivitäten" })).toHaveAttribute("href", "#/activities")
})

test("old note links open the activities", async () => {
  start("#/notes/abc")
  expect(await screen.findByRole("heading", { name: "Aktivitäten" })).toBeInTheDocument()
})
