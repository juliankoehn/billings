//! Tauri-Befehle für den Mailversand. Übersetzen nur; Logik liegt in `billings-core`.

use crate::mail_clients;
use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::mail::{MailAccount, MailClient, MailClientInfo, MailSettings};
use std::sync::Arc;
use tauri::State;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

#[tauri::command]
pub async fn mail_clients() -> Vec<MailClientInfo> {
    mail_clients::all()
        .iter()
        .map(|c| MailClientInfo {
            id: c.id().into(),
            name: c.name(),
            available: c.available(),
            supports_accounts: matches!(c.id(), mail_clients::APPLE_MAIL),
        })
        .collect()
}

#[tauri::command]
pub async fn mail_accounts(client: String) -> R<Vec<MailAccount>> {
    let c = mail_clients::find(&client)
        .ok_or_else(|| CoreError::invalid("client", "Unbekanntes Mailprogramm"))?;
    Ok(c.accounts()?)
}

#[tauri::command]
pub async fn mail_settings_get(core: State<'_, Core>) -> R<MailSettings> {
    core.mail().settings()
}

#[tauri::command]
pub async fn mail_settings_save(core: State<'_, Core>, settings: MailSettings) -> R<MailSettings> {
    if let Some(id) = settings.client.as_deref().filter(|s| !s.trim().is_empty())
        && mail_clients::find(id.trim()).is_none()
    {
        return Err(CoreError::invalid("client", "Unbekanntes Mailprogramm"));
    }
    core.mail().set_settings(settings)
}

/// Das auf diesem Rechner eingestellte Mailprogramm.
fn configured(core: &Core) -> R<Arc<dyn MailClient>> {
    let id = core
        .mail()
        .settings()?
        .client
        .ok_or_else(|| CoreError::invalid("client", "Kein Mailprogramm eingestellt"))?;
    mail_clients::find(&id)
        .ok_or_else(|| CoreError::invalid("client", "Mailprogramm nicht verfügbar"))
}

#[tauri::command]
pub async fn invoices_compose_mail(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.mail().compose_invoice(id, configured(&core)?.as_ref())
}

#[tauri::command]
pub async fn offers_compose_mail(core: State<'_, Core>, id: Uuid) -> R<()> {
    core.mail().compose_offer(id, configured(&core)?.as_ref())
}
