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
})
