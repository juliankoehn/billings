import { describe, expect, it } from "vitest"
import { createFakeApi } from "./fake"
import type { Contact } from "./generated/Contact"

const contact = (id: string, org: string, city: string): Contact => ({
  reference: { source: "fake-contacts", externalId: id },
  givenName: "Erika",
  familyName: "Beispiel",
  organization: org,
  addresses: [{ label: "work", street: "Werkstraße 2", postalCode: "24103", city, country: "DE" }],
  emails: [{ label: "work", address: "büro@example.org" }],
  phones: [],
  isCompany: false,
})

const extras = {
  vatId: "", leitwegId: "", note: "", taxMode: "domestic" as const,
  paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd" as const,
}

describe("fake contacts", () => {
  it("search finds the seeded contact", async () => {
    const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
    const hits = await api.contactsSearch("fake-contacts", "beispiel")
    expect(hits).toHaveLength(1)
    expect(hits[0].reference.externalId).toBe("c-1")
    expect((await api.contactsSources())[0].availability).toBe("available")
  })

  it("create customer links it and locks the contact fields", async () => {
    const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
    const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
    expect(c.city).toBe("Kiel")
    expect((await api.contactsLinkOf(c.id))?.externalId).toBe("c-1")
    await expect(api.customersUpdate(c.id, { ...c, city: "Hamburg" })).rejects.toMatchObject({
      issues: [{ field: "city", message: "Wird vom Adressbuch geführt" }],
    })
    await api.contactsUnlink(c.id)
    expect((await api.customersUpdate(c.id, { ...c, city: "Hamburg" })).city).toBe("Hamburg")
  })

  it("check reports a change and resolve clears it", async () => {
    const api = createFakeApi({ contacts: [contact("c-1", "Beispiel GmbH", "Kiel")] })
    const c = await api.contactsCreateCustomer("fake-contacts", "c-1", { addressIndex: 0, emailIndex: 0 }, extras)
    api.setContact(contact("c-1", "Beispiel GmbH", "Hamburg"))
    const changes = await api.contactsCheck("fake-contacts")
    expect(changes[0].fields[0]).toMatchObject({ field: "city", billings: "Kiel", contact: "Hamburg" })
    const u = await api.contactsResolve(c.id, "fake-contacts", [{ field: "city", take: true }])
    expect(u.city).toBe("Hamburg")
    expect(await api.contactsCheck("fake-contacts")).toEqual([])
  })

  it("has no sources without a seed", async () => {
    expect(await createFakeApi().contactsSources()).toEqual([])
  })

  describe("carddav integration", () => {
    const input = { provider: "iCloud" as const, serverUrl: "https://contacts.icloud.com", username: "max@icloud.com", addressbookUrl: null }
    const card = (id: string, email: string): Contact => ({ ...contact(id, "Beispiel GmbH", "Kiel"), reference: { source: "carddav", externalId: id }, emails: [{ label: "work", address: email }] })

    it("test returns the address book and rejects a wrong password with the auth prefix", async () => {
      const api = createFakeApi()
      const books = await api.integrationsCarddavTest(input, "richtig")
      expect(books[0].name).toBe("Kontakte")
      await expect(api.integrationsCarddavTest(input, "falsch")).rejects.toMatchObject({
        code: "contacts",
        message: expect.stringMatching(/^auth:/),
      })
    })

    it("save without password keeps the old one, identity cannot change, remove clears active", async () => {
      const api = createFakeApi({ macAvailable: true })
      expect((await api.integrationsContactsGet()).macAvailable).toBe(true)
      await api.integrationsCarddavSave(input, "richtig")
      expect((await api.integrationsContactsGet()).hasPassword).toBe(true)
      await api.integrationsCarddavSave(input, null)
      expect((await api.integrationsContactsGet()).hasPassword).toBe(true)
      await expect(api.integrationsCarddavTest(input, null)).resolves.toHaveLength(1)
      await expect(api.integrationsCarddavSave({ ...input, username: "x@icloud.com" }, null)).rejects.toMatchObject({
        issues: [{ field: "username", message: "Zum Ändern erst die Verbindung trennen" }],
      })
      await api.contactsSwitchSource("carddav")
      expect((await api.integrationsContactsGet()).active).toBe("carddav")
      await api.integrationsCarddavRemove()
      const s = await api.integrationsContactsGet()
      expect(s.active).toBeNull()
      expect(s.carddav).toBeNull()
      expect(s.hasPassword).toBe(false)
    })

    it("matches find an unlinked customer by email, link keeping leaves the customer untouched", async () => {
      const api = createFakeApi({ contacts: [], carddavContacts: [card("u-1:ABPerson", "Büro@example.org")], customers: [{ companyName: "Alt", email: "büro@example.org", city: "Bonn" }] })
      await api.integrationsCarddavSave(input, "richtig")
      await api.contactsSwitchSource("carddav")
      const m = await api.contactsMatches("u-1:ABPerson", { addressIndex: 0, emailIndex: 0 })
      expect(m).toHaveLength(1)
      expect(m[0]).toMatchObject({ customerName: "Alt", reason: "email" })
      const c = await api.contactsLinkKeeping(m[0].customerId, "u-1:ABPerson", { addressIndex: 0, emailIndex: 0 })
      expect(c.city).toBe("Bonn")
      expect(await api.contactsMatches("u-1:ABPerson", { addressIndex: 0, emailIndex: 0 })).toEqual([])
      expect((await api.contactsCheck("carddav"))[0].fields.map((f) => f.field)).toContain("city")
    })

    it("switch relinks by uid prefix and by email, releases the rest", async () => {
      const api = createFakeApi({
        contacts: [contact("a-1", "A", "Kiel"), contact("b-1", "B", "Kiel"), { ...contact("c-1", "C", "Kiel"), emails: [{ label: "work", address: "c@example.org" }] }],
        carddavContacts: [card("a-1:ABPerson", "x@example.org"), card("new-b", "büro@example.org"), card("new-c", "c@example.org")],
      })
      const ch = { addressIndex: 0, emailIndex: 0 }
      const a = await api.contactsCreateCustomer("fake-contacts", "a-1", ch, extras)
      await api.contactsCreateCustomer("fake-contacts", "c-1", ch, extras)
      await api.integrationsCarddavSave(input, "richtig")
      const rep = await api.contactsSwitchSource("carddav")
      expect(rep.relinked).toBe(2)
      expect(rep.released).toEqual([])
      expect((await api.contactsLinkOf(a.id))?.externalId).toBe("a-1:ABPerson")
      const none = await api.contactsSwitchSource(null)
      expect(none.released).toHaveLength(2)
      expect((await api.integrationsContactsGet()).active).toBeNull()
    })
  })
})

describe("fake mac source", () => {
  it("lists mac-contacts and can be switched to", async () => {
    const api = createFakeApi({ macContacts: [contact("m-1", "Mac GmbH", "Kiel")], macAvailable: true, contactsActive: null })
    // Wie das echte Backend: nur die aktive Quelle.
    expect(await api.contactsSources()).toEqual([])
    await api.contactsSwitchSource("mac-contacts")
    expect((await api.contactsSources()).map((s) => s.id)).toEqual(["mac-contacts"])
    expect((await api.contactsSearch("mac-contacts", "mac"))).toHaveLength(1)
  })
})

describe("fake sources", () => {
  it("lists only the active source", async () => {
    const api = createFakeApi({
      contacts: [contact("c-1", "Beispiel GmbH", "Kiel")],
      macContacts: [contact("m-1", "Mac GmbH", "Kiel")],
      carddavContacts: [],
    })
    expect((await api.contactsSources()).map((s) => s.id)).toEqual(["fake-contacts"])
    await api.integrationsCarddavSave(
      { provider: "iCloud", serverUrl: "https://contacts.icloud.com/", username: "max@icloud.com", addressbookUrl: null },
      "richtig",
    )
    expect((await api.contactsSources()).map((s) => s.id)).toEqual(["fake-contacts"])
    await api.contactsSwitchSource("carddav")
    expect(await api.contactsSources()).toEqual([{ id: "carddav", name: "iCloud-Kontakte", availability: "available", canOpen: true }])
  })
})
