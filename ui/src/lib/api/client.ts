import { getContext, setContext } from "svelte"
import type { AddressBookInfo } from "./generated/AddressBookInfo"
import type { ContactAccount } from "./generated/ContactAccount"
import type { ContactAccountInput } from "./generated/ContactAccountInput"
import type { ContactsIntegration } from "./generated/ContactsIntegration"
import type { CustomerMatch } from "./generated/CustomerMatch"
import type { SwitchReport } from "./generated/SwitchReport"
import type { Article } from "./generated/Article"
import type { ArticleInput } from "./generated/ArticleInput"
import type { Availability } from "./generated/Availability"
import type { Contact } from "./generated/Contact"
import type { ContactChange } from "./generated/ContactChange"
import type { ContactSourceInfo } from "./generated/ContactSourceInfo"
import type { ContactSummary } from "./generated/ContactSummary"
import type { CustomerExtras } from "./generated/CustomerExtras"
import type { FieldDecision } from "./generated/FieldDecision"
import type { LinkChoice } from "./generated/LinkChoice"
import type { LinkInfo } from "./generated/LinkInfo"
import type { Customer } from "./generated/Customer"
import type { CustomerInput } from "./generated/CustomerInput"
import type { Recurring } from "./generated/Recurring"
import type { RecurringInput } from "./generated/RecurringInput"
import type { CompanyLinkInput } from "./generated/CompanyLinkInput"
import type { CustomerFilter } from "./generated/CustomerFilter"
import type { DraftInput } from "./generated/DraftInput"
import type { ErrorPayload } from "./generated/ErrorPayload"
import type { Invoice } from "./generated/Invoice"
import type { IbanCheck } from "./generated/IbanCheck"
import type { InvoiceStatus } from "./generated/InvoiceStatus"
import type { InvoiceSummary } from "./generated/InvoiceSummary"
import type { IssueCheck } from "./generated/IssueCheck"
import type { NumberSequence } from "./generated/NumberSequence"
import type { Project } from "./generated/Project"
import type { ProjectInput } from "./generated/ProjectInput"
import type { ProjectOverview } from "./generated/ProjectOverview"
import type { ProjectStats } from "./generated/ProjectStats"
import type { BillHoursInput } from "./generated/BillHoursInput"
import type { RunningTimer } from "./generated/RunningTimer"
import type { TimeEntry } from "./generated/TimeEntry"
import type { TimeEntryInput } from "./generated/TimeEntryInput"
import type { Offer } from "./generated/Offer"
import type { OfferInput } from "./generated/OfferInput"
import type { OfferState } from "./generated/OfferState"
import type { OfferSummary } from "./generated/OfferSummary"
import type { Report } from "./generated/Report"
import type { ReportFilter } from "./generated/ReportFilter"
import type { ReportFormat } from "./generated/ReportFormat"
import type { ReportPrintOptions } from "./generated/ReportPrintOptions"
import type { PositionQuantity } from "./generated/PositionQuantity"
import type { InstallmentInput } from "./generated/InstallmentInput"
import type { OrderConfirmation } from "./generated/OrderConfirmation"
import type { OrderConfirmationInput } from "./generated/OrderConfirmationInput"
import type { InvoiceDesign } from "./generated/InvoiceDesign"
import type { LetterheadSlot } from "./generated/LetterheadSlot"
import type { MailAccount } from "./generated/MailAccount"
import type { MailClientInfo } from "./generated/MailClientInfo"
import type { MailSettings } from "./generated/MailSettings"
import type { Settings } from "./generated/Settings"
import type { ValidationIssue } from "./generated/ValidationIssue"
import type { CustomField } from "./generated/CustomField"
import type { CustomModel } from "./generated/CustomModel"
import type { CustomValue } from "./generated/CustomValue"
import type { FieldFilter } from "./generated/FieldFilter"
import type { FieldInput } from "./generated/FieldInput"
import type { FieldPatch } from "./generated/FieldPatch"
import type { FieldType } from "./generated/FieldType"
import type { FieldUsage } from "./generated/FieldUsage"
import type { ListView } from "./generated/ListView"
import type { Revision } from "./generated/Revision"
import type { SystemField } from "./generated/SystemField"
import type { TypeChangePreview } from "./generated/TypeChangePreview"
import type { Change } from "./generated/Change"
import type { CrmColor } from "./generated/CrmColor"
import type { CrmModel } from "./generated/CrmModel"
import type { CrmStatus } from "./generated/CrmStatus"
import type { ListFilter } from "./generated/ListFilter"
import type { Activity } from "./generated/Activity"
import type { ActivityCounts } from "./generated/ActivityCounts"
import type { DueReminders } from "./generated/DueReminders"
import type { ActivityFilter } from "./generated/ActivityFilter"
import type { ActivityInput } from "./generated/ActivityInput"
import type { ActivityLink } from "./generated/ActivityLink"
import type { ActivityType } from "./generated/ActivityType"
import type { ActivityTypeInput } from "./generated/ActivityTypeInput"
import type { CustomerSummary } from "./generated/CustomerSummary"
import type { SavedView } from "./generated/SavedView"
import type { SavedViewInput } from "./generated/SavedViewInput"
import type { Tag } from "./generated/Tag"
import type { TimelinePage } from "./generated/TimelinePage"

/** Werte eigener Felder, nach Feld-ID. */
export type CustomValues = { [fieldId: string]: CustomValue }

export interface BillingsApi {
  appVersion(): Promise<string>
  appUpdateAllowed(): Promise<boolean>
  appOpenDataDir(): Promise<void>
  paymentCheckIban(iban: string): Promise<IbanCheck>
  settingsGet(): Promise<Settings>
  settingsSave(settings: Settings): Promise<Settings>
  settingsSetLogo(path: string): Promise<Settings>
  pickLogoFile(): Promise<string | null>
  settingsClearLogo(): Promise<Settings>
  designPreview(design: InvoiceDesign): Promise<string[]>
  designSetLetterhead(slot: LetterheadSlot, path: string): Promise<Settings>
  designClearLetterhead(slot: LetterheadSlot): Promise<Settings>
  pickLetterheadFile(): Promise<string | null>
  sequenceGet(): Promise<NumberSequence>
  sequenceSetNext(next: number): Promise<NumberSequence>
  customersList(query?: string): Promise<Customer[]>
  customersListFiltered(filter: CustomerFilter): Promise<Customer[]>
  /** Nicht gelöschte Personen einer Firma, mit Position, E-Mail und Telefon bei dieser Firma. */
  customersContactsOf(companyId: string): Promise<Customer[]>
  /** Ordnet einen Kontakt zusätzlich einer Firma zu; seine erste wird die Hauptfirma. */
  customersAddCompany(id: string, companyId: string): Promise<Customer>
  /** Angaben eines Kontakts bei einer weiteren Firma. */
  customersUpdateCompanyLink(id: string, companyId: string, input: CompanyLinkInput): Promise<Customer>
  /** Löst einen Kontakt von einer Firma; bei der Hauptfirma rückt die nächste weitere nach. */
  customersRemoveCompany(id: string, companyId: string): Promise<Customer>
  customersGet(id: string): Promise<Customer>
  customersCreate(input: CustomerInput): Promise<Customer>
  customersUpdate(id: string, input: CustomerInput): Promise<Customer>
  customersDelete(id: string): Promise<void>
  contactsSources(): Promise<ContactSourceInfo[]>
  contactsRequestAccess(source: string): Promise<Availability>
  contactsSearch(source: string, query: string): Promise<ContactSummary[]>
  contactsGet(source: string, externalId: string): Promise<Contact>
  contactsCreateCustomer(source: string, externalId: string, choice: LinkChoice, extra: CustomerExtras): Promise<Customer>
  contactsLink(customerId: string, source: string, externalId: string, choice: LinkChoice): Promise<Customer>
  contactsUnlink(customerId: string): Promise<void>
  contactsLinkOf(customerId: string): Promise<LinkInfo | null>
  /** Zahl der Kunden, die mit `source` verknüpft sind (gelöschte zählen nicht). */
  contactsCountLinks(source: string): Promise<number>
  contactsCheck(source: string): Promise<ContactChange[]>
  contactsResolve(customerId: string, source: string, decisions: FieldDecision[]): Promise<Customer>
  contactsOpen(source: string, externalId: string): Promise<void>
  integrationsContactsGet(): Promise<ContactsIntegration>
  integrationsCarddavTest(input: ContactAccountInput, password: string | null): Promise<AddressBookInfo[]>
  integrationsCarddavSave(input: ContactAccountInput, password: string | null): Promise<ContactAccount>
  integrationsCarddavRemove(): Promise<void>
  integrationsOpenAppleAccount(): Promise<void>
  contactsSwitchSource(to: string | null): Promise<SwitchReport>
  /** Vorhandene Firma mit dem Namen der Organisation (Groß-/Kleinschreibung egal). */
  contactsSuggestCompany(organization: string): Promise<Customer | null>
  contactsMatches(externalId: string, choice: LinkChoice): Promise<CustomerMatch[]>
  contactsLinkKeeping(customerId: string, externalId: string, choice: LinkChoice): Promise<Customer>
  invoicesList(status?: InvoiceStatus): Promise<InvoiceSummary[]>
  invoicesGet(id: string): Promise<Invoice>
  invoicesCreateDraft(customerId: string): Promise<Invoice>
  invoicesUpdateDraft(id: string, input: DraftInput): Promise<Invoice>
  invoicesDeleteDraft(id: string): Promise<void>
  invoicesDuplicate(id: string): Promise<Invoice>
  invoicesPreview(id: string): Promise<string[]>
  invoicesIssueCheck(id: string): Promise<IssueCheck>
  invoicesIssue(id: string): Promise<Invoice>
  invoicesMarkPaid(id: string, paidOn: string): Promise<Invoice>
  invoicesMarkUnpaid(id: string): Promise<Invoice>
  invoicesCancel(id: string): Promise<Invoice>
  invoicesOpenPdf(id: string): Promise<void>
  /** Bereitet die Rechnungsmail mit PDF im eingestellten Mailprogramm vor (sendet nicht). */
  invoicesComposeMail(id: string): Promise<void>
  recurringList(): Promise<Recurring[]>
  recurringGet(id: string): Promise<Recurring>
  recurringCreate(input: RecurringInput): Promise<Recurring>
  recurringUpdate(id: string, input: RecurringInput): Promise<Recurring>
  /** Erzeugte Rechnungen bleiben erhalten. */
  recurringDelete(id: string): Promise<void>
  /** Vorbelegung aus einer Rechnung, noch nicht gespeichert. */
  recurringFromInvoice(invoiceId: string): Promise<RecurringInput>
  /** Legt fällige Entwürfe an und gibt deren Zahl zurück. */
  recurringGenerate(): Promise<number>
  mailClients(): Promise<MailClientInfo[]>
  mailAccounts(client: string): Promise<MailAccount[]>
  mailSettingsGet(): Promise<MailSettings>
  mailSettingsSave(settings: MailSettings): Promise<MailSettings>
  invoicesRevealXml(id: string): Promise<void>
  invoicesSavePdfAs(id: string): Promise<string | null>
  articlesList(): Promise<Article[]>
  articlesCreate(input: ArticleInput): Promise<Article>
  articlesUpdate(id: string, input: ArticleInput): Promise<Article>
  articlesDelete(id: string): Promise<void>
  projectsList(customerId?: string, includeClosed?: boolean): Promise<Project[]>
  projectsGet(id: string): Promise<Project>
  projectsCreate(input: ProjectInput): Promise<Project>
  projectsUpdate(id: string, input: ProjectInput): Promise<Project>
  projectsDelete(id: string): Promise<void>
  projectsStats(id: string): Promise<ProjectStats>
  projectsOverview(customerId?: string, includeClosed?: boolean): Promise<ProjectOverview[]>
  invoicesSetProject(id: string, projectId: string | null): Promise<Invoice>
  timeList(projectId: string): Promise<TimeEntry[]>
  timeCreate(input: TimeEntryInput): Promise<TimeEntry>
  timeUpdate(id: string, input: TimeEntryInput): Promise<TimeEntry>
  timeDelete(id: string): Promise<void>
  timeStart(projectId: string): Promise<TimeEntry>
  timeStop(): Promise<TimeEntry | null>
  timeRunning(): Promise<RunningTimer | null>
  timeBill(input: BillHoursInput): Promise<Invoice>
  offersList(state?: OfferState, customerId?: string, projectId?: string): Promise<OfferSummary[]>
  offersGet(id: string): Promise<Offer>
  offersCreateDraft(customerId: string): Promise<Offer>
  offersUpdateDraft(id: string, input: OfferInput): Promise<Offer>
  offersDeleteDraft(id: string): Promise<void>
  offersFinalize(id: string): Promise<Offer>
  offersAccept(id: string, acceptedOptional: string[]): Promise<Offer>
  offersReject(id: string): Promise<Offer>
  offersReopen(id: string): Promise<Offer>
  offersDuplicate(id: string): Promise<Offer>
  offersPreview(id: string): Promise<string[]>
  offersSavePdfAs(id: string): Promise<string | null>
  /** Bereitet die Angebotsmail mit PDF im eingestellten Mailprogramm vor (sendet nicht). */
  offersComposeMail(id: string): Promise<void>
  offersConfirm(id: string, input: OrderConfirmationInput): Promise<OrderConfirmation>
  offersConfirmations(id: string): Promise<OrderConfirmation[]>
  confirmationsOpenPdf(id: string): Promise<void>
  offersCreateInvoice(id: string): Promise<Invoice>
  offersBillPositions(id: string, quantities: PositionQuantity[]): Promise<Invoice>
  reportsRun(filter: ReportFilter): Promise<Report>
  /** Fragt den Speicherort ab und schreibt CSV, JSON oder PDF; null, wenn abgebrochen. */
  reportsSaveAs(filter: ReportFilter, format: ReportFormat, print: ReportPrintOptions): Promise<string | null>
  offersCreateInstallment(id: string, input: InstallmentInput): Promise<Invoice>
  offersCreateFinalInvoice(id: string): Promise<Invoice>
  customFields(model: CustomModel): Promise<CustomField[]>
  customSystemFields(model: CustomModel): Promise<SystemField[]>
  customFieldCreate(model: CustomModel, input: FieldInput): Promise<CustomField>
  customFieldUpdate(id: string, patch: FieldPatch): Promise<CustomField>
  customFieldsReorder(model: CustomModel, ids: string[]): Promise<void>
  customFieldArchive(id: string): Promise<CustomField>
  customFieldRestore(id: string): Promise<CustomField>
  customFieldUsage(id: string): Promise<FieldUsage>
  /** Endgültig löschen (nur archivierte Felder); legt vorher eine Sicherung an. */
  customFieldDelete(id: string): Promise<Revision>
  customFieldTypePreview(id: string, to: FieldType): Promise<TypeChangePreview>
  customFieldChangeType(id: string, to: FieldType): Promise<CustomField>
  /** Änderungsverlauf der Felder, neueste zuerst. */
  customRevisions(): Promise<Revision[]>
  customRevisionUndo(nr: number): Promise<Revision>
  customValues(model: CustomModel, recordId: string): Promise<CustomValues>
  customValuesAll(model: CustomModel): Promise<Record<string, CustomValues>>
  customFilter(model: CustomModel, filters: FieldFilter[]): Promise<string[]>
  listViewGet(list: string): Promise<ListView | null>
  listViewSave(list: string, view: ListView): Promise<void>
  /** Status eines Modells (auch archivierte), nach Position. */
  crmStatuses(model: CrmModel): Promise<CrmStatus[]>
  crmStatusCreate(model: CrmModel, label: string, color: CrmColor): Promise<CrmStatus>
  crmStatusUpdate(id: string, label: string, color: CrmColor): Promise<CrmStatus>
  /** `ids` muss genau die Status des Modells enthalten. */
  crmStatusesReorder(model: CrmModel, ids: string[]): Promise<void>
  crmStatusArchive(id: string): Promise<CrmStatus>
  crmStatusUnarchive(id: string): Promise<CrmStatus>
  /** Nur ungenutzte Status; sonst Fehler mit Meldung des Core. */
  crmStatusDelete(id: string): Promise<void>
  /** Status „Nach erster Rechnung“; `null` = Automatik aus. */
  crmStatusAfterFirstInvoice(model: CrmModel): Promise<string | null>
  crmStatusSetAfterFirstInvoice(model: CrmModel, statusId: string | null): Promise<void>
  /** Alle Tags (auch archivierte), nach Beschriftung. */
  tagsList(): Promise<Tag[]>
  tagCreate(label: string, color: CrmColor): Promise<Tag>
  tagUpdate(id: string, label: string, color: CrmColor): Promise<Tag>
  tagArchive(id: string): Promise<Tag>
  tagUnarchive(id: string): Promise<Tag>
  /** Ersetzt die Tags einer Firma oder eines Kontakts. */
  customersSetTags(customerId: string, tagIds: string[]): Promise<Customer>
  /** Setzt nur den Status einer Firma oder eines Kontakts (übrige Felder bleiben). */
  customersSetStatus(customerId: string, statusId: string): Promise<Customer>
  /** Änderungsprotokoll, neueste zuerst. */
  customersChanges(customerId: string): Promise<Change[]>
  /**
   * Ändert genau ein Feld (Inline-Bearbeitung): Systemfeld wie `companyName`, `email`,
   * `paymentDays`, `taxMode`, `status`, `companyId`; `address` mit `{ street, postalCode, city,
   * country }` (fehlende Teile bleiben); `custom.<Feld-ID>` mit einem `CustomValue` oder `null`.
   * Fehler stehen am Schlüssel; vom Adressbuch geführte Felder werden abgelehnt.
   */
  customersUpdateField(id: string, key: string, value: unknown): Promise<Customer>
  /** Kennzahlen der Detailseite (Firma inkl. Kontakte als Empfänger). */
  customersSummary(id: string): Promise<CustomerSummary>
  /** Offene aufsteigend nach Fälligkeit, erledigte absteigend nach Erledigt-Zeitpunkt; „jetzt“ = lokale Zeit. */
  activitiesList(filter: ActivityFilter): Promise<Activity[]>
  activitiesGet(id: string): Promise<Activity>
  activitiesCreate(input: ActivityInput): Promise<Activity>
  activitiesUpdate(id: string, input: ActivityInput): Promise<Activity>
  /** Abhaken (Zeitpunkt jetzt, ein bestehender bleibt) oder wieder öffnen. */
  activitiesSetDone(id: string, done: boolean): Promise<Activity>
  /** `dueDate` YYYY-MM-DD, `dueTime` HH:MM oder `null` (ganztägig); setzt die Erinnerung zurück. */
  activitiesReschedule(id: string, dueDate: string, dueTime: string | null): Promise<Activity>
  activitiesDelete(id: string): Promise<void>
  /** Überfällige und heute fällige offene Aktivitäten (für das Badge). */
  activitiesCounts(): Promise<ActivityCounts>
  /** Offene Aktivitäten, deren Erinnerung jetzt fällig ist und noch nicht gezeigt wurde. */
  /** Fällige Erinnerungen der letzten 24 h; ältere markiert der Core still und zählt sie. */
  activitiesDueReminders(): Promise<DueReminders>
  activitiesMarkReminded(id: string): Promise<void>
  /** Offene Aktivitäten einer Firma (inkl. Kontakte), eines Kontakts oder Projekts, überfällige zuerst. */
  activitiesFocus(entity: ActivityLink): Promise<Activity[]>
  /** Alle Typen (auch archivierte) in ihrer Reihenfolge. */
  activityTypesList(): Promise<ActivityType[]>
  activityTypeCreate(input: ActivityTypeInput): Promise<ActivityType>
  activityTypeUpdate(id: string, input: ActivityTypeInput): Promise<ActivityType>
  /** `ids` muss genau alle Typen enthalten. */
  activityTypesReorder(ids: string[]): Promise<void>
  activityTypeArchive(id: string): Promise<ActivityType>
  activityTypeRestore(id: string): Promise<ActivityType>
  /** Nur unbenutzte Typen; sonst Fehler mit Meldung des Core. */
  activityTypeDelete(id: string): Promise<void>
  /** Desktop-Benachrichtigung (Erinnerungen). */
  notificationShow(title: string, body: string): Promise<void>
  /** Zeitleiste, neueste zuerst; `cursor` = `nextCursor` der vorigen Seite, `limit` Vorgabe 50. */
  timelineForCustomer(customerId: string, includeContacts: boolean, limit?: number, cursor?: string | null): Promise<TimelinePage>
  /** Gespeicherte Ansichten einer Liste (ohne Standardansicht). */
  savedViews(list: string): Promise<SavedView[]>
  /** `id = null` legt an, sonst ersetzen. */
  savedViewSave(id: string | null, input: SavedViewInput): Promise<SavedView>
  savedViewRename(id: string, name: string): Promise<SavedView>
  savedViewDelete(id: string): Promise<void>
  /** IDs der Datensätze, die alle Filter (Felder, Status, Tags) erfüllen. */
  customListFilter(model: CustomModel, filters: ListFilter[]): Promise<string[]>
}

export class ApiError extends Error {
  code: string
  issues: ValidationIssue[]

  constructor(payload: ErrorPayload) {
    super(payload.message)
    this.code = payload.code
    this.issues = payload.issues
  }

  issueFor(field: string): string | undefined {
    return this.issues.find((i) => i.field === field)?.message
  }
}

export function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e
  if (e && typeof e === "object" && "code" in e && "message" in e) {
    const p = e as Partial<ErrorPayload>
    return new ApiError({ code: String(p.code), message: String(p.message), issues: p.issues ?? [] })
  }
  return new ApiError({ code: "unknown", message: String(e), issues: [] })
}

const key = Symbol("billings-api")

export function setApi(api: BillingsApi) {
  setContext(key, api)
}

export function useApi(): BillingsApi {
  return getContext<BillingsApi>(key)
}
