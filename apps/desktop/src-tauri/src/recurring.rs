//! Tauri-Befehle für wiederkehrende Rechnungen. Übersetzen nur; Logik liegt in `billings-core`.

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::recurring::{Recurring, RecurringInput};
use tauri::State;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command]
pub async fn recurring_list(core: State<'_, Core>) -> R<Vec<Recurring>> {
    core.recurring().list()
}

#[tauri::command]
pub async fn recurring_get(core: State<'_, Core>, id: Uuid) -> R<Recurring> {
    core.recurring().get(id)
}

#[tauri::command]
pub async fn recurring_create(core: State<'_, Core>, input: RecurringInput) -> R<Recurring> {
    core.recurring().create(input)
}

#[tauri::command]
pub async fn recurring_update(
    core: State<'_, Core>,
    id: Uuid,
    input: RecurringInput,
) -> R<Recurring> {
    core.recurring().update(id, input)
}

#[tauri::command]
pub async fn recurring_delete(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.recurring().delete(id)
}

#[tauri::command]
pub async fn recurring_from_invoice(core: State<'_, Core>, invoice_id: Uuid) -> R<RecurringInput> {
    core.recurring().from_invoice(invoice_id, today())
}

#[tauri::command]
pub async fn recurring_generate(core: State<'_, Core>) -> R<u32> {
    core.recurring().generate(today())
}
