import { invoke } from "@tauri-apps/api/core"
import { open, save } from "@tauri-apps/plugin-dialog"
import { type BillingsApi, toApiError } from "./client"

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args)
  } catch (e) {
    throw toApiError(e)
  }
}

export function createTauriApi(): BillingsApi {
  return {
    appVersion: () => call("app_version"),
    appUpdateAllowed: () => call("app_update_allowed"),
    appOpenDataDir: () => call("app_open_data_dir"),
    paymentCheckIban: (iban) => call("payment_check_iban", { iban }),
    settingsGet: () => call("settings_get"),
    recurringList: () => call("recurring_list"),
    recurringGet: (id) => call("recurring_get", { id }),
    recurringCreate: (input) => call("recurring_create", { input }),
    recurringUpdate: (id, input) => call("recurring_update", { id, input }),
    recurringDelete: (id) => call("recurring_delete", { id }),
    recurringFromInvoice: (invoiceId) => call("recurring_from_invoice", { invoiceId }),
    recurringGenerate: () => call("recurring_generate"),
    settingsSave: (settings) => call("settings_save", { settings }),
    settingsSetLogo: (path) => call("settings_set_logo", { path }),
    pickLogoFile: async () => {
      const path = await open({ multiple: false, filters: [{ name: "Logo", extensions: ["png", "jpg", "jpeg", "svg"] }] })
      return typeof path === "string" ? path : null
    },
    settingsClearLogo: () => call("settings_clear_logo"),
    designPreview: (design) => call("design_preview", { design }),
    designSetLetterhead: (slot, path) => call("design_set_letterhead", { slot, path }),
    designClearLetterhead: (slot) => call("design_clear_letterhead", { slot }),
    pickLetterheadFile: async () => {
      const path = await open({ multiple: false, filters: [{ name: "Briefpapier", extensions: ["pdf", "png", "jpg", "jpeg"] }] })
      return typeof path === "string" ? path : null
    },
    sequenceGet: () => call("sequence_get"),
    sequenceSetNext: (next) => call("sequence_set_next", { next }),
    customersList: (query) => call("customers_list", { query: query ?? null }),
    customersListFiltered: (filter) => call("customers_list_filtered", { filter }),
    customersContactsOf: (companyId) => call("customers_contacts_of", { companyId }),
    customersAddCompany: (id, companyId) => call("customers_add_company", { id, companyId }),
    customersUpdateCompanyLink: (id, companyId, input) => call("customers_update_company_link", { id, companyId, input }),
    customersRemoveCompany: (id, companyId) => call("customers_remove_company", { id, companyId }),
    customersGet: (id) => call("customers_get", { id }),
    customersCreate: (input) => call("customers_create", { input }),
    customersUpdate: (id, input) => call("customers_update", { id, input }),
    customersDelete: (id) => call("customers_delete", { id }),
    contactsSources: () => call("contacts_sources"),
    contactsRequestAccess: (source) => call("contacts_request_access", { source }),
    contactsSearch: (source, query) => call("contacts_search", { source, query }),
    contactsGet: (source, externalId) => call("contacts_get", { source, externalId }),
    contactsCreateCustomer: (source, externalId, choice, extra) =>
      call("contacts_create_customer", { source, externalId, choice, extra }),
    contactsLink: (customerId, source, externalId, choice) =>
      call("contacts_link", { customerId, source, externalId, choice }),
    contactsUnlink: (customerId) => call("contacts_unlink", { customerId }),
    contactsLinkOf: (customerId) => call("contacts_link_of", { customerId }),
    contactsCountLinks: (source) => call("contacts_count_links", { source }),
    contactsCheck: (source) => call("contacts_check", { source }),
    contactsResolve: (customerId, source, decisions) => call("contacts_resolve", { customerId, source, decisions }),
    contactsOpen: (source, externalId) => call("contacts_open", { source, externalId }),
    integrationsContactsGet: () => call("integrations_contacts_get"),
    integrationsCarddavTest: (input, password) => call("integrations_carddav_test", { input, password }),
    integrationsCarddavSave: (input, password) => call("integrations_carddav_save", { input, password }),
    integrationsCarddavRemove: () => call("integrations_carddav_remove"),
    integrationsOpenAppleAccount: () => call("integrations_open_apple_account"),
    contactsSwitchSource: (to) => call("contacts_switch_source", { to }),
    contactsSuggestCompany: (organization) => call("contacts_suggest_company", { organization }),
    contactsMatches: (externalId, choice) => call("contacts_matches", { externalId, choice }),
    contactsLinkKeeping: (customerId, externalId, choice) =>
      call("contacts_link_keeping", { customerId, externalId, choice }),
    invoicesList: (status) => call("invoices_list", { status: status ?? null }),
    invoicesGet: (id) => call("invoices_get", { id }),
    invoicesCreateDraft: (customerId) => call("invoices_create_draft", { customerId }),
    invoicesUpdateDraft: (id, input) => call("invoices_update_draft", { id, input }),
    invoicesDeleteDraft: (id) => call("invoices_delete_draft", { id }),
    invoicesDuplicate: (id) => call("invoices_duplicate", { id }),
    invoicesPreview: (id) => call("invoices_preview", { id }),
    invoicesIssueCheck: (id) => call("invoices_issue_check", { id }),
    invoicesIssue: (id) => call("invoices_issue", { id }),
    invoicesMarkPaid: (id, paidOn) => call("invoices_mark_paid", { id, paidOn }),
    invoicesMarkUnpaid: (id) => call("invoices_mark_unpaid", { id }),
    invoicesCancel: (id) => call("invoices_cancel", { id }),
    invoicesOpenPdf: (id) => call("invoices_open_pdf", { id }),
    invoicesComposeMail: (id) => call("invoices_compose_mail", { id }),
    mailClients: () => call("mail_clients"),
    mailAccounts: (client) => call("mail_accounts", { client }),
    mailSettingsGet: () => call("mail_settings_get"),
    mailSettingsSave: (settings) => call("mail_settings_save", { settings }),
    invoicesRevealXml: (id) => call("invoices_reveal_xml", { id }),
    invoicesSavePdfAs: async (id) => {
      const defaultPath = await call<string>("invoices_pdf_file_name", { id })
      const target = await save({ defaultPath, filters: [{ name: "PDF", extensions: ["pdf"] }] })
      if (!target) return null
      await call("invoices_export_pdf", { id, target })
      return target
    },
    articlesList: () => call("articles_list"),
    articlesCreate: (input) => call("articles_create", { input }),
    articlesUpdate: (id, input) => call("articles_update", { id, input }),
    articlesDelete: (id) => call("articles_delete", { id }),
    projectsList: (customerId, includeClosed = false) =>
      call("projects_list", { customerId: customerId ?? null, includeClosed }),
    projectsGet: (id) => call("projects_get", { id }),
    projectsCreate: (input) => call("projects_create", { input }),
    projectsUpdate: (id, input) => call("projects_update", { id, input }),
    projectsDelete: (id) => call("projects_delete", { id }),
    projectsStats: (id) => call("projects_stats", { id }),
    projectsOverview: (customerId, includeClosed = false) =>
      call("projects_overview", { customerId: customerId ?? null, includeClosed }),
    invoicesSetProject: (id, projectId) => call("invoices_set_project", { id, projectId }),
    timeList: (projectId) => call("time_list", { projectId }),
    timeCreate: (input) => call("time_create", { input }),
    timeUpdate: (id, input) => call("time_update", { id, input }),
    timeDelete: (id) => call("time_delete", { id }),
    timeStart: (projectId) => call("time_start", { projectId }),
    timeStop: () => call("time_stop"),
    timeRunning: () => call("time_running"),
    timeBill: (input) => call("time_bill", { input }),
    offersList: (state, customerId, projectId) =>
      call("offers_list", { state: state ?? null, customerId: customerId ?? null, projectId: projectId ?? null }),
    offersGet: (id) => call("offers_get", { id }),
    offersCreateDraft: (customerId) => call("offers_create_draft", { customerId }),
    offersUpdateDraft: (id, input) => call("offers_update_draft", { id, input }),
    offersDeleteDraft: (id) => call("offers_delete_draft", { id }),
    offersFinalize: (id) => call("offers_finalize", { id }),
    offersAccept: (id, acceptedOptional) => call("offers_accept", { id, acceptedOptional }),
    offersReject: (id) => call("offers_reject", { id }),
    offersReopen: (id) => call("offers_reopen", { id }),
    offersDuplicate: (id) => call("offers_duplicate", { id }),
    offersPreview: (id) => call("offers_preview", { id }),
    offersComposeMail: (id) => call("offers_compose_mail", { id }),
    offersSavePdfAs: async (id) => {
      const defaultPath = await call<string>("offers_pdf_file_name", { id })
      const target = await save({ defaultPath, filters: [{ name: "PDF", extensions: ["pdf"] }] })
      if (!target) return null
      await call("offers_export_pdf", { id, target })
      return target
    },
    offersConfirm: (id, input) => call("offers_confirm", { id, input }),
    offersConfirmations: (id) => call("offers_confirmations", { id }),
    confirmationsOpenPdf: (id) => call("confirmations_open_pdf", { id }),
    offersCreateInvoice: (id) => call("offers_create_invoice", { id }),
    offersBillPositions: (id, quantities) => call("offers_bill_positions", { id, quantities }),
    reportsRun: (filter) => call("reports_run", { filter }),
    reportsSaveAs: async (filter, format, print) => {
      const defaultPath = await call<string>("reports_file_name", { filter, format })
      const name = format === "pdf" ? "PDF" : format === "csv" ? "CSV" : "JSON"
      const target = await save({ defaultPath, filters: [{ name, extensions: [format] }] })
      if (!target) return null
      await call("reports_export", { filter, format, print, target })
      return target
    },
    offersCreateInstallment: (id, input) => call("offers_create_installment", { id, input }),
    offersCreateFinalInvoice: (id) => call("offers_create_final_invoice", { id }),
    customFields: (model) => call("custom_fields_list", { model }),
    customSystemFields: (model) => call("custom_system_fields", { model }),
    customFieldCreate: (model, input) => call("custom_field_create", { model, input }),
    customFieldUpdate: (id, patch) => call("custom_field_update", { id, patch }),
    customFieldsReorder: (model, ids) => call("custom_fields_reorder", { model, ids }),
    customFieldArchive: (id) => call("custom_field_archive", { id }),
    customFieldRestore: (id) => call("custom_field_restore", { id }),
    customFieldUsage: (id) => call("custom_field_usage", { id }),
    customFieldDelete: (id) => call("custom_field_delete", { id }),
    customFieldTypePreview: (id, to) => call("custom_field_type_preview", { id, to }),
    customFieldChangeType: (id, to) => call("custom_field_change_type", { id, to }),
    customRevisions: () => call("custom_revisions"),
    customRevisionUndo: (nr) => call("custom_revision_undo", { nr }),
    customValues: (model, recordId) => call("custom_values", { model, recordId }),
    customValuesAll: (model) => call("custom_values_all", { model }),
    customFilter: (model, filters) => call("custom_filter", { model, filters }),
    listViewGet: (list) => call("list_view_get", { list }),
    listViewSave: (list, view) => call("list_view_save", { list, view }),
    crmStatuses: (model) => call("crm_statuses_list", { model }),
    crmStatusCreate: (model, label, color) => call("crm_status_create", { model, label, color }),
    crmStatusUpdate: (id, label, color) => call("crm_status_update", { id, label, color }),
    crmStatusesReorder: (model, ids) => call("crm_statuses_reorder", { model, ids }),
    crmStatusArchive: (id) => call("crm_status_archive", { id }),
    crmStatusUnarchive: (id) => call("crm_status_unarchive", { id }),
    crmStatusDelete: (id) => call("crm_status_delete", { id }),
    crmStatusAfterFirstInvoice: (model) => call("crm_status_after_first_invoice", { model }),
    crmStatusSetAfterFirstInvoice: (model, statusId) => call("crm_status_set_after_first_invoice", { model, statusId }),
    tagsList: () => call("tags_list"),
    tagCreate: (label, color) => call("tag_create", { label, color }),
    tagUpdate: (id, label, color) => call("tag_update", { id, label, color }),
    tagArchive: (id) => call("tag_archive", { id }),
    tagUnarchive: (id) => call("tag_unarchive", { id }),
    customersSetTags: (customerId, tagIds) => call("customers_set_tags", { customerId, tagIds }),
    customersSetStatus: (customerId, statusId) => call("customers_set_status", { customerId, statusId }),
    customersChanges: (customerId) => call("customers_changes", { customerId }),
    customersUpdateField: (id, key, value) => call("customers_update_field", { id, key, value: value ?? null }),
    customersSummary: (id) => call("customers_summary", { id }),
    activitiesList: (filter) => call("activities_list", { filter }),
    activitiesGet: (id) => call("activities_get", { id }),
    activitiesCreate: (input) => call("activities_create", { input }),
    activitiesUpdate: (id, input) => call("activities_update", { id, input }),
    activitiesSetDone: (id, done) => call("activities_set_done", { id, done }),
    activitiesReschedule: (id, dueDate, dueTime) => call("activities_reschedule", { id, dueDate, dueTime }),
    activitiesDelete: (id) => call("activities_delete", { id }),
    activitiesCounts: () => call("activities_counts"),
    activitiesDueReminders: () => call("activities_due_reminders"),
    activitiesMarkReminded: (id) => call("activities_mark_reminded", { id }),
    activitiesFocus: (entity) => call("activities_focus", { entity }),
    activityTypesList: () => call("activity_types_list"),
    activityTypeCreate: (input) => call("activity_type_create", { input }),
    activityTypeUpdate: (id, input) => call("activity_type_update", { id, input }),
    activityTypesReorder: (ids) => call("activity_types_reorder", { ids }),
    activityTypeArchive: (id) => call("activity_type_archive", { id }),
    activityTypeRestore: (id) => call("activity_type_restore", { id }),
    activityTypeDelete: (id) => call("activity_type_delete", { id }),
    notificationShow: (title, body) => call("notification_show", { title, body }),
    timelineForCustomer: (customerId, includeContacts, limit, cursor) =>
      call("timeline_for_customer", { customerId, includeContacts, limit: limit ?? null, cursor: cursor ?? null }),
    savedViews: (list) => call("saved_views_list", { list }),
    savedViewSave: (id, input) => call("saved_view_save", { id, input }),
    savedViewRename: (id, name) => call("saved_view_rename", { id, name }),
    savedViewDelete: (id) => call("saved_view_delete", { id }),
    customListFilter: (model, filters) => call("custom_list_filter", { model, filters }),
  }
}
