//! Tauri-Befehle für die Adressbuch-Anbindung. Übersetzen nur; Logik liegt in `billings-core`.

use billings_core::Core;
use billings_core::contact::{
    Availability, Contact, ContactSource, ContactSourceInfo, ContactSummary, LinkChoice,
};
use billings_core::error::CoreError;
use billings_core::model::customer::Customer;
use billings_core::services::contact::{ContactChange, CustomerExtras, FieldDecision, LinkInfo};
use tauri::State;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

const SEARCH_LIMIT: usize = 25;

/// Alle auf diesem System verfügbaren Adressbuch-Adapter.
pub struct ContactRegistry {
    sources: Vec<Box<dyn ContactSource>>,
}

impl ContactRegistry {
    pub fn new(sources: Vec<Box<dyn ContactSource>>) -> Self {
        Self { sources }
    }

    pub fn get(&self, id: &str) -> R<&dyn ContactSource> {
        self.sources
            .iter()
            .find(|s| s.id() == id)
            .map(|s| s.as_ref())
            .ok_or_else(|| CoreError::Contacts(format!("Unbekanntes Adressbuch: {id}")))
    }

    pub fn infos(&self) -> Vec<ContactSourceInfo> {
        self.sources
            .iter()
            .map(|s| ContactSourceInfo {
                id: s.id().to_string(),
                name: s.name(),
                availability: s.availability(),
                can_open: true,
            })
            .collect()
    }
}

#[tauri::command]
pub async fn contacts_sources(reg: State<'_, ContactRegistry>) -> R<Vec<ContactSourceInfo>> {
    Ok(reg.infos())
}

#[tauri::command]
pub async fn contacts_request_access(
    reg: State<'_, ContactRegistry>,
    source: String,
) -> R<Availability> {
    Ok(reg.get(&source)?.request_access()?)
}

#[tauri::command]
pub async fn contacts_search(
    reg: State<'_, ContactRegistry>,
    source: String,
    query: String,
) -> R<Vec<ContactSummary>> {
    Ok(reg.get(&source)?.search(&query, SEARCH_LIMIT)?)
}

#[tauri::command]
pub async fn contacts_get(
    reg: State<'_, ContactRegistry>,
    source: String,
    external_id: String,
) -> R<Contact> {
    reg.get(&source)?
        .get(&external_id)?
        .ok_or_else(|| CoreError::invalid("externalId", "Kontakt nicht gefunden"))
}

#[tauri::command]
pub async fn contacts_create_customer(
    core: State<'_, Core>,
    reg: State<'_, ContactRegistry>,
    source: String,
    external_id: String,
    choice: LinkChoice,
    extra: CustomerExtras,
) -> R<Customer> {
    core.contacts()
        .create_customer(reg.get(&source)?, &external_id, choice, extra)
}

#[tauri::command]
pub async fn contacts_link(
    core: State<'_, Core>,
    reg: State<'_, ContactRegistry>,
    customer_id: Uuid,
    source: String,
    external_id: String,
    choice: LinkChoice,
) -> R<Customer> {
    core.contacts()
        .link(customer_id, reg.get(&source)?, &external_id, choice)
}

#[tauri::command]
pub async fn contacts_unlink(core: State<'_, Core>, customer_id: Uuid) -> R<()> {
    core.contacts().unlink(customer_id)
}

#[tauri::command]
pub async fn contacts_link_of(core: State<'_, Core>, customer_id: Uuid) -> R<Option<LinkInfo>> {
    core.contacts().link_of(customer_id)
}

#[tauri::command]
pub async fn contacts_check(
    core: State<'_, Core>,
    reg: State<'_, ContactRegistry>,
    source: String,
) -> R<Vec<ContactChange>> {
    core.contacts().check(reg.get(&source)?)
}

#[tauri::command]
pub async fn contacts_resolve(
    core: State<'_, Core>,
    reg: State<'_, ContactRegistry>,
    customer_id: Uuid,
    source: String,
    decisions: Vec<FieldDecision>,
) -> R<Customer> {
    core.contacts()
        .resolve(customer_id, reg.get(&source)?, decisions)
}

#[tauri::command]
pub async fn contacts_open(
    reg: State<'_, ContactRegistry>,
    source: String,
    external_id: String,
) -> R<()> {
    Ok(reg.get(&source)?.open_in_app(&external_id)?)
}

/// Adapter dieses Systems. Weitere Adapter hier eintragen (siehe docs/contacts.md).
pub fn default_sources() -> Vec<Box<dyn ContactSource>> {
    #[cfg(target_os = "macos")]
    {
        vec![Box::new(crate::contacts_mac::MacContacts)]
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use billings_core::contact::memory::MemoryContacts;

    #[test]
    fn unknown_source_is_an_error() {
        let reg = ContactRegistry::new(Vec::new());
        assert!(reg.get("mac-contacts").is_err());
    }

    #[test]
    fn sources_list_reports_availability() {
        let reg = ContactRegistry::new(vec![Box::new(MemoryContacts::new("memory", vec![]))]);
        let infos = reg.infos();
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].availability, Availability::Available);
        assert!(reg.get("memory").is_ok());
    }
}
