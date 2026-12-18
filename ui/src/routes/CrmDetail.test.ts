import { fireEvent, render, screen, within } from "@testing-library/svelte"
import userEvent from "@testing-library/user-event"
import App from "../App.svelte"
import { createFakeApi } from "../lib/api/fake"
import type { CustomerInput } from "../lib/api/generated/CustomerInput"

type Api = ReturnType<typeof createFakeApi>

const company = (name: string, over: Partial<CustomerInput> = {}): CustomerInput => ({
  customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin",
  country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null,
  paymentMethodIds: null, eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "",
  position: "", phone: "", mobile: "", ...over,
})
const person = (first: string, last: string, companyId: string | null) =>
  company("", { kind: "person", firstName: first, lastName: last, contactName: `${first} ${last}`, companyId })

async function issued(api: Api, customerId: string) {
  const draft = await api.invoicesCreateDraft(customerId)
  await api.invoicesUpdateDraft(draft.id, {
    ...draft, customerId, lines: [{ articleId: null, title: "Beratung", description: "", quantity: "1", unitCode: "HUR", unitPrice: "100.00", taxRate: "19", timeEntryIds: [], offerLineId: null }],
  } as never)
  return api.invoicesIssue(draft.id)
}

function start(hash: string, api: Api) {
  window.location.hash = hash
  render(App, { props: { api } })
}

const timeline = () => screen.findByRole("list", { name: "Zeitleiste" })
const entries = async () => within(await timeline()).getAllByRole("listitem")

test("status picker shows the current status and a change appears in the timeline", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Status: Lead" }))
  const items = (await screen.findAllByRole("menuitem")).map((i) => i.textContent?.trim())
  expect(items).toEqual(["Lead", "Interessent", "Kunde", "Inaktiv"])
  await user.click(screen.getByRole("menuitem", { name: "Kunde" }))
  expect(await screen.findByRole("button", { name: "Status: Kunde" })).toBeInTheDocument()
  expect((await api.customersGet(acme.id)).statusId).not.toBe(acme.statusId)
  await vi.waitFor(async () => {
    const first = (await entries())[0]
    expect(first).toHaveTextContent("Status")
    expect(first).toHaveTextContent("Lead")
    expect(first).toHaveTextContent("Kunde")
    expect(first).toHaveTextContent("manuell")
  })
})

test("setting the status sends only the status and keeps changes made meanwhile", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  const update = vi.spyOn(api, "customersUpdate")
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  const trigger = await screen.findByRole("button", { name: "Status: Lead" })
  // Änderung aus einem anderen Fenster, nachdem die Seite geladen ist.
  await api.customersUpdate(acme.id, company("ACME GmbH", { customerNumber: acme.customerNumber, city: "Köln" }))
  update.mockClear()
  await user.click(trigger)
  await user.click(await screen.findByRole("menuitem", { name: "Kunde" }))
  expect(await screen.findByRole("button", { name: "Status: Kunde" })).toBeInTheDocument()
  expect(update).not.toHaveBeenCalled()
  expect((await api.customersGet(acme.id)).city).toBe("Köln")
  const log = await api.customersChanges(acme.id)
  expect(log.filter((c) => c.field === "city").map((c) => c.newValue)).toEqual(["Köln"])
})

test("archived current status stays visible but is not offered", async () => {
  const api = createFakeApi()
  const [, interested] = await api.crmStatuses("company")
  const acme = await api.customersCreate(company("ACME GmbH", { statusId: interested.id }))
  await api.crmStatusArchive(interested.id)
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Status: Interessent" }))
  const items = (await screen.findAllByRole("menuitem")).map((i) => i.textContent?.trim())
  expect(items).toEqual(["Lead", "Kunde", "Inaktiv"])
})

test("tags: pick an existing tag, create a new one, remove one", async () => {
  const api = createFakeApi()
  await api.tagCreate("Partner", "blue")
  const archived = await api.tagCreate("Alt", "gray")
  await api.tagArchive(archived.id)
  const acme = await api.customersCreate(company("ACME GmbH"))
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "+ Tag" }))
  const pop = await screen.findByRole("dialog", { name: "Tag hinzufügen" })
  expect(within(pop).queryByRole("button", { name: "Alt" })).not.toBeInTheDocument()
  await user.click(within(pop).getByRole("button", { name: "Partner" }))
  const tags = await screen.findByRole("list", { name: "Tags" })
  expect(await within(tags).findByText("Partner")).toBeInTheDocument()

  await user.click(screen.getByRole("button", { name: "+ Tag" }))
  const pop2 = await screen.findByRole("dialog", { name: "Tag hinzufügen" })
  await user.type(within(pop2).getByRole("textbox", { name: "Tag suchen" }), "VIP")
  await user.click(within(pop2).getByRole("button", { name: "„VIP“ anlegen" }))
  expect(await within(tags).findByText("VIP")).toBeInTheDocument()
  expect((await api.tagsList()).some((t) => t.label === "VIP")).toBe(true)

  await user.click(within(tags).getByRole("button", { name: "Tag Partner entfernen" }))
  await vi.waitFor(() => expect(within(tags).queryByText("Partner")).not.toBeInTheDocument())
  const saved = await api.customersGet(acme.id)
  expect(saved.tagIds).toHaveLength(1)
  await vi.waitFor(async () => expect((await entries())[0]).toHaveTextContent("Tags"))
})

test("a new note is linked to the record and appears on top of the timeline", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await timeline()
  await user.type(screen.getByRole("textbox", { name: "Titel (optional)" }), "Telefonat")
  await user.type(screen.getByRole("textbox", { name: "Notiz" }), "Rückruf vereinbart")
  await user.click(screen.getByRole("button", { name: "Notiz speichern" }))
  await vi.waitFor(async () => expect((await entries())[0]).toHaveTextContent("Telefonat"))
  expect((await entries())[0]).toHaveTextContent("Rückruf vereinbart")
  const [note] = await api.notesList({})
  expect(note.links).toEqual([{ entity: "customer", entityId: acme.id }])
  expect(screen.getByRole("textbox", { name: "Notiz" })).toHaveValue("")
})

test("note text is shown as plain text paragraphs, never as HTML", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  await api.notesCreate({
    title: "<b>Titel</b>",
    body: "Erster Absatz <script>window.__x = 1</script>\n\n[Link](javascript:alert(1)) <img src=x onerror=\"window.__y=1\">",
    links: [{ entity: "customer", entityId: acme.id }],
  })
  start(`#/companies/${acme.id}`, api)
  const [entry] = await entries()
  expect(entry.querySelector("script, img, b, a[href^='javascript']")).toBeNull()
  expect(entry).toHaveTextContent("<b>Titel</b>")
  const paragraphs = [...entry.querySelectorAll("p.note-body")].map((p) => p.textContent)
  expect(paragraphs).toEqual(["Erster Absatz <script>window.__x = 1</script>", "[Link](javascript:alert(1)) <img src=x onerror=\"window.__y=1\">"])
  expect((window as unknown as Record<string, unknown>).__x).toBeUndefined()
})

test("timeline filter chips and document entries link to the invoice", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  const invoice = await issued(api, acme.id)
  await api.notesCreate({ title: "Besuch", body: "", links: [{ entity: "customer", entityId: acme.id }] })
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await vi.waitFor(async () => expect((await entries()).length).toBeGreaterThanOrEqual(3))
  await user.click(screen.getByRole("radio", { name: "Notizen" }))
  await vi.waitFor(async () => expect((await entries()).map((e) => e.textContent)).toEqual([expect.stringContaining("Besuch")]))
  await user.click(screen.getByRole("radio", { name: "Dokumente" }))
  await vi.waitFor(async () => {
    const list = await entries()
    expect(list).toHaveLength(1)
    expect(within(list[0]).getByRole("link", { name: `Rechnung ${invoice.number}` })).toHaveAttribute("href", `#/invoices/${invoice.id}`)
  })
  await user.click(screen.getByRole("radio", { name: "Änderungen" }))
  await vi.waitFor(async () => {
    const list = await entries()
    expect(list.length).toBeGreaterThan(0)
    for (const e of list) expect(e.querySelector("[data-kind='change']")).not.toBeNull()
  })
  await user.click(screen.getByRole("radio", { name: "Alles" }))
  await vi.waitFor(async () => expect((await entries()).length).toBeGreaterThanOrEqual(3))
})

test("“Mehr laden” after a backdated note continues from the last server page", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  for (let i = 1; i <= 24; i++)
    await api.notesCreate({
      title: `Notiz ${i}`, body: "", notedAt: `2026-01-${String(i).padStart(2, "0")}T12:00:00Z`,
      links: [{ entity: "customer", entityId: acme.id }],
    })
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await vi.waitFor(async () => expect(await entries()).toHaveLength(20))
  await user.type(screen.getByRole("textbox", { name: "Titel (optional)" }), "Alt")
  await fireEvent.input(screen.getByLabelText("Datum"), { target: { value: "2020-01-01T10:00" } })
  await user.click(screen.getByRole("button", { name: "Notiz speichern" }))
  await vi.waitFor(async () => expect(await entries()).toHaveLength(21))
  expect((await entries()).at(-1)).toHaveTextContent("Alt")
  await user.click(screen.getByRole("button", { name: "Mehr laden" }))
  await vi.waitFor(async () => expect(await entries()).toHaveLength(26))
  const titles = (await entries()).map((e) => e.querySelector("a")?.textContent ?? "")
  expect(titles.slice(-6)).toEqual(["Notiz 5", "Notiz 4", "Notiz 3", "Notiz 2", "Notiz 1", "Alt"])
})

test("“Mehr laden” loads older entries with the cursor", async () => {
  const api = createFakeApi()
  const acme = await api.customersCreate(company("ACME GmbH"))
  for (let i = 1; i <= 24; i++)
    await api.notesCreate({ title: `Notiz ${i}`, body: "", links: [{ entity: "customer", entityId: acme.id }] })
  const spy = vi.spyOn(api, "timelineForCustomer")
  start(`#/companies/${acme.id}`, api)
  const user = userEvent.setup()
  await vi.waitFor(async () => expect(await entries()).toHaveLength(20))
  await user.click(screen.getByRole("button", { name: "Mehr laden" }))
  await vi.waitFor(async () => expect(await entries()).toHaveLength(25))
  const last = spy.mock.calls.at(-1)!
  expect(last[3]).toEqual(expect.any(String))
  expect(screen.queryByRole("button", { name: "Mehr laden" })).not.toBeInTheDocument()
})

test("company timeline includes contacts with their name and labels custom field changes", async () => {
  const api = createFakeApi()
  const field = await api.customFieldCreate("company", { label: "Branche", key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false })
  const acme = await api.customersCreate(company("ACME GmbH"))
  await api.customersUpdate(acme.id, { ...company("ACME GmbH", { customerNumber: acme.customerNumber }), custom: { [field.id]: { type: "text", value: "Handel" } } })
  const max = await api.customersCreate(person("Max", "Muster", acme.id))
  await api.notesCreate({ title: "Gespräch mit Max", body: "", links: [{ entity: "customer", entityId: max.id }] })
  start(`#/companies/${acme.id}`, api)
  await vi.waitFor(async () => expect((await entries())[0]).toHaveTextContent("Gespräch mit Max"))
  const [first] = await entries()
  expect(within(first).getByRole("link", { name: "Max Muster" })).toHaveAttribute("href", `#/contacts/${max.id}`)
  const list = await entries()
  expect(list.some((e) => e.textContent?.includes("Branche") && e.textContent.includes("Handel"))).toBe(true)
})

test("contact detail has status, tags and a timeline of its own", async () => {
  const api = createFakeApi()
  const erika = await api.customersCreate(person("Erika", "Beispiel", null))
  start(`#/contacts/${erika.id}`, api)
  const user = userEvent.setup()
  await user.click(await screen.findByRole("button", { name: "Status: Lead" }))
  await user.click(await screen.findByRole("menuitem", { name: "Interessent" }))
  await vi.waitFor(async () => expect((await entries())[0]).toHaveTextContent("Interessent"))
  expect(screen.getByRole("button", { name: "+ Tag" })).toBeInTheDocument()
})
