import { describe, expect, it } from "vitest"
import { createFakeApi } from "./fake"
import type { Contact } from "./generated/Contact"
import type { CustomerInput } from "./generated/CustomerInput"
import { offerItem, offerWith } from "../../routes/offerFixtures"

const base: CustomerInput = {
  customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "DE",
  email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null,
  eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
}
const company = (name: string): CustomerInput => ({ ...base, companyName: name, street: "Weg 1", postalCode: "10115", city: "Berlin" })
const person = (first: string, last: string, companyId: string | null = null): CustomerInput => ({
  ...base, kind: "person", firstName: first, lastName: last, companyId,
})

const card = (id: string, org: string, extra: Partial<Contact> = {}): Contact => ({
  reference: { source: "fake-contacts", externalId: id },
  givenName: "Erika",
  familyName: "Beispiel",
  organization: org,
  addresses: [{ label: "work", street: "Werkstraße 2", postalCode: "24103", city: "Kiel", country: "DE" }],
  emails: [{ label: "work", address: "erika@example.org" }],
  phones: [],
  isCompany: false,
  ...extra,
})
const extras = {
  vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const,
  paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" as const,
}

describe("fake companies and contacts", () => {
  it("derives the contact name and numbers only billable records", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME GmbH"))
    const erika = await api.customersCreate(person(" Erika ", "Beispiel", acme.id))
    const max = await api.customersCreate(person("Max", "Muster"))
    expect(acme.customerNumber).toBe("K-0001")
    expect(erika).toMatchObject({ contactName: "Erika Beispiel", firstName: "Erika", companyName: "", customerNumber: "" })
    expect(max.customerNumber).toBe("K-0002")
    expect(acme.contactName).toBe("")
  })

  it("validates persons and companies by name only, the address is optional when saving", async () => {
    const api = createFakeApi()
    await expect(api.customersCreate(person("", ""))).rejects.toMatchObject({ issues: [{ field: "lastName" }] })
    await expect(api.customersCreate({ ...base, companyName: "" })).rejects.toMatchObject({ issues: [{ field: "companyName" }] })
    expect(await api.customersCreate({ ...base, companyName: "X" })).toMatchObject({ kind: "company", street: "", country: "DE" })
    const p = await api.customersCreate(person("Max", "Muster"))
    await expect(api.customersCreate(person("A", "B", p.id))).rejects.toMatchObject({ issues: [{ field: "companyId" }] })
  })

  it("filters by kind, company, billability and query", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME GmbH"))
    const beta = await api.customersCreate(company("Beta AG"))
    await api.customersCreate(person("Erika", "Beispiel", acme.id))
    await api.customersCreate(person("Hans", "Beta", beta.id))
    await api.customersCreate(person("Max", "Muster"))
    const names = (list: { contactName: string; companyName: string }[]) => list.map((c) => c.companyName || c.contactName)
    expect(names(await api.customersListFiltered({ kind: "company", billableOnly: false }))).toEqual(["ACME GmbH", "Beta AG"])
    expect(names(await api.customersListFiltered({ kind: "person", billableOnly: false }))).toEqual(["Erika Beispiel", "Hans Beta", "Max Muster"])
    expect(names(await api.customersListFiltered({ billableOnly: true }))).toEqual(["ACME GmbH", "Beta AG", "Max Muster"])
    expect(names(await api.customersListFiltered({ query: "beta", billableOnly: false }))).toEqual(["Beta AG", "Hans Beta"])
    expect(names(await api.customersContactsOf(acme.id))).toEqual(["Erika Beispiel"])
  })

  it("deleting a company detaches its contacts and gives them a number", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME GmbH"))
    const erika = await api.customersCreate(person("Erika", "Beispiel", acme.id))
    await api.customersDelete(acme.id)
    const after = await api.customersGet(erika.id)
    expect(after.companyId).toBeNull()
    expect(after.customerNumber).toBe("K-0002")
    expect(await api.customersContactsOf(acme.id)).toEqual([])
  })

  it("legacy seeds with only a contact name become persons", async () => {
    const api = createFakeApi({ customers: [{ contactName: "Wladimir Petrov" }] })
    const [w] = await api.customersList()
    expect(w).toMatchObject({ kind: "person", firstName: "Wladimir", lastName: "Petrov", contactName: "Wladimir Petrov" })
  })

  it("suggests an existing company case-insensitively", async () => {
    const api = createFakeApi()
    const acme = await api.customersCreate(company("ACME  GmbH"))
    expect((await api.contactsSuggestCompany("acme gmbh"))?.id).toBe(acme.id)
    expect(await api.contactsSuggestCompany("Other")).toBeNull()
    expect(await api.contactsSuggestCompany("  ")).toBeNull()
  })

  it("imports a person card into an existing company", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "ACME GmbH")] })
    const acme = await api.customersCreate(company("ACME GmbH"))
    const p = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0, company: { kind: "existing", id: acme.id } }, extras)
    expect(p).toMatchObject({ kind: "person", companyId: acme.id, firstName: "Erika", lastName: "Beispiel", email: "erika@example.org", street: "", customerNumber: "" })
  })

  it("imports a person card creating its company with the card address", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "Neu AG")] })
    const p = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0, company: { kind: "create" } }, { ...extras, vatId: "DE1" })
    const firm = await api.customersGet(p.companyId!)
    expect(firm).toMatchObject({ kind: "company", companyName: "Neu AG", city: "Kiel", vatId: "DE1" })
    expect(p).toMatchObject({ kind: "person", city: "", vatId: "" })
  })

  it("imports a person card without company as a billable person", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "ACME GmbH")] })
    const p = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0, company: { kind: "none" } }, extras)
    expect(p).toMatchObject({ kind: "person", companyId: null, city: "Kiel", customerNumber: "K-0001" })
  })

  it("imports a company card as a company", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "Firma KG", { givenName: "", familyName: "", isCompany: true })] })
    const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
    expect(c).toMatchObject({ kind: "company", companyName: "Firma KG", city: "Kiel" })
  })

  it("sends the derived company classification with a card", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "Firma KG", { givenName: " ", familyName: "" }), card("c-2", "ACME GmbH")] })
    expect((await api.contactsGet("fake-contacts", "c-1")).isCompany).toBe(true)
    expect((await api.contactsGet("fake-contacts", "c-2")).isCompany).toBe(false)
  })

  it("creates a company from a card without address", async () => {
    const api = createFakeApi({ contacts: [card("c-1", "Neu AG", { addresses: [] })] })
    const p = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0, company: { kind: "create" } }, extras)
    const firm = await api.customersGet(p.companyId!)
    expect(firm).toMatchObject({ kind: "company", companyName: "Neu AG", street: "" })
    expect(p).toMatchObject({ kind: "person", firstName: "Erika" })
  })

  it("requires the company address only when a document leaves", async () => {
    const api = createFakeApi()
    const leer = await api.customersCreate({ ...base, companyName: "Leer GmbH" })
    const inv = await api.invoicesCreateDraft(leer.id)
    const check = await api.invoicesIssueCheck(inv.id)
    expect(check.issues).toContainEqual({ field: "customerId", message: expect.stringMatching(/Adresse.*Leer GmbH|Leer GmbH.*Adresse/) })
    await expect(api.invoicesIssue(inv.id)).rejects.toMatchObject({ issues: [{ field: "customerId" }] })
    const o = await offerWith(api, leer.id, [offerItem("Basis", "1", "100")])
    await expect(api.offersFinalize(o.id)).rejects.toMatchObject({ issues: [{ field: "customerId" }] })
  })
})
