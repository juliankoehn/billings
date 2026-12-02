import { render, screen } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { projectInput, seedProjects } from "./projectFixtures"

afterEach(() => {
  vi.useRealTimers()
})

test("a normal stop shows no cap notice", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  await api.timeStart(p.id)
  window.location.hash = `#/projects/${p.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Timer stoppen" }))
  await vi.waitFor(() => expect(api.calls.timeStop).toHaveLength(1))
  expect(screen.queryByText(/auf 24 Stunden begrenzt/)).not.toBeInTheDocument()
})

test("stopping a timer that ran longer than 24 hours says it was capped", async () => {
  const { api, acme } = await seedProjects()
  const p = await api.projectsCreate(projectInput(acme.id, "Relaunch"))
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2026-12-01T08:00:00Z") })
  await api.timeStart(p.id)
  vi.setSystemTime(new Date("2026-12-02T14:00:00Z"))
  window.location.hash = `#/projects/${p.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Timer stoppen" }))
  expect(await screen.findByText("Timer auf 24 Stunden begrenzt – bitte die Dauer prüfen")).toBeInTheDocument()
  const [entry] = await api.timeList(p.id)
  expect(entry.minutes).toBe(1440)
})
