import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

const section = async (name: string) =>
  within(await screen.findByRole("navigation", { name: "Einstellungen" })).getByRole("link", { name })

const bank = (id: string, label: string, defaultOn: boolean) => ({
  id, kind: "bank" as const, label, accountHolder: "Julian", iban: "DE02120300000000202051", bic: "", bankName: "Testbank",
  paypalMe: "", showQr: true, defaultOn,
})
const paypal = { id: "pp", kind: "paypal" as const, label: "PayPal", accountHolder: "", iban: "", bic: "", bankName: "", paypalMe: "juliankoehn", showQr: true, defaultOn: false }

test("adds a bank account in settings and saves it immediately", async () => {
  const api = createFakeApi()
  window.location.hash = "#/settings"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await section("Zahlung"))
  await user.click(screen.getByRole("button", { name: "Bankkonto hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Bankkonto hinzufügen" })
  await user.type(within(dialog).getByRole("textbox", { name: "Bezeichnung" }), "Hauptkonto")
  await user.type(within(dialog).getByRole("textbox", { name: "Kontoinhaber" }), "Julian Köhn")
  await user.type(within(dialog).getByRole("textbox", { name: "IBAN" }), "de02120300000000202051")
  await user.click(within(dialog).getByRole("button", { name: "Speichern" }))
  await vi.waitFor(async () => expect((await api.settingsGet()).paymentMethods).toHaveLength(1))
  const saved = (await api.settingsGet()).paymentMethods[0]
  expect(saved).toMatchObject({ kind: "bank", label: "Hauptkonto", iban: "DE02120300000000202051", defaultOn: true, showQr: true })
  expect(await screen.findByText("Hauptkonto")).toBeInTheDocument()
})

async function openBankDialog() {
  const api = createFakeApi()
  window.location.hash = "#/settings"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await section("Zahlung"))
  await user.click(screen.getByRole("button", { name: "Bankkonto hinzufügen" }))
  const dialog = await screen.findByRole("dialog", { name: "Bankkonto hinzufügen" })
  return { api, user, dialog, iban: within(dialog).getByRole<HTMLInputElement>("textbox", { name: "IBAN" }) }
}

test("formats the IBAN while typing and confirms a valid one", async () => {
  const { user, dialog, iban } = await openBankDialog()
  await user.type(iban, "de0212030000")
  expect(iban.value).toBe("DE02 1203 0000")
  expect(await within(dialog).findByText("Noch 10 Stellen")).toBeInTheDocument()
  await user.type(iban, "0000202051")
  expect(iban.value).toBe("DE02 1203 0000 0000 2020 51")
  expect(await within(dialog).findByText("Gültige IBAN · Deutschland")).toBeInTheDocument()
  expect(iban).not.toHaveAttribute("aria-invalid", "true")
})

test("flags a typo in the IBAN right away", async () => {
  const { user, dialog, iban } = await openBankDialog()
  await user.type(iban, "DE02120300000000202052")
  expect(await within(dialog).findByText("Prüfsumme stimmt nicht – vermutlich ein Tippfehler")).toBeInTheDocument()
  expect(iban).toHaveAttribute("aria-invalid", "true")
})

test("keeps the caret in place when editing inside the IBAN", async () => {
  const { user, iban } = await openBankDialog()
  await user.type(iban, "DE0212030000")
  iban.setSelectionRange(2, 2)
  await user.keyboard("9")
  expect(iban.value).toBe("DE90 2120 3000 0")
  expect(iban.selectionStart).toBe(3)
})

test("invoice editor lets you choose the payment methods for this invoice", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], settings: { paymentMethods: [bank("b1", "Hauptkonto", true), paypal] } })
  const [customer] = await api.customersList()
  const draft = await api.invoicesCreateDraft(customer.id)
  expect(draft.paymentMethodIds).toEqual(["b1"])
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const group = await screen.findByRole("group", { name: "Zahlungswege auf dieser Rechnung" })
  expect(within(group).getByRole("checkbox", { name: /Hauptkonto/ })).toBeChecked()
  await user.click(within(group).getByRole("checkbox", { name: /PayPal/ }))
  await vi.waitFor(() => expect((api.calls.invoicesUpdateDraft?.at(-1)?.[1] as { paymentMethodIds: string[] })?.paymentMethodIds).toEqual(["b1", "pp"]), { timeout: 3000 })
})

test("a customer can override the default payment methods", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], settings: { paymentMethods: [bank("b1", "Hauptkonto", true), paypal] } })
  window.location.hash = "#/companies/new"
  render(App, { props: { api } })
  const user = userEvent.setup()
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "PayPal Kunde")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Weg 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "50667")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Köln")
  await user.click(within(dialog).getByRole("radio", { name: "Eigene Auswahl" }))
  await user.click(within(dialog).getByRole("checkbox", { name: /Hauptkonto/ }))
  await user.click(within(dialog).getByRole("checkbox", { name: /PayPal/ }))
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  await vi.waitFor(() => expect(api.calls.customersCreate?.[0]?.[0]).toMatchObject({ paymentMethodIds: ["pp"] }))
})

test("e-invoice: settings switch and XRechnung per customer", async () => {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }] })
  window.location.hash = "#/settings"
  const view = render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await section("Rechnungen"))
  const sw = screen.getByRole("switch", { name: "E-Rechnung (ZUGFeRD) in jede Rechnung einbetten" })
  expect(sw).toBeChecked()
  await user.click(sw)
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  expect((api.calls.settingsSave.at(-1)![0] as { zugferd: boolean }).zugferd).toBe(false)
  view.unmount()

  window.location.hash = "#/companies/new"
  render(App, { props: { api } })
  const dialog = await screen.findByRole("dialog", { name: "Neue Firma" })
  await user.type(await within(dialog).findByRole("textbox", { name: "Firmenname" }), "Stadt Musterhausen")
  await user.type(within(dialog).getByRole("textbox", { name: "Straße und Hausnummer" }), "Rathausplatz 1")
  await user.type(within(dialog).getByRole("textbox", { name: "PLZ" }), "12345")
  await user.type(within(dialog).getByRole("textbox", { name: "Ort" }), "Musterhausen")
  await user.click(within(dialog).getByRole("radio", { name: /XRechnung/ }))
  await user.click(within(dialog).getByRole("button", { name: "Firma anlegen" }))
  await vi.waitFor(() => expect(api.calls.customersCreate?.[0]?.[0]).toMatchObject({ eInvoiceFormat: "xrechnung" }))
})
