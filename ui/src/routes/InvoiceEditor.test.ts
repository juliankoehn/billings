import { render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import type { DraftInput } from "../lib/api/generated/DraftInput"
import { draftInputOf } from "../lib/documents"
import { offerItem, offerWith, seedOffers } from "./offerFixtures"
import { seedPeople } from "./recipientFixtures"

test("invoice editor keeps the offer line link", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersFinalize(o.id)
  const offer = await api.offersAccept(o.id, [])
  const inv = await api.offersBillPositions(offer.id, [{ offerLineId: offer.lines[0].id, quantity: "4" }])
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const qty = await screen.findByRole("textbox", { name: "Menge Position 1" })
  await user.clear(qty)
  await user.type(qty, "5")
  await vi.waitFor(
    () =>
      expect(api.calls.invoicesUpdateDraft?.at(-1)?.[1]).toMatchObject({
        lines: [{ quantity: "5", offerLineId: offer.lines[0].id }],
      }),
    { timeout: 3000 },
  )
})

test("final invoice shows deductions and amount due", async () => {
  const { api, acme } = await seedOffers()
  const o = await offerWith(api, acme.id, [offerItem("Konzept", "10", "100")])
  await api.offersFinalize(o.id)
  const offer = await api.offersAccept(o.id, [])
  const inst = await api.offersCreateInstallment(offer.id, {
    label: "Abschlag", percent: "30", net: null, serviceTime: { type: "date", date: "2026-12-02" },
  })
  const issued = await api.invoicesIssue(inst.id)
  await api.invoicesMarkPaid(inst.id, "2026-12-03")
  const fin = await api.offersCreateFinalInvoice(offer.id)
  window.location.hash = `#/invoices/${fin.id}`
  render(App, { props: { api } })
  expect(await screen.findByRole("heading", { level: 1, name: /Schlussrechnungsentwurf/ })).toBeInTheDocument()
  expect(screen.getByText(`Abzüglich Abschlag ${issued.number}`)).toBeInTheDocument()
  expect(screen.getByRole("status", { name: "Zahlbetrag" })).toHaveTextContent("833,00")
})

test("a draft is deleted from the header without saving it again", async () => {
  const { api, acme } = await seedOffers()
  const inv = await api.invoicesCreateDraft(acme.id)
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const header = (await screen.findByRole("button", { name: "Rechnung stellen" })).closest("header")!
  await user.type(screen.getByRole("textbox", { name: "Schlusstext" }), "x")
  const saves = api.calls.invoicesUpdateDraft?.length ?? 0
  await user.click(within(header).getByRole("button", { name: "Entwurf löschen" }))
  const dialog = await screen.findByRole("alertdialog", { name: "Entwurf löschen?" })
  await user.click(within(dialog).getByRole("button", { name: "Löschen" }))
  await vi.waitFor(() => expect(window.location.hash).toBe("#/invoices"))
  await expect(api.invoicesGet(inv.id)).rejects.toBeTruthy()
  expect(api.calls.invoicesUpdateDraft?.length ?? 0).toBe(saves)
})

test("title and description of a line take several lines", async () => {
  const { api, acme } = await seedOffers()
  const inv = await api.invoicesCreateDraft(acme.id)
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Position hinzufügen" }))
  await user.type(screen.getByRole("textbox", { name: "Bezeichnung Position 1" }), "Entwicklung{Shift>}{Enter}{/Shift}Backend")
  await user.type(screen.getByRole("textbox", { name: "Beschreibung Position 1" }), "eins{Enter}zwei")
  await user.type(screen.getByRole("textbox", { name: "Einzelpreis Position 1" }), "100")
  await vi.waitFor(
    () => expect(lastDraft(api)).toMatchObject({ lines: [{ title: "Entwicklung\nBackend", description: "eins\nzwei" }] }),
    { timeout: 3000 },
  )
})

type Api = Awaited<ReturnType<typeof seedOffers>>["api"]
const lastDraft = (api: Api) => api.calls.invoicesUpdateDraft?.at(-1)?.[1] as DraftInput | undefined

async function invoiceWithFields(introText = "") {
  const { api, acme } = await seedOffers()
  const cost = await api.customFieldCreate("invoice", {
    label: "Kostenstelle", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false,
  })
  const branch = await api.customFieldCreate("customer", {
    label: "Branche", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false,
  })
  const draft = await api.invoicesCreateDraft(acme.id)
  const inv = await api.invoicesUpdateDraft(draft.id, {
    ...draft, introText,
    lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100", taxRate: "19", timeEntryIds: [], offerLineId: null }],
    custom: { [cost.id]: { type: "text", value: "KS-1" } },
  })
  return { api, inv, cost, branch }
}

test("draft_saves_custom_values", async () => {
  const { api, inv, cost } = await invoiceWithFields()
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  const input = within(own).getByRole("textbox", { name: "Kostenstelle" })
  expect(input).toHaveValue("KS-1")
  await user.type(input, "2")
  await vi.waitFor(
    () => expect(lastDraft(api)?.custom).toEqual({ [cost.id]: { type: "text", value: "KS-12" } }),
    { timeout: 3000 },
  )
})

test("readonly_for_issued_invoice", async () => {
  const { api, inv } = await invoiceWithFields()
  await api.invoicesIssue(inv.id)
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const own = await screen.findByRole("region", { name: "Weitere Angaben" })
  expect(await within(own).findByText("KS-1")).toBeInTheDocument()
  expect(within(own).getByText("Kostenstelle")).toBeInTheDocument()
  expect(within(own).queryByRole("textbox")).not.toBeInTheDocument()
})

test("placeholder_menu_inserts_token", async () => {
  const { api, inv } = await invoiceWithFields("Hallo\nDanke")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  const intro = (await screen.findByRole("textbox", { name: "Einleitungstext" })) as HTMLTextAreaElement
  await user.click(intro)
  intro.setSelectionRange(5, 5)
  await user.click(await screen.findByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  const menu = await screen.findByRole("menu")
  expect(within(menu).queryByRole("menuitem", { name: /angebot\./ })).not.toBeInTheDocument()
  await user.click(within(menu).getByRole("menuitem", { name: /kunde\.branche/ }))
  await vi.waitFor(() => expect(intro).toHaveValue("Hallo{kunde.branche}\nDanke"))
  await user.click(screen.getByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: /Kostenstelle/ }))
  await vi.waitFor(() => expect(intro).toHaveValue("Hallo{kunde.branche}{rechnung.kostenstelle}\nDanke"))
  await vi.waitFor(
    () => expect(lastDraft(api)?.introText).toBe("Hallo{kunde.branche}{rechnung.kostenstelle}\nDanke"),
    { timeout: 3000 },
  )
})

test("unknown_placeholder_hint", async () => {
  const { api, inv } = await invoiceWithFields("Ihre Kostenstelle: {kunde.tippfehler}\nProjekt {angebot.kostenstelle}")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  expect(await screen.findByText("Unbekannte Felder: {kunde.tippfehler}, {angebot.kostenstelle}")).toBeInTheDocument()
  const user = userEvent.setup()
  const intro = screen.getByRole("textbox", { name: "Einleitungstext" })
  await user.clear(intro)
  await user.type(intro, "{{rechnung.kostenstelle}")
  await vi.waitFor(() => expect(screen.queryByText(/Unbekannte/)).not.toBeInTheDocument())
})

async function openInvoice(api: Api, invoiceId: string) {
  window.location.hash = `#/invoices/${invoiceId}`
  render(App, { props: { api } })
  await screen.findByRole("heading", { level: 1, name: /Rechnungsentwurf|Rechnung / })
  return userEvent.setup()
}

async function draftFor(api: Api, customerId: string, attentionId: string | null = null) {
  const draft = await api.invoicesCreateDraft(customerId)
  return api.invoicesUpdateDraft(draft.id, { ...draftInputOf(draft), attentionId })
}

test("draft_keeps_attention_on_every_save", async () => {
  const { api, acme, max } = await seedPeople()
  const inv = await draftFor(api, acme.id, max.id)
  const user = await openInvoice(api, inv.id)
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Ansprechpartner" })).toHaveTextContent("Max Mustermann"))
  await user.type(screen.getByRole("textbox", { name: "Ihre Referenz / Leitweg-ID" }), "R1")
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ buyerReference: "R1", attentionId: max.id }), { timeout: 3000 })
})

test("recipient_search_lists_companies_private_contacts_and_people_with_company", async () => {
  const { api, acme } = await seedPeople()
  const inv = await draftFor(api, acme.id)
  const user = await openInvoice(api, inv.id)
  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await vi.waitFor(() => expect(box).toHaveValue("ACME GmbH"))
  await user.clear(box)
  await user.type(box, "Mu")
  expect(await screen.findByRole("option", { name: "Max Mustermann – ACME GmbH" })).toBeInTheDocument()
  expect(screen.getByRole("option", { name: "Erika Muster" })).toBeInTheDocument()
  expect(screen.queryByRole("option", { name: "Max Mustermann" })).not.toBeInTheDocument()
  await user.clear(box)
  await user.type(box, "AG")
  expect(await screen.findByRole("option", { name: "Andere AG" })).toBeInTheDocument()
})

test("choosing_person_with_company_sets_recipient_and_attention", async () => {
  const { api, acme, andere, lena } = await seedPeople()
  const inv = await draftFor(api, acme.id)
  const user = await openInvoice(api, inv.id)
  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await vi.waitFor(() => expect(box).toHaveValue("ACME GmbH"))
  await user.clear(box)
  await user.type(box, "Lena")
  await user.click(await screen.findByRole("option", { name: "Lena Lange – Andere AG" }))
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ customerId: andere.id, attentionId: lena.id }), { timeout: 3000 })
  await vi.waitFor(() => expect(box).toHaveValue("Andere AG"))
  await vi.waitFor(() => expect(screen.getByRole("combobox", { name: "Ansprechpartner" })).toHaveTextContent("Lena Lange"))
})

test("attention_lists_company_contacts_and_hides_for_private_recipient", async () => {
  const { api, acme, max } = await seedPeople()
  const inv = await draftFor(api, acme.id)
  const user = await openInvoice(api, inv.id)
  const attention = await screen.findByRole("combobox", { name: "Ansprechpartner" })
  await user.click(attention)
  const listbox = await screen.findByRole("listbox")
  expect(within(listbox).getAllByRole("option").map((o) => o.textContent)).toEqual(["Kein Ansprechpartner", "Max Mustermann", "Neuer Kontakt…"])
  await user.click(within(listbox).getByRole("option", { name: "Max Mustermann" }))
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ customerId: acme.id, attentionId: max.id }), { timeout: 3000 })

  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await user.clear(box)
  await user.type(box, "Erika")
  await user.click(await screen.findByRole("option", { name: "Erika Muster" }))
  await vi.waitFor(() => expect(screen.queryByRole("combobox", { name: "Ansprechpartner" })).not.toBeInTheDocument())
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ attentionId: null }), { timeout: 3000 })
})

test("recipient_change_clears_attention", async () => {
  const { api, acme, andere, max } = await seedPeople()
  const inv = await draftFor(api, acme.id, max.id)
  const user = await openInvoice(api, inv.id)
  const box = screen.getByRole("combobox", { name: "Empfänger" })
  await vi.waitFor(() => expect(box).toHaveValue("ACME GmbH"))
  await user.clear(box)
  await user.type(box, "Andere")
  await user.click(await screen.findByRole("option", { name: "Andere AG" }))
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ customerId: andere.id, attentionId: null }), { timeout: 3000 })
})

test("new_contact_from_attention_dropdown", async () => {
  const { api, acme } = await seedPeople()
  const inv = await draftFor(api, acme.id)
  const user = await openInvoice(api, inv.id)
  await user.click(await screen.findByRole("combobox", { name: "Ansprechpartner" }))
  await user.click(await screen.findByRole("option", { name: "Neuer Kontakt…" }))
  const dialog = await screen.findByRole("dialog", { name: "Neuer Kontakt" })
  await user.type(within(dialog).getByRole("textbox", { name: "Vorname" }), "Nina")
  await user.type(within(dialog).getByRole("textbox", { name: "Nachname" }), "Neu")
  await user.click(within(dialog).getByRole("button", { name: "Kontakt anlegen" }))
  await vi.waitFor(() => expect(api.calls.customersCreate.at(-1)?.[0]).toMatchObject({ firstName: "Nina", companyId: acme.id }))
  const nina = (await api.customersContactsOf(acme.id)).find((c) => c.firstName === "Nina")!
  await vi.waitFor(() => expect(lastDraft(api)).toMatchObject({ attentionId: nina.id }), { timeout: 3000 })
  expect(screen.getByRole("combobox", { name: "Ansprechpartner" })).toHaveTextContent("Nina Neu")
})

test("attention_is_read_only_on_issued_invoice", async () => {
  const { api, acme, max } = await seedPeople()
  const inv = await draftFor(api, acme.id, max.id)
  await api.invoicesUpdateDraft(inv.id, {
    ...draftInputOf(inv), attentionId: max.id,
    lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100", taxRate: "19", timeEntryIds: [], offerLineId: null }],
  })
  await api.invoicesIssue(inv.id)
  await openInvoice(api, inv.id)
  const attention = await screen.findByRole("combobox", { name: "Ansprechpartner" })
  await vi.waitFor(() => expect(attention).toHaveTextContent("Max Mustermann"))
  expect(attention).toBeDisabled()
  expect(screen.getByRole("combobox", { name: "Empfänger" })).toBeDisabled()
})

test("placeholder_menu_offers_attention_group", async () => {
  const { api, inv } = await invoiceWithFields("Hallo")
  await api.customFieldCreate("customer", {
    label: "Durchwahl", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, appliesTo: "person",
  })
  await api.customFieldCreate("customer", {
    label: "Handelsregister", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, appliesTo: "company",
  })
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("textbox", { name: "Einleitungstext" })
  await user.click(await screen.findByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  const menu = await screen.findByRole("menu")
  const group = within(menu).getByRole("group", { name: "Ansprechpartner" })
  const items = within(group).getAllByRole("menuitem").map((i) => i.textContent)
  expect(items).toEqual(expect.arrayContaining([
    expect.stringContaining("{ansprechpartner.name}"),
    expect.stringContaining("{ansprechpartner.email}"),
    expect.stringContaining("{ansprechpartner.telefon}"),
    expect.stringContaining("{ansprechpartner.position}"),
    expect.stringContaining("{ansprechpartner.durchwahl}"),
  ]))
  // Felder ohne Angabe sind Firmenfelder (kein „für beide“ mehr).
  expect(items.join()).not.toContain("{ansprechpartner.branche}")
  expect(items.join()).not.toContain("{ansprechpartner.handelsregister}")
  await user.click(within(group).getByRole("menuitem", { name: /ansprechpartner\.name/ }))
  await vi.waitFor(() => expect(screen.getByRole("textbox", { name: "Einleitungstext" })).toHaveValue("Hallo{ansprechpartner.name}"))
})

test("attention_placeholders_are_known", async () => {
  const { api, inv } = await invoiceWithFields("Hallo {ansprechpartner.name} {ansprechpartner.branche}\n{ansprechpartner.tippfehler}")
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  expect(await screen.findByText("Unbekanntes Feld: {ansprechpartner.tippfehler}")).toBeInTheDocument()
  void api
})

test("placeholder_menu_lists_a_split_pair_once_with_the_company_label", async () => {
  const { api, inv } = await invoiceWithFields("Hallo")
  const base = { fieldType: "text" as const, required: false, options: [], linkModel: null, showOnDocuments: false }
  await api.customFieldCreate("customer", { ...base, label: "Region Kontakt", key: "region", appliesTo: "person" })
  await api.customFieldCreate("customer", { ...base, label: "Region", key: "region", appliesTo: "company" })
  window.location.hash = `#/invoices/${inv.id}`
  render(App, { props: { api } })
  const user = userEvent.setup()
  await screen.findByRole("textbox", { name: "Einleitungstext" })
  await user.click(await screen.findByRole("button", { name: "Feld einfügen: Einleitungstext" }))
  const menu = await screen.findByRole("menu")
  const recipient = within(menu).getByRole("group", { name: "Empfänger" })
  const items = within(recipient).getAllByRole("menuitem").filter((i) => i.textContent?.includes("{kunde.region}"))
  expect(items).toHaveLength(1)
  expect(items[0]).toHaveTextContent("Region {kunde.region}")
  expect(items[0]).not.toHaveTextContent("Region Kontakt")
  const attention = within(menu).getByRole("group", { name: "Ansprechpartner" })
  expect(within(attention).getAllByRole("menuitem").filter((i) => i.textContent?.includes("{ansprechpartner.region}"))).toHaveLength(1)
})
