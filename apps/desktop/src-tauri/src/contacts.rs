//! Tauri-Befehle für die Adressbuch-Anbindung. Übersetzen nur; Logik liegt in `billings-core`.

use crate::secrets::{SecretStore, keychain_account, server_url_for};
use billings_carddav::source::{Opener, SOURCE_ID as CARDDAV};
use billings_carddav::{CardDavSource, PasswordProvider};
use billings_core::Core;
use billings_core::contact::{
    Availability, Contact, ContactSource, ContactSourceInfo, ContactSummary, LinkChoice,
};
use billings_core::error::CoreError;
use billings_core::model::customer::Customer;
use billings_core::services::contact::{
    ContactChange, CustomerExtras, CustomerMatch, FieldDecision, LinkInfo, SwitchReport,
};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

type R<T> = Result<T, CoreError>;

const SEARCH_LIMIT: usize = 25;
/// Kennung der Kontakte-App des Macs.
pub const MAC_CONTACTS: &str = "mac-contacts";

/// Vorgabe ohne gespeicherte Wahl: auf dem Mac die Kontakte-App, sonst keine.
pub const DEFAULT_SOURCE: Option<&str> = if cfg!(target_os = "macos") {
    Some(MAC_CONTACTS)
} else {
    None
};

/// Eine gebaute Quelle und ob sie „Im Adressbuch bearbeiten“ kann.
pub type BuiltSource = (Arc<dyn ContactSource>, bool);

struct Active {
    source: Arc<dyn ContactSource>,
    can_open: bool,
}

/// Die aktive Kontaktquelle dieses Rechners (oder keine). Austauschbar zur Laufzeit.
pub struct ContactRegistry {
    active: RwLock<Option<Active>>,
    /// Hält Wechsel der aktiven Quelle (Registry und Datenbank) hintereinander.
    switching: Mutex<()>,
}

impl ContactRegistry {
    pub fn new() -> Self {
        Self {
            active: RwLock::new(None),
            switching: Mutex::new(()),
        }
    }

    /// Sperre für Änderungen der aktiven Quelle, damit Registry und Datenbank übereinstimmen.
    pub fn lock_switch(&self) -> MutexGuard<'_, ()> {
        self.switching.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn active(&self) -> R<Arc<dyn ContactSource>> {
        self.read()
            .as_ref()
            .map(|a| a.source.clone())
            .ok_or_else(|| CoreError::Contacts("Kein Adressbuch ausgewählt".into()))
    }

    /// Die aktive Quelle, wenn sie `id` hat.
    pub fn get(&self, id: &str) -> R<Arc<dyn ContactSource>> {
        self.built(id)
            .map(|(s, _)| s)
            .ok_or_else(|| CoreError::Contacts(format!("Unbekanntes Adressbuch: {id}")))
    }

    /// Wie [`Self::get`], samt „kann öffnen“.
    pub fn built(&self, id: &str) -> Option<BuiltSource> {
        self.read()
            .as_ref()
            .filter(|a| a.source.id() == id)
            .map(|a| (a.source.clone(), a.can_open))
    }

    pub fn set_active(&self, source: Option<Arc<dyn ContactSource>>, can_open: bool) {
        *self.active.write().unwrap_or_else(|e| e.into_inner()) =
            source.map(|source| Active { source, can_open });
    }

    /// 0 oder 1 Eintrag.
    pub fn infos(&self) -> Vec<ContactSourceInfo> {
        self.read()
            .as_ref()
            .map(|a| ContactSourceInfo {
                id: a.source.id().to_string(),
                name: a.source.name(),
                availability: a.source.availability(),
                can_open: a.can_open,
            })
            .into_iter()
            .collect()
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Option<Active>> {
        self.active.read().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for ContactRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Die Schlüsselbund-Ablage der App (in Tests ein Speicher im Arbeitsspeicher).
pub struct Secrets(pub Arc<dyn SecretStore>);

/// Liest das Passwort erst beim ersten echten Zugriff der Quelle.
struct StoredPassword {
    store: Arc<dyn SecretStore>,
    account: String,
}

impl PasswordProvider for StoredPassword {
    fn password(&self) -> Result<Option<String>, String> {
        self.store.get(&self.account)
    }
}

/// Baut die Quelle `id` ohne Netz- und ohne Schlüsselbund-Zugriff.
pub fn build_source(
    core: &Core,
    id: &str,
    secrets: Arc<dyn SecretStore>,
    app: &AppHandle,
) -> Option<BuiltSource> {
    let app = app.clone();
    let opener: Opener = Box::new(move |url| {
        let _ = app.opener().open_url(url, None::<&str>);
    });
    build_source_with(core, id, secrets, Some(opener))
}

pub(crate) fn build_source_with(
    core: &Core,
    id: &str,
    secrets: Arc<dyn SecretStore>,
    opener: Option<Opener>,
) -> Option<BuiltSource> {
    match id {
        #[cfg(target_os = "macos")]
        MAC_CONTACTS => Some((Arc::new(crate::contacts_mac::MacContacts), true)),
        CARDDAV => {
            let account = core.contact_accounts().get(CARDDAV).ok()??;
            let server_url = server_url_for(account.provider, &account.server_url);
            let source = CardDavSource::new(
                account.provider,
                server_url.clone(),
                account.username.clone(),
                // Ohne gespeichertes Adressbuch ermittelt die Quelle es selbst beim ersten Zugriff.
                account.addressbook_url.clone(),
                Box::new(StoredPassword {
                    store: secrets,
                    account: keychain_account(
                        account.provider,
                        &account.server_url,
                        &account.username,
                    ),
                }),
                opener,
            );
            let can_open = source.can_open();
            Some((Arc::new(source), can_open))
        }
        _ => None,
    }
}

/// Aktive Quelle beim Start. Gibt es für diesen Rechner noch keine gespeicherte Wahl, wird die
/// Vorgabe gespeichert, damit ein späterer Wechsel die bisherige Quelle kennt.
pub fn init_active_source(core: &Core, default: Option<&str>) -> R<Option<String>> {
    let contacts = core.contacts();
    let active = contacts.active_source(default)?;
    // Unterscheiden sich die Antworten, gibt es keine gespeicherte Zeile.
    if active != contacts.active_source(None)? {
        contacts.set_active_source(active.as_deref())?;
    }
    Ok(active)
}

/// Führt einen Quellzugriff außerhalb des UI-Threads aus.
pub(crate) async fn blocking<T, F>(app: AppHandle, f: F) -> R<T>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> R<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(|e| CoreError::Contacts(format!("Hintergrundaufgabe fehlgeschlagen: {e}")))?
}

fn registry(app: &AppHandle) -> State<'_, ContactRegistry> {
    app.state::<ContactRegistry>()
}

fn fetch(source: &dyn ContactSource, external_id: &str) -> R<Contact> {
    source
        .get(external_id)?
        .ok_or_else(|| CoreError::invalid("externalId", "Kontakt nicht gefunden"))
}

#[tauri::command]
pub async fn contacts_sources(reg: State<'_, ContactRegistry>) -> R<Vec<ContactSourceInfo>> {
    Ok(reg.infos())
}

#[tauri::command]
pub async fn contacts_request_access(app: AppHandle, source: String) -> R<Availability> {
    blocking(app, move |app| {
        Ok(registry(app).get(&source)?.request_access()?)
    })
    .await
}

#[tauri::command]
pub async fn contacts_search(
    app: AppHandle,
    source: String,
    query: String,
) -> R<Vec<ContactSummary>> {
    blocking(app, move |app| {
        Ok(registry(app).get(&source)?.search(&query, SEARCH_LIMIT)?)
    })
    .await
}

#[tauri::command]
pub async fn contacts_get(app: AppHandle, source: String, external_id: String) -> R<Contact> {
    blocking(app, move |app| {
        fetch(registry(app).get(&source)?.as_ref(), &external_id)
    })
    .await
}

#[tauri::command]
pub async fn contacts_create_customer(
    app: AppHandle,
    source: String,
    external_id: String,
    choice: LinkChoice,
    extra: CustomerExtras,
) -> R<Customer> {
    blocking(app, move |app| {
        let src = registry(app).get(&source)?;
        app.state::<Core>()
            .contacts()
            .create_customer(src.as_ref(), &external_id, choice, extra)
    })
    .await
}

#[tauri::command]
pub async fn contacts_link(
    app: AppHandle,
    customer_id: Uuid,
    source: String,
    external_id: String,
    choice: LinkChoice,
) -> R<Customer> {
    blocking(app, move |app| {
        let src = registry(app).get(&source)?;
        app.state::<Core>()
            .contacts()
            .link(customer_id, src.as_ref(), &external_id, choice)
    })
    .await
}

/// Vorhandene Firma mit dem Namen der Organisation einer Karte.
#[tauri::command]
pub async fn contacts_suggest_company(
    core: State<'_, Core>,
    organization: String,
) -> R<Option<Customer>> {
    core.contacts().suggest_company(&organization)
}

/// Mögliche Dubletten des Kontakts der aktiven Quelle unter den unverknüpften Kunden.
#[tauri::command]
pub async fn contacts_matches(
    app: AppHandle,
    external_id: String,
    choice: LinkChoice,
) -> R<Vec<CustomerMatch>> {
    blocking(app, move |app| {
        let contact = fetch(registry(app).active()?.as_ref(), &external_id)?;
        app.state::<Core>().contacts().matches(&contact, choice)
    })
    .await
}

/// Verknüpft mit der aktiven Quelle, ohne Kundenfelder zu ändern.
#[tauri::command]
pub async fn contacts_link_keeping(
    app: AppHandle,
    customer_id: Uuid,
    external_id: String,
    choice: LinkChoice,
) -> R<Customer> {
    blocking(app, move |app| {
        let src = registry(app).active()?;
        app.state::<Core>()
            .contacts()
            .link_keeping(customer_id, src.as_ref(), &external_id, choice)
    })
    .await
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
pub async fn contacts_count_links(core: State<'_, Core>, source: String) -> R<u32> {
    core.contacts().count_links(&source)
}

#[tauri::command]
pub async fn contacts_check(app: AppHandle, source: String) -> R<Vec<ContactChange>> {
    blocking(app, move |app| {
        let src = registry(app).get(&source)?;
        app.state::<Core>().contacts().check(src.as_ref())
    })
    .await
}

#[tauri::command]
pub async fn contacts_resolve(
    app: AppHandle,
    customer_id: Uuid,
    source: String,
    decisions: Vec<FieldDecision>,
) -> R<Customer> {
    blocking(app, move |app| {
        let src = registry(app).get(&source)?;
        app.state::<Core>()
            .contacts()
            .resolve(customer_id, src.as_ref(), decisions)
    })
    .await
}

#[tauri::command]
pub async fn contacts_open(
    reg: State<'_, ContactRegistry>,
    source: String,
    external_id: String,
) -> R<()> {
    Ok(reg.get(&source)?.open_in_app(&external_id)?)
}

/// Wechselt die aktive Quelle (`None` = „Keine“) und ordnet Verknüpfungen neu zu.
#[tauri::command]
pub async fn contacts_switch_source(app: AppHandle, to: Option<String>) -> R<SwitchReport> {
    blocking(app, move |app| {
        let core = app.state::<Core>();
        let reg = registry(app);
        let _switching = reg.lock_switch();
        let Some(id) = to else {
            let report = core.contacts().switch_source(None)?;
            reg.set_active(None, false);
            return Ok(report);
        };
        // Dieselbe Quelle behält ihren Zustand (Passwort, Cache).
        let (source, can_open) = match reg.built(&id) {
            Some(built) => built,
            None => build_source(&core, &id, app.state::<Secrets>().0.clone(), app)
                .ok_or_else(|| CoreError::Contacts(format!("Unbekanntes Adressbuch: {id}")))?,
        };
        source.request_access()?;
        let report = core.contacts().switch_source(Some(source.as_ref()))?;
        reg.set_active(Some(source), can_open);
        Ok(report)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;
    use billings_core::contact::ContactError;
    use billings_core::contact::memory::MemoryContacts;
    use billings_core::services::contact_account::{CardDavProvider, ContactAccountInput};

    fn memory(id: &'static str) -> Arc<dyn ContactSource> {
        Arc::new(MemoryContacts::new(id, vec![]))
    }

    #[test]
    fn empty_registry_has_no_source() {
        let reg = ContactRegistry::new();
        assert!(reg.infos().is_empty());
        assert!(reg.active().is_err());
        assert!(reg.get("mac-contacts").is_err());
    }

    #[test]
    fn registry_has_at_most_one_source() {
        let reg = ContactRegistry::new();
        reg.set_active(Some(memory("memory")), true);
        let infos = reg.infos();
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].id, "memory");
        assert_eq!(infos[0].availability, Availability::Available);
        assert!(infos[0].can_open);
        assert!(reg.get("memory").is_ok());
        assert!(reg.get("carddav").is_err());
    }

    #[test]
    fn set_active_replaces_source() {
        let reg = ContactRegistry::new();
        reg.set_active(Some(memory("memory")), true);
        reg.set_active(Some(memory("other")), false);
        let infos = reg.infos();
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].id, "other");
        assert!(!infos[0].can_open);
        assert!(reg.get("memory").is_err());
        assert_eq!(reg.active().unwrap().id(), "other");
        reg.set_active(None, false);
        assert!(reg.infos().is_empty());
    }

    fn core() -> (tempfile::TempDir, Core) {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path()).unwrap();
        (dir, core)
    }

    fn save_icloud(core: &Core) {
        core.contact_accounts()
            .save(
                "carddav",
                ContactAccountInput {
                    provider: CardDavProvider::ICloud,
                    server_url: String::new(),
                    username: "max@icloud.com".into(),
                    addressbook_url: Some(
                        "https://p1-contacts.icloud.com/1/carddavhome/card/".into(),
                    ),
                },
            )
            .unwrap();
    }

    #[test]
    fn build_source_does_not_touch_secrets() {
        let (_dir, core) = core();
        save_icloud(&core);
        let store = Arc::new(MemoryStore::default());
        let opener: Opener = Box::new(|_| {});
        let (source, can_open) =
            build_source_with(&core, "carddav", store.clone(), Some(opener)).unwrap();
        assert_eq!(source.id(), "carddav");
        assert_eq!(source.name(), "iCloud-Kontakte");
        assert_eq!(source.availability(), Availability::Available);
        assert!(can_open);
        assert_eq!(store.accesses(), 0);
    }

    #[test]
    fn carddav_source_reads_password_lazily_from_store() {
        let (_dir, core) = core();
        save_icloud(&core);
        let store = Arc::new(MemoryStore::default());
        let (source, _) = build_source_with(&core, "carddav", store.clone(), None).unwrap();
        // Ohne Passwort im Schlüsselbund: Zugriff verweigert, ohne Netz.
        assert_eq!(source.request_access().unwrap(), Availability::Denied);
        assert_eq!(store.accesses(), 1);
    }

    struct BrokenStore;

    impl SecretStore for BrokenStore {
        fn get(&self, _account: &str) -> Result<Option<String>, String> {
            Err("Schlüsselbund gesperrt".into())
        }
        fn set(&self, _account: &str, _secret: &str) -> Result<(), String> {
            Err("Schlüsselbund gesperrt".into())
        }
        fn delete(&self, _account: &str) -> Result<(), String> {
            Err("Schlüsselbund gesperrt".into())
        }
    }

    #[test]
    fn keychain_read_error_is_not_denied() {
        let (_dir, core) = core();
        save_icloud(&core);
        let (source, _) = build_source_with(&core, "carddav", Arc::new(BrokenStore), None).unwrap();
        assert!(matches!(
            source.request_access(),
            Err(ContactError::Other(_))
        ));
        assert_eq!(source.availability(), Availability::Available);
    }

    #[test]
    fn build_source_without_account_or_unknown_id_is_none() {
        let (_dir, core) = core();
        let store = Arc::new(MemoryStore::default());
        assert!(build_source_with(&core, "carddav", store.clone(), None).is_none());
        assert!(build_source_with(&core, "unbekannt", store.clone(), None).is_none());
        assert_eq!(store.accesses(), 0);
    }

    #[test]
    fn startup_persists_default_once() {
        let (_dir, core) = core();
        assert_eq!(
            init_active_source(&core, Some("mac-contacts"))
                .unwrap()
                .as_deref(),
            Some("mac-contacts")
        );
        // Gespeichert: gilt auch ohne Vorgabe.
        assert_eq!(
            core.contacts().active_source(None).unwrap().as_deref(),
            Some("mac-contacts")
        );
        // „Keine“ bleibt „Keine“, auch mit Vorgabe.
        core.contacts().set_active_source(None).unwrap();
        assert_eq!(
            init_active_source(&core, Some("mac-contacts")).unwrap(),
            None
        );
    }

    #[test]
    fn startup_without_default_stores_nothing() {
        let (_dir, core) = core();
        assert_eq!(init_active_source(&core, None).unwrap(), None);
        assert_eq!(
            core.contacts().active_source(Some("x")).unwrap().as_deref(),
            Some("x")
        );
    }
}
