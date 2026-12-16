//! `CardDavSource`: `ContactSource` über ein CardDAV-Adressbuch mit 60-s-Cache im Speicher.

use crate::discovery::{discover_with, list_cards};
use crate::http::{CardDavError, Client, Credentials, Policy, href_path, parse_url};
use crate::vcard::map_vcard;
use crate::xml;
use billings_core::contact::{Availability, Contact, ContactError, ContactSource, ContactSummary};
use billings_core::services::contact_account::CardDavProvider;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const SOURCE_ID: &str = "carddav";
const ICLOUD_WEB: &str = "https://www.icloud.com/contacts/";
const CACHE_TTL: Duration = Duration::from_secs(60);
const MULTIGET_BATCH: usize = 100;

/// Liefert das Passwort erst beim ersten echten Zugriff (z. B. aus dem Schlüsselbund).
/// `Ok(None)`: kein Passwort gespeichert (Anmeldung nötig). `Err`: konnte nicht gelesen
/// werden (z. B. Schlüsselbund gesperrt) – das ist keine abgelaufene Anmeldung.
pub trait PasswordProvider: Send + Sync {
    fn password(&self) -> Result<Option<String>, String>;
}

/// Öffnet eine Adresse im Browser (von der Desktop-App übergeben).
pub type Opener = Box<dyn Fn(&str) + Send + Sync>;
type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// Karten im Speicher. Kein Cache auf der Festplatte.
struct Cache {
    loaded_at: Instant,
    /// external_id → (href, etag, Kontakt)
    cards: HashMap<String, (String, String, Contact)>,
    /// Karten ohne Kontakt (z. B. Gruppen): href → etag, damit sie nicht erneut geladen werden.
    skipped: HashMap<String, String>,
}

pub struct CardDavSource {
    provider: CardDavProvider,
    server_url: String,
    username: String,
    /// Gespeichertes Adressbuch. `None` bei älteren Konten: dann beim ersten echten Zugriff
    /// per Discovery ermittelt (erstes Adressbuch) und in `resolved_book` gemerkt.
    addressbook_url: Option<String>,
    resolved_book: Mutex<Option<String>>,
    password_provider: Box<dyn PasswordProvider>,
    password: Mutex<Option<String>>,
    opener: Option<Opener>,
    denied: AtomicBool,
    cache: Mutex<Option<Cache>>,
    clock: Clock,
    policy: Policy,
}

impl fmt::Debug for CardDavSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CardDavSource")
            .field("provider", &self.provider)
            .field("server_url", &self.server_url)
            .field("username", &self.username)
            .field("addressbook_url", &self.addressbook_url)
            .finish_non_exhaustive()
    }
}

impl CardDavSource {
    /// Macht keine Anfrage und fragt nicht nach dem Passwort.
    pub fn new(
        provider: CardDavProvider,
        server_url: String,
        username: String,
        addressbook_url: Option<String>,
        password: Box<dyn PasswordProvider>,
        opener: Option<Opener>,
    ) -> Self {
        Self {
            provider,
            server_url,
            username,
            addressbook_url,
            resolved_book: Mutex::new(None),
            password_provider: password,
            password: Mutex::new(None),
            opener,
            denied: AtomicBool::new(false),
            cache: Mutex::new(None),
            clock: Arc::new(Instant::now),
            policy: Policy {
                icloud: provider == CardDavProvider::ICloud,
                ..Policy::default()
            },
        }
    }

    /// „Im Adressbuch bearbeiten“ ist nur bei iCloud mit Öffner möglich.
    pub fn can_open(&self) -> bool {
        self.provider == CardDavProvider::ICloud && self.opener.is_some()
    }

    /// Nur für Tests: injizierbare Uhr für den 60-s-Cache.
    #[cfg(any(test, feature = "test-util"))]
    pub fn with_clock(mut self, clock: Arc<dyn Fn() -> Instant + Send + Sync>) -> Self {
        self.clock = clock;
        self
    }

    /// Nur für Tests: erlaubt `http://` zu 127.0.0.1/localhost (Mock-Server).
    #[cfg(any(test, feature = "test-util"))]
    pub fn allow_loopback_http(mut self) -> Self {
        self.policy.allow_loopback_http = true;
        self
    }

    /// Fehlendes Passwort setzt `Denied`; ein Lesefehler ist `Other` und ändert nichts.
    fn credentials(&self) -> Result<Credentials, ContactError> {
        let mut pw = self.password.lock().unwrap_or_else(|e| e.into_inner());
        if pw.is_none() {
            *pw = self.password_provider.password().map_err(|e| {
                ContactError::Other(format!(
                    "Passwort konnte nicht aus dem Schlüsselbund gelesen werden ({e})"
                ))
            })?;
        }
        match pw.as_ref() {
            Some(p) => Ok(Credentials {
                username: self.username.clone(),
                password: p.clone(),
            }),
            None => {
                self.denied.store(true, Ordering::SeqCst);
                Err(ContactError::PermissionDenied)
            }
        }
    }

    /// Übersetzt Fehler; 401/403 setzen `Denied`.
    fn fail(&self, e: CardDavError) -> ContactError {
        match e {
            CardDavError::Auth => {
                self.denied.store(true, Ordering::SeqCst);
                // Beim nächsten Zugriff neu lesen, falls es inzwischen ersetzt wurde.
                *self.password.lock().unwrap_or_else(|e| e.into_inner()) = None;
                ContactError::PermissionDenied
            }
            other => ContactError::Other(other.to_string()),
        }
    }

    /// Cache, höchstens 60 s alt. Fehler lassen den alten Cache unangetastet.
    fn load(&self) -> Result<MutexGuard<'_, Option<Cache>>, ContactError> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let now = (self.clock)();
        let fresh = cache
            .as_ref()
            .is_some_and(|c| now.saturating_duration_since(c.loaded_at) < CACHE_TTL);
        if !fresh {
            let creds = self.credentials()?;
            let next = self
                .refresh(&creds, cache.as_ref(), now)
                .map_err(|e| self.fail(e))?;
            self.denied.store(false, Ordering::SeqCst);
            *cache = Some(next);
        }
        Ok(cache)
    }

    /// Adresse des Adressbuchs; nie die Server-Adresse. Ohne gespeicherte Adresse einmalig
    /// per Discovery (erstes Adressbuch), danach aus dem Speicher.
    fn book_url(&self, creds: &Credentials) -> Result<String, CardDavError> {
        if let Some(url) = &self.addressbook_url {
            return Ok(url.clone());
        }
        let mut resolved = self.resolved_book.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(url) = resolved.as_ref() {
            return Ok(url.clone());
        }
        let first = discover_with(&self.server_url, creds, self.policy)?
            .into_iter()
            .next()
            .ok_or(CardDavError::NoAddressbook)?;
        *resolved = Some(first.url.clone());
        Ok(first.url)
    }

    fn refresh(
        &self,
        creds: &Credentials,
        old: Option<&Cache>,
        now: Instant,
    ) -> Result<Cache, CardDavError> {
        let book_url = self.book_url(creds)?;
        let client = Client::new(&book_url, creds, self.policy)?;
        let listing = list_cards(&client, &book_url)?;

        let by_href: HashMap<&str, &str> = old
            .map(|c| {
                c.cards
                    .iter()
                    .map(|(id, (href, _, _))| (href.as_str(), id.as_str()))
                    .collect()
            })
            .unwrap_or_default();
        let mut cards = HashMap::new();
        let mut skipped = HashMap::new();
        let mut to_fetch = Vec::new();
        let mut listed_etags = HashMap::new();
        for entry in listing {
            let unchanged = !entry.etag.is_empty();
            let reused = unchanged
                && old.is_some_and(|c| {
                    if let Some(id) = by_href.get(entry.path.as_str())
                        && let Some(hit) = c.cards.get(*id)
                        && hit.1 == entry.etag
                    {
                        cards.insert((*id).to_string(), hit.clone());
                        true
                    } else if c.skipped.get(&entry.path) == Some(&entry.etag) {
                        skipped.insert(entry.path.clone(), entry.etag.clone());
                        true
                    } else {
                        false
                    }
                });
            if !reused {
                listed_etags.insert(entry.path.clone(), entry.etag);
                to_fetch.push((entry.path, entry.href));
            }
        }

        let book_path = href_path(&book_url, &book_url);
        let book_dir = format!("{}/", book_path.trim_end_matches('/'));
        for batch in to_fetch.chunks(MULTIGET_BATCH) {
            // Angefragt wird mit der Kodierung des Servers, verglichen wird dekodiert.
            let body = xml::multiget(batch.iter().map(|(_, href)| href.as_str()));
            let res = client.report(&book_url, &body)?;
            let mut pending: HashSet<&str> = batch.iter().map(|(path, _)| path.as_str()).collect();
            for r in res.multistatus()? {
                let path = href_path(&res.url, &r.href);
                pending.remove(path.as_str());
                // Nur ein ausdrückliches 404 heißt „gelöscht“; alles andere ist „konnte nicht laden“.
                if let Some(s) = r.status.filter(|s| !(200..300).contains(s)) {
                    if s == 404 {
                        continue;
                    }
                    return Err(CardDavError::Network(format!("HTTP {s} für eine Karte")));
                }
                let Some(data) = r.props.address_data else {
                    // Nur ein 404 auf `address-data` selbst heißt „gelöscht“, nicht eines auf
                    // irgendeine andere Eigenschaft.
                    if r.failed_propstats
                        .iter()
                        .any(|p| p.status == 404 && p.address_data)
                    {
                        continue;
                    }
                    return Err(CardDavError::Network(
                        "Karte ohne Inhalt in der Antwort".into(),
                    ));
                };
                let etag = r
                    .props
                    .etag
                    .or_else(|| listed_etags.get(&path).cloned())
                    .unwrap_or_default();
                let fallback = path.strip_prefix(&book_dir).unwrap_or(&path).to_string();
                match map_vcard(SOURCE_ID, &data, &fallback) {
                    Some(c) => {
                        cards.insert(c.reference.external_id.clone(), (path, etag, c));
                    }
                    None => {
                        skipped.insert(path, etag);
                    }
                }
            }
            if !pending.is_empty() {
                return Err(CardDavError::Network(format!(
                    "{} Karten fehlen in der Antwort",
                    pending.len()
                )));
            }
        }
        Ok(Cache {
            loaded_at: now,
            cards,
            skipped,
        })
    }
}

fn label_of(c: &Contact) -> String {
    if c.organization.trim().is_empty() {
        format!("{} {}", c.given_name.trim(), c.family_name.trim())
            .trim()
            .to_string()
    } else {
        c.organization.trim().to_string()
    }
}

fn haystack(c: &Contact) -> String {
    let mut s = format!("{} {} {}", c.given_name, c.family_name, c.organization);
    for e in &c.emails {
        s.push(' ');
        s.push_str(&e.address);
    }
    s.to_lowercase()
}

impl ContactSource for CardDavSource {
    fn id(&self) -> &'static str {
        SOURCE_ID
    }

    fn name(&self) -> String {
        match self.provider {
            CardDavProvider::ICloud => "iCloud-Kontakte".into(),
            CardDavProvider::Generic => {
                let host = parse_url(&self.server_url)
                    .map(|p| p.host)
                    .unwrap_or_else(|| self.server_url.clone());
                format!("CardDAV ({host})")
            }
        }
    }

    /// Ohne Netz und ohne Passwortabfrage.
    fn availability(&self) -> Availability {
        if self.denied.load(Ordering::SeqCst) {
            Availability::Denied
        } else {
            Availability::Available
        }
    }

    fn request_access(&self) -> Result<Availability, ContactError> {
        let creds = match self.credentials() {
            Ok(c) => c,
            Err(ContactError::PermissionDenied) => return Ok(Availability::Denied),
            Err(e) => return Err(e),
        };
        match discover_with(&self.server_url, &creds, self.policy) {
            Ok(_) => {
                self.denied.store(false, Ordering::SeqCst);
                Ok(Availability::Available)
            }
            Err(CardDavError::Auth) => {
                self.fail(CardDavError::Auth);
                Ok(Availability::Denied)
            }
            Err(e) => Err(self.fail(e)),
        }
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError> {
        let cache = self.load()?;
        let Some(cache) = cache.as_ref() else {
            return Ok(Vec::new());
        };
        let q = query.trim().to_lowercase();
        let mut hits: Vec<(String, &Contact)> = cache
            .cards
            .values()
            .map(|(_, _, c)| c)
            .filter(|c| q.is_empty() || haystack(c).contains(&q))
            .map(|c| (label_of(c), c))
            .collect();
        hits.sort_by(|(la, a), (lb, b)| {
            la.to_lowercase()
                .cmp(&lb.to_lowercase())
                .then_with(|| a.reference.external_id.cmp(&b.reference.external_id))
        });
        Ok(hits
            .into_iter()
            .take(limit)
            .map(|(label, c)| ContactSummary {
                reference: c.reference.clone(),
                label,
                subtitle: c
                    .addresses
                    .first()
                    .map(|a| a.city.clone())
                    .unwrap_or_default(),
            })
            .collect())
    }

    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError> {
        let cache = self.load()?;
        Ok(cache
            .as_ref()
            .and_then(|c| c.cards.get(external_id))
            .map(|(_, _, c)| c.clone()))
    }

    fn open_in_app(&self, _external_id: &str) -> Result<(), ContactError> {
        match (&self.provider, &self.opener) {
            (CardDavProvider::ICloud, Some(open)) => {
                open(ICLOUD_WEB);
                Ok(())
            }
            _ => Err(ContactError::Unavailable),
        }
    }
}
