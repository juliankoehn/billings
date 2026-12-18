mod common;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::{ContactField, LinkChoice};
use billings_core::model::customer::Customer;
use billings_core::services::contact::{ChangeStatus, CustomerExtras, FieldDecision};

fn setup() -> (common::TestCore, MemoryContacts, Customer) {
    let t = common::core();
    let s = MemoryContacts::new(
        "memory",
        vec![common::contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(&s, "c-1", LinkChoice::default(), CustomerExtras::default())
        .unwrap();
    (t, s, c)
}

fn take(field: ContactField, take: bool) -> FieldDecision {
    FieldDecision { field, take }
}

#[test]
fn no_change_yields_nothing() {
    let (t, s, _) = setup();
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn changed_city_is_reported_with_both_values() {
    let (t, s, c) = setup();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].customer_id, c.id);
    assert_eq!(ch[0].status, ChangeStatus::Changed);
    assert_eq!(ch[0].fields.len(), 1);
    assert_eq!(ch[0].fields[0].field, ContactField::City);
    assert_eq!(
        (
            ch[0].fields[0].billings.as_str(),
            ch[0].fields[0].contact.as_str()
        ),
        ("Kiel", "Hamburg")
    );
}

#[test]
fn take_updates_customer_and_clears_the_notice() {
    let (t, s, c) = setup();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    let u = t
        .core
        .contacts()
        .resolve(c.id, &s, vec![take(ContactField::City, true)])
        .unwrap();
    assert_eq!(u.city, "Hamburg");
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn keep_leaves_customer_but_clears_the_notice() {
    let (t, s, c) = setup();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    let u = t
        .core
        .contacts()
        .resolve(c.id, &s, vec![take(ContactField::City, false)])
        .unwrap();
    assert_eq!(u.city, "Kiel");
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn later_change_after_keep_is_reported_again() {
    let (t, s, c) = setup();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    t.core
        .contacts()
        .resolve(c.id, &s, vec![take(ContactField::City, false)])
        .unwrap();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Lübeck"));
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch[0].fields[0].contact, "Lübeck");
}

#[test]
fn missing_contact_is_reported_as_missing() {
    let (t, s, c) = setup();
    s.remove("c-1");
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(
        (ch[0].customer_id, ch[0].status),
        (c.id, ChangeStatus::ContactMissing)
    );
    assert!(ch[0].fields.is_empty());
}

#[test]
fn deleted_customer_is_skipped() {
    let (t, s, c) = setup();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    t.core.customers().delete(c.id).unwrap();
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn whitespace_only_change_is_not_reported() {
    let (t, s, _) = setup();
    s.set(common::contact_sample("c-1", "  Beispiel GmbH ", " Kiel\n"));
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn stored_index_out_of_range_falls_back_to_default() {
    let t = common::core();
    let s = MemoryContacts::new(
        "memory",
        vec![common::contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(
            &s,
            "c-1",
            LinkChoice {
                address_index: 7,
                email_index: 7,
                ..Default::default()
            },
            CustomerExtras::default(),
        )
        .unwrap();
    assert_eq!(c.city, "Kiel");
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn links_of_other_machines_are_ignored() {
    let (t, s, c) = setup();
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    conn.execute(
        "UPDATE contact_links SET machine_id = ?1 WHERE customer_id = ?2",
        [uuid::Uuid::now_v7().to_string(), c.id.to_string()],
    )
    .unwrap();
    drop(conn);
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
    assert!(t.core.contacts().link_of(c.id).unwrap().is_none());
}

struct Flaky {
    inner: MemoryContacts,
    broken: &'static str,
}
impl billings_core::contact::ContactSource for Flaky {
    fn id(&self) -> &'static str {
        self.inner.id()
    }
    fn name(&self) -> String {
        "Flaky".into()
    }
    fn availability(&self) -> billings_core::contact::Availability {
        billings_core::contact::Availability::Available
    }
    fn request_access(
        &self,
    ) -> Result<billings_core::contact::Availability, billings_core::contact::ContactError> {
        self.inner.request_access()
    }
    fn search(
        &self,
        q: &str,
        l: usize,
    ) -> Result<Vec<billings_core::contact::ContactSummary>, billings_core::contact::ContactError>
    {
        self.inner.search(q, l)
    }
    fn get(
        &self,
        id: &str,
    ) -> Result<Option<billings_core::contact::Contact>, billings_core::contact::ContactError> {
        if id == self.broken {
            Err(billings_core::contact::ContactError::Other("kaputt".into()))
        } else {
            self.inner.get(id)
        }
    }
    fn open_in_app(&self, id: &str) -> Result<(), billings_core::contact::ContactError> {
        self.inner.open_in_app(id)
    }
}

#[test]
fn one_failing_contact_does_not_block_the_others() {
    let t = common::core();
    let inner = MemoryContacts::new(
        "memory",
        vec![
            common::contact_sample("bad", "Kaputt GmbH", "Kiel"),
            common::contact_sample("good", "Gut GmbH", "Kiel"),
        ],
    );
    let s = Flaky {
        inner,
        broken: "never",
    };
    for id in ["bad", "good"] {
        t.core
            .contacts()
            .create_customer(&s, id, LinkChoice::default(), CustomerExtras::default())
            .unwrap();
    }
    s.inner
        .set(common::contact_sample("good", "Gut GmbH", "Hamburg"));
    let s = Flaky {
        inner: s.inner,
        broken: "bad",
    };
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].customer_name, "Gut GmbH");
}
