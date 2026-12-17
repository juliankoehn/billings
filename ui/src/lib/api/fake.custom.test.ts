import { describe, expect, it } from "vitest"
import { createFakeApi } from "./fake"
import type { CustomerInput } from "./generated/CustomerInput"
import type { FieldInput } from "./generated/FieldInput"

const field = (label: string, over: Partial<FieldInput> = {}): FieldInput => ({
  label, key: null, fieldType: "text", required: false, options: [], linkModel: null, showOnDocuments: false, ...over,
})

const customer = (name: string, custom?: CustomerInput["custom"]): CustomerInput => ({
  customerNumber: "", companyName: name, contactName: "", street: "Hauptstraße 1", postalCode: "10115", city: "Berlin",
  country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null,
  paymentMethodIds: null, eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "", custom,
})

describe("fake custom fields", () => {
  it("derives the key from the label and rejects duplicates and empty labels", async () => {
    const api = createFakeApi()
    const f = await api.customFieldCreate("customer", field("Größe (cm)"))
    expect(f).toMatchObject({ key: "groesse_cm", status: "active", position: 0, model: "customer" })
    expect(f.column).toMatch(/^f_[0-9a-f]{32}$/)
    await expect(api.customFieldCreate("customer", field("Größe cm"))).rejects.toMatchObject({
      issues: [{ field: "key", message: "Schlüssel ist bereits vergeben" }],
    })
    await expect(api.customFieldCreate("customer", field("  "))).rejects.toMatchObject({
      issues: [{ field: "label", message: "Beschriftung fehlt" }],
    })
    // gleiche Beschriftung in einem anderen Modell ist erlaubt
    expect((await api.customFieldCreate("article", field("Größe (cm)"))).key).toBe("groesse_cm")
  })

  it("stores values with the customer and keeps them when custom is omitted", async () => {
    const api = createFakeApi()
    const f = await api.customFieldCreate("customer", field("Branche"))
    const c = await api.customersCreate(customer("ACME", { [f.id]: { type: "text", value: "Maschinenbau" } }))
    expect(await api.customValues("customer", c.id)).toEqual({ [f.id]: { type: "text", value: "Maschinenbau" } })
    const { custom: _, ...plain } = customer("ACME GmbH")
    await api.customersUpdate(c.id, plain)
    expect(await api.customValues("customer", c.id)).toEqual({ [f.id]: { type: "text", value: "Maschinenbau" } })
    expect((await api.customersGet(c.id)).companyName).toBe("ACME GmbH")
    // Some ersetzt: leeres Objekt leert
    await api.customersUpdate(c.id, customer("ACME GmbH", {}))
    expect(await api.customValues("customer", c.id)).toEqual({})
  })

  it("blocks saving when a required field is missing", async () => {
    const api = createFakeApi()
    const f = await api.customFieldCreate("customer", field("Debitor", { required: true }))
    await expect(api.customersCreate(customer("ACME", {}))).rejects.toMatchObject({
      issues: [{ field: `custom.${f.id}`, message: "Pflichtfeld „Debitor“ fehlt" }],
    })
    // ohne custom: nicht geprüft (unverändert-Semantik)
    await expect(api.customersCreate(customer("ACME"))).resolves.toBeTruthy()
    expect(await api.customersList()).toHaveLength(1)
  })

  it("accepts German number input and rejects garbage", async () => {
    const api = createFakeApi()
    const n = await api.customFieldCreate("customer", field("Rabatt", { fieldType: "number" }))
    const c = await api.customersCreate(customer("A", { [n.id]: { type: "number", value: "1.234,50" } }))
    expect((await api.customValues("customer", c.id))[n.id]).toEqual({ type: "number", value: "1234.50" })
    await expect(api.customersUpdate(c.id, customer("A", { [n.id]: { type: "number", value: "abc" } }))).rejects.toMatchObject({
      issues: [{ field: `custom.${n.id}` }],
    })
  })

  it("archives, restores and deletes only archived fields; undo only the newest revision", async () => {
    const api = createFakeApi()
    const f = await api.customFieldCreate("customer", field("Branche"))
    await expect(api.customFieldDelete(f.id)).rejects.toMatchObject({
      issues: [{ message: "Nur archivierte oder beschädigte Felder lassen sich endgültig löschen" }],
    })
    await api.customFieldArchive(f.id)
    await expect(api.customFieldArchive(f.id)).rejects.toMatchObject({ issues: [{ message: "Das Feld ist bereits archiviert" }] })
    await api.customFieldRestore(f.id)
    await api.customFieldUpdate(f.id, { label: "Sparte", key: "sparte", required: false, options: [], showOnDocuments: true })
    const revs = await api.customRevisions()
    expect(revs.map((r) => r.nr)).toEqual([4, 3, 2, 1]) // neueste zuerst
    expect(revs.map((r) => r.kind)).toEqual(["fieldRenamed", "fieldRestored", "fieldArchived", "fieldCreated"])
    expect(revs[0].undoable).toBe(true)
    expect(revs[1].undoable).toBe(false)
    await expect(api.customRevisionUndo(3)).rejects.toMatchObject({ issues: [{ field: "nr" }] })
    await api.customRevisionUndo(4)
    expect((await api.customFields("customer"))[0]).toMatchObject({ label: "Branche", key: "branche" })
    // Löschen: Revision mit Sicherung, danach nicht mehr zurücknehmbar
    await api.customFieldArchive(f.id)
    const del = await api.customFieldDelete(f.id)
    expect(del).toMatchObject({ kind: "fieldDeleted", undoable: false })
    expect(del.backup).toMatch(/^vor-feldaenderung-\d{8}-\d{6}\.sqlite3$/)
    expect(await api.customFields("customer")).toEqual([])
  })

  it("hides archived fields' values and reorders", async () => {
    const api = createFakeApi()
    const a = await api.customFieldCreate("customer", field("A"))
    const b = await api.customFieldCreate("customer", field("B"))
    await api.customFieldsReorder("customer", [b.id, a.id])
    expect((await api.customFields("customer")).map((f) => f.key)).toEqual(["b", "a"])
    await expect(api.customFieldsReorder("customer", [a.id])).rejects.toBeTruthy()
    const c = await api.customersCreate(customer("X", { [a.id]: { type: "text", value: "1" } }))
    expect((await api.customFieldUsage(a.id)).records).toBe(1)
    await api.customFieldArchive(a.id)
    expect(await api.customValues("customer", c.id)).toEqual({})
  })

  it("filters with contains, anyOf and empty (AND-combined)", async () => {
    const api = createFakeApi()
    const t = await api.customFieldCreate("customer", field("Branche"))
    const s = await api.customFieldCreate(
      "customer",
      field("Stufe", { fieldType: "select", options: [{ id: "g", label: "Gold", hidden: false }, { id: "s", label: "Silber", hidden: false }] }),
    )
    const a = await api.customersCreate(customer("A", { [t.id]: { type: "text", value: "Maschinenbau" }, [s.id]: { type: "option", value: "g" } }))
    const b = await api.customersCreate(customer("B", { [t.id]: { type: "text", value: "Handel" }, [s.id]: { type: "option", value: "s" } }))
    const c = await api.customersCreate(customer("C", {}))
    const ids = (r: string[]) => [...r].sort()
    expect(await api.customFilter("customer", [{ fieldId: t.id, op: { op: "contains", value: "MASCHINEN" } }])).toEqual([a.id])
    expect(ids(await api.customFilter("customer", [{ fieldId: s.id, op: { op: "anyOf", value: ["g", "s"] } }]))).toEqual(ids([a.id, b.id]))
    expect(await api.customFilter("customer", [{ fieldId: t.id, op: { op: "empty", value: true } }])).toEqual([c.id])
    expect(ids(await api.customFilter("customer", [{ fieldId: t.id, op: { op: "empty", value: false } }]))).toEqual(ids([a.id, b.id]))
    expect(
      await api.customFilter("customer", [
        { fieldId: s.id, op: { op: "anyOf", value: ["g", "s"] } },
        { fieldId: t.id, op: { op: "contains", value: "handel" } },
      ]),
    ).toEqual([b.id])
    expect(Object.keys(await api.customValuesAll("customer")).sort()).toEqual(ids([a.id, b.id]))
  })

  it("persists list views per list and rejects unknown lists", async () => {
    const api = createFakeApi()
    expect(await api.listViewGet("customers")).toBeNull()
    await api.listViewSave("customers", { columns: ["x"], sort: { column: "x", descending: true } })
    expect(await api.listViewGet("customers")).toEqual({ columns: ["x"], sort: { column: "x", descending: true } })
    await expect(api.listViewGet("nope")).rejects.toMatchObject({ issues: [{ message: "Unbekannte Liste" }] })
  })
})
