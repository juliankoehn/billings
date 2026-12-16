//! Passwörter im Schlüsselbund des Systems. Nur die Desktop-App kennt den Schlüsselbund.

use billings_core::services::contact_account::{CardDavProvider, ICLOUD_URL};
#[cfg(test)]
use std::collections::HashMap;
#[cfg(test)]
use std::sync::Mutex;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};

/// Dienst der Schlüsselbund-Einträge; Konto ist `username@host` (siehe [`account_key`]).
pub const SERVICE: &str = "pro.julian.billings.carddav";

const NO_KEYCHAIN: &str =
    "Kein Schlüsselbund gefunden – Passwort kann nicht sicher gespeichert werden";

/// Ablage für Geheimnisse. Fehlertexte enthalten nie das Geheimnis.
pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// Schlüssel eines Kontos: `username@host` (Host klein, ohne Port).
pub fn account_key(username: &str, server_url: &str) -> String {
    let host = tauri::Url::parse(server_url.trim())
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_default();
    format!("{}@{host}", username.trim())
}

/// Server-Adresse eines Kontos: bei iCloud fest, sonst die eingegebene (getrimmt).
pub fn server_url_for(provider: CardDavProvider, server_url: &str) -> String {
    match provider {
        CardDavProvider::ICloud => ICLOUD_URL.to_string(),
        CardDavProvider::Generic => server_url.trim().to_string(),
    }
}

/// Schlüsselbund-Konto eines CardDAV-Kontos – an allen Stellen gleich gebildet.
pub fn keychain_account(provider: CardDavProvider, server_url: &str, username: &str) -> String {
    account_key(username, &server_url_for(provider, server_url))
}

/// Schlüsselbund des Systems (macOS-Schlüsselbund, Windows-Anmeldeinformationen,
/// Secret Service unter Linux).
pub struct KeyringStore;

impl KeyringStore {
    fn entry(account: &str) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new(SERVICE, account)
    }
}

fn describe(e: keyring::Error) -> String {
    match e {
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            NO_KEYCHAIN.to_string()
        }
        _ => "Zugriff auf den Schlüsselbund fehlgeschlagen".to_string(),
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match Self::entry(account).and_then(|e| e.get_password()) {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(describe(e)),
        }
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        Self::entry(account)
            .and_then(|e| e.set_password(secret))
            .map_err(describe)
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match Self::entry(account).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(describe(e)),
        }
    }
}

/// Speicher im Arbeitsspeicher für Tests; zählt alle Zugriffe.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryStore {
    entries: Mutex<HashMap<String, String>>,
    accesses: AtomicUsize,
}

#[cfg(test)]
impl MemoryStore {
    pub fn accesses(&self) -> usize {
        self.accesses.load(Ordering::SeqCst)
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.accesses.fetch_add(1, Ordering::SeqCst);
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.entries().get(account).cloned())
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        self.entries().insert(account.into(), secret.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        self.entries().remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrip() {
        let store = MemoryStore::default();
        assert_eq!(store.get("max@host").unwrap(), None);
        store.set("max@host", "geheim ä").unwrap();
        assert_eq!(store.get("max@host").unwrap().as_deref(), Some("geheim ä"));
        store.set("max@host", "neu").unwrap();
        assert_eq!(store.get("max@host").unwrap().as_deref(), Some("neu"));
        store.delete("max@host").unwrap();
        assert_eq!(store.get("max@host").unwrap(), None);
        // Löschen eines fehlenden Eintrags ist kein Fehler.
        store.delete("max@host").unwrap();
        assert_eq!(store.accesses(), 8);
    }

    #[test]
    fn account_key_is_username_at_host() {
        assert_eq!(
            account_key("max@icloud.com", "https://contacts.icloud.com/"),
            "max@icloud.com@contacts.icloud.com"
        );
        assert_eq!(
            account_key(" max ", "https://DAV.Example.org:8443/remote.php/dav"),
            "max@dav.example.org"
        );
    }

    #[test]
    fn keychain_account_uses_fixed_icloud_host() {
        assert_eq!(
            keychain_account(
                CardDavProvider::ICloud,
                "https://evil.example/",
                " max@icloud.com "
            ),
            "max@icloud.com@contacts.icloud.com"
        );
        assert_eq!(
            keychain_account(CardDavProvider::ICloud, "", "max@icloud.com"),
            "max@icloud.com@contacts.icloud.com"
        );
        assert_eq!(
            keychain_account(
                CardDavProvider::Generic,
                " https://dav.example.org/x ",
                "max"
            ),
            "max@dav.example.org"
        );
        assert_eq!(
            server_url_for(CardDavProvider::Generic, " https://dav.example.org/x "),
            "https://dav.example.org/x"
        );
    }

    #[test]
    fn keyring_service_name() {
        assert_eq!(SERVICE, "pro.julian.billings.carddav");
    }
}
