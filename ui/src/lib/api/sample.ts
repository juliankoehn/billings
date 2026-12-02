import { defaultSettings, createFakeApi } from "./fake"

// Synthetic sample data for the browser dev preview only.
export async function createSampleApi() {
  const settings = defaultSettings()
  settings.company = { ...settings.company, name: "Beispiel Software", street: "Musterweg 5", postalCode: "50667", city: "Köln", taxNumber: "215/5555/1234" }
  settings.paymentMethods = [
    { id: "pm-bank", kind: "bank", label: "Hauptkonto", accountHolder: "Beispiel Software", iban: "DE02120300000000202051", bic: "BYLADEM1001", bankName: "Beispielbank", paypalMe: "", showQr: true, defaultOn: true },
    { id: "pm-paypal", kind: "paypal", label: "PayPal", accountHolder: "", iban: "", bic: "", bankName: "", paypalMe: "beispiel", showQr: true, defaultOn: false },
  ]
  const api = createFakeApi({
    nextNumber: 40,
    settings,
    customers: [
      { companyName: "ACME GmbH", contactName: "Jana Berg", customerNumber: "K-1001" },
      { contactName: "Wladimir Petrov", city: "Köln", postalCode: "50667" },
      { companyName: "Nordlicht Digital GmbH", city: "Hamburg", postalCode: "20095" },
    ],
  })
  const dev = await api.articlesCreate({ title: "Beratung / Softwareentwicklung", description: "", unitCode: "HUR", unitPrice: "180", taxRate: "19" })
  const board = await api.articlesCreate({ title: "Beirat", description: "Monatliche Beiratstätigkeit", unitCode: "LS", unitPrice: "1500", taxRate: "19" })
  const [acme, nord, wlad] = await api.customersList()
  const line = (a: typeof dev, quantity: string) => ({ articleId: a.id, title: a.title, description: a.description, quantity, unitCode: a.unitCode, unitPrice: a.unitPrice, taxRate: a.taxRate, timeEntryIds: [] as string[] })
  const project = (customerId: string, name: string, extra: Partial<Parameters<typeof api.projectsCreate>[0]>) =>
    api.projectsCreate({
      customerId, name, number: "", status: "active", notes: "", budgetAmount: null, budgetHours: null,
      billingIncrementMinutes: 15, billable: true, startDate: null, endDate: null, color: "", includeTimeReport: true,
      rates: [{ articleId: dev.id, hourlyRate: null }], ...extra,
    })
  const relaunch = await project(acme.id, "Website-Relaunch", {
    number: "P-7", budgetAmount: "20000", budgetHours: "120", startDate: "2026-09-01", endDate: "2027-02-28", color: "#1e4078",
  })
  const app = await project(nord.id, "App-Wartung", { budgetAmount: "3000", endDate: "2026-11-30", color: "#047857" })
  const make = async (customerId: string, date: string, lines: ReturnType<typeof line>[], issue: boolean, paidOn?: string, projectId: string | null = null) => {
    const d = await api.invoicesCreateDraft(customerId)
    await api.invoicesUpdateDraft(d.id, { ...d, invoiceDate: date, lines, projectId })
    if (!issue) return
    await api.invoicesIssue(d.id)
    if (paidOn) await api.invoicesMarkPaid(d.id, paidOn)
  }
  await make(acme.id, "2026-10-01", [line(dev, "11.9")], true, "2026-12-01", relaunch.id)
  await make(nord.id, "2026-11-03", [line(dev, "13.9")], true, undefined, app.id)
  await make(wlad.id, "2026-11-01", [line(board, "1")], true, "2026-11-10")
  await make(acme.id, "2026-11-28", [line(dev, "16.5")], true, undefined, relaunch.id)
  await make(wlad.id, "2026-12-01", [line(board, "1")], false)
  const time = (date: string, minutes: number, note: string, billable = true) =>
    api.timeCreate({ projectId: relaunch.id, date, minutes, note, articleId: null, billable })
  await time("2026-11-17", 210, "Wireframes Startseite")
  await time("2026-11-19", 95, "Abstimmung mit Jana", false)
  await time("2026-11-24", 300, "Komponenten Header und Navigation")
  await time("2026-11-26", 140, "Formulare und Validierung")
  await time("2026-12-01", 75, "Review und Feinschliff")
  return api
}
