mod common;
use billings_core::contact::ContactSource;
use billings_core::contact::LinkChoice;
use billings_core::contact::memory::MemoryContacts;
use billings_core::error::CoreError;
use billings_core::services::contact::CustomerExtras;
use billings_core::services::contact_account::{CardDavProvider, ContactAccountInput};

fn generic(url: &str, user: &str) -> ContactAccountInput {
    ContactAccountInput {
        provider: CardDavProvider::Generic,
        server_url: url.into(),
        username: user.into(),
        addressbook_url: None,
    }
}

fn fields_of(e: CoreError) -> Vec<String> {
    match e {
        CoreError::Validation(i) => i.into_iter().map(|i| i.field).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn icloud_save_forces_icloud_url() {
    let t = common::core();
    let acc = t
        .core
        .contact_accounts()
        .save(
            "carddav",
            ContactAccountInput {
                provider: CardDavProvider::ICloud,
                server_url: "https://x".into(),
                username: "a@icloud.com".into(),
                addressbook_url: None,
            },
        )
        .unwrap();
    assert_eq!(acc.server_url, "https://contacts.icloud.com/");
}

#[test]
fn generic_requires_https() {
    let t = common::core();
    let svc = t.core.contact_accounts();
    let e = svc
        .save("carddav", generic("http://nc.example", "anna"))
        .unwrap_err();
    assert_eq!(fields_of(e), ["serverUrl"]);
    let e = svc
        .save("carddav", generic("https://nc.example", "  "))
        .unwrap_err();
    assert_eq!(fields_of(e), ["username"]);
    assert!(svc.get("carddav").unwrap().is_none());
}

#[test]
fn save_rejects_changing_identity() {
    let t = common::core();
    let svc = t.core.contact_accounts();
    let first = svc
        .save("carddav", generic("https://nc.example", "anna"))
        .unwrap();
    for (changed, field) in [
        (generic("https://nc.example", "bert"), "username"),
        (generic("https://other.example", "anna"), "serverUrl"),
        (
            ContactAccountInput {
                addressbook_url: Some("https://nc.example/ab/".into()),
                ..generic("https://nc.example", "anna")
            },
            "addressbookUrl",
        ),
        (
            ContactAccountInput {
                provider: CardDavProvider::ICloud,
                ..generic("https://nc.example", "anna")
            },
            "provider",
        ),
    ] {
        match svc.save("carddav", changed).unwrap_err() {
            CoreError::Validation(i) => {
                assert!(!i.is_empty());
                assert!(i.iter().any(|i| i.field == field), "{field}: {i:?}");
                assert!(
                    i.iter()
                        .all(|i| i.message == "Zum Ändern erst die Verbindung trennen")
                );
            }
            other => panic!("{other:?}"),
        }
    }
    let again = svc
        .save("carddav", generic("https://nc.example", "anna"))
        .unwrap();
    assert_eq!(again.created_at, first.created_at);
    assert!(again.updated_at >= first.updated_at);
}

#[test]
fn remove_releases_links() {
    let t = common::core();
    let s = MemoryContacts::new(
        "carddav",
        vec![common::contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    t.core
        .contact_accounts()
        .save("carddav", generic("https://nc.example", "anna"))
        .unwrap();
    let c = t
        .core
        .contacts()
        .create_customer(
            &s as &dyn ContactSource,
            "c-1",
            LinkChoice::default(),
            CustomerExtras::default(),
        )
        .unwrap();
    assert!(t.core.contacts().link_of(c.id).unwrap().is_some());
    t.core.contact_accounts().remove("carddav").unwrap();
    assert!(t.core.contacts().link_of(c.id).unwrap().is_none());
    assert!(t.core.contact_accounts().get("carddav").unwrap().is_none());
    assert!(t.core.customers().get(c.id).is_ok());
}

#[test]
fn remove_resets_active_source() {
    let t = common::core();
    t.core
        .contact_accounts()
        .save("carddav", generic("https://nc.example", "anna"))
        .unwrap();
    t.core
        .contacts()
        .set_active_source(Some("carddav"))
        .unwrap();
    assert_eq!(
        t.core.contacts().active_source(None).unwrap().as_deref(),
        Some("carddav")
    );
    t.core.contact_accounts().remove("carddav").unwrap();
    assert_eq!(t.core.contacts().active_source(None).unwrap(), None);
}

#[test]
fn active_source_defaults_and_persists() {
    let t = common::core();
    let c = t.core.contacts();
    assert_eq!(
        c.active_source(Some("mac-contacts")).unwrap().as_deref(),
        Some("mac-contacts")
    );
    c.set_active_source(None).unwrap();
    assert_eq!(c.active_source(Some("mac-contacts")).unwrap(), None);
}

#[test]
fn carddav_needs_account() {
    let t = common::core();
    assert!(matches!(
        t.core.contacts().set_active_source(Some("carddav")),
        Err(CoreError::Validation(_))
    ));
}

#[test]
fn migration_009_applies() {
    let t = common::core();
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    for table in ["contact_accounts", "contact_settings"] {
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{table}");
    }
}

#[test]
fn non_ascii_urls_are_validated_without_panic() {
    let t = common::core();
    let svc = t.core.contact_accounts();
    let e = svc.save("carddav", generic("xääääää", "anna")).unwrap_err();
    assert_eq!(fields_of(e), ["serverUrl"]);
    assert!(svc.save("carddav", generic("https://ä", "anna")).is_ok());
}
