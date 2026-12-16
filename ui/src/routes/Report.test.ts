import { createFakeApi } from "../lib/api/fake"
import type { ReportFilter } from "../lib/api/generated/ReportFilter"

export async function seedReport() {
  const api = createFakeApi({ customers: [{ companyName: "ACME GmbH" }, { companyName: "Beta AG" }], today: "2026-12-10" })
  const [acme, beta] = await api.customersList()
  const consulting = await api.articlesCreate({ title: "Beratung", description: "", unitCode: "HUR", unitPrice: "100", taxRate: "19" })
  const issue = async (customerId: string, date: string, lines: { title: string; quantity: string; unitPrice: string; unitCode?: string; articleId?: string | null }[]) => {
    const draft = await api.invoicesCreateDraft(customerId)
    await api.invoicesUpdateDraft(draft.id, {
      ...draft,
      invoiceDate: date,
      lines: lines.map((l) => ({ articleId: l.articleId ?? null, title: l.title, description: "", quantity: l.quantity, unitCode: l.unitCode ?? "HUR", unitPrice: l.unitPrice, taxRate: "19", timeEntryIds: [] })),
    })
    return api.invoicesIssue(draft.id)
  }
  return { api, acme, beta, consulting, issue }
}

export const year = (y: number, extra: Partial<ReportFilter> = {}): ReportFilter => ({
  from: `${y}-01-01`, to: `${y}-12-31`, basis: "invoiceDate", articleIds: [], customerIds: [], projectIds: [], ...extra,
})

test("fake report counts and cancels like core", async () => {
  const { api, acme, consulting, issue } = await seedReport()
  await issue(acme.id, "2026-11-02", [{ title: "Workshop", quantity: "2", unitPrice: "100", articleId: consulting.id }])
  const gone = await issue(acme.id, "2026-11-03", [{ title: "Sonst", quantity: "1", unitPrice: "50", unitCode: "C62" }])
  await api.invoicesCancel(gone.id)
  const r = await api.reportsRun(year(2026))
  expect(r.totals).toMatchObject({ net: "200", invoices: 1, hours: "2", tax: "38", gross: "238" })
  expect(r.byService.map((g) => [g.label, g.net])).toEqual([
    ["Beratung", "200"],
    ["Ohne Produkt", "0"],
  ])
  const filtered = await api.reportsRun(year(2026, { articleIds: [consulting.id] }))
  expect(filtered.totals).toMatchObject({ net: "200", tax: null, gross: null })
})
