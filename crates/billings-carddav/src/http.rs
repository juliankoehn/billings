//! Blockierender HTTP-Client für CardDAV: Basic-Auth, eigene Methoden
//! (`PROPFIND`, `REPORT`), Weiterleitungen selbst verfolgt (max. 5, nur https,
//! nur derselbe Anbieter, gleiche Zugangsdaten). Loggt nichts.

use crate::xml::{DavResponse, parse_multistatus};
use base64::Engine;
use std::fmt;
use std::time::Duration;
use ureq::http::{Method, Request, Uri};

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 5;
/// Obergrenze für einen Antwortkörper (multiget mit 100 Karten samt Fotos).
const BODY_LIMIT: u64 = 256 * 1024 * 1024;

/// Zugangsdaten. `Debug` zeigt das Passwort nie.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"***")
            .finish()
    }
}

/// Fehler von Discovery und Laden. Die Texte sind die der Oberfläche.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CardDavError {
    #[error(
        "Anmeldung fehlgeschlagen. Erzeuge ein neues App-Passwort – nach einer Änderung des Apple-ID-Passworts werden alle App-Passwörter ungültig."
    )]
    Auth,
    /// Die Einzelheit (z. B. „Verbindung abgelehnt“) steht nur im Feld, nicht im Text.
    #[error("Server nicht erreichbar")]
    Network(String),
    #[error("Unter dieser Adresse wurde kein Adressbuch gefunden")]
    NotCardDav,
    #[error("In diesem Konto wurde kein Adressbuch gefunden")]
    NoAddressbook,
    #[error("Die Server-Adresse muss mit https:// beginnen")]
    InsecureUrl,
}

/// Welche Adressen der Client ansprechen darf.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Policy {
    /// Nur über das Feature `test-util` erreichbar: `http://` zu 127.0.0.1/localhost
    /// für den Mock-Server. Produktion lehnt jedes `http://` ab.
    pub allow_loopback_http: bool,
    /// Konfigurierter Anbieter iCloud: Zugangsdaten dürfen auch an `*.icloud.com`.
    pub icloud: bool,
}

pub(crate) struct Parsed {
    pub scheme: String,
    pub host: String,
    /// Ausdrücklicher Port oder der Standard des Schemas (443/80).
    pub port: u16,
    pub authority: String,
    pub path: String,
}

pub(crate) fn parse_url(url: &str) -> Option<Parsed> {
    let uri: Uri = url.parse().ok()?;
    let scheme = uri.scheme_str()?.to_ascii_lowercase();
    let host = uri.host()?.trim_end_matches('.').to_ascii_lowercase();
    let port = uri
        .port_u16()
        .unwrap_or(if scheme == "http" { 80 } else { 443 });
    let authority = uri.authority()?.as_str().to_string();
    let path = uri.path().to_string();
    Some(Parsed {
        scheme,
        host,
        port,
        authority,
        path,
    })
}

/// Löst eine href oder `Location` gegen die Adresse auf, von der sie kam.
pub(crate) fn resolve(base: &str, href: &str) -> String {
    let href = href.trim();
    let lower = href.get(..8).unwrap_or(href).to_ascii_lowercase();
    if lower.starts_with("http:") || lower.starts_with("https:") {
        return href.to_string();
    }
    let Some(b) = parse_url(base) else {
        return href.to_string();
    };
    if let Some(rest) = href.strip_prefix("//") {
        return format!("{}://{rest}", b.scheme);
    }
    if href.starts_with('/') {
        return format!("{}://{}{href}", b.scheme, b.authority);
    }
    let dir = match b.path.rfind('/') {
        Some(i) => &b.path[..=i],
        None => "/",
    };
    format!("{}://{}{dir}{href}", b.scheme, b.authority)
}

/// Pfad einer href (absolut oder relativ), aufgelöst gegen `base`, wie gesendet (nicht dekodiert).
/// Für Anfragen an den Server.
pub(crate) fn href_request_path(base: &str, href: &str) -> String {
    parse_url(&resolve(base, href))
        .map(|p| p.path)
        .unwrap_or_else(|| href.to_string())
}

/// Pfad einer href zum Vergleichen: aufgelöst gegen `base` und prozent-dekodiert, damit
/// `a%40b.vcf` und `a@b.vcf` (unterschiedlich kodiert in PROPFIND und REPORT) gleich sind.
pub(crate) fn href_path(base: &str, href: &str) -> String {
    percent_decode(&href_request_path(base, href))
}

/// Dekodiert `%XX`. Ungültige Folgen und ungültiges UTF-8 bleiben unverändert.
pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s
                .get(i + 1..i + 3)
                .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}

pub(crate) fn is_icloud_host(host: &str) -> bool {
    host == "icloud.com" || host.ends_with(".icloud.com")
}

/// Zugangsdaten gehen nur an genau denselben Host und Port wie die erste Adresse,
/// beim konfigurierten Anbieter iCloud außerdem an `icloud.com`/`*.icloud.com`
/// (`pNN-contacts.icloud.com`). Keine sonstigen Unterdomänen.
pub(crate) fn same_provider(origin: (&str, u16), target: (&str, u16), icloud: bool) -> bool {
    origin == target || (icloud && is_icloud_host(target.0))
}

pub(crate) struct Response {
    pub status: u16,
    /// Adresse nach allen Weiterleitungen.
    pub url: String,
    pub body: String,
}

impl Response {
    pub fn is_multistatus(&self) -> bool {
        self.status == 207
    }

    pub fn multistatus(&self) -> Result<Vec<DavResponse>, CardDavError> {
        if !self.is_multistatus() {
            return Err(status_error(self.status));
        }
        parse_multistatus(&self.body).map_err(|_| CardDavError::NotCardDav)
    }
}

pub(crate) fn status_error(status: u16) -> CardDavError {
    match status {
        401 | 403 => CardDavError::Auth,
        500.. => CardDavError::Network(format!("HTTP {status}")),
        _ => CardDavError::NotCardDav,
    }
}

pub(crate) struct Client {
    agent: ureq::Agent,
    auth: String,
    policy: Policy,
    /// Host und Port der ersten Adresse; nur dorthin (bzw. zum selben Anbieter) gehen Zugangsdaten.
    origin: (String, u16),
}

impl Client {
    /// Prüft die Startadresse, bevor irgendetwas gesendet wird.
    pub fn new(start_url: &str, creds: &Credentials, policy: Policy) -> Result<Self, CardDavError> {
        let start = parse_url(start_url).ok_or(CardDavError::NotCardDav)?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .allow_non_standard_methods(true)
            .timeout_global(Some(TIMEOUT))
            .user_agent(concat!("Billings/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let raw = format!("{}:{}", creds.username, creds.password);
        let client = Client {
            agent,
            auth: format!(
                "Basic {}",
                base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
            ),
            policy,
            origin: (start.host, start.port),
        };
        client.check(start_url)?;
        Ok(client)
    }

    fn check(&self, url: &str) -> Result<(), CardDavError> {
        let p = parse_url(url).ok_or(CardDavError::NotCardDav)?;
        let secure = p.scheme == "https"
            || (p.scheme == "http" && self.policy.allow_loopback_http && is_loopback(&p.host));
        if !secure {
            return Err(CardDavError::InsecureUrl);
        }
        // Nur Tests: der Mock läuft auf mehreren Loopback-Ports.
        let test_loopback =
            self.policy.allow_loopback_http && is_loopback(&self.origin.0) && is_loopback(&p.host);
        if !test_loopback
            && !same_provider(
                (&self.origin.0, self.origin.1),
                (&p.host, p.port),
                self.policy.icloud,
            )
        {
            return Err(CardDavError::NotCardDav);
        }
        Ok(())
    }

    /// Sendet eine Anfrage und folgt Weiterleitungen. 401/403 → `Auth`.
    pub fn send(
        &self,
        method: &str,
        url: &str,
        depth: Option<&str>,
        body: &str,
    ) -> Result<Response, CardDavError> {
        let method = Method::from_bytes(method.as_bytes())
            .map_err(|_| CardDavError::Network("ungültige Methode".into()))?;
        let mut url = url.to_string();
        for _ in 0..=MAX_REDIRECTS {
            self.check(&url)?;
            let mut req = Request::builder()
                .method(method.clone())
                .uri(url.as_str())
                .header("Authorization", self.auth.as_str())
                .header("Content-Type", "application/xml; charset=utf-8");
            if let Some(d) = depth {
                req = req.header("Depth", d);
            }
            let req = req
                .body(body.to_string())
                .map_err(|_| CardDavError::NotCardDav)?;
            let mut res = self
                .agent
                .run(req)
                .map_err(|e| CardDavError::Network(e.to_string()))?;
            let status = res.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let location = res
                    .headers()
                    .get("Location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or(CardDavError::NotCardDav)?;
                url = resolve(&url, location);
                continue;
            }
            if matches!(status, 401 | 403) {
                return Err(CardDavError::Auth);
            }
            let body = res
                .body_mut()
                .with_config()
                .limit(BODY_LIMIT)
                .read_to_string()
                .map_err(|e| CardDavError::Network(e.to_string()))?;
            return Ok(Response { status, url, body });
        }
        Err(CardDavError::Network("zu viele Weiterleitungen".into()))
    }

    pub fn propfind(&self, url: &str, depth: &str, body: &str) -> Result<Response, CardDavError> {
        self.send("PROPFIND", url, Some(depth), body)
    }

    pub fn report(&self, url: &str, body: &str) -> Result<Response, CardDavError> {
        self.send("REPORT", url, Some("1"), body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn href_path_is_percent_decoded() {
        let base = "https://dav.example.org/book/";
        assert_eq!(href_path(base, "/book/a%40b.vcf"), "/book/a@b.vcf");
        assert_eq!(href_path(base, "a%40b.vcf"), "/book/a@b.vcf");
        assert_eq!(href_path(base, "/book/a@b.vcf"), "/book/a@b.vcf");
        assert_eq!(
            href_path(base, "/book/M%C3%BCller%20X.vcf"),
            "/book/Müller X.vcf"
        );
        // Ungültige Folgen bleiben stehen.
        assert_eq!(percent_decode("a%zz%4"), "a%zz%4");
        assert_eq!(percent_decode("%+1"), "%+1");
        // Für Anfragen bleibt die Kodierung des Servers erhalten.
        assert_eq!(
            href_request_path(base, "/book/a%40b.vcf"),
            "/book/a%40b.vcf"
        );
    }

    #[test]
    fn resolves_hrefs() {
        let base = "https://p42-contacts.icloud.com:443/123/carddav/";
        assert_eq!(
            resolve(base, "/123/carddav/card/"),
            "https://p42-contacts.icloud.com:443/123/carddav/card/"
        );
        assert_eq!(
            resolve(base, "card/a.vcf"),
            "https://p42-contacts.icloud.com:443/123/carddav/card/a.vcf"
        );
        assert_eq!(
            resolve(base, "https://x.icloud.com/y"),
            "https://x.icloud.com/y"
        );
        assert_eq!(href_path(base, "https://x.icloud.com/y/z.vcf"), "/y/z.vcf");
    }

    #[test]
    fn provider_rules() {
        // Generic: nur exakt derselbe Host und Port.
        assert!(same_provider(
            ("dav.example.com", 443),
            ("dav.example.com", 443),
            false
        ));
        assert!(!same_provider(
            ("dav.example.com", 443),
            ("dav.example.com", 8443),
            false
        ));
        assert!(!same_provider(
            ("fastmail.com", 443),
            ("carddav.fastmail.com", 443),
            false
        ));
        assert!(!same_provider(
            ("dav.example.com", 443),
            ("example.com", 443),
            false
        ));
        assert!(!same_provider(
            ("contacts.icloud.com", 443),
            ("p42-contacts.icloud.com", 443),
            false
        ));
        // iCloud: icloud.com und *.icloud.com.
        assert!(same_provider(
            ("contacts.icloud.com", 443),
            ("p42-contacts.icloud.com", 443),
            true
        ));
        assert!(same_provider(
            ("contacts.icloud.com", 443),
            ("icloud.com", 443),
            true
        ));
        assert!(!same_provider(
            ("contacts.icloud.com", 443),
            ("evil.example.com", 443),
            true
        ));
        assert!(!same_provider(
            ("contacts.icloud.com", 443),
            ("icloud.com.evil.example", 443),
            true
        ));
        assert!(!same_provider(
            ("contacts.icloud.com", 443),
            ("evilicloud.com", 443),
            true
        ));
    }

    #[test]
    fn scheme_only_marks_absolute_hrefs() {
        let base = "https://dav.example.com/book/";
        assert_eq!(
            resolve(base, "/x?r=https://evil"),
            "https://dav.example.com/x?r=https://evil"
        );
        assert_eq!(href_path(base, "/x?r=https://evil"), "/x");
        assert_eq!(resolve(base, "HTTPS://Other/y"), "HTTPS://Other/y");
    }

    #[test]
    fn production_policy_rejects_http_even_to_loopback() {
        let creds = Credentials {
            username: "u".into(),
            password: "p".into(),
        };
        assert!(matches!(
            Client::new("http://127.0.0.1:1/", &creds, Policy::default()),
            Err(CardDavError::InsecureUrl)
        ));
        let test = Policy {
            allow_loopback_http: true,
            ..Policy::default()
        };
        assert!(Client::new("http://127.0.0.1:1/", &creds, test).is_ok());
        assert!(matches!(
            Client::new("http://example.com/", &creds, test),
            Err(CardDavError::InsecureUrl)
        ));
    }

    #[test]
    fn foreign_host_redirect_refused() {
        let creds = Credentials {
            username: "u".into(),
            password: "p".into(),
        };
        let icloud = Policy {
            icloud: true,
            ..Policy::default()
        };
        let c = Client::new("https://contacts.icloud.com/", &creds, icloud).unwrap();
        assert!(c.check("https://p42-contacts.icloud.com/x").is_ok());
        assert_eq!(
            c.check("https://evil.example.com/"),
            Err(CardDavError::NotCardDav)
        );
        let g = Client::new("https://dav.example.com/", &creds, Policy::default()).unwrap();
        assert!(g.check("https://dav.example.com:443/a").is_ok());
        assert_eq!(
            g.check("https://cloud.dav.example.com/"),
            Err(CardDavError::NotCardDav)
        );
        assert_eq!(
            g.check("https://dav.example.com:8443/"),
            Err(CardDavError::NotCardDav)
        );
    }
}
