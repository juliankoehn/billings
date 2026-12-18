//! Tauri-Befehle für das Mini-CRM: Status, Tags, Änderungsprotokoll, Notizen, Zeitleiste und
//! gespeicherte Ansichten. Übersetzen nur; Logik liegt in `billings-core`.

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::crm::{Change, CrmColor, CrmModel, CrmStatus, Tag};
use billings_core::model::custom::{CustomModel, ListFilter, SavedView, SavedViewInput};
use billings_core::model::customer::Customer;
use billings_core::model::note::{Note, NoteFilter, NoteInput};
use billings_core::model::timeline::TimelinePage;
use tauri::State;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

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

// --- Notizen und Zeitleiste ---------------------------------------------------------------

#[tauri::command]
pub async fn notes_list(core: State<'_, Core>, filter: NoteFilter) -> R<Vec<Note>> {
    core.notes().list(filter)
}

#[tauri::command]
pub async fn notes_get(core: State<'_, Core>, id: Uuid) -> R<Note> {
    core.notes().get(id)
}

#[tauri::command]
pub async fn notes_create(core: State<'_, Core>, input: NoteInput) -> R<Note> {
    core.notes().create(input)
}

#[tauri::command]
pub async fn notes_update(core: State<'_, Core>, id: Uuid, input: NoteInput) -> R<Note> {
    core.notes().update(id, input)
}

#[tauri::command]
pub async fn notes_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.notes().delete(id)
}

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
