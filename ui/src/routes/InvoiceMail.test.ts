import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import { tick } from "svelte"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"

const complete = {
  company: { name: "Julian", ownerName: "", legalForm: "", street: "", postalCode: "", city: "", country: "DE", phone: "", email: "", website: "", taxNumber: "215/5555/1234", vatId: "", registerCourt: "", registerNumber: "", managingDirectors: "" },
}

async function openIssued(configure: boolean) {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], nextNumber: 43, settings: complete })
  if (configure) await api.mailSettingsSave({ client: "fake-mail", account: null })
  const [acme] = await api.customersList()
  const draft = await api.invoicesCreateDraft(acme.id)
  await api.invoicesUpdateDraft(draft.id, {
    customerId: acme.id,
    invoiceDate: "2026-12-01",
    serviceTime: draft.serviceTime,
    paymentDays: 14,
    buyerReference: "",
    orderReference: "",
    introText: "",
    closingText: "",
    paymentMethodIds: [],
    projectId: null,
    timeReport: false,
    attentionId: null,
    lines: [{ articleId: null, title: "Entwicklung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100", taxRate: "19", timeEntryIds: [], offerLineId: null }],
  } as never)
  await api.invoicesIssue(draft.id)
  window.location.hash = `#/invoices/${draft.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnung 2026-0043/ })
  return { api, id: draft.id }
}

test("no mail button without a configured mail client", async () => {
  await openIssued(false)
  expect(screen.queryByRole("button", { name: "Per Mail senden" })).not.toBeInTheDocument()
})

test("mail button hands the invoice over to the mail client", async () => {
  const { api, id } = await openIssued(true)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Per Mail senden" }))
  await tick()
  expect(api.calls.invoicesComposeMail.at(-1)).toEqual([id])
  expect(await screen.findByText("Mail vorbereitet")).toBeInTheDocument()
})

test("settings: choose mail client, account and template", async () => {
  const api = createFakeApi({})
  window.location.hash = "#/settings/mail"
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("heading", { level: 2, name: "E-Mail-Versand" })
  await user.click(await screen.findByRole("combobox", { name: "Mailprogramm" }))
  await user.click(await screen.findByRole("option", { name: "Test-Mail" }))
  await user.click(await screen.findByRole("combobox", { name: "Bevorzugtes Konto" }))
  await user.click(await screen.findByRole("option", { name: "ich@example.de" }))
  const subject = screen.getByRole("textbox", { name: "Betreff" })
  await user.clear(subject)
  await user.type(subject, "Rechnung {{Nummer} bitte")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await tick()
  expect(api.calls.mailSettingsSave.at(-1)![0]).toEqual({ client: "fake-mail", account: "ich@example.de" })
  const saved = api.calls.settingsSave.at(-1)![0] as { invoiceMailSubject: string }
  expect(saved.invoiceMailSubject).toBe("Rechnung {Nummer} bitte")
  expect(within(screen.getByRole("navigation", { name: "Einstellungen" })).getByRole("link", { name: "E-Mail-Versand" })).toBeInTheDocument()
})
