//! Tauri-Befehle für Einstellungen › Integrationen. Übersetzen nur; Logik liegt in
//! `billings-core` und `billings-carddav`.

use crate::contacts::{ContactRegistry, DEFAULT_SOURCE, Secrets, blocking, build_source};
use crate::secrets::account_key;
use billings_carddav::source::SOURCE_ID as CARDDAV;
use billings_carddav::{CardDavError, Credentials, discover};
use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::services::contact_account::{
    CardDavProvider, ContactAccount, ContactAccountInput, ICLOUD_URL,
};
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

/// Startpunkt der Discovery: bei iCloud fest, sonst die eingegebene Adresse.
fn start_url(input: &ContactAccountInput) -> String {
    match input.provider {
        CardDavProvider::ICloud => ICLOUD_URL.to_string(),
        CardDavProvider::Generic => input.server_url.trim().to_string(),
    }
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
        let has_password = match &carddav {
            Some(a) => app
                .state::<Secrets>()
                .0
                .get(&account_key(&a.username, &a.server_url))
                .map_err(CoreError::Contacts)?
                .is_some(),
            None => false,
        };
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
        let start = start_url(&input);
        let username = input.username.trim().to_string();
        let password = match given(password) {
            Some(p) => p,
            None => app
                .state::<Secrets>()
                .0
                .get(&account_key(&username, &start))
                .map_err(CoreError::Contacts)?
                .ok_or_else(|| CoreError::invalid("password", "Passwort fehlt"))?,
        };
        let books = discover(&start, &Credentials { username, password }).map_err(test_error)?;
        Ok(books.into_iter().map(AddressBookInfo::from).collect())
    })
    .await
}

/// Speichert das Konto; das Passwort nur, wenn übergeben. Ist CardDAV aktiv, wird die Quelle
/// neu gebaut, damit sie das neue Passwort liest.
#[tauri::command]
pub async fn integrations_carddav_save(
    app: AppHandle,
    input: ContactAccountInput,
    password: Option<String>,
) -> R<ContactAccount> {
    blocking(app, move |app| {
        let core = app.state::<Core>();
        let secrets = app.state::<Secrets>().0.clone();
        let accounts = core.contact_accounts();
        let existed = accounts.get(CARDDAV)?.is_some();
        let account = accounts.save(CARDDAV, input)?;
        if let Some(password) = given(password)
            && let Err(e) = secrets.set(
                &account_key(&account.username, &account.server_url),
                &password,
            )
        {
            // Ohne Schlüsselbund nichts speichern.
            if !existed {
                accounts.remove(CARDDAV)?;
            }
            return Err(CoreError::Contacts(e));
        }
        let reg = app.state::<ContactRegistry>();
        if reg.get(CARDDAV).is_ok()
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
        let account = core.contact_accounts().get(CARDDAV)?;
        core.contact_accounts().remove(CARDDAV)?;
        let reg = app.state::<ContactRegistry>();
        if reg.get(CARDDAV).is_ok() {
            reg.set_active(None, false);
        }
        if let Some(a) = account {
            app.state::<Secrets>()
                .0
                .delete(&account_key(&a.username, &a.server_url))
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
