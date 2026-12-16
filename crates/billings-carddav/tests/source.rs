mod mock;

use billings_carddav::{CardDavSource, PasswordProvider, map_vcard};
use billings_core::contact::contract::assert_contact_source_contract;
use billings_core::contact::{Availability, ContactError, ContactSource};
use billings_core::services::contact_account::CardDavProvider;
use mock::*;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Pw {
    value: Arc<Mutex<Result<Option<String>, String>>>,
    asked: Arc<AtomicUsize>,
}

impl PasswordProvider for Pw {
    fn password(&self) -> Result<Option<String>, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.value.lock().unwrap().clone()
    }
}

fn pw(value: Option<&str>) -> (Box<dyn PasswordProvider>, Arc<AtomicUsize>) {
    let (p, asked, _) = pw_result(Ok(value.map(str::to_string)));
    (p, asked)
}

type PwValue = Arc<Mutex<Result<Option<String>, String>>>;

fn pw_result(
    value: Result<Option<String>, String>,
) -> (Box<dyn PasswordProvider>, Arc<AtomicUsize>, PwValue) {
    let asked = Arc::new(AtomicUsize::new(0));
    let value = Arc::new(Mutex::new(value));
    (
        Box::new(Pw {
            value: value.clone(),
            asked: asked.clone(),
        }),
        asked,
        value,
    )
}

struct Fixture {
    mock: Mock,
    book: SharedBook,
}

fn fixture(cards: Vec<(&str, String)>) -> Fixture {
    let book: SharedBook = Arc::default();
    {
        let mut st = book.lock().unwrap();
        for (name, card) in cards {
            st.cards
                .insert(card_href(name), (format!("{name}-1"), Some(card)));
        }
    }
    let mock = Mock::start(book_handler(book.clone()));
    Fixture { mock, book }
}

fn default_cards() -> Vec<(&'static str, String)> {
    vec![
        (
            "max",
            vcard(
                "UID-MAX",
                "Max",
                "Mustermann",
                "Max GmbH",
                "info@max.example",
                "Köln",
            ),
        ),
        (
            "erika",
            vcard(
                "UID-ERIKA",
                "Erika",
                "Musterfrau",
                "",
                "erika@example.org",
                "Bonn",
            ),
        ),
        (
            "otto",
            vcard(
                "UID-OTTO",
                "Otto",
                "Normal",
                "Normal AG",
                "otto@normal.example",
                "Berlin",
            ),
        ),
    ]
}

fn source(f: &Fixture, provider: CardDavProvider) -> CardDavSource {
    let (p, _) = pw(Some("pä§s wört"));
    CardDavSource::new(
        provider,
        f.mock.url("/"),
        "max@icloud.com".into(),
        Some(f.mock.url(BOOK)),
        p,
        None,
    )
    .allow_loopback_http()
}

type Clock = Arc<AtomicU64>;

fn with_clock(src: CardDavSource) -> (CardDavSource, Clock) {
    let base = Instant::now();
    let secs: Clock = Arc::default();
    let s = secs.clone();
    (
        src.with_clock(Arc::new(move || {
            base + Duration::from_secs(s.load(Ordering::SeqCst))
        })),
        secs,
    )
}

fn propfinds_on_book(f: &Fixture) -> usize {
    f.mock
        .requests()
        .iter()
        .filter(|r| r.method == "PROPFIND" && r.path == BOOK)
        .count()
}

#[test]
fn contract_holds() {
    let cards = default_cards();
    let known = map_vcard("carddav", &cards[0].1, "max.vcf").unwrap();
    let f = fixture(cards);
    let src = source(&f, CardDavProvider::ICloud);
    assert_contact_source_contract(&src, &known);
    assert_eq!(src.id(), "carddav");
}

#[test]
fn refresh_uses_etags() {
    let f = fixture(default_cards());
    let (src, clock) = with_clock(source(&f, CardDavProvider::ICloud));
    assert!(src.get("UID-MAX").unwrap().is_some());
    assert_eq!(f.book.lock().unwrap().multiget_hrefs.len(), 1);
    assert_eq!(f.book.lock().unwrap().multiget_hrefs[0].len(), 3);

    // Ort von Max ändert sich auf dem Server, neue ETag.
    f.book.lock().unwrap().cards.insert(
        card_href("max"),
        (
            "max-2".into(),
            Some(vcard(
                "UID-MAX",
                "Max",
                "Mustermann",
                "Max GmbH",
                "info@max.example",
                "Düsseldorf",
            )),
        ),
    );
    clock.store(61, Ordering::SeqCst);
    let c = src.get("UID-MAX").unwrap().unwrap();
    assert_eq!(c.addresses[0].city, "Düsseldorf");
    let st = f.book.lock().unwrap();
    assert_eq!(st.multiget_hrefs.len(), 2);
    assert_eq!(st.multiget_hrefs[1], vec![card_href("max")]);
    drop(st);
    // Unveränderte Karten bleiben aus dem Cache verfügbar.
    assert!(src.get("UID-OTTO").unwrap().is_some());
}

#[test]
fn cache_valid_for_60s() {
    let f = fixture(default_cards());
    let (src, clock) = with_clock(source(&f, CardDavProvider::ICloud));
    src.get("UID-MAX").unwrap();
    src.get("UID-ERIKA").unwrap();
    assert_eq!(propfinds_on_book(&f), 1);
    clock.store(59, Ordering::SeqCst);
    src.search("", 10).unwrap();
    assert_eq!(propfinds_on_book(&f), 1);
    clock.store(61, Ordering::SeqCst);
    src.search("", 10).unwrap();
    assert_eq!(propfinds_on_book(&f), 2);
    // Keine Änderungen -> kein weiteres multiget.
    assert_eq!(f.book.lock().unwrap().multiget_hrefs.len(), 1);
}

#[test]
fn multiget_batches_by_100() {
    let cards: Vec<(String, String)> = (0..250)
        .map(|i| {
            (
                format!("c{i:03}"),
                vcard(
                    &format!("UID-{i:03}"),
                    "Vor",
                    &format!("Nach{i:03}"),
                    &format!("Firma {i:03}"),
                    &format!("p{i}@example.org"),
                    "Köln",
                ),
            )
        })
        .collect();
    let f = fixture(cards.iter().map(|(n, c)| (n.as_str(), c.clone())).collect());
    let src = source(&f, CardDavProvider::ICloud);
    assert_eq!(src.search("", 25).unwrap().len(), 25);
    let st = f.book.lock().unwrap();
    assert_eq!(st.multiget_hrefs.len(), 3);
    assert_eq!(
        st.multiget_hrefs.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![100, 100, 50]
    );
}

#[test]
fn multiget_skips_missing_cards() {
    let f = fixture(default_cards());
    // Zwischen PROPFIND und multiget gelöscht: gelistet, aber 404.
    f.book
        .lock()
        .unwrap()
        .cards
        .insert(card_href("weg"), ("weg-1".into(), None));
    let src = source(&f, CardDavProvider::ICloud);
    assert!(src.get("UID-MAX").unwrap().is_some());
    assert_eq!(src.search("", 10).unwrap().len(), 3);
}

#[test]
fn multiget_skips_response_level_404() {
    let f = fixture(default_cards());
    f.book
        .lock()
        .unwrap()
        .item_status
        .insert(card_href("erika"), 404);
    let src = source(&f, CardDavProvider::ICloud);
    assert_eq!(src.get("UID-ERIKA"), Ok(None));
    assert!(src.get("UID-MAX").unwrap().is_some());
}

#[test]
fn multiget_item_error_is_not_missing() {
    let f = fixture(default_cards());
    f.book
        .lock()
        .unwrap()
        .item_status
        .insert(card_href("erika"), 503);
    let src = source(&f, CardDavProvider::ICloud);
    assert!(matches!(src.get("UID-ERIKA"), Err(ContactError::Other(_))));
}

#[test]
fn multiget_forbidden_propstat_is_not_missing() {
    let f = fixture(default_cards());
    f.book
        .lock()
        .unwrap()
        .propstat_status
        .insert(card_href("erika"), 403);
    let src = source(&f, CardDavProvider::ICloud);
    assert!(matches!(src.get("UID-ERIKA"), Err(ContactError::Other(_))));
}

#[test]
fn multiget_omitted_href_is_not_missing() {
    let f = fixture(default_cards());
    f.book.lock().unwrap().omit.push(card_href("erika"));
    let src = source(&f, CardDavProvider::ICloud);
    assert!(matches!(src.get("UID-ERIKA"), Err(ContactError::Other(_))));
}

#[test]
fn failed_refresh_keeps_old_cache_and_errs() {
    let f = fixture(default_cards());
    let (src, clock) = with_clock(source(&f, CardDavProvider::ICloud));
    assert!(src.get("UID-ERIKA").unwrap().is_some());
    {
        let mut st = f.book.lock().unwrap();
        st.cards.insert(
            card_href("erika"),
            (
                "erika-2".into(),
                Some(vcard(
                    "UID-ERIKA",
                    "Erika",
                    "Musterfrau",
                    "",
                    "e@x.org",
                    "Bonn",
                )),
            ),
        );
        st.item_status.insert(card_href("erika"), 503);
    }
    clock.store(61, Ordering::SeqCst);
    assert!(matches!(src.get("UID-ERIKA"), Err(ContactError::Other(_))));
    // Server wieder gesund: Karte wird geladen.
    f.book.lock().unwrap().item_status.clear();
    assert!(src.get("UID-ERIKA").unwrap().is_some());
}

#[test]
fn network_error_is_not_missing() {
    let f = fixture(default_cards());
    let src = source(&f, CardDavProvider::ICloud);
    drop(f);
    match src.get("UID-MAX") {
        Err(ContactError::Other(_)) => {}
        other => panic!("erwartet Err(Other), bekam {other:?}"),
    }
    assert!(matches!(src.search("", 5), Err(ContactError::Other(_))));
}

#[test]
fn auth_failure_sets_denied() {
    let f = fixture(default_cards());
    f.book.lock().unwrap().unauthorized = true;
    let src = source(&f, CardDavProvider::ICloud);
    assert_eq!(src.get("UID-MAX"), Err(ContactError::PermissionDenied));
    assert_eq!(src.availability(), Availability::Denied);
    assert_eq!(src.request_access(), Ok(Availability::Denied));

    // Nach erneuerter Anmeldung wieder verfügbar.
    f.book.lock().unwrap().unauthorized = false;
    assert_eq!(src.request_access(), Ok(Availability::Available));
    assert_eq!(src.availability(), Availability::Available);
}

#[test]
fn request_access_runs_discovery() {
    let f = fixture(default_cards());
    let src = source(&f, CardDavProvider::ICloud);
    assert_eq!(src.request_access(), Ok(Availability::Available));
    assert!(f.mock.requests().iter().any(|r| r.path == PRINCIPAL));
}

#[test]
fn no_password_is_denied() {
    let f = fixture(default_cards());
    let (p, asked) = pw(None);
    let src = CardDavSource::new(
        CardDavProvider::ICloud,
        f.mock.url("/"),
        "max@icloud.com".into(),
        Some(f.mock.url(BOOK)),
        p,
        None,
    )
    .allow_loopback_http();
    assert_eq!(src.request_access(), Ok(Availability::Denied));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert!(f.mock.requests().is_empty());
    assert_eq!(src.get("UID-MAX"), Err(ContactError::PermissionDenied));
    assert_eq!(src.availability(), Availability::Denied);
}

#[test]
fn password_fetched_once() {
    let f = fixture(default_cards());
    let (p, asked) = pw(Some("x"));
    let (src, clock) = with_clock(
        CardDavSource::new(
            CardDavProvider::ICloud,
            f.mock.url("/"),
            "max@icloud.com".into(),
            Some(f.mock.url(BOOK)),
            p,
            None,
        )
        .allow_loopback_http(),
    );
    src.get("UID-MAX").unwrap();
    clock.store(120, Ordering::SeqCst);
    src.get("UID-MAX").unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn availability_does_no_io() {
    let f = fixture(default_cards());
    let (p, asked) = pw(Some("x"));
    let src = CardDavSource::new(
        CardDavProvider::ICloud,
        f.mock.url("/"),
        "max@icloud.com".into(),
        Some(f.mock.url(BOOK)),
        p,
        None,
    )
    .allow_loopback_http();
    assert_eq!(src.availability(), Availability::Available);
    assert!(f.mock.requests().is_empty());
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn search_matches_name_company_email() {
    let f = fixture(default_cards());
    let src = source(&f, CardDavProvider::ICloud);
    let ids = |q: &str| -> Vec<String> {
        src.search(q, 10)
            .unwrap()
            .into_iter()
            .map(|s| s.reference.external_id)
            .collect()
    };
    assert_eq!(ids("mustermann"), vec!["UID-MAX"]);
    assert_eq!(ids("MAX GMBH"), vec!["UID-MAX"]);
    assert_eq!(ids("ERIKA@EXAMPLE"), vec!["UID-ERIKA"]);
    assert_eq!(ids("normal ag"), vec!["UID-OTTO"]);
    assert!(ids("nobody").is_empty());
    // Leere Anfrage: nach Anzeigename sortiert, limit beachtet.
    let all = src.search("", 2).unwrap();
    let labels: Vec<_> = all.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, vec!["Erika Musterfrau", "Max GmbH"]);
}

#[test]
fn open_in_app_icloud_opens_web() {
    let f = fixture(default_cards());
    let opened: Arc<Mutex<Vec<String>>> = Arc::default();
    let o = opened.clone();
    let (p, _) = pw(Some("x"));
    let icloud = CardDavSource::new(
        CardDavProvider::ICloud,
        f.mock.url("/"),
        "max@icloud.com".into(),
        Some(f.mock.url(BOOK)),
        p,
        Some(Box::new(move |url: &str| {
            o.lock().unwrap().push(url.to_string())
        })),
    )
    .allow_loopback_http();
    assert!(icloud.can_open());
    assert_eq!(icloud.open_in_app("UID-MAX"), Ok(()));
    assert_eq!(
        *opened.lock().unwrap(),
        vec!["https://www.icloud.com/contacts/".to_string()]
    );
    assert!(f.mock.requests().is_empty());

    let generic = source(&f, CardDavProvider::Generic);
    assert!(!generic.can_open());
    assert_eq!(
        generic.open_in_app("UID-MAX"),
        Err(ContactError::Unavailable)
    );

    let no_opener = source(&f, CardDavProvider::ICloud);
    assert!(!no_opener.can_open());
    assert_eq!(
        no_opener.open_in_app("UID-MAX"),
        Err(ContactError::Unavailable)
    );
}

#[test]
fn names_follow_provider() {
    let (p1, _) = pw(None);
    let (p2, _) = pw(None);
    let icloud = CardDavSource::new(
        CardDavProvider::ICloud,
        "https://contacts.icloud.com/".into(),
        "max@icloud.com".into(),
        Some("https://p42-contacts.icloud.com/1/carddav/card/".into()),
        p1,
        None,
    );
    assert_eq!(icloud.name(), "iCloud-Kontakte");
    let generic = CardDavSource::new(
        CardDavProvider::Generic,
        "https://dav.example.com/remote.php/dav".into(),
        "max".into(),
        Some("https://dav.example.com/remote.php/dav/addressbooks/max/contacts/".into()),
        p2,
        None,
    );
    assert_eq!(generic.name(), "CardDAV (dav.example.com)");
}

#[test]
fn production_source_rejects_http() {
    let f = fixture(default_cards());
    let (p, _) = pw(Some("x"));
    let src = CardDavSource::new(
        CardDavProvider::Generic,
        f.mock.url("/"),
        "max".into(),
        Some(f.mock.url(BOOK)),
        p,
        None,
    );
    assert!(matches!(src.get("UID-MAX"), Err(ContactError::Other(_))));
    assert!(f.mock.requests().is_empty());
}

#[test]
fn without_addressbook_url_discovers_book_lazily() {
    let f = fixture(default_cards());
    let (p, asked) = pw(Some("x"));
    let src = CardDavSource::new(
        CardDavProvider::ICloud,
        f.mock.url("/"),
        "max@icloud.com".into(),
        None,
        p,
        None,
    )
    .allow_loopback_http();
    // Bauen fragt weder Netz noch Schlüsselbund.
    assert!(f.mock.requests().is_empty());
    assert_eq!(asked.load(Ordering::SeqCst), 0);

    assert!(src.get("UID-MAX").unwrap().is_some());
    assert_eq!(src.search("", 10).unwrap().len(), 3);
    // Die Wurzel wurde nie als Adressbuch gelesen.
    assert!(
        !f.mock
            .requests()
            .iter()
            .any(|r| r.path == "/" && (r.method == "REPORT" || r.depth() == Some("1")))
    );
    assert_eq!(f.book.lock().unwrap().multiget_hrefs.len(), 1);

    // Nach Ablauf des Caches keine erneute Discovery.
    let principal_hits = || {
        f.mock
            .requests()
            .iter()
            .filter(|r| r.path == PRINCIPAL)
            .count()
    };
    let before = principal_hits();
    let (src, clock) = with_clock(src);
    clock.store(61, Ordering::SeqCst);
    src.get("UID-MAX").unwrap();
    assert_eq!(principal_hits(), before);
}

#[test]
fn keychain_error_is_not_denied() {
    let f = fixture(default_cards());
    let (p, asked, value) = pw_result(Err("Schlüsselbund gesperrt".into()));
    let src = CardDavSource::new(
        CardDavProvider::ICloud,
        f.mock.url("/"),
        "max@icloud.com".into(),
        Some(f.mock.url(BOOK)),
        p,
        None,
    )
    .allow_loopback_http();
    // Lesefehler: kein „Anmeldung abgelaufen“, sondern ein gewöhnlicher Fehler.
    assert!(matches!(src.get("UID-MAX"), Err(ContactError::Other(_))));
    assert_eq!(src.availability(), Availability::Available);
    assert!(matches!(src.request_access(), Err(ContactError::Other(_))));
    assert_eq!(src.availability(), Availability::Available);
    assert!(f.mock.requests().is_empty());

    // Schlüsselbund wieder lesbar: es wird erneut gefragt.
    *value.lock().unwrap() = Ok(Some("x".into()));
    assert!(src.get("UID-MAX").unwrap().is_some());
    assert_eq!(asked.load(Ordering::SeqCst), 3);
}

#[test]
fn hrefs_compared_percent_decoded() {
    // Listing kodiert `@` als `%40`, das multiget antwortet dekodiert.
    let book: SharedBook = Arc::default();
    let encoded = format!("{BOOK}max%40example.vcf");
    book.lock().unwrap().cards.insert(
        encoded.clone(),
        (
            "max-1".into(),
            Some(vcard("UID-MAX", "Max", "M", "Max GmbH", "m@x.de", "Köln")),
        ),
    );
    book.lock().unwrap().decode_report_hrefs = true;
    let f = Fixture {
        mock: Mock::start(book_handler(book.clone())),
        book,
    };
    let (src, clock) = with_clock(source(&f, CardDavProvider::ICloud));
    assert!(src.get("UID-MAX").unwrap().is_some());
    // Angefragt wird die href so, wie der Server sie gelistet hat.
    assert_eq!(f.book.lock().unwrap().multiget_hrefs[0], vec![encoded]);
    // Unveränderte Karte wird beim nächsten Laden aus dem Cache genommen.
    clock.store(61, Ordering::SeqCst);
    assert!(src.get("UID-MAX").unwrap().is_some());
    assert_eq!(f.book.lock().unwrap().multiget_hrefs.len(), 1);
}

#[test]
fn propstat_404_without_address_data_is_not_missing() {
    let f = fixture(default_cards());
    f.book
        .lock()
        .unwrap()
        .etag_only_404
        .push(card_href("erika"));
    let src = source(&f, CardDavProvider::ICloud);
    assert!(matches!(src.get("UID-ERIKA"), Err(ContactError::Other(_))));
}
