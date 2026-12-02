import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import { tick } from "svelte"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

async function open(api = createFakeApi({ nextNumber: 43 })) {
  window.location.hash = "#/settings"
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: "Einstellungen" })
  await screen.findByRole("textbox", { name: "Firmenname" })
  return api
}

test("saves the tax number", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Steuer" }))
  await user.type(screen.getByRole("textbox", { name: "Steuernummer" }), "215/5555/1234")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await tick()
  const saved = api.calls.settingsSave.at(-1)![0] as { company: { taxNumber: string } }
  expect(saved.company.taxNumber).toBe("215/5555/1234")
})

test("shows the next invoice number and rejects a pattern without sequence", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Nummernkreise" }))
  expect(await screen.findByText("Nächste Nummer: 2026-0043")).toBeInTheDocument()
  const format = screen.getByRole("textbox", { name: "Nummernformat" })
  await user.clear(format)
  await user.type(format, "{{YYYY}")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const field = format.closest("[data-slot=field]") as HTMLElement
  expect(await within(field).findByText("Laufnummer {NNNN} fehlt")).toBeInTheDocument()
  expect(format).toHaveAttribute("aria-invalid", "true")
})

test("small business switch is saved", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Steuer" }))
  await user.click(screen.getByRole("switch", { name: "Kleinunternehmer (§ 19 UStG)" }))
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const saved = api.calls.settingsSave.at(-1)![0] as { smallBusiness: boolean }
  expect(saved.smallBusiness).toBe(true)
})

test("customer number format is configurable", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Nummernkreise" }))
  const format = screen.getByRole("textbox", { name: "Format Kundennummer" })
  expect(format).toHaveValue("K-{NNNN}")
  await user.clear(format)
  await user.type(format, "KD-{{NNN}")
  expect(screen.getByText("Nächste: KD-001")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const saved = api.calls.settingsSave.at(-1)![0] as { customerNumberFormat: string }
  expect(saved.customerNumberFormat).toBe("KD-{NNN}")
})

test("project number range is configurable", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Nummernkreise" }))
  const format = screen.getByRole("textbox", { name: "Format Projektnummer" })
  expect(format).toHaveValue("P-{NNNN}")
  await user.clear(format)
  await user.type(format, "PRJ-{{NNN}")
  expect(screen.getByText("Nächste: PRJ-001")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const saved = api.calls.settingsSave.at(-1)![0] as { projectNumberFormat: string }
  expect(saved.projectNumberFormat).toBe("PRJ-{NNN}")
})

test("number ranges are no longer on the invoice tab", async () => {
  await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Rechnung" }))
  expect(screen.queryByRole("textbox", { name: "Nummernformat" })).not.toBeInTheDocument()
  expect(screen.queryByRole("textbox", { name: "Format Kundennummer" })).not.toBeInTheDocument()
})

test("tax rates are added and removed immediately with confirmation", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Steuer" }))
  await user.click(screen.getByRole("button", { name: "Steuersatz hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Steuersatz hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "Satz in %" }), "7,5")
  await user.click(within(dialog).getByRole("button", { name: "Hinzufügen" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).taxRates).toEqual(["19", "7", "0", "7.5"]))
  await user.click(screen.getByRole("button", { name: "Steuersatz 0 % entfernen" }))
  const confirm = await screen.findByRole("alertdialog", { name: "Steuersatz 0 % entfernen?" })
  expect((await api.settingsGet()).taxRates).toContain("0")
  await user.click(within(confirm).getByRole("button", { name: "Entfernen" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).taxRates).toEqual(["19", "7", "7.5"]))
})

test("info tab shows the installed version", async () => {
  await open(createFakeApi({ version: "0.4.2" }))
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Info" }))
  expect(await screen.findByText("Version 0.4.2")).toBeInTheDocument()
})

test("offer number ranges are configurable", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Nummernkreise" }))
  const offer = screen.getByRole("textbox", { name: "Format Angebotsnummer" })
  expect(offer).toHaveValue("AN-{YYYY}-{NNNN}")
  await user.clear(offer)
  await user.type(offer, "ANG-{{NNN}")
  expect(screen.getByText("Nächste: ANG-001")).toBeInTheDocument()
  const ab = screen.getByRole("textbox", { name: "Format Auftragsbestätigung" })
  expect(ab).toHaveValue("AB-{YYYY}-{NNNN}")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const saved = api.calls.settingsSave.at(-1)![0] as { offerNumberFormat: string }
  expect(saved.offerNumberFormat).toBe("ANG-{NNN}")
})

test("offer validity and texts are saved", async () => {
  const api = await open()
  const user = userEvent.setup()
  await user.click(screen.getByRole("tab", { name: "Angebote" }))
  const days = screen.getByRole("textbox", { name: "Angebote gültig (Tage)" })
  await user.clear(days)
  await user.type(days, "14")
  await user.type(screen.getByRole("textbox", { name: "Einleitungstext Angebot" }), "Gerne bieten wir an:")
  expect(screen.getByRole("textbox", { name: "Einleitungstext Auftragsbestätigung" })).toHaveValue(
    "Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.",
  )
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  const saved = api.calls.settingsSave.at(-1)![0] as { offerValidDays: number; offerIntroText: string }
  expect(saved.offerValidDays).toBe(14)
  expect(saved.offerIntroText).toBe("Gerne bieten wir an:")
})
