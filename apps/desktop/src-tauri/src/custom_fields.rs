//! Tauri-Befehle für eigene Felder. Übersetzen nur; Logik liegt in `billings-core`.

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValues, FieldFilter, FieldInput, FieldPatch, FieldType,
    FieldUsage, ListView, Revision, SystemField, TypeChangePreview,
};
use std::collections::BTreeMap;
use tauri::State;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

#[tauri::command]
pub async fn custom_fields_list(core: State<'_, Core>, model: CustomModel) -> R<Vec<CustomField>> {
    core.custom_fields().fields(model)
}

#[tauri::command]
pub async fn custom_system_fields(
    core: State<'_, Core>,
    model: CustomModel,
) -> R<Vec<SystemField>> {
    Ok(core.custom_fields().system_fields(model))
}

#[tauri::command]
pub async fn custom_field_create(
    core: State<'_, Core>,
    model: CustomModel,
    input: FieldInput,
) -> R<CustomField> {
    core.custom_fields().create_field(model, input)
}

#[tauri::command]
pub async fn custom_field_update(
    core: State<'_, Core>,
    id: Uuid,
    patch: FieldPatch,
) -> R<CustomField> {
    core.custom_fields().update_field(id, patch)
}

#[tauri::command]
pub async fn custom_fields_reorder(
    core: State<'_, Core>,
    model: CustomModel,
    ids: Vec<Uuid>,
) -> R<()> {
    core.custom_fields().reorder(model, ids)
}

#[tauri::command]
pub async fn custom_field_archive(core: State<'_, Core>, id: Uuid) -> R<CustomField> {
    core.custom_fields().archive_field(id)
}

#[tauri::command]
pub async fn custom_field_restore(core: State<'_, Core>, id: Uuid) -> R<CustomField> {
    core.custom_fields().restore_field(id)
}

#[tauri::command]
pub async fn custom_field_usage(core: State<'_, Core>, id: Uuid) -> R<FieldUsage> {
    core.custom_fields().usage(id)
}

#[tauri::command]
pub async fn custom_field_delete(core: State<'_, Core>, id: Uuid) -> R<Revision> {
    core.custom_fields().delete_field(id)
}

#[tauri::command]
pub async fn custom_field_type_preview(
    core: State<'_, Core>,
    id: Uuid,
    to: FieldType,
) -> R<TypeChangePreview> {
    core.custom_fields().type_change_preview(id, to)
}

#[tauri::command]
pub async fn custom_field_change_type(
    core: State<'_, Core>,
    id: Uuid,
    to: FieldType,
) -> R<CustomField> {
    core.custom_fields().change_type(id, to)
}

#[tauri::command]
pub async fn custom_revisions(core: State<'_, Core>) -> R<Vec<Revision>> {
    core.custom_fields().revisions()
}

#[tauri::command]
pub async fn custom_revision_undo(core: State<'_, Core>, nr: u32) -> R<Revision> {
    core.custom_fields().undo(nr)
}

#[tauri::command]
pub async fn custom_values(
    core: State<'_, Core>,
    model: CustomModel,
    record_id: Uuid,
) -> R<CustomValues> {
    core.custom_fields().values(model, record_id)
}

#[tauri::command]
pub async fn custom_values_all(
    core: State<'_, Core>,
    model: CustomModel,
) -> R<BTreeMap<Uuid, CustomValues>> {
    core.custom_fields().all_values(model)
}

#[tauri::command]
pub async fn custom_filter(
    core: State<'_, Core>,
    model: CustomModel,
    filters: Vec<FieldFilter>,
) -> R<Vec<Uuid>> {
    core.custom_fields().filter_ids(model, filters)
}

#[tauri::command]
pub async fn list_view_get(core: State<'_, Core>, list: String) -> R<Option<ListView>> {
    core.custom_fields().list_view(&list)
}

#[tauri::command]
pub async fn list_view_save(core: State<'_, Core>, list: String, view: ListView) -> R<()> {
    core.custom_fields().save_list_view(&list, view)
}
