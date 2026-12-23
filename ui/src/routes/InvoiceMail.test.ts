import { cleanup, render, screen, waitFor, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import { tick } from "svelte"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import { offerItem, offerWith } from "./offerFixtures"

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
  await user.click(await screen.findByRole("combobox", { name: "Konto für Rechnungen" }))
  await user.click(await screen.findByRole("option", { name: "ich@example.de" }))
  await user.click(screen.getByRole("combobox", { name: "Konto für Angebote" }))
  await user.click(await screen.findByRole("option", { name: "ich@example.de" }))
  const subject = screen.getByRole("textbox", { name: "Betreff Rechnung" })
  await user.clear(subject)
  await user.type(subject, "Rechnung {{Nummer} bitte")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await tick()
  expect(api.calls.mailSettingsSave.at(-1)![0]).toEqual({ client: "fake-mail", account: "ich@example.de", offerAccount: "ich@example.de" })
  const saved = api.calls.settingsSave.at(-1)![0] as { invoiceMailSubject: string }
  expect(saved.invoiceMailSubject).toBe("Rechnung {Nummer} bitte")
  expect(within(screen.getByRole("navigation", { name: "Einstellungen" })).getByRole("link", { name: "E-Mail-Versand" })).toBeInTheDocument()
})

async function openOffer(configure: boolean, finalize: boolean) {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }], today: "2026-12-02" })
  if (configure) await api.mailSettingsSave({ client: "fake-mail", account: null })
  const [acme] = await api.customersList()
  const offer = await offerWith(api, acme.id, [offerItem("Entwicklung", "1", "100")])
  if (finalize) await api.offersFinalize(offer.id)
  window.location.hash = `#/offers/${offer.id}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Angebot/ })
  return { api, id: offer.id }
}

test("no offer mail button without a mail client or for a draft", async () => {
  await openOffer(false, true)
  expect(screen.queryByRole("button", { name: "Per Mail senden" })).not.toBeInTheDocument()
  cleanup()
  await openOffer(true, false)
  expect(screen.queryByRole("button", { name: "Per Mail senden" })).not.toBeInTheDocument()
})

test("mail button hands the offer over to the mail client", async () => {
  const { api, id } = await openOffer(true, true)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Per Mail senden" }))
  expect((await screen.findAllByText("Mail vorbereitet")).length).toBeGreaterThan(0)
  expect(api.calls.offersComposeMail.at(-1)).toEqual([id])
})

test("settings: offer mail template is saved", async () => {
  const api = createFakeApi({})
  window.location.hash = "#/settings/mail"
  render(App, { props: { api } })
  const user = userEvent.setup()
  const subject = await screen.findByRole("textbox", { name: "Betreff Angebot" })
  await user.clear(subject)
  await user.type(subject, "Unser Angebot")
  await user.click(screen.getByRole("button", { name: "Speichern" }))
  await tick()
  const saved = api.calls.settingsSave.at(-1)![0] as { offerMailSubject: string }
  expect(saved.offerMailSubject).toBe("Unser Angebot")
})

test("offer mail waits for a save that is still running", async () => {
  const { api } = await openOffer(true, true)
  const user = userEvent.setup()
  let release!: () => void
  const gate = new Promise<void>((r) => (release = r))
  const update = api.offersUpdateDraft.bind(api)
  let saving = false
  api.offersUpdateDraft = async (id, input) => {
    saving = true
    await gate
    return update(id, input)
  }
  await user.type(screen.getByRole("textbox", { name: "Titel / Betreff" }), "Neu")
  await waitFor(() => expect(saving).toBe(true), { timeout: 2000 })
  await user.click(screen.getByRole("button", { name: "Per Mail senden" }))
  await tick()
  expect(api.calls.offersComposeMail ?? []).toHaveLength(0)
  release()
  await waitFor(() => expect(api.calls.offersComposeMail).toHaveLength(1))
})

test("a second click while the invoice mail is being prepared does nothing", async () => {
  const { api } = await openIssued(true)
  const user = userEvent.setup()
  let release!: () => void
  const gate = new Promise<void>((r) => (release = r))
  let started = 0
  api.invoicesComposeMail = async () => {
    started++
    await gate
  }
  const button = await screen.findByRole("button", { name: "Per Mail senden" })
  await user.click(button)
  await user.click(button)
  expect(started).toBe(1)
  expect(button).toHaveAttribute("aria-disabled", "true")
  release()
  await waitFor(() => expect(button).not.toHaveAttribute("aria-disabled"))
})
