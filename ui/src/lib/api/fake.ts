import { companyIdsOf } from "../people"
import { ApiError, type BillingsApi, type CustomValues } from "./client"
import { createCrmStore } from "./fake.crm"
import { createRecurringStore, type RecurringApi } from "./fake.recurring"
import { createCustomStore } from "./fake.custom"
import type { AddressBookInfo } from "./generated/AddressBookInfo"
import type { ContactAccount } from "./generated/ContactAccount"
import type { CustomerMatch } from "./generated/CustomerMatch"
import type { CustomModel } from "./generated/CustomModel"
import type { SwitchReport } from "./generated/SwitchReport"
import type { Availability } from "./generated/Availability"
import type { Contact } from "./generated/Contact"
import type { ContactField } from "./generated/ContactField"
import type { ContactFields } from "./generated/ContactFields"
import type { LinkChoice } from "./generated/LinkChoice"
import type { Article } from "./generated/Article"
import type { Customer } from "./generated/Customer"
import type { CustomerInput } from "./generated/CustomerInput"
import type { CustomerFilter } from "./generated/CustomerFilter"
import type { DraftInput } from "./generated/DraftInput"
import type { Invoice } from "./generated/Invoice"
import type { Deduction } from "./generated/Deduction"
import type { InvoiceKind } from "./generated/InvoiceKind"
import type { ServiceTime } from "./generated/ServiceTime"
import type { NumberSequence } from "./generated/NumberSequence"
import type { Project } from "./generated/Project"
import type { ProjectInput } from "./generated/ProjectInput"
import type { ProjectStats } from "./generated/ProjectStats"
import type { MailAccount } from "./generated/MailAccount"
import type { MailClientInfo } from "./generated/MailClientInfo"
import type { MailSettings } from "./generated/MailSettings"
import type { Settings } from "./generated/Settings"
import type { TimeEntry } from "./generated/TimeEntry"
import type { Offer } from "./generated/Offer"
import type { OfferState } from "./generated/OfferState"
import type { Booking } from "./generated/Booking"
import type { Report } from "./generated/Report"
import type { ReportFilter } from "./generated/ReportFilter"
import type { ReportGroup } from "./generated/ReportGroup"
import type { BillingMode } from "./generated/BillingMode"
import type { LineInput } from "./generated/LineInput"
import type { OfferLineBilling } from "./generated/OfferLineBilling"
import type { OrderConfirmation } from "./generated/OrderConfirmation"
import type { Totals } from "./generated/Totals"

// In-memory stand-in for the Rust core, for UI tests only.

export function defaultSettings(): Settings {
  return {
    company: {
      name: "", ownerName: "", legalForm: "", street: "", postalCode: "", city: "", country: "DE",
      phone: "", email: "", website: "", taxNumber: "", vatId: "", registerCourt: "", registerNumber: "",
      managingDirectors: "",
    },
    bank: { accountHolder: "", iban: "", bic: "", bankName: "" },
    smallBusiness: false,
    taxRates: ["19", "7", "0"],
    units: [
      { code: "HUR", label: "Stunde" },
      { code: "DAY", label: "Tag" },
      { code: "MON", label: "Monat" },
      { code: "H87", label: "Stück" },
      { code: "LS", label: "Pauschale" },
    ],
    notes: {
      smallBusiness: "Gemäß § 19 UStG wird keine Umsatzsteuer berechnet.",
      reverseCharge: "Steuerschuldnerschaft des Leistungsempfängers (Reverse Charge).",
      thirdCountry: "Nicht im Inland steuerbare Leistung.",
      zeroRate: "",
    },
    numberFormat: "{YYYY}-{NNNN}",
    yearlyReset: false,
    defaultPaymentDays: 14,
    introText: "",
    closingText: "",
    logoFile: null,
    customerNumberFormat: "K-{NNNN}",
    nextCustomerNumber: 1,
    projectNumberFormat: "P-{NNNN}",
    nextProjectNumber: 1,
    offerNumberFormat: "AN-{YYYY}-{NNNN}",
    nextOfferNumber: 1,
    confirmationNumberFormat: "AB-{YYYY}-{NNNN}",
    nextConfirmationNumber: 1,
    offerValidDays: 30,
    offerIntroText: "",
    offerClosingText: "",
    confirmationIntroText: "Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.",
    paymentMethods: [],
    zugferd: true,
    invoiceMailSubject: "Rechnung {Nummer}",
    invoiceMailBody: "Guten Tag,\n\nanbei erhalten Sie die Rechnung {Nummer} über {Betrag}. Bitte überweisen Sie den Betrag bis zum {Faellig}.\n\nMit freundlichen Grüßen\n{Firma}",
    offerMailSubject: "Angebot {Nummer}",
    offerMailBody: "Guten Tag,\n\nanbei erhalten Sie unser Angebot {Nummer} über {Betrag}. Es ist gültig bis zum {Gueltig}.\n\nMit freundlichen Grüßen\n{Firma}",
    design: {
      layout: "classic",
      accent: "#1e4078",
      font: "sourceSans3",
      logoPosition: "right",
      logoHeightMm: 20,
      tableStyle: "lines",
      showHeader: true,
      showFooter: true,
      letterheadFirst: null,
      letterheadFollowing: null,
    },
  }
}

const round2 = (n: number) => Math.round((n + Number.EPSILON) * 100) / 100
const fix = (n: number) => n.toFixed(2)

function totals(inv: Invoice, customer: Customer, settings: Settings): Totals {
  const nets = inv.lines.map((l) => round2(Number(l.quantity) * Number(l.unitPrice)))
  const zero = settings.smallBusiness || customer.taxMode !== "domestic"
  const groups = new Map<string, number>()
  inv.lines.forEach((l, i) => {
    const rate = zero ? "0" : l.taxRate
    groups.set(rate, (groups.get(rate) ?? 0) + nets[i])
  })
  const g = [...groups].map(([rate, net]) => ({
    category: zero ? ("AE" as const) : Number(rate) > 0 ? ("S" as const) : ("Z" as const),
    rate,
    net: fix(net),
    tax: fix(round2((net * Number(rate)) / 100)),
  }))
  const net = g.reduce((s, x) => s + Number(x.net), 0)
  const tax = g.reduce((s, x) => s + Number(x.tax), 0)
  return { lineNets: nets.map(fix), groups: g, netTotal: fix(net), taxTotal: fix(tax), grossTotal: fix(net + tax) }
}

function addDays(iso: string, days: number) {
  const d = new Date(`${iso}T00:00:00Z`)
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}

export interface FakeSeed {
  settings?: Partial<Settings>
  customers?: Partial<CustomerInput>[]
  contacts?: Contact[]
  contactsAvailability?: Availability
  /** Kontakte der CardDAV-Quelle (Quelle `carddav`). */
  carddavContacts?: Contact[]
  /** Kontakte der Mac-Kontakte-App (Quelle `mac-contacts`). */
  macContacts?: Contact[]
  macAvailable?: boolean
  /** Vorbelegte aktive Quelle; Standard: `fake-contacts`, wenn `contacts` gesetzt ist. */
  contactsActive?: string | null
  nextNumber?: number
  today?: string
  /** Lokale Uhrzeit „jetzt“ (`YYYY-MM-DDTHH:MM`) für Aktivitäten; Standard `today` 09:00. */
  now?: string
  version?: string
  /** Wählbare Mailprogramme; Standard: ein Test-Mailprogramm mit einem Konto. */
  mailClients?: MailClientInfo[]
  mailAccounts?: MailAccount[]
}

const CONTACT_FIELDS: ContactField[] = ["companyName", "firstName", "lastName", "street", "postalCode", "city", "country", "email", "phone"]
export const FAKE_CONTACT_SOURCE = "fake-contacts"
const CARDDAV = "carddav"
const MAC = "mac-contacts"
const APPLE_SUFFIX = ":ABPerson"
const normText = (s: string) => s.split(/\s+/).filter(Boolean).join(" ").toLowerCase()

/** Wie `Contact::is_company` im Core, der `isCompany` abgeleitet sendet. */
const isCompanyCard = (c: Contact) =>
  (c.isCompany ?? false) || (!c.givenName.trim() && !c.familyName.trim() && !!c.organization.trim())

function contactFields(c: Contact, choice: LinkChoice): ContactFields {
  const work = (labels: string[]) => Math.max(0, labels.indexOf("work"))
  const ai = choice.addressIndex < c.addresses.length ? choice.addressIndex : work(c.addresses.map((a) => a.label))
  const ei = choice.emailIndex < c.emails.length ? choice.emailIndex : work(c.emails.map((e) => e.label))
  const a = c.addresses[ai]
  const phones = c.phones ?? []
  return {
    companyName: c.organization.trim(),
    contactName: `${c.givenName.trim()} ${c.familyName.trim()}`.trim(),
    firstName: c.givenName.trim(),
    lastName: c.familyName.trim(),
    street: a?.street.trim() ?? "",
    postalCode: a?.postalCode.trim() ?? "",
    city: a?.city.trim() ?? "",
    country: a?.country.trim().toUpperCase() ?? "",
    email: c.emails[ei]?.address.trim() ?? "",
    phone: phones[work(phones.map((p) => p.label))]?.number.trim() ?? "",
    isCompany: isCompanyCard(c),
  }
}

const fullName = (first: string, last: string) => `${first} ${last}`.split(/\s+/).filter(Boolean).join(" ")
function splitName(full: string): [string, string] {
  const words = full.split(/\s+/).filter(Boolean)
  const last = words.pop() ?? ""
  return [words.join(" "), last]
}
export const displayName = (c: Pick<Customer, "kind" | "companyName" | "contactName">) =>
  c.kind === "person" ? c.contactName : c.companyName || c.contactName
type Kinded = { kind: Customer["kind"]; companyId?: string | null }
const isBillable = (c: Kinded) => c.kind === "company" || !c.companyId

/** Wie der Core: welche Felder das Adressbuch je Art führt. */
function led(c: Kinded, f: ContactField): boolean {
  const address = ["street", "postalCode", "city", "country"].includes(f)
  if (f === "contactName") return false
  if (f === "email" || f === "phone") return true
  if (c.kind === "company") return f === "companyName" || address
  return f === "firstName" || f === "lastName" || (address && !c.companyId)
}

/** Wie der Core: trimmen, Art aus Altformen ableiten, `contactName` nur abgeleitet. */
function normalizeCustomer(input: CustomerInput): CustomerInput {
  const i = { ...input }
  for (const k of ["customerNumber", "companyName", "contactName", "street", "postalCode", "city", "email", "vatId", "leitwegId", "firstName", "lastName", "position", "phone", "mobile"] as const)
    i[k] = i[k].trim()
  i.country = i.country.trim().toUpperCase()
  i.vatId = i.vatId.replaceAll(" ", "")
  i.companyId = i.companyId ?? null
  if (i.kind === "company" && !i.companyName && !i.firstName && !i.lastName && i.contactName) {
    i.kind = "person"
    ;[i.firstName, i.lastName] = splitName(i.contactName)
  }
  if (i.kind === "person") {
    i.companyName = ""
    i.contactName = fullName(i.firstName, i.lastName)
    if (i.companyId) i.customerNumber = ""
  } else {
    i.firstName = ""
    i.lastName = ""
    i.contactName = ""
  }
  return i
}

/** Übernimmt die vom Adressbuch geführten Felder je nach Art. */
function applyFields<T extends CustomerInput | Customer>(c: T, f: ContactFields): T {
  const out = { ...c }
  if (out.kind === "company") out.companyName = f.companyName
  else {
    ;[out.firstName, out.lastName] = f.firstName || f.lastName ? [f.firstName, f.lastName] : splitName(f.contactName)
    out.contactName = fullName(out.firstName, out.lastName)
  }
  if (led(out, "street")) Object.assign(out, { street: f.street, postalCode: f.postalCode, city: f.city, country: f.country })
  out.email = f.email
  out.phone = f.phone
  return out
}

interface FakeLink {
  externalId: string
  choice: LinkChoice
  base: ContactFields
}

export function createFakeApi(
  seed: FakeSeed = {},
): BillingsApi & { calls: Record<string, unknown[][]>; setContact(c: Contact): void; removeContact(id: string): void } {
  const today = seed.today ?? "2026-12-01"
  let settings: Settings = { ...defaultSettings(), ...seed.settings }
  let mailSettings: MailSettings = { client: null, account: null, offerAccount: null }
  const mailClients: MailClientInfo[] = seed.mailClients ?? [{ id: "fake-mail", name: "Test-Mail", available: true, supportsAccounts: true }]
  const mailAccounts: MailAccount[] = seed.mailAccounts ?? [{ id: "ich@example.de", label: "ich@example.de" }]
  let sequence: NumberSequence = { nextNumber: seed.nextNumber ?? 1, year: null }
  const customers = new Map<string, Customer>()
  const invoices = new Map<string, Invoice>()
  const articles = new Map<string, Article>()
  const projects = new Map<string, Project>()
  const entries = new Map<string, TimeEntry>()
  const offers = new Map<string, Offer>()
  const offerModes = new Map<string, BillingMode>()
  const confirmations = new Map<string, OrderConfirmation>()
  const deleted = new Set<string>()
  const calls: Record<string, unknown[][]> = {}
  const generated = new Set<string>()
  const toMap = (list: Contact[]) => new Map<string, Contact>(list.map((c) => [c.reference.externalId, c]))
  const stores: Record<string, Map<string, Contact>> = {
    [FAKE_CONTACT_SOURCE]: toMap(seed.contacts ?? []),
    [CARDDAV]: toMap(seed.carddavContacts ?? []),
    [MAC]: toMap(seed.macContacts ?? []),
  }
  let active: string | null = seed.contactsActive !== undefined ? seed.contactsActive : seed.contacts ? FAKE_CONTACT_SOURCE : null
  // Kontakte der aktiven Quelle; ohne aktive Quelle leer.
  let contactStore: Map<string, Contact> = active ? stores[active] : new Map()
  let account: ContactAccount | null = null
  let password: string | null = null
  const links = new Map<string, FakeLink>()
  let idCounter = 0
  const id = () => `00000000-0000-7000-8000-${String(++idCounter).padStart(12, "0")}`
  const track = (name: string, args: unknown[]) => (calls[name] ??= []).push(args)
  const customStore = createCustomStore({
    id,
    now: () => new Date().toISOString(),
    recordIds: (model) => {
      const ids = {
        customer: () => [...customers.keys()].filter((k) => !deleted.has(k)),
        company: () => [...customers.values()].filter((c) => !deleted.has(c.id) && c.kind === "company").map((c) => c.id),
        person: () => [...customers.values()].filter((c) => !deleted.has(c.id) && c.kind === "person").map((c) => c.id),
        article: () => [...articles.keys()],
        project: () => [...projects.keys()],
        offer: () => [...offers.keys()],
        invoice: () => [...invoices.keys()],
        activity: () => crm.activityIds(),
      }
      return ids[model]()
    },
    onKeyChange: (model, from, to) => {
      const prefix = { customer: "kunde", company: "kunde", person: "kunde", article: "artikel", project: "projekt", offer: "angebot", invoice: "rechnung", activity: "aktivitaet" }[model]
      for (const k of ["introText", "closingText", "offerIntroText", "offerClosingText", "confirmationIntroText"] as const)
        settings[k] = settings[k].replaceAll(`{${prefix}.${from}}`, `{${prefix}.${to}}`)
    },
    savedViewUsage: (fieldId) => crm.savedViewUsage(fieldId),
  })

  const now = seed.now ?? `${today}T09:00`
  const crm = createCrmStore({ id, today, customers, deleted, invoices, offers, projects, custom: customStore, settings: () => settings, now: () => now })

  const validateCustomer = (input: CustomerInput, own: string | null = null) => {
    const issues = []
    if (input.kind === "company") {
      if (!input.companyName) issues.push({ field: "companyName", message: "Firmenname fehlt" })
      if (input.companyId) issues.push({ field: "companyId", message: "Eine Firma gehört zu keiner Firma" })
    } else if (!input.firstName && !input.lastName) {
      issues.push({ field: "lastName", message: "Vor- oder Nachname angeben" })
    }
    if (isBillable(input) && input.taxMode === "euReverseCharge" && !input.vatId)
      issues.push({ field: "vatId", message: "USt-IdNr. ist bei Reverse Charge Pflicht" })
    if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
    if (input.companyId) {
      const firm = customers.get(input.companyId)
      if (!firm || firm.kind !== "company" || deleted.has(firm.id) || firm.id === own) throw validation("companyId", "Firma nicht gefunden")
    }
  }

  const nextCustomerNumber = () => {
    let n = Math.max(1, settings.nextCustomerNumber)
    const taken = new Set([...customers.values()].map((c) => c.customerNumber))
    for (;;) {
      const candidate = settings.customerNumberFormat
        .replace(/\{(N+)\}/, (_, ns: string) => String(n).padStart(ns.length, "0"))
        .replace("{YYYY}", today.slice(0, 4))
      n++
      if (!taken.has(candidate)) {
        settings = { ...settings, nextCustomerNumber: n }
        return candidate
      }
    }
  }

  const createCustomer = (raw: CustomerInput, source: "manual" | "addressbook" = "manual"): Customer => {
    const input = normalizeCustomer(raw)
    validateCustomer(input)
    const { custom, ...fields } = input
    if (isBillable(fields) && !fields.customerNumber) fields.customerNumber = nextCustomerNumber()
    const c: Customer = {
      ...fields, companyId: fields.companyId ?? null, statusId: crm.settleStatus(fields.kind, fields.statusId, null), tagIds: [], otherCompanies: [], mainCompanyDetails: null,
      id: id(), createdAt: today, updatedAt: today,
    }
    customStore.write(c.kind, c.id, custom, true)
    customers.set(c.id, c)
    crm.recordChanges(null, c, source)
    return c
  }

  for (const c of seed.customers ?? []) {
    createCustomer({
      customerNumber: "", companyName: "", contactName: "", street: "Hauptstraße 1", postalCode: "10115",
      city: "Berlin", country: "DE", email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic",
      paymentDays: null, paymentMethodIds: null, eInvoiceFormat: "zugferd",
      kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "", ...c,
    })
  }

  const listFiltered = (filter: CustomerFilter): Customer[] => {
    const q = filter.query?.trim().toLowerCase()
    return [...customers.values()]
      .filter((c) => !deleted.has(c.id))
      .filter((c) => (!filter.kind || c.kind === filter.kind) && (!filter.companyId || companyIdsOf(c).includes(filter.companyId)))
      .filter((c) => !filter.billableOnly || isBillable(c))
      .filter((c) => !filter.statusIds?.length || filter.statusIds.includes(c.statusId ?? ""))
      .filter((c) => !filter.tagIds?.length || c.tagIds.some((t) => filter.tagIds!.includes(t)))
      .filter((c) => !q || [c.companyName, c.contactName, c.firstName, c.lastName, c.customerNumber, c.city].some((f) => f.toLowerCase().includes(q)))
      .sort((a, b) => displayName(a).toLowerCase().localeCompare(displayName(b).toLowerCase()))
      .map((c) => structuredClone(c))
  }
  // Wie `at_company` im Core: Angaben des Kontakts bei dieser Firma.
  const atCompany = (p: Customer, companyId: string): Customer => {
    const main = p.companyId === companyId
    const l = main ? p.mainCompanyDetails : p.otherCompanies.find((x) => x.companyId === companyId)
    return l ? { ...p, position: main ? p.position : l.position, email: l.email || p.email, phone: l.phone || p.phone } : p
  }
  const contactsOf = (companyId: string) =>
    listFiltered({ kind: "person", companyId, billableOnly: false }).map((p) => atCompany(p, companyId))
  // Wie `settle_company` im Core: nachrücken und Angaben der neuen Hauptfirma übernehmen.
  const settleCompany = <T extends CustomerInput>(current: Customer, input: T): T => {
    if (input.kind !== "person" || (input.companyId ?? null) === current.companyId) return input
    const companyId = input.companyId ?? current.otherCompanies[0]?.companyId ?? null
    if (!companyId) return input
    const there = atCompany(current, companyId)
    const next = { ...input, companyId, customerNumber: "" }
    if (input.position === current.position) next.position = there.position
    if (!links.has(current.id)) {
      if (input.email === current.email) next.email = there.email
      if (input.phone === current.phone) next.phone = there.phone
    }
    return next
  }
  /** Wie `move_links`: Einträge nach einem Wechsel der Hauptfirma. */
  const moveLinks = (current: Customer, next: CustomerInput): Pick<Customer, "otherCompanies" | "mainCompanyDetails"> => {
    const { otherCompanies, mainCompanyDetails } = current
    const companyId = next.companyId ?? null
    if (next.kind === "company") return { otherCompanies: [], mainCompanyDetails: null }
    if (companyId === current.companyId) return { otherCompanies, mainCompanyDetails }
    const own = otherCompanies.find((l) => l.companyId === companyId)
    return {
      mainCompanyDetails: own && links.has(current.id) && (own.email || own.phone) ? { ...own, position: "" } : null,
      otherCompanies: otherCompanies.filter((l) => l !== own).map((l) => ({
        ...l,
        email: l.email || (next.email !== current.email ? current.email : ""),
        phone: l.phone || (next.phone !== current.phone ? current.phone : ""),
      })),
    }
  }
  /** Wie `leave_company`: Entwürfe, offene Angebote und Projekte der Firma verlieren die Person. */
  const leaveCompany = (personId: string, companyId: string) => {
    for (const i of invoices.values()) if (i.customerId === companyId && i.attentionId === personId && i.status === "draft") i.attentionId = null
    for (const o of offers.values())
      if (o.customerId === companyId && o.attentionId === personId && (o.status === "draft" || o.status === "open")) o.attentionId = null
    crm.dropProjectContact(personId, companyId)
  }
  const changeLinks = (person: Customer, otherCompanies: Customer["otherCompanies"], source: "manual" | "system" = "manual") => {
    const next = { ...person, otherCompanies, updatedAt: today }
    crm.recordChanges(person, next, source)
    customers.set(person.id, next)
    return structuredClone(next)
  }

  const refresh = (inv: Invoice): Invoice => {
    if (inv.snapshot) return inv
    const c = customers.get(inv.customerId)!
    const t = totals(inv, c, settings)
    inv.totals = t
    if (inv.kind === "final" && inv.status === "draft" && inv.offerId) inv.deductions = paidInstallments(inv.offerId)
    inv.amountDue = fix(Number(t.grossTotal) - (inv.deductions ?? []).reduce((s, d) => s + Number(d.gross), 0))
    inv.lines = inv.lines.map((l, i) => ({ ...l, net: t.lineNets[i] }))
    inv.customerName = displayName(c)
    inv.dueDate = addDays(inv.invoiceDate, inv.paymentDays)
    inv.projectName = inv.projectId ? (projects.get(inv.projectId)?.name ?? null) : null
    return structuredClone(inv)
  }

  const paidInstallments = (offerId: string): Deduction[] =>
    [...invoices.values()]
      .filter((i) => i.offerId === offerId && i.kind === "installment" && i.status === "paid")
      .sort((a, b) => a.invoiceDate.localeCompare(b.invoiceDate))
      .map((i) => ({
        invoiceId: i.id, number: i.number ?? "", invoiceDate: i.invoiceDate, paidOn: i.paidOn ?? i.invoiceDate,
        net: i.totals.netTotal, groups: i.totals.groups, gross: i.totals.grossTotal,
      }))
  const effectiveNet = (i: Invoice) => Number(i.totals.netTotal) - (i.deductions ?? []).reduce((s, d) => s + Number(d.net), 0)
  const checkInstallmentsSettled = (offerId: string) => {
    const insts = [...invoices.values()].filter((i) => i.offerId === offerId && i.kind === "installment")
    if (insts.some((i) => i.status === "draft")) throw validation("status", "Abschlag im Entwurf – erst stellen oder löschen")
    const open = insts.filter((i) => i.status === "issued").map((i) => i.number)
    if (open.length === 1) throw validation("status", `Abschlag ${open[0]} ist noch offen – als bezahlt markieren oder stornieren`)
    if (open.length > 1) throw validation("status", `Abschläge ${open.join(", ")} sind noch offen – als bezahlt markieren oder stornieren`)
  }
  const liveFinal = (offerId: string | null) =>
    offerId ? [...invoices.values()].find((i) => i.offerId === offerId && i.kind === "final" && i.status !== "cancelled") : undefined

  const formatMoneyDe = (n: number) =>
    `${n.toLocaleString("de-DE", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} €`

  const notFound = () => new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
  const validation = (field: string, message: string) => new ApiError({ code: "validation", message, issues: [{ field, message }] })
  // Wie `settle_recipient` im Core.
  const belongsTo = (recipient: string, attention: string) => {
    const p = customers.get(attention)
    return !!p && !deleted.has(attention) && p.kind === "person" && companyIdsOf(p).includes(recipient) && customers.get(recipient)?.kind === "company"
  }
  const checkRecipient = (recipient: string, attention: string | null) => {
    const c = customers.get(recipient)
    if (!c) throw notFound()
    if (!isBillable(c)) {
      const company = customers.get(c.companyId ?? "")
      throw validation("customerId", `${displayName(c)} gehört zur Firma ${company ? displayName(company) : ""} – die Firma als Empfänger und die Person als Ansprechpartner wählen`)
    }
    if (attention && !belongsTo(recipient, attention)) throw validation("attentionId", "Ansprechpartner gehört nicht zur Empfänger-Firma")
  }
  // Wie der Core: Empfänger brauchen die Anschrift erst, wenn ein Dokument das Haus verlässt.
  const addressIssue = (customerId: string) => {
    const c = customers.get(customerId)
    if (!c || [c.street, c.postalCode, c.city, c.country].every((v) => v.trim())) return null
    return { field: "customerId", message: `Adresse von ${displayName(c)} fehlt – bitte beim Kontakt ergänzen` }
  }
  const requireAddress = (customerId: string) => {
    const issue = addressIssue(customerId)
    if (issue) throw validation(issue.field, issue.message)
  }
  const settleRecipient = (current: { customerId: string; attentionId?: string | null }, recipient: string, attention: string | null) => {
    if (recipient !== current.customerId) {
      const kept = attention && belongsTo(recipient, attention) ? attention : null
      checkRecipient(recipient, kept)
      return kept
    }
    if (attention !== (current.attentionId ?? null)) checkRecipient(recipient, attention)
    return attention
  }
  const requireCustom = (model: CustomModel, recordId: string) => {
    const issues = customStore.requiredIssues(model, recordId)
    if (issues.length) throw new ApiError({ code: "validation", message: issues[0].message, issues })
  }
  const numbered = (format: string, n: number) =>
    format.replace("{YYYY}", today.slice(0, 4)).replace(/\{(N+)\}/, (_, d: string) => String(n).padStart(d.length, "0"))
  const offer = (offerId: string) => {
    const o = offers.get(offerId)
    if (!o) throw notFound()
    return o
  }
  const invoicesOf = (offerId: string) => [...invoices.values()].filter((i) => i.offerId === offerId && i.status !== "cancelled")
  // Testdouble: Summen und Zustände vereinfacht wie in billings-core.
  const offerView = (o: Offer): Offer => {
    const accepted = o.status === "accepted"
    const counting = o.lines.filter((l) => l.kind === "item" && (!l.optional || (accepted && l.accepted)))
    const net = counting.reduce((s, l) => s + round2(Number(l.quantity) * Number(l.unitPrice)), 0)
    const tax = counting.reduce((s, l) => s + round2((Number(l.quantity) * Number(l.unitPrice) * Number(l.taxRate)) / 100), 0)
    const live = invoicesOf(o.id)
    const all = [...invoices.values()].filter((i) => i.offerId === o.id)
    const billing: OfferLineBilling[] = accepted
      ? counting.map((l) => {
          const billed = live.flatMap((i) => i.lines).filter((il) => il.offerLineId === l.id).reduce((s, il) => s + Number(il.quantity), 0)
          const offered = Number(l.quantity)
          return { offerLineId: l.id, title: l.title, unitCode: l.unitCode, offered: String(offered), billed: String(billed), open: String(offered - billed), over: billed > offered }
        })
      : []
    const billingMode = accepted && live.length ? (offerModes.get(o.id) ?? "full") : null
    let state: OfferState = o.status
    if (o.status === "open" && o.validUntil < today) state = "expired"
    if (billingMode === "installments") {
      const settled = live.filter((i) => i.status === "issued" || i.status === "paid")
      state = settled.some((i) => i.kind === "final") ? "billed" : settled.some((i) => i.kind === "installment") ? "partiallyBilled" : "inBilling"
    } else if (billingMode === "positions")
      state = !live.some((i) => i.status === "draft") && billing.every((b) => Number(b.open) <= 0) ? "billed" : "partiallyBilled"
    else if (accepted && live.some((i) => i.status === "issued" || i.status === "paid")) state = "billed"
    else if (accepted && live.length) state = "inBilling"
    return structuredClone({
      ...o,
      state,
      billing,
      billingMode,
      remainingNet:
        billingMode === "installments"
          ? fix(net - live.filter((i) => i.kind === "installment").reduce((s, i) => s + Number(refresh(i).totals.netTotal), 0))
          : null,
      invoices: all.map((i) => {
        const r = refresh(i)
        return { id: r.id, number: r.number, status: r.status, invoiceDate: r.invoiceDate, netTotal: fix(effectiveNet(r)), kind: r.kind }
      }),
      invoiceIds: all.map((i) => i.id),
      lines: o.lines.map((l) => ({ ...l, net: l.kind === "item" ? fix(round2(Number(l.quantity) * Number(l.unitPrice))) : "0" })),
      totals: { lineNets: counting.map((l) => fix(round2(Number(l.quantity) * Number(l.unitPrice)))), groups: [], netTotal: fix(net), taxTotal: fix(tax), grossTotal: fix(net + tax) },
    })
  }

  const offerInvoiceLine = (l: Offer["lines"][number], quantity: string): LineInput => ({
    articleId: l.articleId, title: l.title, description: l.description, quantity, unitCode: l.unitCode,
    unitPrice: l.unitPrice, taxRate: l.taxRate, timeEntryIds: [], offerLineId: l.id,
  })
  const draftFromOffer = async (
    o: Offer,
    lines: LineInput[],
    mode: BillingMode,
    kind: InvoiceKind = "invoice",
    extra: { introText?: string; serviceTime?: ServiceTime } = {},
  ): Promise<Invoice> => {
    const draft = await api.invoicesCreateDraft(o.customerId)
    await api.invoicesUpdateDraft(draft.id, { ...draft, ...extra, lines, projectId: o.projectId })
    get(draft.id).kind = kind
    get(draft.id).offerId = o.id
    offerModes.set(o.id, mode)
    return refresh(get(draft.id))
  }

  // Testdouble der Auswertung: dieselben Regeln wie billings-core, vereinfacht gerechnet.
  const months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
  const num = (n: number) => String(Math.round(n * 1000) / 1000)
  const reportOf = (filter: ReportFilter): Report => {
    const inRange = (d: string | null) => !!d && d >= filter.from && d <= filter.to
    const contributions = [...invoices.values()]
      .filter((i) => i.number && i.status !== "draft")
      .filter((i) =>
        filter.basis === "invoiceDate" ? inRange(i.invoiceDate) : i.status === "paid" && i.kind !== "cancellation" && inRange(i.paidOn),
      )
      .filter((i) => !filter.customerIds.length || filter.customerIds.includes(i.customerId))
      .filter((i) => !filter.projectIds.length || (i.projectId !== null && filter.projectIds.includes(i.projectId)))
      .map((i) => {
        const date = filter.basis === "invoiceDate" ? i.invoiceDate : i.paidOn!
        const original = i.cancelsId ? invoices.get(i.cancelsId) : undefined
        const installment = i.kind === "installment" || original?.kind === "installment"
        const project = i.projectId ? projects.get(i.projectId) : undefined
        const base = {
          date, invoiceId: i.id, invoiceNumber: i.number!, invoiceKind: i.kind, invoiceStatus: i.status, customerId: i.customerId,
          customerName: i.customerName, customerNumber: customers.get(i.customerId)?.customerNumber ?? "",
          projectId: i.projectId, projectName: project?.name ?? null, projectNumber: project?.number || null,
        }
        const lines: Booking[] = i.lines
          .filter((l) => !filter.articleIds.length || (l.articleId !== null && filter.articleIds.includes(l.articleId)))
          .map((l) => {
            const [serviceKey, service] = installment
              ? ["installments", "Abschläge (verrechnet)"]
              : l.articleId
                ? [l.articleId, articles.get(l.articleId)?.title ?? l.title]
                : ["none", "Ohne Produkt"]
            return {
              ...base, serviceKey, service, title: l.title, quantity: l.quantity, unitCode: l.unitCode, unitPrice: l.unitPrice,
              net: l.net, taxRate: l.taxRate, taxCategory: "S" as const, kind: "line" as const,
            }
          })
        const deductions: Booking[] = filter.articleIds.length
          ? []
          : (i.deductions ?? []).flatMap((d) =>
              d.groups.map((g) => ({
                ...base, serviceKey: "installments", service: "Abschläge (verrechnet)", title: `Abschlag ${d.number}`, quantity: "1",
                unitCode: "C62", unitPrice: num(-Number(g.net)), net: num(-Number(g.net)), taxRate: g.rate, taxCategory: g.category,
                kind: "deduction" as const,
              })),
            )
        const tax = Number(i.totals.taxTotal) - (i.deductions ?? []).flatMap((d) => d.groups).reduce((s, g) => s + Number(g.tax), 0)
        return { invoice: i, sign: i.kind === "cancellation" ? -1 : 1, bookings: [...lines, ...deductions], tax }
      })
      .filter((c) => c.bookings.length)
    const bookings = contributions.flatMap((c) => c.bookings).sort((a, b) => a.date.localeCompare(b.date) || a.invoiceNumber.localeCompare(b.invoiceNumber))
    const net = bookings.reduce((s, b) => s + Number(b.net), 0)
    const hours = (bs: Booking[]) => bs.filter((b) => b.unitCode === "HUR" && b.kind === "line").reduce((s, b) => s + Number(b.quantity), 0)
    const groupBy = (key: (b: Booking) => [string, string]) => {
      const acc = new Map<string, { label: string; net: number; hours: number; invoices: Map<string, number> }>()
      for (const c of contributions)
        for (const b of c.bookings) {
          const [k, label] = key(b)
          const a = acc.get(k) ?? { label, net: 0, hours: 0, invoices: new Map() }
          a.net += Number(b.net)
          a.hours += hours([b])
          if (b.kind === "line") a.invoices.set(c.invoice.id, c.sign)
          acc.set(k, a)
        }
      return [...acc].map(([k, a]): ReportGroup => ({
        key: k, label: a.label, net: num(a.net), hours: num(a.hours), share: net ? num(Math.round((a.net / net) * 1000) / 10) : "0",
        invoices: [...a.invoices.values()].reduce((s, v) => s + v, 0),
      }))
    }
    const byNet = (g: ReportGroup[]) => g.sort((a, b) => Number(b.net) - Number(a.net) || a.label.localeCompare(b.label))
    const tax = filter.articleIds.length ? null : contributions.reduce((s, c) => s + c.tax, 0)
    return structuredClone({
      filter,
      totals: {
        net: num(net), tax: tax === null ? null : num(tax), gross: tax === null ? null : num(net + tax), hours: num(hours(bookings)),
        invoices: contributions.reduce((s, c) => s + c.sign, 0),
      },
      byService: byNet(groupBy((b) => [b.serviceKey, b.service])),
      byCustomer: byNet(groupBy((b) => [b.customerId, b.customerName])),
      byMonth: groupBy((b) => [b.date.slice(0, 7), `${months[Number(b.date.slice(5, 7)) - 1]} ${b.date.slice(0, 4)}`]).sort((a, b) => a.key.localeCompare(b.key)),
      bookings,
    })
  }

  const buildProject = (projectId: string, input: ProjectInput, createdAt: string, current?: Project): Project => {
    const c = customers.get(input.customerId)
    if (!c) throw notFound()
    if (!input.name.trim())
      throw new ApiError({ code: "validation", message: "ungültig", issues: [{ field: "name", message: "Name fehlt" }] })
    const { contacts, ...rest } = input
    if (contacts) crm.checkProjectContacts(input.customerId, contacts)
    // Wie billings-core: ohne Angabe unverändert, bei neuem Empfänger leer.
    const kept = current && current.customerId === input.customerId ? current.contacts : []
    return {
      ...rest,
      contacts: contacts ? contacts.map((x, position) => ({ personId: x.personId, role: x.role.trim(), position })) : kept,
      id: projectId,
      name: input.name.trim(),
      color: input.color || "#1e4078",
      customerName: displayName(c),
      rates: input.rates.map((r) => {
        const a = articles.get(r.articleId)!
        return {
          articleId: r.articleId, title: a.title, catalogPrice: a.unitPrice, hourlyRate: r.hourlyRate,
          effectiveRate: r.hourlyRate ?? a.unitPrice, taxRate: a.taxRate, unitCode: a.unitCode,
        }
      }),
      createdAt, updatedAt: today,
    }
  }

  // Testdouble: vereinfachte Kennzahlen; die echte Rechnung liegt in billings-core.
  const mineEntries = (projectId: string) => [...entries.values()].filter((e) => e.projectId === projectId)
  const openOf = (p: Project) => mineEntries(p.id).filter((e) => e.billable && !e.invoiceId && !e.runningSince)
  const rateOf = (p: Project, articleId: string | null) => p.rates.find((r) => r.articleId === articleId) ?? p.rates[0]
  const weeklyOf = (projectId: string) => {
    const d = new Date(`${today}T00:00:00Z`)
    d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7) - 77)
    return Array.from({ length: 12 }, (_, i) => {
      const start = addDays(d.toISOString().slice(0, 10), i * 7)
      const end = addDays(start, 7)
      const minutes = mineEntries(projectId).filter((e) => !e.runningSince && e.date >= start && e.date < end).reduce((s, e) => s + e.minutes, 0)
      return { weekStart: start, minutes }
    })
  }
  const billedHours = (minutes: number[], increment: number) =>
    String(Math.round((minutes.reduce((s, m) => s + Math.ceil(m / increment) * increment, 0) / 60) * 100) / 100)
  const bindEntries = (inv: Invoice) => {
    const ids = new Set(inv.lines.flatMap((l) => l.timeEntryIds))
    for (const e of entries.values()) {
      if (e.invoiceId === inv.id && !ids.has(e.id)) e.invoiceId = null
      if (ids.has(e.id)) e.invoiceId = inv.id
    }
  }
  const entryError = (message: string, field = "id") => new ApiError({ code: "validation", message, issues: [{ field, message }] })
  const editable = (entryId: string) => {
    const e = entries.get(entryId)
    if (!e) throw notFound()
    if (e.invoiceId) throw entryError("Zeit ist abgerechnet – erst die Position aus der Rechnung entfernen")
    if (e.runningSince) throw entryError("Timer läuft noch – erst stoppen")
    return e
  }
  const withInvoice = (e: TimeEntry): TimeEntry => ({ ...structuredClone(e), invoiceNumber: e.invoiceId ? (invoices.get(e.invoiceId)?.number ?? null) : null })
  const stopTimer = () => {
    const e = [...entries.values()].find((x) => x.runningSince)
    if (!e) return null
    e.minutes = Math.min(1440, Math.max(1, Math.round((Date.now() - Date.parse(e.runningSince!)) / 60000)))
    e.runningSince = null
    return e
  }

  const statsFor = (p: Project): ProjectStats => {
    const mine = [...invoices.values()].filter((i) => i.projectId === p.id).map(refresh)
    const billed = mine.filter((i) => i.status !== "draft")
    const billedNet = billed.reduce((s, i) => s + effectiveNet(i), 0)
    const billedHours = billed.flatMap((i) => i.lines).filter((l) => l.unitCode === "HUR").reduce((s, l) => s + Number(l.quantity), 0)
    const ratio = (v: number, b: string | null) => (b && Number(b) > 0 ? String(Math.round((v / Number(b)) * 10000) / 10000) : null)
    return {
      projectId: p.id,
      billedNet: fix(billedNet),
      plannedNet: fix(mine.filter((i) => i.status === "draft").reduce((s, i) => s + effectiveNet(i), 0)),
      openGross: fix(billed.filter((i) => i.status === "issued" && i.kind !== "cancellation").reduce((s, i) => s + Number(i.amountDue), 0)),
      billedHours: String(billedHours),
      openMinutes: openOf(p).reduce((s, e) => s + e.minutes, 0),
      nonbillableMinutes: mineEntries(p.id).filter((e) => !e.billable && !e.runningSince).reduce((s, e) => s + e.minutes, 0),
      unbilledValue: p.rates.length
        ? fix(openOf(p).reduce((s, e) => s + (e.quantity !== null ? Number(e.quantity) : e.minutes / 60) * Number(rateOf(p, e.articleId)?.effectiveRate ?? 0), 0))
        : null,
      amountRatio: ratio(billedNet, p.budgetAmount),
      hoursRatio: ratio(billedHours, p.budgetHours),
      overdue: p.status === "active" && !!p.endDate && p.endDate < today,
      weekly: weeklyOf(p.id),
    }
  }

  const listProjects = (customerId?: string, includeClosed = false) =>
    [...projects.values()]
      .filter((p) => (!customerId || p.customerId === customerId) && (includeClosed || p.status === "active"))
      .sort((a, b) => a.name.localeCompare(b.name))

  const get = (invoiceId: string) => {
    const inv = invoices.get(invoiceId)
    if (!inv) throw new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
    return inv
  }

  const draft = (invoiceId: string) => {
    const inv = get(invoiceId)
    if (inv.status !== "draft") throw new ApiError({ code: "notDraft", message: "nur Entwürfe", issues: [] })
    return inv
  }

  const api: Omit<BillingsApi, keyof typeof customStore.api | keyof typeof crm.api | keyof RecurringApi> = {
    async appVersion() {
      return seed.version ?? "0.0.0"
    },
    async appUpdateAllowed() {
      return false
    },
    async appOpenDataDir() {},
    async paymentCheckIban(iban) {
      // Testdouble: nur DE-Länge und Prüfsumme; die echte Prüfung liegt in billings-core.
      const compact = iban.replace(/[\s-]/g, "").toUpperCase()
      const formatted = compact.replace(/(.{4})(?=.)/g, "$1 ")
      const base = { formatted, compact, country: compact.startsWith("DE") ? "Deutschland" : null }
      if (!compact) return { ...base, state: "empty", message: null }
      if (compact.length < 22) return { ...base, state: "incomplete", message: `Noch ${22 - compact.length} Stellen` }
      const digits = (compact.slice(4) + compact.slice(0, 4)).replace(/[A-Z]/g, (c) => String(c.charCodeAt(0) - 55))
      const valid = compact.length === 22 && BigInt(digits) % 97n === 1n
      return valid
        ? { ...base, state: "valid", message: null }
        : { ...base, state: "invalid", message: "Prüfsumme stimmt nicht – vermutlich ein Tippfehler" }
    },
    async settingsGet() {
      return structuredClone({ ...settings, statusAfterFirstInvoiceCompany: crm.after.company, statusAfterFirstInvoicePerson: crm.after.person })
    },
    async settingsSave(s) {
      track("settingsSave", [s])
      if (!/\{N+\}/.test(s.numberFormat))
        throw new ApiError({ code: "validation", message: "ungültig", issues: [{ field: "numberFormat", message: "Laufnummer {NNNN} fehlt" }] })
      const d = s.design
      const issues = []
      if (!/^#[0-9a-fA-F]{6}$/.test(d.accent)) issues.push({ field: "design.accent", message: "Farbe als Hexwert angeben, z. B. #1e4078" })
      if (d.logoHeightMm < 10 || d.logoHeightMm > 35) issues.push({ field: "design.logoHeightMm", message: "Logo-Höhe zwischen 10 und 35 mm" })
      if (!d.letterheadFirst && !d.showHeader)
        issues.push({ field: "design.showHeader", message: "Kopfbereich kann nur mit eigenem Briefpapier ausgeblendet werden" })
      if (!d.letterheadFirst && !d.showFooter)
        issues.push({ field: "design.showFooter", message: "Fußzeile kann nur mit eigenem Briefpapier ausgeblendet werden" })
      if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
      // wie billings-core: Briefpapier ändert sich nur über designSetLetterhead/designClearLetterhead
      const next = structuredClone(s)
      next.design.letterheadFirst = settings.design.letterheadFirst
      next.design.letterheadFollowing = settings.design.letterheadFollowing
      settings = next
      return structuredClone(settings)
    },
    async settingsClearLogo() {
      settings.logoFile = null
      return structuredClone(settings)
    },
    async designPreview(design) {
      track("designPreview", [design])
      // Testdouble: die echte Vorschau rendert billings-core; hier nur ein markiertes SVG.
      return [`<svg xmlns="http://www.w3.org/2000/svg" data-layout="${design.layout}" data-accent="${design.accent}" data-font="${design.font}" viewBox="0 0 595 842"><rect width="595" height="842" fill="white"/></svg>`]
    },
    async designSetLetterhead(slot, path) {
      track("designSetLetterhead", [slot, path])
      const ref = { sha256: "fake", format: "png" }
      if (slot === "first") settings.design.letterheadFirst = ref
      else settings.design.letterheadFollowing = ref
      return structuredClone(settings)
    },
    async designClearLetterhead(slot) {
      if (slot === "first") {
        settings.design.letterheadFirst = null
        settings.design.showHeader = true
        settings.design.showFooter = true
      } else settings.design.letterheadFollowing = null
      return structuredClone(settings)
    },
    async pickLetterheadFile() {
      return "/tmp/briefpapier.pdf"
    },
    async settingsSetLogo(path) {
      settings.logoFile = `logo.${path.split(".").pop()}`
      return structuredClone(settings)
    },
    async pickLogoFile() {
      return null
    },
    async sequenceGet() {
      return { ...sequence }
    },
    async sequenceSetNext(next) {
      sequence = { ...sequence, nextNumber: next }
      return { ...sequence }
    },
    async customersList(query) {
      return listFiltered({ query, billableOnly: false })
    },
    async customersListFiltered(filter) {
      return listFiltered(filter)
    },
    async customersContactsOf(companyId) {
      return contactsOf(companyId)
    },
    async customersAddCompany(customerId, companyId) {
      track("customersAddCompany", [customerId, companyId])
      const p = customers.get(customerId)
      if (!p || deleted.has(customerId)) throw notFound()
      if (companyIdsOf(p).includes(companyId)) return structuredClone(p)
      if (p.kind !== "person") throw validation("companyId", "Eine Firma gehört zu keiner Firma")
      if (!p.companyId) return api.customersUpdateField(customerId, "companyId", companyId)
      validateCustomer({ ...p, companyId } as CustomerInput, customerId)
      return changeLinks(p, [...p.otherCompanies, { companyId, position: "", email: "", phone: "" }])
    },
    async customersUpdateCompanyLink(customerId, companyId, input) {
      track("customersUpdateCompanyLink", [customerId, companyId, input])
      const p = customers.get(customerId)
      if (!p) throw notFound()
      if (p.mainCompanyDetails?.companyId === companyId) {
        const own = { companyId, position: "", email: input.email.trim(), phone: input.phone.trim() }
        return changeLinks({ ...p, mainCompanyDetails: own.email || own.phone ? own : null }, p.otherCompanies)
      }
      if (!p.otherCompanies.some((l) => l.companyId === companyId)) throw validation("companyId", "Kontakt hat diese Firma nicht als weitere Firma")
      const details = { position: input.position.trim(), email: input.email.trim(), phone: input.phone.trim() }
      return changeLinks(p, p.otherCompanies.map((l) => (l.companyId === companyId ? { companyId, ...details } : l)))
    },
    async customersRemoveCompany(customerId, companyId) {
      track("customersRemoveCompany", [customerId, companyId])
      const p = customers.get(customerId)
      if (!p) throw notFound()
      if (p.companyId === companyId) return api.customersUpdateField(customerId, "companyId", null)
      if (!companyIdsOf(p).includes(companyId)) return structuredClone(p)
      leaveCompany(customerId, companyId)
      return changeLinks(p, p.otherCompanies.filter((l) => l.companyId !== companyId))
    },
    async customersGet(customerId) {
      const c = customers.get(customerId)
      if (!c) throw new ApiError({ code: "notFound", message: "nicht gefunden", issues: [] })
      return structuredClone(c)
    },
    async customersCreate(input) {
      track("customersCreate", [input])
      return createCustomer(input)
    },
    async customersUpdate(customerId, raw) {
      track("customersUpdate", [customerId, raw])
      const current = customers.get(customerId)
      if (!current || deleted.has(customerId)) throw notFound()
      const input = settleCompany(current, normalizeCustomer(raw))
      validateCustomer(input, customerId)
      if (current.kind === "company" && input.kind === "person" && contactsOf(customerId).length)
        throw validation("kind", "Firma hat Kontakte – erst von der Firma lösen")
      if (links.has(customerId)) {
        const issues = CONTACT_FIELDS.filter((f) => led(current, f) && current[f] !== input[f]).map((f) => ({
          field: f,
          message: "Wird vom Adressbuch geführt",
        }))
        if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
      }
      const { custom, ...fields } = input
      if (isBillable(fields) && !fields.customerNumber) fields.customerNumber = nextCustomerNumber()
      const statusId = crm.settleStatus(fields.kind, fields.statusId, current.kind === fields.kind ? current.statusId : null)
      const valuesBefore = customStore.snapshot("customer", customerId)
      customStore.write(fields.kind, customerId, custom, true)
      const c = { ...current, ...fields, companyId: fields.companyId ?? null, statusId, ...moveLinks(current, fields), updatedAt: today }
      customers.set(customerId, c)
      crm.recordChanges(current, c, "manual")
      crm.recordCustomChanges(customerId, valuesBefore, customStore.snapshot("customer", customerId), "manual")
      if (current.kind === "person" && current.companyId && current.companyId !== c.companyId) leaveCompany(customerId, current.companyId)
      if (c.kind === "company") for (const l of current.otherCompanies) leaveCompany(customerId, l.companyId)
      return structuredClone(c)
    },
    // Wie `CustomerService::update_field`: genau ein Feld, Fehler am Schlüssel.
    async customersUpdateField(customerId, key, value) {
      track("customersUpdateField", [customerId, key, value])
      const current = customers.get(customerId)
      if (!current || deleted.has(customerId)) throw notFound()
      if (key === "status") {
        try {
          return await crm.api.customersSetStatus(customerId, String(value ?? ""))
        } catch (e) {
          const err = e as ApiError
          throw new ApiError({ ...err, message: err.message, issues: err.issues.map((i) => ({ ...i, field: "status" })) })
        }
      }
      const { id: _i, createdAt: _c, updatedAt: _u, tagIds: _t, otherCompanies: _o, mainCompanyDetails: _m, ...rest } = current
      const input = { ...rest, contactName: "", custom: undefined } as unknown as CustomerInput
      const text = (v: unknown) => (typeof v === "string" ? v : v == null ? "" : String(v))
      let owned: string[] = [key]
      if (key === "address") {
        const a = (value ?? {}) as Partial<Record<"street" | "postalCode" | "city" | "country", string>>
        for (const k of ["street", "postalCode", "city", "country"] as const) if (a[k] !== undefined) input[k] = a[k]!
        owned = ["street", "postalCode", "city", "country"]
      } else if (key.startsWith("custom.")) {
        const fieldId = key.slice("custom.".length)
        const values = { ...customStore.snapshot("customer", customerId) }
        if (value === null || value === undefined) delete values[fieldId]
        else values[fieldId] = value as CustomValues[string]
        input.custom = values
        owned = [fieldId, `custom.${fieldId}`]
      } else if (key === "paymentDays") {
        input.paymentDays = value === null || value === "" ? null : Number(value)
        if (Number.isNaN(input.paymentDays)) throw validation(key, "Zahlungsziel muss eine Zahl sein")
      } else if (key === "paymentMethodIds") input.paymentMethodIds = (value as string[] | null) ?? null
      else if (key === "companyId") input.companyId = (value as string | null) ?? null
      else if (key in input && !["kind", "custom", "statusId", "contactName"].includes(key)) (input as Record<string, unknown>)[key] = text(value)
      else throw validation(key, "Feld kann hier nicht geändert werden")
      try {
        return await api.customersUpdate(customerId, input)
      } catch (e) {
        const err = e as ApiError
        if (err.code !== "validation") throw err
        const mine = err.issues.filter((i) => owned.includes(i.field) || i.field.startsWith(`custom.${owned[0]}`))
        const issues = (mine.length ? mine : err.issues).map((i) => ({ ...i, field: key }))
        throw new ApiError({ code: "validation", message: err.message, issues })
      }
    },
    async customersSummary(customerId) {
      const c = customers.get(customerId)
      if (!c) throw notFound()
      const year = today.slice(0, 4)
      const recipients = [customerId, ...(c.kind === "company" ? contactsOf(customerId).filter((p) => p.companyId === customerId).map((p) => p.id) : [])]
      const issued = [...invoices.values()].filter(
        (i) => recipients.includes(i.customerId) && i.status !== "draft" && i.status !== "cancelled" && i.kind !== "cancellation" && !i.cancelledById,
      )
      const sum = (xs: number[]) => fix(xs.reduce((a, b) => a + b, 0))
      const last = [...issued].sort((a, b) => b.invoiceDate.localeCompare(a.invoiceDate) || (b.issuedAt ?? "").localeCompare(a.issuedAt ?? ""))[0]
      const open = [...offers.values()].filter((o) => recipients.includes(o.customerId) && o.status === "open")
      return {
        revenueYear: sum(issued.filter((i) => i.invoiceDate.startsWith(year)).map((i) => Number(i.totals.netTotal))),
        openAmount: sum(issued.filter((i) => !i.paidOn).map((i) => Number(i.amountDue))),
        lastInvoice: last ? { id: last.id, number: last.number, invoiceDate: last.invoiceDate, gross: last.totals.grossTotal } : null,
        openOffers: open.length,
        openOffersAmount: sum(open.map((o) => Number(o.totals.grossTotal))),
      }
    },
    async notificationShow(title, body) {
      track("notificationShow", [title, body])
    },
    async customersDelete(customerId) {
      track("customersDelete", [customerId])
      if (!customers.has(customerId) || deleted.has(customerId)) throw notFound()
      if ([...projects.values()].some((p) => p.customerId === customerId && p.status === "active"))
        throw validation("id", "Hat laufende Projekte – erst abschließen")
      for (const p of contactsOf(customerId)) {
        const before = customers.get(p.id)!
        if (before.companyId !== customerId) {
          changeLinks(before, before.otherCompanies.filter((l) => l.companyId !== customerId), "system")
          leaveCompany(p.id, customerId)
          continue
        }
        const next = settleCompany(before, { ...before, companyId: null })
        const released = {
          ...next, customerNumber: before.customerNumber || (next.companyId ? "" : nextCustomerNumber()),
          ...moveLinks(before, next), updatedAt: today,
        }
        crm.recordChanges(before, released, "system")
        customers.set(p.id, released)
        leaveCompany(p.id, customerId)
      }
      if (customers.get(customerId)!.kind === "person") crm.dropProjectContact(customerId)
      deleted.add(customerId)
      for (const inv of invoices.values()) if (inv.attentionId === customerId && inv.status === "draft") inv.attentionId = null
      for (const o of offers.values()) if (o.attentionId === customerId && (o.status === "draft" || o.status === "open")) o.attentionId = null
    },
    // Wie das echte Backend: höchstens die aktive Quelle. „Bearbeiten“ kann CardDAV nur bei iCloud.
    async contactsSources() {
      switch (active) {
        case FAKE_CONTACT_SOURCE:
          return [{ id: FAKE_CONTACT_SOURCE, name: "Kontakte (Test)", availability: seed.contactsAvailability ?? "available", canOpen: true }]
        case MAC:
          return [{ id: MAC, name: "Kontakte", availability: "available" as const, canOpen: true }]
        case CARDDAV: {
          if (!account) return []
          const icloud = account.provider === "iCloud"
          const host = account.serverUrl.replace(/^https?:\/\//, "").split("/")[0]
          return [{ id: CARDDAV, name: icloud ? "iCloud-Kontakte" : `CardDAV (${host})`, availability: "available" as const, canOpen: icloud }]
        }
        default:
          return []
      }
    },
    async contactsRequestAccess() {
      return seed.contactsAvailability ?? "available"
    },
    async contactsSearch(_source, query) {
      const q = query.trim().toLowerCase()
      return [...contactStore.values()]
        .filter((c) => !q || `${c.givenName} ${c.familyName} ${c.organization}`.toLowerCase().includes(q))
        .slice(0, 25)
        .map((c) => ({
          reference: c.reference,
          label: c.organization.trim() || `${c.givenName} ${c.familyName}`.trim(),
          subtitle: c.addresses[0]?.city ?? "",
        }))
    },
    async contactsGet(_source, externalId) {
      const c = contactStore.get(externalId)
      if (!c) throw validation("externalId", "Kontakt nicht gefunden")
      return { ...structuredClone(c), isCompany: isCompanyCard(c) }
    },
    async contactsCreateCustomer(_source, externalId, choice, extra) {
      track("contactsCreateCustomer", [externalId, choice, extra])
      const c = contactStore.get(externalId)
      if (!c) throw validation("externalId", "Kontakt nicht gefunden")
      if ([...links].some(([id, l]) => l.externalId === externalId && !deleted.has(id)))
        throw validation("externalId", "Kontakt ist bereits verknüpft")
      const fields = contactFields(c, choice)
      const blank: CustomerInput = {
        customerNumber: "", companyName: "", contactName: "", street: "", postalCode: "", city: "", country: "",
        email: "", vatId: "", leitwegId: "", note: "", taxMode: "domestic", paymentDays: null, paymentMethodIds: null,
        eInvoiceFormat: "zugferd", kind: "company", companyId: null, firstName: "", lastName: "", position: "", phone: "", mobile: "",
      }
      const billing = { ...blank, ...extra }
      let input: CustomerInput
      if (fields.isCompany) {
        input = billing
      } else {
        const company = choice.company ?? { kind: "none" as const }
        let companyId: string | null = null
        if (company.kind === "existing") companyId = company.id
        if (company.kind === "create") {
          if (!fields.companyName) throw validation("companyName", "Der Kontakt hat keine Firma")
          // Adresse der Karte (auch keine) geht an die Firma; E-Mail und Telefon bleiben bei der Person.
          const { street, postalCode, city, country } = fields
          const input = normalizeCustomer({ ...billing, companyName: fields.companyName, street, postalCode, city, country })
          validateCustomer(input)
          companyId = createCustomer(input).id
        }
        input = { ...(companyId ? blank : billing), kind: "person", companyId }
      }
      const customer = createCustomer(applyFields(input, fields), "addressbook")
      links.set(customer.id, { externalId, choice, base: fields })
      return structuredClone(customer)
    },
    async contactsLink(customerId, _source, externalId, choice) {
      const c = contactStore.get(externalId)
      if (!c) throw validation("externalId", "Kontakt nicht gefunden")
      const fields = contactFields(c, choice)
      const updated = applyFields(customers.get(customerId)!, fields)
      crm.recordChanges(customers.get(customerId)!, updated, "addressbook")
      customers.set(customerId, updated)
      links.set(customerId, { externalId, choice, base: fields })
      return structuredClone(updated)
    },
    async contactsUnlink(customerId) {
      links.delete(customerId)
    },
    async contactsLinkOf(customerId) {
      const l = links.get(customerId)
      if (!l) return null
      return {
        customerId, source: active ?? FAKE_CONTACT_SOURCE, externalId: l.externalId,
        addressIndex: l.choice.addressIndex, emailIndex: l.choice.emailIndex, linkedAt: today, checkedAt: today,
      }
    },
    async contactsCountLinks(source) {
      if (source !== (active ?? FAKE_CONTACT_SOURCE)) return 0
      return [...links.keys()].filter((id) => !deleted.has(id)).length
    },
    async contactsCheck() {
      const out = []
      for (const [customerId, l] of links) {
        const customer = customers.get(customerId)!
        if (deleted.has(customerId)) continue
        const contact = contactStore.get(l.externalId)
        const name = displayName(customer)
        if (!contact) {
          out.push({ customerId, customerName: name, status: "contactMissing" as const, fields: [] })
          continue
        }
        const now = contactFields(contact, l.choice)
        const fields = CONTACT_FIELDS.filter((f) => led(customer, f) && now[f] !== l.base[f] && now[f] !== customer[f]).map((f) => ({
          field: f, billings: customer[f], contact: now[f],
        }))
        if (fields.length) out.push({ customerId, customerName: name, status: "changed" as const, fields })
      }
      return out
    },
    async contactsResolve(customerId, _source, decisions) {
      const l = links.get(customerId)
      const contact = l && contactStore.get(l.externalId)
      if (!l || !contact) throw notFound()
      const now = contactFields(contact, l.choice)
      const updated = { ...customers.get(customerId)! }
      for (const d of decisions) if (d.take) updated[d.field] = now[d.field]
      if (updated.kind === "person") updated.contactName = fullName(updated.firstName, updated.lastName)
      crm.recordChanges(customers.get(customerId)!, updated, "addressbook")
      customers.set(customerId, updated)
      l.base = now
      return structuredClone(updated)
    },
    async integrationsContactsGet() {
      return { active, macAvailable: seed.macAvailable ?? false, carddav: account && { ...account }, hasPassword: password !== null }
    },
    async integrationsCarddavTest(input, given): Promise<AddressBookInfo[]> {
      const pw = given || password
      if (!pw) throw validation("password", "Passwort fehlt")
      if (input.serverUrl.trim().toLowerCase().startsWith("http://"))
        throw new ApiError({ code: "contacts", message: "insecure:Nur verschlüsselte Verbindungen (https) sind erlaubt", issues: [] })
      if (pw !== "richtig") throw new ApiError({ code: "contacts", message: "auth:Anmeldung fehlgeschlagen", issues: [] })
      return [{ url: `${input.serverUrl.replace(/\/+$/, "")}/addressbooks/kontakte/`, name: "Kontakte", count: stores[CARDDAV].size }]
    },
    async integrationsCarddavSave(input, given) {
      const next = {
        provider: input.provider,
        serverUrl: input.serverUrl.trim(),
        username: input.username.trim(),
        addressbookUrl: input.addressbookUrl?.trim() || null,
      }
      if (account) {
        const issues = (["provider", "serverUrl", "username", "addressbookUrl"] as const)
          .filter((f) => account![f] !== next[f])
          .map((f) => ({ field: f, message: "Zum Ändern erst die Verbindung trennen" }))
        if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
        account = { ...account, updatedAt: today }
      } else {
        account = { source: CARDDAV, ...next, createdAt: today, updatedAt: today }
      }
      if (given) password = given
      return { ...account }
    },
    async integrationsCarddavRemove() {
      account = null
      password = null
      if (active === CARDDAV) {
        active = null
        contactStore = new Map()
        links.clear()
      }
    },
    async integrationsOpenAppleAccount() {
      track("integrationsOpenAppleAccount", [])
    },
    async contactsSwitchSource(to): Promise<SwitchReport> {
      if (to !== null && !(to in stores)) throw new ApiError({ code: "contacts", message: `Unbekanntes Adressbuch: ${to}`, issues: [] })
      if (to === CARDDAV && !account) throw validation("source", "Zuerst ein CardDAV-Konto verbinden")
      if (to === active) return { relinked: 0, released: [] }
      const target = to ? stores[to] : null
      const taken = new Set<string>()
      let relinked = 0
      const released: SwitchReport["released"] = []
      for (const [customerId, l] of [...links]) {
        const customer = customers.get(customerId)!
        if (deleted.has(customerId)) {
          links.delete(customerId)
          continue
        }
        let found: string | undefined
        if (target) {
          const bare = l.externalId.endsWith(APPLE_SUFFIX) ? l.externalId.slice(0, -APPLE_SUFFIX.length) : l.externalId
          found = [l.externalId, bare, bare + APPLE_SUFFIX].find((id) => target.has(id))
          const email = normText(l.base.email)
          if (!found && email) {
            const hits = [...target.values()].filter((c) => c.emails.some((e) => normText(e.address) === email))
            if (hits.length === 1) found = hits[0].reference.externalId
          }
        }
        if (found && !taken.has(found)) {
          taken.add(found)
          l.externalId = found
          relinked++
        } else {
          links.delete(customerId)
          released.push({ customerId, customerName: displayName(customer) })
        }
      }
      active = to
      contactStore = target ?? new Map()
      return { relinked, released }
    },
    async contactsSuggestCompany(organization) {
      const wanted = normText(organization)
      if (!wanted) return null
      return listFiltered({ kind: "company", billableOnly: false }).find((c) => normText(c.companyName) === wanted) ?? null
    },
    async contactsMatches(externalId, choice): Promise<CustomerMatch[]> {
      const c = contactStore.get(externalId)
      if (!c) throw validation("externalId", "Kontakt nicht gefunden")
      const f = contactFields(c, choice)
      const emails = c.emails.map((e) => normText(e.address)).filter(Boolean)
      const org = normText(f.companyName)
      const kind = f.isCompany ? "company" : "person"
      const name = f.isCompany ? org : normText(f.contactName)
      const plz = normText(f.postalCode)
      const byEmail: CustomerMatch[] = []
      const byName: CustomerMatch[] = []
      for (const cu of customers.values()) {
        if (deleted.has(cu.id) || links.has(cu.id)) continue
        const m = { customerId: cu.id, customerName: displayName(cu), customerNumber: cu.customerNumber }
        const sameName = !!name && cu.kind === kind && normText(displayName(cu)) === name
        const atOrg = companyIdsOf(cu).some((id) => normText(customers.get(id)?.companyName ?? "") === org)
        const own = [cu.email, cu.mainCompanyDetails?.email ?? "", ...cu.otherCompanies.map((l) => l.email)].map(normText)
        if (own.some((e) => e && emails.includes(e))) byEmail.push({ ...m, reason: "email" })
        else if (sameName && kind === "person" && org && atOrg) byName.push({ ...m, reason: "nameAndCompany" })
        else if (sameName && plz && normText(cu.postalCode) === plz && (kind === "company" || (!org && !cu.companyId)))
          byName.push({ ...m, reason: "nameAndPostalCode" })
      }
      return [...byEmail, ...byName].slice(0, 5)
    },
    async contactsLinkKeeping(customerId, externalId, choice) {
      track("contactsLinkKeeping", [customerId, externalId, choice])
      const c = contactStore.get(externalId)
      if (!c) throw validation("externalId", "Kontakt nicht gefunden")
      const customer = customers.get(customerId)
      if (!customer || deleted.has(customerId)) throw notFound()
      if ([...links].some(([id, l]) => id !== customerId && l.externalId === externalId && !deleted.has(id)))
        throw validation("externalId", "Kontakt ist bereits verknüpft")
      const base = Object.fromEntries(CONTACT_FIELDS.map((f) => [f, customer[f]])) as unknown as ContactFields
      links.set(customerId, { externalId, choice, base })
      return structuredClone(customer)
    },
    async contactsOpen(_source, externalId) {
      track("contactsOpen", [externalId])
    },
    async invoicesList(status) {
      return [...invoices.values()]
        .map(refresh)
        .filter((i) => !status || i.status === status)
        .map((i) => ({
          relatedId: i.cancelledById ?? i.cancelsId,
          relatedNumber: invoices.get(i.cancelledById ?? i.cancelsId ?? "")?.number ?? null,
          id: i.id, customerId: i.customerId, status: i.status, kind: i.kind, number: i.number, customerName: i.customerName,
          invoiceDate: i.invoiceDate, grossTotal: i.amountDue, dueDate: i.dueDate, paidOn: i.paidOn,
          projectId: i.projectId, projectName: i.projectName, offerId: i.offerId,
          dueRecurring: i.status === "draft" && generated.has(i.id),
        }))
    },
    async invoicesGet(invoiceId) {
      return refresh(get(invoiceId))
    },
    async invoicesCreateDraft(customerId) {
      const c = customers.get(customerId)!
      const inv: Invoice = {
        id: id(), status: "draft", kind: "invoice", number: null, cancelsId: null, cancelledById: null, deductions: [], amountDue: "0",
        customerId, attentionId: null, invoiceDate: today, serviceTime: { type: "period", from: "2026-11-01", to: "2026-11-30" },
        paymentDays: c.paymentDays ?? settings.defaultPaymentDays, dueDate: today,
        paymentMethodIds: c.paymentMethodIds ?? settings.paymentMethods.filter((m) => m.defaultOn).map((m) => m.id), buyerReference: "",
        orderReference: "", introText: settings.introText, closingText: settings.closingText, lines: [],
        totals: { lineNets: [], groups: [], netTotal: "0.00", taxTotal: "0.00", grossTotal: "0.00" },
        customerName: "", snapshot: null, pdfFile: null, pdfSha256: null, xmlFile: null, issuedAt: null, paidOn: null,
        createdAt: today, updatedAt: today, projectId: null, projectName: null, timeReport: false, offerId: null,
      }
      invoices.set(inv.id, inv)
      return refresh(inv)
    },
    async invoicesUpdateDraft(invoiceId, input: DraftInput) {
      track("invoicesUpdateDraft", [invoiceId, input])
      const inv = draft(invoiceId)
      if (input.expectedUpdatedAt && input.expectedUpdatedAt !== inv.updatedAt) {
        const message = "Der Entwurf wurde inzwischen geändert – bitte neu laden"
        throw new ApiError({ code: "validation", message, issues: [{ field: "updatedAt", message }] })
      }
      const scale = (v: string) => (v.split(".")[1] ?? "").replace(/0+$/, "").length
      const issues = input.lines.flatMap((l, i) => [
        ...(scale(l.quantity) > 3 ? [{ field: `lines.${i}.quantity`, message: "höchstens 3 Nachkommastellen" }] : []),
        ...(scale(l.unitPrice) > 4 ? [{ field: `lines.${i}.unitPrice`, message: "höchstens 4 Nachkommastellen" }] : []),
      ])
      if (issues.length) throw new ApiError({ code: "validation", message: "Eingaben unvollständig oder ungültig", issues })
      const attentionId = settleRecipient(inv, input.customerId, input.attentionId ?? null)
      const { expectedUpdatedAt: _, custom, ...rest } = input
      customStore.write("invoice", inv.id, custom, false)
      Object.assign(inv, { ...rest, attentionId, updatedAt: `${today}T00:00:${String(++idCounter % 60).padStart(2, "0")}.${idCounter}Z`, lines: input.lines.map((l, i) => ({ ...l, timeEntryIds: l.timeEntryIds ?? [], offerLineId: l.offerLineId ?? null, id: id(), position: i + 1, net: "0" })) })
      bindEntries(inv)
      return refresh(inv)
    },
    async invoicesDeleteDraft(invoiceId) {
      draft(invoiceId)
      invoices.delete(invoiceId)
      for (const e of entries.values()) if (e.invoiceId === invoiceId) e.invoiceId = null
    },
    async invoicesDuplicate(invoiceId) {
      const src = refresh(get(invoiceId))
      const copy: Invoice = {
        ...src, id: id(), status: "draft", number: null, snapshot: null, pdfFile: null, issuedAt: null,
        paidOn: null, invoiceDate: today, offerId: null,
      }
      // Wie billings-core: Kopien bleiben am Angebot, wenn sich die Abrechnungsarten nicht mischen.
      const o = src.offerId ? offers.get(src.offerId) : undefined
      const mode = src.offerId ? (offerModes.get(src.offerId) ?? "full") : null
      if (o?.status === "accepted" && (mode === "positions" || !invoicesOf(o.id).length)) copy.offerId = o.id
      if (!copy.offerId) copy.lines = copy.lines.map((l) => ({ ...l, offerLineId: null }))
      invoices.set(copy.id, copy)
      return refresh(copy)
    },
    async invoicesPreview() {
      return [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 595 842"><rect width="595" height="842" fill="#fff"/>' +
          '<text x="297" y="400" text-anchor="middle" font-family="sans-serif" font-size="16" fill="#5e5e59">Beispielvorschau</text>' +
          '<text x="297" y="426" text-anchor="middle" font-family="sans-serif" font-size="12" fill="#5e5e59">Das echte PDF rendert die Desktop-App.</text></svg>',
      ]
    },
    async invoicesIssueCheck(invoiceId) {
      track("invoicesIssueCheck", [invoiceId])
      const inv = draft(invoiceId)
      const issues = []
      if (!settings.company.taxNumber && !settings.company.vatId)
        issues.push({ field: "company.taxNumber", message: "Steuernummer oder USt-IdNr. fehlt in den Einstellungen" })
      if (!inv.lines.length) issues.push({ field: "lines", message: "Die Rechnung hat keine Positionen" })
      if (settings.paymentMethods.length && !inv.paymentMethodIds.length)
        issues.push({ field: "paymentMethods", message: "Kein Zahlungsweg ausgewählt" })
      const address = addressIssue(inv.customerId)
      if (address) issues.push(address)
      return { issues, invoiceDateInPast: inv.invoiceDate < today, earlierThanLastIssued: null }
    },
    async invoicesIssue(invoiceId) {
      track("invoicesIssue", [invoiceId])
      const pre = draft(invoiceId)
      requireAddress(pre.customerId)
      if (pre.kind === "final" && pre.offerId) checkInstallmentsSettled(pre.offerId)
      const inv = refresh(pre)
      const stored = get(invoiceId)
      stored.status = "issued"
      stored.number = `2026-${String(sequence.nextNumber).padStart(4, "0")}`
      sequence = { ...sequence, nextNumber: sequence.nextNumber + 1 }
      stored.pdfFile = `invoices/2026/${stored.number}.pdf`
      stored.issuedAt = today
      stored.totals = inv.totals
      stored.deductions = inv.deductions
      stored.amountDue = inv.amountDue
      if (stored.kind === "final" && Number(stored.amountDue) <= 0) {
        stored.status = "paid"
        stored.paidOn = stored.invoiceDate
      }
      stored.lines = inv.lines
      stored.customerName = inv.customerName
      crm.stamp(`issued:${stored.id}`)
      crm.applyFirstInvoice(stored.customerId)
      return structuredClone(stored)
    },
    async invoicesMarkPaid(invoiceId, paidOn) {
      track("invoicesMarkPaid", [invoiceId, paidOn])
      const inv = get(invoiceId)
      inv.status = "paid"
      inv.paidOn = paidOn
      return structuredClone(inv)
    },
    async invoicesMarkUnpaid(invoiceId) {
      const inv = get(invoiceId)
      const fin = inv.kind === "installment" ? liveFinal(inv.offerId) : undefined
      if (fin && fin.status !== "draft" && fin.deductions.some((d) => d.invoiceId === inv.id))
        throw validation("status", `Abschlag ist in Schlussrechnung ${fin.number} abgezogen`)
      inv.status = "issued"
      inv.paidOn = null
      return structuredClone(inv)
    },
    async invoicesCancel(invoiceId) {
      track("invoicesCancel", [invoiceId])
      const inv = get(invoiceId)
      const blocking = inv.kind === "installment" ? liveFinal(inv.offerId) : undefined
      if (blocking?.status === "draft") throw validation("status", "Erst den Entwurf der Schlussrechnung löschen")
      if (blocking) throw validation("status", "Erst die Schlussrechnung stornieren")
      const mirrored = inv.deductions.map((d) => ({
        ...d, net: fix(-Number(d.net)), gross: fix(-Number(d.gross)),
        groups: d.groups.map((g) => ({ ...g, net: fix(-Number(g.net)), tax: fix(-Number(g.tax)) })),
      }))
      const storno: Invoice = {
        ...structuredClone(inv),
        id: id(),
        kind: "cancellation",
        invoiceDate: today,
        status: "issued",
        number: `2026-${String(sequence.nextNumber).padStart(4, "0")}`,
        cancelsId: inv.id,
        cancelledById: null,
        paymentDays: 0,
        paidOn: null,
        offerId: null,
        deductions: mirrored,
        amountDue: fix(-Number(inv.amountDue)),
        lines: inv.lines.map((l) => ({ ...l, offerLineId: null, quantity: String(-Number(l.quantity)), net: String(-Number(l.net)) })),
        totals: { ...inv.totals, netTotal: String(-Number(inv.totals.netTotal)), taxTotal: String(-Number(inv.totals.taxTotal)), grossTotal: String(-Number(inv.totals.grossTotal)) },
      }
      storno.pdfFile = `invoices/2026/${storno.number}.pdf`
      sequence = { ...sequence, nextNumber: sequence.nextNumber + 1 }
      invoices.set(storno.id, storno)
      crm.stamp(`issued:${storno.id}`)
      inv.status = "cancelled"
      inv.cancelledById = storno.id
      return structuredClone(storno)
    },
    async invoicesOpenPdf(invoiceId) {
      track("invoicesOpenPdf", [invoiceId])
    },
    async invoicesComposeMail(invoiceId) {
      track("invoicesComposeMail", [invoiceId])
      const inv = get(invoiceId)
      if (!mailSettings.client) throw validation("client", "Kein Mailprogramm eingestellt")
      if (!inv.pdfFile) throw validation("pdfFile", "Nur gestellte Rechnungen können per Mail gesendet werden")
    },
    async mailClients() {
      return structuredClone(mailClients)
    },
    async mailAccounts(client) {
      track("mailAccounts", [client])
      return client === "fake-mail" ? structuredClone(mailAccounts) : []
    },
    async mailSettingsGet() {
      return { ...mailSettings }
    },
    async mailSettingsSave(m) {
      track("mailSettingsSave", [m])
      const client = m.client?.trim() || null
      mailSettings = { client, account: client ? m.account?.trim() || null : null, offerAccount: client ? m.offerAccount?.trim() || null : null }
      return { ...mailSettings }
    },
    async invoicesRevealXml(invoiceId) {
      track("invoicesRevealXml", [invoiceId])
    },
    async invoicesSavePdfAs(invoiceId) {
      track("invoicesSavePdfAs", [invoiceId])
      return `/home/test/Rechnung-${get(invoiceId).number}.pdf`
    },
    async articlesList() {
      return [...articles.values()].sort((a, b) => a.title.localeCompare(b.title))
    },
    async articlesCreate(input) {
      track("articlesCreate", [input])
      if (!input.title.trim())
        throw new ApiError({ code: "validation", message: "ungültig", issues: [{ field: "title", message: "Bezeichnung fehlt" }] })
      const { custom, ...fields } = input
      const a: Article = { ...fields, id: id(), createdAt: today, updatedAt: today }
      customStore.write("article", a.id, custom, true)
      articles.set(a.id, a)
      return structuredClone(a)
    },
    async articlesUpdate(articleId, input) {
      const { custom, ...fields } = input
      customStore.write("article", articleId, custom, true)
      const a = { ...articles.get(articleId)!, ...fields }
      articles.set(articleId, a)
      return structuredClone(a)
    },
    async articlesDelete(articleId) {
      articles.delete(articleId)
    },
    async projectsList(customerId, includeClosed) {
      return structuredClone(listProjects(customerId, includeClosed))
    },
    async projectsGet(projectId) {
      const p = projects.get(projectId)
      if (!p) throw notFound()
      return structuredClone(p)
    },
    async projectsCreate(input) {
      track("projectsCreate", [input])
      let number = input.number.trim()
      if (!number && settings.projectNumberFormat.trim()) {
        number = settings.projectNumberFormat.replace(/\{(N+)\}/, (_, n: string) => String(settings.nextProjectNumber).padStart(n.length, "0"))
        settings.nextProjectNumber += 1
      }
      const { custom, ...fields } = input
      const p = buildProject(id(), { ...fields, number }, today)
      customStore.write("project", p.id, custom, true)
      projects.set(p.id, p)
      return structuredClone(p)
    },
    async projectsUpdate(projectId, input) {
      track("projectsUpdate", [projectId, input])
      const current = projects.get(projectId)
      if (!current) throw notFound()
      const { custom, moveOffers, ...fields } = input
      if (current.customerId !== input.customerId) {
        const linked = [...offers.values()].filter((o) => o.projectId === projectId)
        const blocked = (reason: string) => validation("customerId", `Projekt hat ${reason} – Kunde kann nicht mehr geändert werden`)
        if (linked.some((o) => o.status === "accepted")) throw blocked("angenommene Angebote")
        if (linked.length && !moveOffers) throw blocked("Angebote")
        const name = displayName(await this.customersGet(input.customerId))
        for (const o of linked) Object.assign(o, { customerId: input.customerId, customerName: name, attentionId: null })
      }
      const p = buildProject(projectId, { ...fields, color: input.color || current.color }, current.createdAt, current)
      customStore.write("project", projectId, custom, true)
      projects.set(projectId, p)
      return structuredClone(p)
    },
    async projectsDelete(projectId) {
      projects.delete(projectId)
      crm.dropProjectLinks(projectId)
    },
    async projectsStats(projectId) {
      const p = projects.get(projectId)
      if (!p) throw notFound()
      return statsFor(p)
    },
    async projectsOverview(customerId, includeClosed) {
      const usage = (s: ProjectStats) => Math.max(Number(s.amountRatio ?? -1), Number(s.hoursRatio ?? -1))
      return listProjects(customerId, includeClosed)
        .map((project) => ({ project: structuredClone(project), stats: statsFor(project) }))
        .sort((a, b) => usage(b.stats) - usage(a.stats))
    },
    async timeList(projectId) {
      return mineEntries(projectId).sort((a, b) => b.date.localeCompare(a.date) || b.createdAt.localeCompare(a.createdAt)).map(withInvoice)
    },
    async timeCreate(input) {
      track("timeCreate", [input])
      const p = projects.get(input.projectId)
      if (!p) throw notFound()
      const articleId = input.articleId ?? p.rates[0]?.articleId ?? null
      const byQuantity = (p.rates.find((r) => r.articleId === articleId)?.unitCode ?? "HUR") !== "HUR"
      const quantity = byQuantity ? (input.quantity ?? null) : null
      if (byQuantity && !(Number(quantity) > 0)) throw entryError("Menge größer 0, höchstens 4 Nachkommastellen", "quantity")
      if (!byQuantity && (input.minutes < 1 || input.minutes > 1440)) throw entryError("Dauer zwischen 1 Minute und 24 Stunden", "minutes")
      const e: TimeEntry = {
        id: id(), projectId: p.id, date: input.date, minutes: byQuantity ? 0 : input.minutes, quantity, note: input.note.trim(), user: "",
        runningSince: null, invoiceId: null, invoiceNumber: null, articleId,
        serviceTitle: p.rates.find((r) => r.articleId === articleId)?.title ?? null,
        billable: input.billable && p.billable, createdAt: new Date(Date.now() + idCounter).toISOString(), updatedAt: today,
      }
      entries.set(e.id, e)
      return withInvoice(e)
    },
    async timeUpdate(entryId, input) {
      const e = editable(entryId)
      Object.assign(e, { date: input.date, minutes: input.minutes, quantity: input.quantity ?? null, note: input.note.trim(), billable: input.billable, articleId: input.articleId ?? e.articleId })
      return withInvoice(e)
    },
    async timeDelete(entryId) {
      editable(entryId)
      entries.delete(entryId)
    },
    async timeStart(projectId) {
      track("timeStart", [projectId])
      const p = projects.get(projectId)
      if (!p) throw notFound()
      stopTimer()
      const e: TimeEntry = {
        id: id(), projectId, date: today, minutes: 0, quantity: null, note: "", user: "", runningSince: new Date().toISOString(),
        invoiceId: null, invoiceNumber: null, articleId: p.rates[0]?.articleId ?? null, serviceTitle: p.rates[0]?.title ?? null,
        billable: p.billable, createdAt: new Date().toISOString(), updatedAt: today,
      }
      entries.set(e.id, e)
      return withInvoice(e)
    },
    async timeStop() {
      track("timeStop", [])
      const e = stopTimer()
      return e ? withInvoice(e) : null
    },
    async timeRunning() {
      const e = [...entries.values()].find((x) => x.runningSince)
      if (!e) return null
      const p = projects.get(e.projectId)!
      return { entry: withInvoice(e), projectName: p.name, projectColor: p.color }
    },
    async timeBill(input) {
      track("timeBill", [input])
      // Testdouble: Gruppierung je Leistung und Gruppierung wie billings-core, ohne alle Prüfungen.
      const p = projects.get(input.projectId)
      if (!p) throw notFound()
      const chosen = input.entryIds.map((x) => entries.get(x)!).sort((a, b) => a.date.localeCompare(b.date))
      if (chosen.some((e) => e.invoiceId)) throw entryError("Zeit ist bereits abgerechnet", "entryIds")
      if (!p.rates.length && !input.unitPrice) throw entryError("Stundensatz fehlt", "unitPrice")
      const describe = (e: TimeEntry) => `${e.date.split("-").reverse().join(".")}${e.note ? ` – ${e.note}` : ""}`
      const services = new Map<string | null, TimeEntry[]>()
      for (const e of chosen) {
        const key = p.rates.length ? (e.articleId ?? p.rates[0].articleId) : null
        services.set(key, [...(services.get(key) ?? []), e])
      }
      const lines = [...services].flatMap(([service, list]) => {
        const rate = p.rates.find((r) => r.articleId === service)
        const groups: [TimeEntry[], string][] =
          input.grouping === "single" ? [[list, list.map(describe).join("\n")]]
          : input.grouping === "perDay" ? [...new Set(list.map((e) => e.date))].map((d) => [list.filter((e) => e.date === d), d.split("-").reverse().join(".")])
          : list.map((e) => [[e], describe(e)])
        const over = input.overrides?.find((o) => (o.articleId ?? null) === (service ?? null))
        if (over?.quantity && groups.length !== 1) throw entryError("Eine feste Menge geht nur bei einer Position je Leistung – „Zusammenfassen“ wählen", "overrides")
        return groups.map(([g, description]) => {
          const byQuantity = g.some((e) => e.quantity !== null)
          return {
            articleId: service, title: rate?.title ?? input.title ?? "Stunden", description,
            quantity: over?.quantity ?? (byQuantity ? String(g.reduce((s, e) => s + Number(e.quantity ?? 0), 0)) : billedHours(g.map((e) => e.minutes), p.billingIncrementMinutes)),
            unitCode: over?.unitCode ?? (byQuantity ? (rate?.unitCode ?? "H87") : "HUR"),
            unitPrice: over?.unitPrice ?? rate?.effectiveRate ?? input.unitPrice!, taxRate: rate?.taxRate ?? input.taxRate ?? settings.taxRates[0],
            timeEntryIds: g.map((e) => e.id),
            offerLineId: null,
            quantityLocked: !!over?.quantity,
          }
        })
      })
      const draft = input.draftId ? get(input.draftId) : get((await api.invoicesCreateDraft(p.customerId)).id)
      const existing = draft.lines.map((l) => ({ articleId: l.articleId, title: l.title, description: l.description, quantity: l.quantity, unitCode: l.unitCode, unitPrice: l.unitPrice, taxRate: l.taxRate, timeEntryIds: l.timeEntryIds, offerLineId: l.offerLineId ?? null, quantityLocked: l.quantityLocked }))
      return api.invoicesUpdateDraft(draft.id, {
        customerId: draft.customerId, invoiceDate: draft.invoiceDate, serviceTime: draft.serviceTime, paymentDays: draft.paymentDays,
        buyerReference: draft.buyerReference, orderReference: draft.orderReference, introText: draft.introText, closingText: draft.closingText,
        paymentMethodIds: draft.paymentMethodIds, projectId: p.id, timeReport: draft.timeReport || input.timeReport,
        lines: [...existing, ...lines],
      })
    },
    async offersList(state, customerId, projectId) {
      return [...offers.values()]
        .map(offerView)
        .filter((o) => (!state || o.state === state) && (!customerId || o.customerId === customerId) && (!projectId || o.projectId === projectId))
        .map((o) => ({
          id: o.id, number: o.number, state: o.state, customerId: o.customerId, customerName: o.customerName, projectId: o.projectId,
          title: o.title, offerDate: o.offerDate, validUntil: o.validUntil, netTotal: o.totals.netTotal, grossTotal: o.totals.grossTotal,
        }))
    },
    async offersGet(offerId) {
      return offerView(offer(offerId))
    },
    async offersCreateDraft(customerId) {
      track("offersCreateDraft", [customerId])
      const c = customers.get(customerId)
      if (!c) throw notFound()
      const o: Offer = {
        id: id(), number: null, status: "draft", state: "draft", customerId, attentionId: null, customerName: displayName(c),
        projectId: null, projectName: null, offerDate: today, validUntil: addDays(today, settings.offerValidDays), title: "",
        introText: settings.offerIntroText, closingText: settings.offerClosingText, lines: [],
        totals: { lineNets: [], groups: [], netTotal: "0.00", taxTotal: "0.00", grossTotal: "0.00" }, paymentPlan: [], acceptedAt: null,
        invoiceIds: [], invoices: [], billing: [], billingMode: null, remainingNet: null, confirmations: [], createdAt: today, updatedAt: `${today}T00:00:00.${++idCounter}Z`,
      }
      offers.set(o.id, o)
      crm.stamp(`offerCreated:${o.id}`)
      return offerView(o)
    },
    async offersUpdateDraft(offerId, input) {
      track("offersUpdateDraft", [offerId, input])
      const o = offer(offerId)
      if (o.status !== "draft" && o.status !== "open") throw validation("status", "Angenommene oder abgelehnte Angebote können nicht mehr geändert werden")
      if (input.expectedUpdatedAt && input.expectedUpdatedAt !== o.updatedAt) throw validation("updatedAt", "Das Angebot wurde inzwischen geändert – bitte neu laden")
      const attentionId = settleRecipient(o, input.customerId, input.attentionId ?? null)
      const { expectedUpdatedAt: _, custom, ...rest } = input
      customStore.write("offer", o.id, custom, false)
      Object.assign(o, {
        ...rest,
        attentionId,
        projectName: input.projectId ? (projects.get(input.projectId)?.name ?? null) : null,
        lines: input.lines.map((l, i) => ({ ...l, id: o.lines[i]?.id ?? id(), position: i + 1, accepted: false, net: "0" })),
        updatedAt: `${today}T00:00:01.${++idCounter}Z`,
      })
      return offerView(o)
    },
    async offersDeleteDraft(offerId) {
      if (offer(offerId).status !== "draft") throw validation("status", "Nur Entwürfe können gelöscht werden")
      offers.delete(offerId)
    },
    async offersFinalize(offerId) {
      track("offersFinalize", [offerId])
      const o = offer(offerId)
      requireCustom("offer", o.id)
      if (!o.lines.some((l) => l.kind === "item" && !l.optional)) throw validation("lines", "Das Angebot braucht mindestens eine Position mit Preis")
      requireAddress(o.customerId)
      o.number = numbered(settings.offerNumberFormat, settings.nextOfferNumber++)
      o.status = "open"
      return offerView(o)
    },
    async offersAccept(offerId, acceptedOptional) {
      track("offersAccept", [offerId, acceptedOptional])
      const o = offer(offerId)
      requireCustom("offer", o.id)
      requireAddress(o.customerId)
      o.lines = o.lines.map((l) => ({ ...l, accepted: !l.optional || acceptedOptional.includes(l.id) }))
      o.status = "accepted"
      o.acceptedAt = today
      crm.stamp(`offerAccepted:${o.id}`)
      return offerView(o)
    },
    async offersReject(offerId) {
      offer(offerId).status = "rejected"
      crm.stamp(`offerRejected:${offerId}`)
      return offerView(offer(offerId))
    },
    async offersReopen(offerId) {
      const o = offer(offerId)
      if (o.status === "accepted" && (o.confirmations.length || invoicesOf(o.id).length))
        throw validation("status", "Angebot hat bereits eine Auftragsbestätigung oder Rechnung")
      o.status = "open"
      o.acceptedAt = null
      return offerView(o)
    },
    async offersDuplicate(offerId) {
      const src = offer(offerId)
      const copy = await api.offersCreateDraft(src.customerId)
      return api.offersUpdateDraft(copy.id, {
        customerId: src.customerId, projectId: src.projectId, offerDate: today, validUntil: copy.validUntil, title: src.title,
        introText: src.introText, closingText: src.closingText, paymentPlan: src.paymentPlan,
        lines: src.lines.map(({ kind, articleId, title, description, quantity, unitCode, unitPrice, taxRate, optional }) => ({ kind, articleId, title, description, quantity, unitCode, unitPrice, taxRate, optional })),
      })
    },
    async offersPreview() {
      return ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 595 842"><rect width="595" height="842" fill="#fff"/></svg>']
    },
    async offersComposeMail(offerId) {
      track("offersComposeMail", [offerId])
      const offer = await this.offersGet(offerId)
      if (!mailSettings.client) throw validation("client", "Kein Mailprogramm eingestellt")
      if (offer.status === "draft") throw validation("status", "Nur abgeschlossene Angebote können per Mail gesendet werden")
    },
    async offersSavePdfAs(offerId) {
      track("offersSavePdfAs", [offerId])
      return `/home/test/Angebot-${offer(offerId).number}.pdf`
    },
    async offersConfirm(offerId, input) {
      track("offersConfirm", [offerId, input])
      const o = offer(offerId)
      if (o.status !== "accepted") throw validation("status", "Nur angenommene Angebote können bestätigt werden")
      requireAddress(o.customerId)
      const ab: OrderConfirmation = {
        id: id(), offerId, number: numbered(settings.confirmationNumberFormat, settings.nextConfirmationNumber++), date: input.date,
        introText: input.introText.replace("{Nummer}", o.number ?? ""), closingText: input.closingText,
        pdfFile: "confirmations/ab.pdf", pdfSha256: "fake", createdAt: today,
      }
      confirmations.set(ab.id, ab)
      o.confirmations = [...o.confirmations, { id: ab.id, number: ab.number, date: ab.date }]
      return structuredClone(ab)
    },
    async offersConfirmations(offerId) {
      return [...confirmations.values()].filter((c) => c.offerId === offerId)
    },
    async confirmationsOpenPdf(confirmationId) {
      track("confirmationsOpenPdf", [confirmationId])
    },
    async offersCreateInvoice(offerId) {
      track("offersCreateInvoice", [offerId])
      const o = offerView(offer(offerId))
      if (o.status !== "accepted") throw validation("status", "Nur angenommene Angebote können abgerechnet werden")
      if (o.billingMode) throw validation("status", "Zu diesem Angebot gibt es bereits eine Rechnung")
      const lines = o.lines
        .filter((l) => l.kind === "item" && (!l.optional || l.accepted))
        .map((l) => offerInvoiceLine(l, l.quantity))
      return draftFromOffer(o, lines, "full")
    },
    async reportsRun(filter) {
      track("reportsRun", [filter])
      if (filter.from > filter.to) throw validation("to", "Ende liegt vor dem Anfang")
      return reportOf(filter)
    },
    async reportsSaveAs(filter, format, print) {
      track("reportsSaveAs", [filter, format, print])
      return `/tmp/Auswertung.${format}`
    },
    async offersBillPositions(offerId, quantities) {
      track("offersBillPositions", [offerId, quantities])
      const o = offerView(offer(offerId))
      if (o.status !== "accepted") throw validation("status", "Nur angenommene Angebote können abgerechnet werden")
      quantities.forEach((q, i) => {
        if (Number(q.quantity) < 0) throw validation(`quantities.${i}`, "Menge muss größer als 0 sein")
        if (!o.billing.some((b) => b.offerLineId === q.offerLineId)) throw validation(`quantities.${i}`, "Position gehört nicht zum Angebot")
      })
      const lines = o.lines.flatMap((l) =>
        quantities.filter((q) => q.offerLineId === l.id && Number(q.quantity) !== 0).map((q) => offerInvoiceLine(l, q.quantity)),
      )
      if (!lines.length) throw validation("quantities", "Mindestens eine Position mit Menge angeben")
      if (o.billingMode === "full") throw validation("status", "Das Angebot wird bereits als Ganzes abgerechnet")
      if (o.billingMode === "installments") throw validation("status", "Das Angebot wird bereits in Abschlägen abgerechnet")
      return draftFromOffer(o, lines, "positions")
    },
    async offersCreateInstallment(offerId, input) {
      track("offersCreateInstallment", [offerId, input])
      const o = offerView(offer(offerId))
      if (o.status !== "accepted") throw validation("status", "Nur angenommene Angebote können abgerechnet werden")
      if (o.billingMode === "full") throw validation("status", "Das Angebot wird bereits als Ganzes abgerechnet")
      if (o.billingMode === "positions") throw validation("status", "Das Angebot wird bereits nach Positionen abgerechnet")
      const fin = liveFinal(o.id)
      if (fin?.status === "draft") throw validation("status", "Erst den Entwurf der Schlussrechnung löschen")
      if (fin) throw validation("status", "Zu diesem Angebot gibt es bereits eine Schlussrechnung")
      const groups = new Map<string, number>()
      for (const l of o.lines.filter((l) => l.kind === "item" && (!l.optional || l.accepted)))
        groups.set(String(Number(l.taxRate)), (groups.get(String(Number(l.taxRate))) ?? 0) + Number(l.net))
      const base = [...groups.values()].reduce((s, v) => s + v, 0)
      let net: number
      let percent: number
      if (input.percent !== null && input.net === null) {
        percent = Number(input.percent)
        if (!(percent > 0 && percent <= 100)) throw validation("percent", "Zwischen 0 und 100 %")
        net = round2((base * percent) / 100)
      } else if (input.percent === null && input.net !== null) {
        net = round2(Number(input.net))
        if (!(net > 0)) throw validation("net", "Betrag muss größer als 0 sein")
        percent = round2((net / base) * 100)
      } else throw validation("percent", "Prozent oder Betrag angeben")
      const previous = invoicesOf(o.id).filter((i) => i.kind === "installment").map(refresh)
      const billedByRate = new Map<string, number>()
      for (const l of previous.flatMap((i) => i.lines)) billedByRate.set(String(Number(l.taxRate)), (billedByRate.get(String(Number(l.taxRate))) ?? 0) + Number(l.net))
      const billed = [...billedByRate.values()].reduce((s, v) => s + v, 0)
      const closing = input.percent !== null && Math.abs(billed + net - base) <= 0.01 * (previous.length + 1) + 1e-9
      if (!closing && billed + net > base + 1e-9)
        throw validation(input.percent !== null ? "percent" : "net", `Übersteigt den offenen Betrag von ${formatMoneyDe(base - billed)}`)
      const rates = [...groups.keys()].sort((a, b) => Number(b) - Number(a))
      const shares = new Map<string, number>()
      let rest = net
      for (const rate of rates.slice(1)) {
        const share = closing ? groups.get(rate)! - (billedByRate.get(rate) ?? 0) : round2((net * groups.get(rate)!) / base)
        shares.set(rate, share)
        rest -= share
      }
      if (rates.length) shares.set(rates[0], closing ? groups.get(rates[0])! - (billedByRate.get(rates[0]) ?? 0) : rest)
      const label = input.label.trim()
      const n = previous.length + 1
      const title = `Abschlag ${n}${label && label !== "Abschlag" ? ` – ${label}` : ""} gemäß Angebot ${o.number} (${String(percent).replace(".", ",")} %)`
      const lines: LineInput[] = rates.map((rate) => ({
        articleId: null, title, description: "", quantity: "1", unitCode: "C62", unitPrice: fix(shares.get(rate)!), taxRate: rate,
        timeEntryIds: [], offerLineId: null,
      }))
      return draftFromOffer(o, lines, "installments", "installment", {
        introText: `Abschlag zu Angebot ${o.number}; die Endabrechnung erfolgt mit der Schlussrechnung.`,
        serviceTime: input.serviceTime,
      })
    },
    async offersCreateFinalInvoice(offerId) {
      track("offersCreateFinalInvoice", [offerId])
      const o = offerView(offer(offerId))
      if (o.status !== "accepted") throw validation("status", "Nur angenommene Angebote können abgerechnet werden")
      const live = invoicesOf(o.id)
      if (live.some((i) => i.kind === "final")) throw validation("status", "Zu diesem Angebot gibt es bereits eine Schlussrechnung")
      if (!live.some((i) => i.kind === "installment")) throw validation("status", "Ohne Abschläge bitte „Rechnung erstellen“ verwenden")
      checkInstallmentsSettled(o.id)
      const lines = o.lines.filter((l) => l.kind === "item" && (!l.optional || l.accepted)).map((l) => offerInvoiceLine(l, l.quantity))
      return draftFromOffer(o, lines, "installments", "final")
    },
    async invoicesSetProject(invoiceId, projectId) {
      track("invoicesSetProject", [invoiceId, projectId])
      const inv = get(invoiceId)
      for (const target of [inv.id, inv.cancelsId, inv.cancelledById]) {
        const t = target ? invoices.get(target) : undefined
        if (t) t.projectId = projectId
      }
      return refresh(inv)
    },
  }
  const recurring = createRecurringStore({
    id, today, customers, deleted, generated, track, notFound, validation,
    api: () => api as BillingsApi,
  })
  return Object.assign(api, customStore.api, crm.api, recurring.api, {
    calls,
    setContact: (c: Contact) => void contactStore.set(c.reference.externalId, c),
    removeContact: (externalId: string) => void contactStore.delete(externalId),
  })
}
