//! Discovery: Startpunkt → `current-user-principal` (Rückfall `/.well-known/carddav`)
//! → `addressbook-home-set` → Adressbücher mit Anzahl der Karten.

use crate::http::{
    CardDavError, Client, Credentials, Policy, href_path, href_request_path, is_icloud_host,
    parse_url, resolve,
};
use crate::xml;

/// Ein gefundenes Adressbuch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressBookInfo {
    pub url: String,
    pub name: String,
    pub count: u32,
}

const DEFAULT_NAME: &str = "Kontakte";

/// Sucht die Adressbücher des Kontos. Nur `https://`.
pub fn discover(
    start_url: &str,
    creds: &Credentials,
) -> Result<Vec<AddressBookInfo>, CardDavError> {
    discover_with(start_url, creds, Policy::default())
}

pub(crate) fn discover_with(
    start_url: &str,
    creds: &Credentials,
    mut policy: Policy,
) -> Result<Vec<AddressBookInfo>, CardDavError> {
    // `discover` kennt den Anbieter nicht: der iCloud-Startpunkt bedeutet iCloud.
    policy.icloud |= parse_url(start_url).is_some_and(|p| is_icloud_host(&p.host));
    let client = Client::new(start_url, creds, policy)?;
    let principal = match find_principal(&client, start_url)? {
        Some(p) => p,
        None => {
            let origin = parse_url(start_url).ok_or(CardDavError::NotCardDav)?;
            let well_known = format!(
                "{}://{}/.well-known/carddav",
                origin.scheme, origin.authority
            );
            find_principal(&client, &well_known)?.ok_or(CardDavError::NotCardDav)?
        }
    };

    let res = client.propfind(&principal, "0", &xml::propfind_home_set())?;
    let home = res
        .multistatus()?
        .into_iter()
        .find_map(|r| r.props.home_set)
        .map(|h| resolve(&res.url, &h))
        .ok_or(CardDavError::NotCardDav)?;

    let res = client.propfind(&home, "1", &xml::propfind_collections())?;
    let mut books = Vec::new();
    for r in res.multistatus()? {
        if !r.props.is_addressbook {
            continue;
        }
        let url = resolve(&res.url, &r.href);
        let name = r
            .props
            .displayname
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| DEFAULT_NAME.to_string());
        let count = list_cards(&client, &url)?.len() as u32;
        books.push(AddressBookInfo { url, name, count });
    }
    if books.is_empty() {
        return Err(CardDavError::NoAddressbook);
    }
    Ok(books)
}

/// `current-user-principal` an `url`; `None` bei 404 und Ähnlichem oder ohne Ergebnis.
fn find_principal(client: &Client, url: &str) -> Result<Option<String>, CardDavError> {
    let res = client.propfind(url, "0", &xml::propfind_principal())?;
    if res.status >= 500 {
        return Err(CardDavError::Network(format!("HTTP {}", res.status)));
    }
    if !res.is_multistatus() {
        return Ok(None);
    }
    let Ok(responses) = res.multistatus() else {
        return Ok(None);
    };
    Ok(responses
        .into_iter()
        .find_map(|r| r.props.principal)
        .map(|p| resolve(&res.url, &p)))
}

/// Eine Karte im Adressbuch: Pfad (dekodiert, zum Vergleichen), Pfad wie vom Server gelistet
/// (für Anfragen) und ETag.
pub(crate) struct CardEntry {
    pub path: String,
    pub href: String,
    pub etag: String,
}

/// `PROPFIND Depth: 1` mit `getetag` auf das Adressbuch; ohne die Sammlung selbst.
pub(crate) fn list_cards(client: &Client, book_url: &str) -> Result<Vec<CardEntry>, CardDavError> {
    let res = client.propfind(book_url, "1", &xml::propfind_etags())?;
    let book_path = href_path(&res.url, &res.url);
    let same = |a: &str, b: &str| a.trim_end_matches('/') == b.trim_end_matches('/');
    Ok(res
        .multistatus()?
        .into_iter()
        .filter(|r| !r.props.is_collection)
        .filter_map(|r| {
            let path = href_path(&res.url, &r.href);
            if same(&path, &book_path) {
                return None;
            }
            Some(CardEntry {
                path,
                href: href_request_path(&res.url, &r.href),
                etag: r.props.etag.unwrap_or_default(),
            })
        })
        .collect())
}
