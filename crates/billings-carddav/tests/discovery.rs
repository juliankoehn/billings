mod mock;

use base64::Engine;
use billings_carddav::testing::discover_allowing_loopback_http as discover_test;
use billings_carddav::{CardDavError, Credentials, discover};
use mock::*;
use std::sync::{Arc, Mutex};

fn creds(password: &str) -> Credentials {
    Credentials {
        username: "max@icloud.com".into(),
        password: password.into(),
    }
}

fn basic(user: &str, password: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}").as_bytes())
    )
}

fn three_cards() -> Vec<(String, String)> {
    (1..=3)
        .map(|i| (card_href(&format!("c{i}")), format!("e{i}")))
        .collect()
}

#[test]
fn discovers_icloud_via_principal_and_redirect() {
    // Zweiter Host simuliert pNN-contacts.icloud.com.
    let second = Mock::start(|req| match (req.method.as_str(), req.path.as_str()) {
        ("PROPFIND", PRINCIPAL) => home_set_reply(PRINCIPAL, HOME),
        ("PROPFIND", HOME) if req.depth() == Some("1") => home_listing_reply(HOME, &[(BOOK, None)]),
        ("PROPFIND", BOOK) if req.depth() == Some("1") => {
            Reply::multistatus(card_listing(BOOK, &three_cards()))
        }
        _ => Reply::status(404),
    });
    let second_principal = second.url(PRINCIPAL);
    let first = Mock::start(move |req| match (req.method.as_str(), req.path.as_str()) {
        ("PROPFIND", "/") if req.depth() == Some("0") => principal_reply("/", PRINCIPAL),
        ("PROPFIND", PRINCIPAL) => Reply::redirect(301, &second_principal),
        _ => Reply::status(404),
    });

    let books = discover_test(&first.url("/"), &creds("secret")).unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].name, "Kontakte");
    assert_eq!(books[0].count, 3);
    assert_eq!(books[0].url, second.url(BOOK));

    let expected = basic("max@icloud.com", "secret");
    let seen_second = second.requests();
    assert_eq!(seen_second.len(), 3, "principal, home-set, addressbook");
    for r in seen_second.iter().chain(first.requests().iter()) {
        assert_eq!(r.header("Authorization"), Some(expected.as_str()));
    }
}

#[test]
fn falls_back_to_well_known() {
    let m = Mock::start(|req| match (req.method.as_str(), req.path.as_str()) {
        ("PROPFIND", "/") => Reply::status(404),
        ("PROPFIND", "/.well-known/carddav") => Reply::redirect(301, "/dav/"),
        ("PROPFIND", "/dav/") => principal_reply("/dav/", PRINCIPAL),
        ("PROPFIND", PRINCIPAL) => home_set_reply(PRINCIPAL, HOME),
        ("PROPFIND", HOME) => home_listing_reply(HOME, &[(BOOK, Some("Arbeit"))]),
        ("PROPFIND", BOOK) => Reply::multistatus(card_listing(BOOK, &[])),
        _ => Reply::status(404),
    });
    let books = discover_test(&m.url("/"), &creds("x")).unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].name, "Arbeit");
    assert_eq!(books[0].count, 0);
    assert!(
        m.requests()
            .iter()
            .any(|r| r.path == "/.well-known/carddav")
    );
}

#[test]
fn unauthorized_is_auth_error() {
    let m = Mock::start(|_| Reply::status(401));
    assert_eq!(
        discover_test(&m.url("/"), &creds("wrong")),
        Err(CardDavError::Auth)
    );
}

#[test]
fn http_url_rejected() {
    let m = Mock::start(|_| Reply::status(500));
    // Produktions-API: kein http, auch nicht zur Loopback-Adresse.
    assert_eq!(
        discover(&m.url("/"), &creds("x")),
        Err(CardDavError::InsecureUrl)
    );
    assert_eq!(
        discover_test("http://contacts.example.com/", &creds("x")),
        Err(CardDavError::InsecureUrl)
    );
    assert!(m.requests().is_empty(), "keine Anfrage gesendet");
}

#[test]
fn redirect_to_http_refused() {
    let m = Mock::start(|_| Reply::redirect(302, "http://contacts.example.com/"));
    assert_eq!(
        discover_test(&m.url("/"), &creds("x")),
        Err(CardDavError::InsecureUrl)
    );
    assert_eq!(m.requests().len(), 1);
}

#[test]
fn basic_auth_encodes_utf8_password() {
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let s = seen.clone();
    let m = Mock::start(move |req| {
        s.lock()
            .unwrap()
            .push(req.header("Authorization").unwrap_or_default().to_string());
        Reply::status(401)
    });
    let _ = discover_test(
        &m.url("/"),
        &Credentials {
            username: "user".into(),
            password: "pä§s wört".into(),
        },
    );
    let expected = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode("user:pä§s wört".as_bytes())
    );
    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty());
    assert_eq!(seen[0], expected);
}

#[test]
fn sends_user_agent() {
    let m = Mock::start(|_| Reply::status(401));
    let _ = discover_test(&m.url("/"), &creds("x"));
    let ua = m.requests()[0].header("User-Agent").unwrap().to_string();
    assert!(ua.starts_with("Billings/"), "{ua}");
}

#[test]
fn no_addressbook_is_reported() {
    let m = Mock::start(|req| match req.path.as_str() {
        "/" => principal_reply("/", PRINCIPAL),
        PRINCIPAL => home_set_reply(PRINCIPAL, HOME),
        HOME => home_listing_reply(HOME, &[]),
        _ => Reply::status(404),
    });
    assert_eq!(
        discover_test(&m.url("/"), &creds("x")),
        Err(CardDavError::NoAddressbook)
    );
}

#[test]
fn not_carddav_when_nothing_found() {
    let m = Mock::start(|_| Reply::status(404));
    assert_eq!(
        discover_test(&m.url("/"), &creds("x")),
        Err(CardDavError::NotCardDav)
    );
}

#[test]
fn credentials_debug_masks_password() {
    let dbg = format!("{:?}", creds("geheim"));
    assert!(dbg.contains("***"));
    assert!(!dbg.contains("geheim"));
}
