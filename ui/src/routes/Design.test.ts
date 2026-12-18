import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

const section = async (name: string) =>
  within(await screen.findByRole("navigation", { name: "Einstellungen" })).getByRole("link", { name })

async function openDesign(api = createFakeApi()) {
  window.location.hash = "#/settings"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await section("Design"))
  await screen.findByRole("radiogroup", { name: "Vorlage" })
  return { api, user }
}

function previewSvg(): string {
  const img = screen.getByRole("img", { name: "Vorschau Seite 1" }) as HTMLImageElement
  return decodeURIComponent(img.src)
}

test("choosing Modern updates the preview and saves the design", async () => {
  const { api, user } = await openDesign()
  await user.click(screen.getByRole("radio", { name: /Modern/ }))
  await vi.waitFor(() => expect(previewSvg()).toContain('data-layout="modern"'), { timeout: 2000 })
  await vi.waitFor(async () => expect((await api.settingsGet()).design.layout).toBe("modern"), { timeout: 2000 })
  expect(await screen.findByText("Design gespeichert")).toBeInTheDocument()
})

test("an accent suggestion applies to the preview", async () => {
  const { user } = await openDesign()
  await user.click(screen.getByRole("button", { name: "Farbe #0f766e" }))
  await vi.waitFor(() => expect(previewSvg()).toContain('data-accent="#0f766e"'), { timeout: 2000 })
  expect(screen.getByRole("textbox", { name: "Akzentfarbe (Hex)" })).toHaveValue("#0f766e")
})

test("an invalid hex color shows a field error instead of saving", async () => {
  const { api, user } = await openDesign()
  const hex = screen.getByRole("textbox", { name: "Akzentfarbe (Hex)" })
  await user.clear(hex)
  await user.type(hex, "#12")
  expect(await screen.findByText("Farbe als Hexwert angeben, z. B. #1e4078")).toBeInTheDocument()
  await new Promise((r) => setTimeout(r, 600))
  expect((await api.settingsGet()).design.accent).toBe("#1e4078")
})

test("header and footer switches need a letterhead", async () => {
  const { api, user } = await openDesign()
  const footer = screen.getByRole("switch", { name: "Fußzeile anzeigen" })
  expect(footer).toBeDisabled()
  await user.click(screen.getByRole("button", { name: "Briefpapier erste Seite hochladen" }))
  await vi.waitFor(() => expect(screen.getByRole("switch", { name: "Fußzeile anzeigen" })).toBeEnabled())
  expect(api.calls.designSetLetterhead?.[0]).toEqual(["first", "/tmp/briefpapier.pdf"])
  await user.click(screen.getByRole("switch", { name: "Fußzeile anzeigen" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).design.showFooter).toBe(false), { timeout: 2000 })
})

test("shows that only new invoices are affected", async () => {
  await openDesign()
  expect(screen.getByText("Gilt für neue Rechnungen. Bereits gestellte Rechnungen behalten ihr Aussehen.")).toBeInTheDocument()
})

test("the main save button does not overwrite the design", async () => {
  const { api, user } = await openDesign()
  await user.click(screen.getByRole("radio", { name: /Minimal/ }))
  await vi.waitFor(async () => expect((await api.settingsGet()).design.layout).toBe("minimal"), { timeout: 2000 })
  await user.click(await section("Unternehmen"))
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await vi.waitFor(() => expect(api.calls.settingsSave.length).toBeGreaterThan(1))
  expect((await api.settingsGet()).design.layout).toBe("minimal")
})

test("template tiles are named by layout", async () => {
  await openDesign()
  const group = screen.getByRole("radiogroup", { name: "Vorlage" })
  for (const name of ["Klassisch", "Modern", "Minimal", "Kompakt"]) {
    expect(within(group).getByRole("radio", { name: new RegExp(name) })).toBeInTheDocument()
  }
  expect(within(group).getByRole("radio", { name: /Klassisch/ })).toBeChecked()
})

test("a change right before leaving the tab is still saved", async () => {
  const { api, user } = await openDesign()
  await user.click(screen.getByRole("button", { name: "Farbe #0f766e" }))
  await user.click(await section("Rechnungen"))
  await vi.waitFor(async () => expect((await api.settingsGet()).design.accent).toBe("#0f766e"), { timeout: 2000 })
})

test("uploading a letterhead keeps a pending colour change and the letterhead", async () => {
  const { api, user } = await openDesign()
  await user.click(screen.getByRole("button", { name: "Farbe #be123c" }))
  await user.click(screen.getByRole("button", { name: "Briefpapier erste Seite hochladen" }))
  await new Promise((r) => setTimeout(r, 900))
  const saved = (await api.settingsGet()).design
  expect(saved.accent).toBe("#be123c")
  expect(saved.letterheadFirst).not.toBeNull()
  expect(screen.getByRole("switch", { name: "Fußzeile anzeigen" })).toBeEnabled()
})
