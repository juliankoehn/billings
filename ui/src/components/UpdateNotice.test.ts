import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import { tick } from "svelte"
import { createUpdateState } from "../lib/update.svelte"
import UpdateNotice from "./UpdateNotice.svelte"

test("shows download progress", async () => {
  const state = createUpdateState()
  state.phase = { kind: "downloading", version: "0.2.0", received: 50, total: 200 }
  render(UpdateNotice, { props: { state, onRestart: () => {} } })
  const bar = screen.getByRole("progressbar", { name: "Update auf Version 0.2.0 wird geladen" })
  expect(bar).toHaveAttribute("aria-valuenow", "25")
})

test("asks not to close the app while installing", async () => {
  const state = createUpdateState()
  state.phase = { kind: "installing", version: "0.2.0" }
  render(UpdateNotice, { props: { state, onRestart: () => {} } })
  expect(screen.getByText("Update 0.2.0 wird installiert")).toBeInTheDocument()
  expect(screen.getByText("Bitte Billings jetzt nicht schließen.")).toBeInTheDocument()
  expect(screen.queryByRole("button")).toBeNull()
})

test("offers a restart once installed, or later", async () => {
  const state = createUpdateState()
  state.phase = { kind: "ready", version: "0.2.0" }
  const onRestart = vi.fn()
  render(UpdateNotice, { props: { state, onRestart } })
  const user = userEvent.setup()
  await user.click(screen.getByRole("button", { name: "Jetzt neu starten" }))
  expect(onRestart).toHaveBeenCalledOnce()
  await user.click(screen.getByRole("button", { name: "Später" }))
  await tick()
  expect(screen.queryByText("Update 0.2.0 installiert")).toBeNull()
})

test("shows a failed install", async () => {
  const state = createUpdateState()
  state.phase = { kind: "failed", version: "0.2.0", message: "kein Platz" }
  render(UpdateNotice, { props: { state, onRestart: () => {} } })
  expect(screen.getByText("Update 0.2.0 fehlgeschlagen")).toBeInTheDocument()
  expect(screen.getByText("kein Platz")).toBeInTheDocument()
})

test("renders nothing when idle", () => {
  const state = createUpdateState()
  const { container } = render(UpdateNotice, { props: { state, onRestart: () => {} } })
  expect(container.querySelector("[data-update]")).toBeNull()
})
