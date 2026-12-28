use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::article::{Article, ArticleInput};
use billings_core::model::customer::{CompanyLinkInput, Customer, CustomerFilter, CustomerInput};
use billings_core::model::design::{InvoiceDesign, LetterheadSlot};
use billings_core::model::invoice::{DraftInput, Invoice, InvoiceStatus, InvoiceSummary};
use billings_core::model::offer::{
    InstallmentInput, Offer, OfferInput, OfferState, OfferSummary, OrderConfirmation,
    OrderConfirmationInput, PositionQuantity,
};
use billings_core::model::project::{Project, ProjectInput, ProjectOverview, ProjectStats};
use billings_core::model::report::{Report, ReportFilter, ReportFormat, ReportPrintOptions};
use billings_core::model::settings::{NumberSequence, Settings};
use billings_core::model::time::{BillHoursInput, RunningTimer, TimeEntry, TimeEntryInput};
use billings_core::services::issue::IssueCheck;
use billings_core::services::report::ReportService;
use chrono::NaiveDate;
use tauri::State;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command]
pub fn app_version() -> &'static str {
    billings_core::version()
}

#[tauri::command]
pub fn app_update_allowed() -> bool {
    crate::environment::self_update_allowed(
        |k| std::env::var(k).ok(),
        |p| std::path::Path::new(p).exists(),
    )
}

#[tauri::command]
pub async fn app_open_data_dir(app: tauri::AppHandle, core: State<'_, Core>) -> R<()> {
    app.opener()
        .open_path(core.data_dir().to_string_lossy(), None::<&str>)
        .map_err(|e| CoreError::Io(e.to_string()))
}

#[tauri::command]
pub fn payment_check_iban(iban: String) -> billings_core::payment::IbanCheck {
    billings_core::payment::check_iban(&iban)
}

#[tauri::command]
pub async fn settings_get(core: State<'_, Core>) -> R<Settings> {
    core.settings().get()
}

#[tauri::command]
pub async fn settings_save(core: State<'_, Core>, settings: Settings) -> R<Settings> {
    core.settings().save(settings)
}

#[tauri::command]
pub async fn settings_set_logo(core: State<'_, Core>, path: String) -> R<Settings> {
    core.settings().set_logo(std::path::Path::new(&path))
}

#[tauri::command]
pub async fn settings_clear_logo(core: State<'_, Core>) -> R<Settings> {
    core.settings().clear_logo()
}

#[tauri::command]
pub async fn design_preview(core: State<'_, Core>, design: InvoiceDesign) -> R<Vec<String>> {
    core.design().preview(&design)
}

#[tauri::command]
pub async fn design_set_letterhead(
    core: State<'_, Core>,
    slot: LetterheadSlot,
    path: String,
) -> R<Settings> {
    core.design()
        .set_letterhead(slot, std::path::Path::new(&path))
}

#[tauri::command]
pub async fn design_clear_letterhead(core: State<'_, Core>, slot: LetterheadSlot) -> R<Settings> {
    core.design().clear_letterhead(slot)
}

#[tauri::command]
pub async fn sequence_get(core: State<'_, Core>) -> R<NumberSequence> {
    core.settings().sequence()
}

#[tauri::command]
pub async fn sequence_set_next(core: State<'_, Core>, next: u32) -> R<NumberSequence> {
    core.settings().set_next_number(next)
}

#[tauri::command]
pub async fn customers_list(core: State<'_, Core>, query: Option<String>) -> R<Vec<Customer>> {
    core.customers().list(query)
}

#[tauri::command]
pub async fn customers_list_filtered(
    core: State<'_, Core>,
    filter: CustomerFilter,
) -> R<Vec<Customer>> {
    core.customers().list_filtered(filter)
}

#[tauri::command]
pub async fn customers_contacts_of(core: State<'_, Core>, company_id: Uuid) -> R<Vec<Customer>> {
    core.customers().contacts_of(company_id)
}

#[tauri::command]
pub async fn customers_add_company(
    core: State<'_, Core>,
    id: Uuid,
    company_id: Uuid,
) -> R<Customer> {
    core.customers().add_company(id, company_id)
}

#[tauri::command]
pub async fn customers_update_company_link(
    core: State<'_, Core>,
    id: Uuid,
    company_id: Uuid,
    input: CompanyLinkInput,
) -> R<Customer> {
    core.customers().update_company_link(id, company_id, input)
}

#[tauri::command]
pub async fn customers_remove_company(
    core: State<'_, Core>,
    id: Uuid,
    company_id: Uuid,
) -> R<Customer> {
    core.customers().remove_company(id, company_id)
}

#[tauri::command]
pub async fn customers_get(core: State<'_, Core>, id: Uuid) -> R<Customer> {
    core.customers().get(id)
}

#[tauri::command]
pub async fn customers_create(core: State<'_, Core>, input: CustomerInput) -> R<Customer> {
    core.customers().create(input)
}

#[tauri::command]
pub async fn customers_update(
    core: State<'_, Core>,
    id: Uuid,
    input: CustomerInput,
) -> R<Customer> {
    core.customers().update(id, input)
}

#[tauri::command]
pub async fn customers_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.customers().delete(id)
}

#[tauri::command]
pub async fn invoices_list(
    core: State<'_, Core>,
    status: Option<InvoiceStatus>,
) -> R<Vec<InvoiceSummary>> {
    core.invoices().list(status)
}

#[tauri::command]
pub async fn invoices_get(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.invoices().get(id)
}

#[tauri::command]
pub async fn invoices_create_draft(core: State<'_, Core>, customer_id: Uuid) -> R<Invoice> {
    core.invoices().create_draft(customer_id, today())
}

#[tauri::command]
pub async fn invoices_update_draft(
    core: State<'_, Core>,
    id: Uuid,
    input: DraftInput,
) -> R<Invoice> {
    core.invoices().update_draft(id, input)
}

#[tauri::command]
pub async fn invoices_delete_draft(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.invoices().delete_draft(id)
}

#[tauri::command]
pub async fn invoices_duplicate(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.invoices().duplicate(id, today())
}

#[tauri::command]
pub async fn invoices_preview(core: State<'_, Core>, id: Uuid) -> R<Vec<String>> {
    core.invoices().preview_svg(id)
}

#[tauri::command]
pub async fn invoices_issue_check(core: State<'_, Core>, id: Uuid) -> R<IssueCheck> {
    core.invoices().issue_check(id, today())
}

#[tauri::command]
pub async fn invoices_issue(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.invoices().issue(id, today())
}

#[tauri::command]
pub async fn invoices_mark_paid(core: State<'_, Core>, id: Uuid, paid_on: NaiveDate) -> R<Invoice> {
    core.invoices().mark_paid(id, paid_on)
}

#[tauri::command]
pub async fn invoices_mark_unpaid(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.invoices().mark_unpaid(id)
}

#[tauri::command]
pub async fn invoices_cancel(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.invoices().cancel(id, today())
}

#[tauri::command]
pub async fn invoices_open_pdf(app: tauri::AppHandle, core: State<'_, Core>, id: Uuid) -> R<()> {
    let inv = core.invoices().get(id)?;
    let file = inv
        .pdf_file
        .ok_or_else(|| CoreError::invalid("pdfFile", "Rechnung ist noch nicht gestellt"))?;
    app.opener()
        .open_path(core.data_dir().join(file).to_string_lossy(), None::<&str>)
        .map_err(|e| CoreError::Io(e.to_string()))
}

#[tauri::command]
pub async fn articles_list(core: State<'_, Core>) -> R<Vec<Article>> {
    core.articles().list()
}

#[tauri::command]
pub async fn articles_create(core: State<'_, Core>, input: ArticleInput) -> R<Article> {
    core.articles().create(input)
}

#[tauri::command]
pub async fn articles_update(core: State<'_, Core>, id: Uuid, input: ArticleInput) -> R<Article> {
    core.articles().update(id, input)
}

#[tauri::command]
pub async fn articles_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.articles().delete(id)
}

#[tauri::command]
pub async fn projects_list(
    core: State<'_, Core>,
    customer_id: Option<Uuid>,
    include_closed: bool,
) -> R<Vec<Project>> {
    core.projects().list(customer_id, include_closed)
}

#[tauri::command]
pub async fn projects_get(core: State<'_, Core>, id: Uuid) -> R<Project> {
    core.projects().get(id)
}

#[tauri::command]
pub async fn projects_create(core: State<'_, Core>, input: ProjectInput) -> R<Project> {
    core.projects().create(input)
}

#[tauri::command]
pub async fn projects_update(core: State<'_, Core>, id: Uuid, input: ProjectInput) -> R<Project> {
    core.projects().update(id, input)
}

#[tauri::command]
pub async fn projects_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.projects().delete(id)
}

#[tauri::command]
pub async fn projects_stats(core: State<'_, Core>, id: Uuid) -> R<ProjectStats> {
    core.projects().stats(id, today())
}

#[tauri::command]
pub async fn projects_overview(
    core: State<'_, Core>,
    customer_id: Option<Uuid>,
    include_closed: bool,
) -> R<Vec<ProjectOverview>> {
    core.projects()
        .overview(customer_id, include_closed, today())
}

#[tauri::command]
pub async fn invoices_set_project(
    core: State<'_, Core>,
    id: Uuid,
    project_id: Option<Uuid>,
) -> R<Invoice> {
    core.invoices().set_project(id, project_id)
}

#[tauri::command]
pub async fn time_list(core: State<'_, Core>, project_id: Uuid) -> R<Vec<TimeEntry>> {
    core.time().list(project_id)
}

#[tauri::command]
pub async fn time_create(core: State<'_, Core>, input: TimeEntryInput) -> R<TimeEntry> {
    core.time().create(input)
}

#[tauri::command]
pub async fn time_update(core: State<'_, Core>, id: Uuid, input: TimeEntryInput) -> R<TimeEntry> {
    core.time().update(id, input)
}

#[tauri::command]
pub async fn time_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.time().delete(id)
}

#[tauri::command]
pub async fn time_start(core: State<'_, Core>, project_id: Uuid) -> R<TimeEntry> {
    core.time().start(project_id, chrono::Utc::now())
}

#[tauri::command]
pub async fn time_stop(core: State<'_, Core>) -> R<Option<TimeEntry>> {
    core.time().stop(chrono::Utc::now())
}

#[tauri::command]
pub async fn time_running(core: State<'_, Core>) -> R<Option<RunningTimer>> {
    core.time().running()
}

#[tauri::command]
pub async fn time_bill(core: State<'_, Core>, input: BillHoursInput) -> R<Invoice> {
    core.time().bill(input, today())
}

#[tauri::command]
pub async fn invoices_reveal_xml(app: tauri::AppHandle, core: State<'_, Core>, id: Uuid) -> R<()> {
    let inv = core.invoices().get(id)?;
    let file = inv.xml_file.ok_or_else(|| {
        CoreError::invalid("xmlFile", "Für diese Rechnung gibt es keine E-Rechnung")
    })?;
    app.opener()
        .reveal_item_in_dir(core.data_dir().join(file))
        .map_err(|e| CoreError::Io(e.to_string()))
}

#[tauri::command]
pub async fn invoices_pdf_file_name(core: State<'_, Core>, id: Uuid) -> R<String> {
    core.invoices().suggested_file_name(id)
}

#[tauri::command]
pub async fn invoices_export_pdf(core: State<'_, Core>, id: Uuid, target: String) -> R<()> {
    core.invoices()
        .export_pdf(id, std::path::Path::new(&target))
}

#[tauri::command]
pub async fn offers_list(
    core: State<'_, Core>,
    state: Option<OfferState>,
    customer_id: Option<Uuid>,
    project_id: Option<Uuid>,
) -> R<Vec<OfferSummary>> {
    core.offers().list(state, customer_id, project_id, today())
}

#[tauri::command]
pub async fn offers_get(core: State<'_, Core>, id: Uuid) -> R<Offer> {
    core.offers().get(id)
}

#[tauri::command]
pub async fn offers_create_draft(core: State<'_, Core>, customer_id: Uuid) -> R<Offer> {
    core.offers().create_draft(customer_id, today())
}

#[tauri::command]
pub async fn offers_update_draft(core: State<'_, Core>, id: Uuid, input: OfferInput) -> R<Offer> {
    core.offers().update_draft(id, input)
}

#[tauri::command]
pub async fn offers_delete_draft(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.offers().delete_draft(id)
}

#[tauri::command]
pub async fn offers_finalize(core: State<'_, Core>, id: Uuid) -> R<Offer> {
    core.offers().finalize(id, today())
}

#[tauri::command]
pub async fn offers_accept(
    core: State<'_, Core>,
    id: Uuid,
    accepted_optional: Vec<Uuid>,
) -> R<Offer> {
    core.offers().accept(id, accepted_optional, today())
}

#[tauri::command]
pub async fn offers_reject(core: State<'_, Core>, id: Uuid) -> R<Offer> {
    core.offers().reject(id)
}

#[tauri::command]
pub async fn offers_reopen(core: State<'_, Core>, id: Uuid) -> R<Offer> {
    core.offers().reopen(id)
}

#[tauri::command]
pub async fn offers_duplicate(core: State<'_, Core>, id: Uuid) -> R<Offer> {
    core.offers().duplicate(id, today())
}

#[tauri::command]
pub async fn offers_preview(core: State<'_, Core>, id: Uuid) -> R<Vec<String>> {
    core.offers().preview_svg(id)
}

#[tauri::command]
pub async fn offers_pdf_file_name(core: State<'_, Core>, id: Uuid) -> R<String> {
    core.offers().suggested_file_name(id)
}

#[tauri::command]
pub async fn offers_export_pdf(core: State<'_, Core>, id: Uuid, target: String) -> R<()> {
    core.offers().export_pdf(id, std::path::Path::new(&target))
}

#[tauri::command]
pub async fn offers_confirm(
    core: State<'_, Core>,
    id: Uuid,
    input: OrderConfirmationInput,
) -> R<OrderConfirmation> {
    core.offers().confirm(id, input)
}

#[tauri::command]
pub async fn offers_confirmations(core: State<'_, Core>, id: Uuid) -> R<Vec<OrderConfirmation>> {
    core.offers().confirmations(id)
}

#[tauri::command]
pub async fn confirmations_open_pdf(
    app: tauri::AppHandle,
    core: State<'_, Core>,
    id: Uuid,
) -> R<()> {
    let path = core.offers().confirmation_pdf_path(id)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| CoreError::Io(e.to_string()))
}

#[tauri::command]
pub async fn offers_create_invoice(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.offers().create_invoice(id, today())
}

#[tauri::command]
pub async fn offers_bill_positions(
    core: State<'_, Core>,
    id: Uuid,
    quantities: Vec<PositionQuantity>,
) -> R<Invoice> {
    core.offers().bill_positions(id, quantities, today())
}

#[tauri::command]
pub async fn offers_create_installment(
    core: State<'_, Core>,
    id: Uuid,
    input: InstallmentInput,
) -> R<Invoice> {
    core.offers().create_installment(id, input, today())
}

#[tauri::command]
pub async fn offers_create_final_invoice(core: State<'_, Core>, id: Uuid) -> R<Invoice> {
    core.offers().create_final_invoice(id, today())
}

#[tauri::command]
pub async fn reports_run(core: State<'_, Core>, filter: ReportFilter) -> R<Report> {
    core.reports().run(&filter)
}

#[tauri::command]
pub async fn reports_file_name(filter: ReportFilter, format: ReportFormat) -> R<String> {
    Ok(ReportService::suggested_file_name(&filter, format))
}

#[tauri::command]
pub async fn reports_export(
    core: State<'_, Core>,
    filter: ReportFilter,
    format: ReportFormat,
    print: ReportPrintOptions,
    target: String,
) -> R<()> {
    core.reports()
        .export(&filter, format, &print, std::path::Path::new(&target))
}
