//! Tauri-Befehle für das Mini-CRM: Status, Tags, Änderungsprotokoll, Aktivitäten,
//! Inline-Bearbeitung, Zeitleiste, gespeicherte Ansichten und Desktop-Benachrichtigungen.
//! Übersetzen nur; Logik liegt in `billings-core`.

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::activity::{
    Activity, ActivityCounts, ActivityFilter, ActivityInput, ActivityLink, ActivityType,
    ActivityTypeInput, DueReminders,
};
use billings_core::model::crm::{Change, CrmColor, CrmModel, CrmStatus, Tag};
use billings_core::model::custom::{CustomModel, ListFilter, SavedView, SavedViewInput};
use billings_core::model::customer::{Customer, CustomerSummary};
use billings_core::model::timeline::TimelinePage;
use chrono::{NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_notification::NotificationExt;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

/// „Jetzt“ für Fälligkeiten: lokale Wanduhrzeit.
fn local_now() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

// --- Status ------------------------------------------------------------------------------

#[tauri::command]
pub async fn crm_statuses_list(core: State<'_, Core>, model: CrmModel) -> R<Vec<CrmStatus>> {
    core.statuses().list(model)
}

#[tauri::command]
pub async fn crm_status_create(
    core: State<'_, Core>,
    model: CrmModel,
    label: String,
    color: CrmColor,
) -> R<CrmStatus> {
    core.statuses().create(model, label, color)
}

#[tauri::command]
pub async fn crm_status_update(
    core: State<'_, Core>,
    id: Uuid,
    label: String,
    color: CrmColor,
) -> R<CrmStatus> {
    core.statuses().update(id, label, color)
}

#[tauri::command]
pub async fn crm_statuses_reorder(core: State<'_, Core>, model: CrmModel, ids: Vec<Uuid>) -> R<()> {
    core.statuses().reorder(model, ids)
}

#[tauri::command]
pub async fn crm_status_archive(core: State<'_, Core>, id: Uuid) -> R<CrmStatus> {
    core.statuses().archive(id)
}

#[tauri::command]
pub async fn crm_status_unarchive(core: State<'_, Core>, id: Uuid) -> R<CrmStatus> {
    core.statuses().unarchive(id)
}

#[tauri::command]
pub async fn crm_status_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.statuses().delete(id)
}

#[tauri::command]
pub async fn crm_status_after_first_invoice(
    core: State<'_, Core>,
    model: CrmModel,
) -> R<Option<Uuid>> {
    core.statuses().after_first_invoice(model)
}

#[tauri::command]
pub async fn crm_status_set_after_first_invoice(
    core: State<'_, Core>,
    model: CrmModel,
    status_id: Option<Uuid>,
) -> R<()> {
    core.statuses().set_after_first_invoice(model, status_id)
}

// --- Tags und Protokoll ------------------------------------------------------------------

#[tauri::command]
pub async fn tags_list(core: State<'_, Core>) -> R<Vec<Tag>> {
    core.tags().list()
}

#[tauri::command]
pub async fn tag_create(core: State<'_, Core>, label: String, color: CrmColor) -> R<Tag> {
    core.tags().create(label, color)
}

#[tauri::command]
pub async fn tag_update(core: State<'_, Core>, id: Uuid, label: String, color: CrmColor) -> R<Tag> {
    core.tags().update(id, label, color)
}

#[tauri::command]
pub async fn tag_archive(core: State<'_, Core>, id: Uuid) -> R<Tag> {
    core.tags().archive(id)
}

#[tauri::command]
pub async fn tag_unarchive(core: State<'_, Core>, id: Uuid) -> R<Tag> {
    core.tags().unarchive(id)
}

#[tauri::command]
pub async fn customers_set_tags(
    core: State<'_, Core>,
    customer_id: Uuid,
    tag_ids: Vec<Uuid>,
) -> R<Customer> {
    core.tags().set_tags(customer_id, tag_ids)
}

#[tauri::command]
pub async fn customers_set_status(
    core: State<'_, Core>,
    customer_id: Uuid,
    status_id: Uuid,
) -> R<Customer> {
    core.customers().set_status(customer_id, status_id)
}

#[tauri::command]
pub async fn customers_changes(core: State<'_, Core>, customer_id: Uuid) -> R<Vec<Change>> {
    core.customers().changes(customer_id)
}

// --- Inline-Bearbeitung und Übersicht -------------------------------------------------------

#[tauri::command]
pub async fn customers_update_field(
    core: State<'_, Core>,
    id: Uuid,
    key: String,
    value: serde_json::Value,
) -> R<Customer> {
    core.customers().update_field(id, &key, value)
}

#[tauri::command]
pub async fn customers_summary(core: State<'_, Core>, id: Uuid) -> R<CustomerSummary> {
    core.customers()
        .summary(id, chrono::Local::now().date_naive())
}

// --- Aktivitäten -----------------------------------------------------------------------------

#[tauri::command]
pub async fn activities_list(core: State<'_, Core>, filter: ActivityFilter) -> R<Vec<Activity>> {
    core.activities().list(filter, local_now())
}

#[tauri::command]
pub async fn activities_get(core: State<'_, Core>, id: Uuid) -> R<Activity> {
    core.activities().get(id)
}

#[tauri::command]
pub async fn activities_create(core: State<'_, Core>, input: ActivityInput) -> R<Activity> {
    core.activities().create(input)
}

#[tauri::command]
pub async fn activities_update(
    core: State<'_, Core>,
    id: Uuid,
    input: ActivityInput,
) -> R<Activity> {
    core.activities().update(id, input)
}

#[tauri::command]
pub async fn activities_set_done(core: State<'_, Core>, id: Uuid, done: bool) -> R<Activity> {
    core.activities().set_done(id, done)
}

#[tauri::command]
pub async fn activities_reschedule(
    core: State<'_, Core>,
    id: Uuid,
    due_date: NaiveDate,
    due_time: Option<String>,
) -> R<Activity> {
    core.activities().reschedule(id, due_date, due_time)
}

#[tauri::command]
pub async fn activities_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.activities().delete(id)
}

#[tauri::command]
pub async fn activities_counts(core: State<'_, Core>) -> R<ActivityCounts> {
    core.activities().counts(local_now())
}

#[tauri::command]
pub async fn activities_due_reminders(core: State<'_, Core>) -> R<DueReminders> {
    core.activities().due_reminders(local_now())
}

#[tauri::command]
pub async fn activities_mark_reminded(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.activities().mark_reminded(id)
}

#[tauri::command]
pub async fn activities_focus(core: State<'_, Core>, entity: ActivityLink) -> R<Vec<Activity>> {
    core.activities().focus(entity, local_now())
}

#[tauri::command]
pub async fn activity_types_list(core: State<'_, Core>) -> R<Vec<ActivityType>> {
    core.activity_types().list()
}

#[tauri::command]
pub async fn activity_type_create(
    core: State<'_, Core>,
    input: ActivityTypeInput,
) -> R<ActivityType> {
    core.activity_types().create(input)
}

#[tauri::command]
pub async fn activity_type_update(
    core: State<'_, Core>,
    id: Uuid,
    input: ActivityTypeInput,
) -> R<ActivityType> {
    core.activity_types().update(id, input)
}

#[tauri::command]
pub async fn activity_types_reorder(core: State<'_, Core>, ids: Vec<Uuid>) -> R<()> {
    core.activity_types().reorder(ids)
}

#[tauri::command]
pub async fn activity_type_archive(core: State<'_, Core>, id: Uuid) -> R<ActivityType> {
    core.activity_types().archive(id)
}

#[tauri::command]
pub async fn activity_type_restore(core: State<'_, Core>, id: Uuid) -> R<ActivityType> {
    core.activity_types().restore(id)
}

#[tauri::command]
pub async fn activity_type_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.activity_types().delete(id)
}

/// Zeigt eine Desktop-Benachrichtigung (Erinnerungen). Fehler des Systems werden als
/// `io`-Fehler gemeldet.
#[tauri::command]
pub async fn notification_show(app: AppHandle, title: String, body: String) -> R<()> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| CoreError::Io(e.to_string()))
}

// --- Zeitleiste -------------------------------------------------------------------------------

#[tauri::command]
pub async fn timeline_for_customer(
    core: State<'_, Core>,
    customer_id: Uuid,
    include_contacts: bool,
    limit: Option<u32>,
    cursor: Option<String>,
) -> R<TimelinePage> {
    core.timeline()
        .for_customer(customer_id, include_contacts, limit, cursor.as_deref())
}

// --- Gespeicherte Ansichten und Filter ----------------------------------------------------

#[tauri::command]
pub async fn saved_views_list(core: State<'_, Core>, list: String) -> R<Vec<SavedView>> {
    core.custom_fields().views(&list)
}

#[tauri::command]
pub async fn saved_view_save(
    core: State<'_, Core>,
    id: Option<Uuid>,
    input: SavedViewInput,
) -> R<SavedView> {
    core.custom_fields().save_view(id, input)
}

#[tauri::command]
pub async fn saved_view_rename(core: State<'_, Core>, id: Uuid, name: String) -> R<SavedView> {
    core.custom_fields().rename_view(id, name)
}

#[tauri::command]
pub async fn saved_view_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.custom_fields().delete_view(id)
}

#[tauri::command]
pub async fn custom_list_filter(
    core: State<'_, Core>,
    model: CustomModel,
    filters: Vec<ListFilter>,
) -> R<Vec<Uuid>> {
    core.custom_fields().list_filter_ids(model, filters)
}
