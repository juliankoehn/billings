//! Tauri-Befehle für Einstellungen › Integrationen. Übersetzen nur; Logik liegt in
//! `billings-core` und `billings-carddav`.

use crate::contacts::{ContactRegistry, DEFAULT_SOURCE, Secrets, blocking, build_source};
use crate::secrets::{SecretStore, keychain_account, server_url_for};
use billings_carddav::source::SOURCE_ID as CARDDAV;
use billings_carddav::{CardDavError, Credentials, discover};
use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::services::contact_account::{ContactAccount, ContactAccountInput};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use ts_rs::TS;

type R<T> = Result<T, CoreError>;

/// Fest hinterlegt; das Frontend übergibt keine Adresse.
const APPLE_ACCOUNT_URL: &str = "https://account.apple.com";

/// Zustand des Abschnitts „Kontakte“. Enthält nie ein Passwort.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactsIntegration {
    pub active: Option<String>,
    pub mac_available: bool,
    pub carddav: Option<ContactAccount>,
    pub has_password: bool,
}

/// Ein beim Verbindungstest gefundenes Adressbuch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AddressBookInfo {
    pub url: String,
    pub name: String,
    pub count: u32,
}

impl From<billings_carddav::AddressBookInfo> for AddressBookInfo {
    fn from(b: billings_carddav::AddressBookInfo) -> Self {
        Self {
            url: b.url,
            name: b.name,
            count: b.count,
        }
    }
}

/// Fehler des Verbindungstests mit Art als Präfix (`auth:…`), damit die Oberfläche
/// unterscheiden kann. Einzelheiten von Netzfehlern bleiben draußen.
pub(crate) fn test_error(e: CardDavError) -> CoreError {
    let kind = match &e {
        CardDavError::Auth => "auth",
        CardDavError::Network(_) => "network",
        CardDavError::NotCardDav => "notCardDav",
        CardDavError::NoAddressbook => "noAddressbook",
        CardDavError::InsecureUrl => "insecure",
    };
    CoreError::Contacts(format!("{kind}:{e}"))
}

/// Schlüsselbund-Konto eines gespeicherten Kontos.
fn account_of(a: &ContactAccount) -> String {
    keychain_account(a.provider, &a.server_url, &a.username)
}

/// Ob ein Passwort gespeichert ist. Ein Lesefehler (gesperrter Schlüsselbund, abgebrochene
/// Entsperrung) gilt als „keins“, damit der Reiter trotzdem lädt.
fn has_password(store: &dyn SecretStore, account: Option<&ContactAccount>) -> bool {
    account.is_some_and(|a| matches!(store.get(&account_of(a)), Ok(Some(_))))
}

/// Leeres Passwortfeld heißt „nicht übergeben“.
fn given(password: Option<String>) -> Option<String> {
    password.filter(|p| !p.is_empty())
}

#[tauri::command]
pub async fn integrations_contacts_get(app: AppHandle) -> R<ContactsIntegration> {
    blocking(app, |app| {
        let core = app.state::<Core>();
        let carddav = core.contact_accounts().get(CARDDAV)?;
        // Einziger Lesezugriff auf den Schlüsselbund außerhalb echter Quellzugriffe.
        let has_password = has_password(app.state::<Secrets>().0.as_ref(), carddav.as_ref());
        Ok(ContactsIntegration {
            active: core.contacts().active_source(DEFAULT_SOURCE)?,
            mac_available: cfg!(target_os = "macos"),
            carddav,
            has_password,
        })
    })
    .await
}

/// Verbindungstest (Discovery). Speichert nichts. Ohne Passwort gilt das gespeicherte.
#[tauri::command]
pub async fn integrations_carddav_test(
    app: AppHandle,
    input: ContactAccountInput,
    password: Option<String>,
) -> R<Vec<AddressBookInfo>> {
    blocking(app, move |app| {
        let start = server_url_for(input.provider, &input.server_url);
        let username = input.username.trim().to_string();
        let password = match given(password) {
            Some(p) => p,
            None => app
                .state::<Secrets>()
                .0
                .get(&keychain_account(
                    input.provider,
                    &input.server_url,
                    &username,
                ))
                .map_err(CoreError::Contacts)?
                .ok_or_else(|| CoreError::invalid("password", "Passwort fehlt"))?,
        };
        let books = discover(&start, &Credentials { username, password }).map_err(test_error)?;
        Ok(books.into_iter().map(AddressBookInfo::from).collect())
    })
    .await
}

/// Speichert das Konto; das Passwort nur, wenn übergeben. Ist CardDAV aktiv und ein neues
/// Passwort übergeben, wird die Quelle neu gebaut, damit sie es liest; sonst behält sie ihren
/// Zustand (Passwort, Cache).
#[tauri::command]
pub async fn integrations_carddav_save(
    app: AppHandle,
    input: ContactAccountInput,
    password: Option<String>,
) -> R<ContactAccount> {
    blocking(app, move |app| {
        let core = app.state::<Core>();
        let secrets = app.state::<Secrets>().0.clone();
        let reg = app.state::<ContactRegistry>();
        let _switching = reg.lock_switch();
        let accounts = core.contact_accounts();
        let existed = accounts.get(CARDDAV)?.is_some();
        let account = accounts.save(CARDDAV, input)?;
        let password = given(password);
        if let Some(password) = &password
            && let Err(e) = secrets.set(&account_of(&account), password)
        {
            // Ohne Schlüsselbund nichts speichern.
            if !existed {
                accounts.remove(CARDDAV)?;
            }
            return Err(CoreError::Contacts(e));
        }
        if password.is_some()
            && reg.get(CARDDAV).is_ok()
            && let Some((source, can_open)) = build_source(&core, CARDDAV, secrets, app)
        {
            reg.set_active(Some(source), can_open);
        }
        Ok(account)
    })
    .await
}

/// Trennt die Verbindung: Konto, Verknüpfungen und Schlüsselbund-Eintrag fallen weg; war
/// CardDAV aktiv, ist danach keine Quelle aktiv.
#[tauri::command]
pub async fn integrations_carddav_remove(app: AppHandle) -> R<()> {
    blocking(app, |app| {
        let core = app.state::<Core>();
        let reg = app.state::<ContactRegistry>();
        let _switching = reg.lock_switch();
        let account = core.contact_accounts().get(CARDDAV)?;
        core.contact_accounts().remove(CARDDAV)?;
        if reg.get(CARDDAV).is_ok() {
            reg.set_active(None, false);
        }
        if let Some(a) = account {
            app.state::<Secrets>()
                .0
                .delete(&account_of(&a))
                .map_err(CoreError::Contacts)?;
        }
        Ok(())
    })
    .await
}

/// Öffnet die Apple-Account-Seite zum Erzeugen eines App-Passworts.
#[tauri::command]
pub async fn integrations_open_apple_account(app: AppHandle) -> R<()> {
    app.opener()
        .open_url(APPLE_ACCOUNT_URL, None::<&str>)
        .map_err(|e| CoreError::Contacts(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use billings_carddav::CardDavError;

    fn message(e: CoreError) -> String {
        match e {
            CoreError::Contacts(m) => m,
            other => panic!("falscher Fehler: {other:?}"),
        }
    }

    struct LockedStore;

    impl SecretStore for LockedStore {
        fn get(&self, _: &str) -> Result<Option<String>, String> {
            Err("Schlüsselbund gesperrt".into())
        }
        fn set(&self, _: &str, _: &str) -> Result<(), String> {
            Err("Schlüsselbund gesperrt".into())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            Err("Schlüsselbund gesperrt".into())
        }
    }

    fn icloud_account() -> ContactAccount {
        ContactAccount {
            source: "carddav".into(),
            provider: billings_core::services::contact_account::CardDavProvider::ICloud,
            server_url: billings_core::services::contact_account::ICLOUD_URL.into(),
            username: "max@icloud.com".into(),
            addressbook_url: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn keychain_read_error_means_no_password() {
        assert!(!has_password(&LockedStore, Some(&icloud_account())));
    }

    #[test]
    fn has_password_reads_store_under_keychain_account() {
        let store = crate::secrets::MemoryStore::default();
        assert!(!has_password(&store, None));
        assert!(!has_password(&store, Some(&icloud_account())));
        store
            .set("max@icloud.com@contacts.icloud.com", "geheim")
            .unwrap();
        assert!(has_password(&store, Some(&icloud_account())));
    }

    #[test]
    fn test_error_prefixes() {
        let auth = message(test_error(CardDavError::Auth));
        assert!(auth.starts_with("auth:"), "{auth}");
        assert!(auth.contains("Anmeldung fehlgeschlagen"));
        assert!(message(test_error(CardDavError::Network("x".into()))).starts_with("network:"));
        assert!(message(test_error(CardDavError::NotCardDav)).starts_with("notCardDav:"));
        assert!(message(test_error(CardDavError::NoAddressbook)).starts_with("noAddressbook:"));
        assert!(message(test_error(CardDavError::InsecureUrl)).starts_with("insecure:"));
    }

    #[test]
    fn network_detail_stays_out_of_message() {
        let m = message(test_error(CardDavError::Network("geheim-detail".into())));
        assert_eq!(m, "network:Server nicht erreichbar");
    }
}
