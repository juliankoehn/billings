import { emptyCustomer } from "../people"
import type { OfferLineInput } from "./generated/OfferLineInput"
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
      { companyName: "ACME GmbH", customerNumber: "K-1001" },
      { contactName: "Wladimir Petrov", city: "Köln", postalCode: "50667" },
      { companyName: "Nordlicht Digital GmbH", city: "Hamburg", postalCode: "20095" },
    ],
  })
  const dev = await api.articlesCreate({ title: "Beratung / Softwareentwicklung", description: "", unitCode: "HUR", unitPrice: "180", taxRate: "19" })
  const board = await api.articlesCreate({ title: "Beirat", description: "Monatliche Beiratstätigkeit", unitCode: "LS", unitPrice: "1500", taxRate: "19" })
  const [acme, nord, wlad] = await api.customersList()
  const jana = await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Jana", lastName: "Berg", position: "Buchhaltung", email: "jana.berg@acme.example" })
  await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Tom", lastName: "Kraus", position: "Einkauf", phone: "030 555 12 34" })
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

  const offerLine = (title: string, quantity: string, unitPrice: string, extra: Partial<OfferLineInput> = {}): OfferLineInput =>
    ({ kind: "item", articleId: null, title, description: "", quantity, unitCode: "HUR", unitPrice, taxRate: "19", optional: false, ...extra })
  const heading = (title: string) => offerLine(title, "0", "0", { kind: "heading" })
  const makeOffer = async (customerId: string, title: string, lines: OfferLineInput[], projectId: string | null = null) => {
    const o = await api.offersCreateDraft(customerId)
    return api.offersUpdateDraft(o.id, {
      customerId, projectId, offerDate: o.offerDate, validUntil: o.validUntil, title,
      introText: "vielen Dank für Ihre Anfrage. Gerne bieten wir Ihnen an:", closingText: "Wir freuen uns auf Ihre Rückmeldung.", lines, paymentPlan: [],
    })
  }
  const shop = await makeOffer(nord.id, "Online-Shop", [
    heading("Phase 1 · Konzept"),
    offerLine("Workshop und Anforderungen", "8", "180"),
    heading("Phase 2 · Umsetzung"),
    offerLine("Entwicklung Shop-Frontend", "60", "180"),
    offerLine("Wartung 12 Monate", "12", "150", { optional: true, unitCode: "MON" }),
  ])
  await api.offersFinalize(shop.id)
  const portal = await makeOffer(acme.id, "Kundenportal", [offerLine("Konzept Kundenportal", "16", "180")], relaunch.id)
  await api.offersFinalize(portal.id)
  await api.offersAccept(portal.id, [])
  await api.offersConfirm(portal.id, { date: "2026-12-01", introText: settings.confirmationIntroText, closingText: "" })
  const care = await makeOffer(acme.id, "Wartung 2027", [offerLine("Wartungsstunden", "40", "150"), offerLine("Monitoring", "12", "80", { unitCode: "MON" })], relaunch.id)
  await api.offersFinalize(care.id)
  const careAccepted = await api.offersAccept(care.id, [])
  const firstPart = await api.offersBillPositions(care.id, [
    { offerLineId: careAccepted.lines[0].id, quantity: "10" },
    { offerLineId: careAccepted.lines[1].id, quantity: "3" },
  ])
  await api.invoicesIssue(firstPart.id)
  const appOffer = await makeOffer(nord.id, "App-Entwicklung", [
    offerLine("Konzept und Design", "40", "160"),
    offerLine("Entwicklung", "120", "160"),
    offerLine("Fachbuch Mobile UX", "1", "60", { unitCode: "C62", taxRate: "7" }),
  ])
  await api.offersUpdateDraft(appOffer.id, {
    customerId: nord.id, projectId: null, offerDate: appOffer.offerDate, validUntil: appOffer.validUntil, title: appOffer.title,
    introText: appOffer.introText, closingText: appOffer.closingText,
    lines: appOffer.lines.map(({ kind, articleId, title, description, quantity, unitCode, unitPrice, taxRate, optional }) => ({ kind, articleId, title, description, quantity, unitCode, unitPrice, taxRate, optional })),
    paymentPlan: [{ label: "bei Auftrag", percent: "30" }, { label: "bei Abnahme", percent: "70" }],
  })
  await api.offersFinalize(appOffer.id)
  await api.offersAccept(appOffer.id, [])
  const deposit = await api.offersCreateInstallment(appOffer.id, {
    label: "bei Auftrag", percent: "30", net: null, serviceTime: { type: "period", from: "2026-12-01", to: "2026-12-31" },
  })
  await api.invoicesIssue(deposit.id)
  await api.invoicesMarkPaid(deposit.id, "2026-12-02")
  await api.offersCreateFinalInvoice(appOffer.id)

  const types = Object.fromEntries((await api.activityTypesList()).map((t) => [t.systemKey, t.id]))
  const activity = (key: string, subject: string, dueDate: string, extra: Partial<Parameters<typeof api.activitiesCreate>[0]> = {}) =>
    api.activitiesCreate({ typeId: types[key], subject, description: "", dueDate, done: false, links: [], ...extra })
  const at = (id: string) => [{ entity: "customer" as const, entityId: id }]
  await activity("call", "Rückruf wegen Rechnung", "2026-11-28", { dueTime: "10:00", links: at(jana.id) })
  await activity("meeting", "Abnahme Relaunch", "2026-12-01", { dueTime: "14:00", durationMinutes: 60, remindOffsetMinutes: 15, links: [...at(acme.id), { entity: "project", entityId: relaunch.id }] })
  await activity("task", "Angebot Wartung 2028 vorbereiten", "2026-12-04", { links: at(acme.id) })
  await activity("email", "Zugangsdaten geschickt", "2026-11-25", { done: true, description: "Testzugang für das Kundenportal.", links: at(acme.id) })
  await activity("deadline", "Kündigungsfrist App-Wartung", "2026-12-15", { links: at(nord.id) })
  return api
}
