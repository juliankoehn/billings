mod common;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::{
    Availability, Contact, ContactError, ContactSource, ContactSummary, LinkChoice,
};
use billings_core::error::CoreError;
use billings_core::model::customer::Customer;
use billings_core::services::contact::{ChangeStatus, CustomerExtras};
use billings_core::services::contact_account::{CardDavProvider, ContactAccountInput};

fn account(t: &common::TestCore) {
    t.core
        .contact_accounts()
        .save(
            "carddav",
            ContactAccountInput {
                provider: CardDavProvider::Generic,
                server_url: "https://nc.example".into(),
                username: "anna".into(),
                addressbook_url: None,
            },
        )
        .unwrap();
}

/// Kontakt mit Quelle `source` und Kennung `id`.
fn contact(source: &str, id: &str, org: &str, email: &str) -> Contact {
    let mut c = common::contact_sample(id, org, "Kiel");
    c.reference.source = source.into();
    c.emails[0].address = email.into();
    c
}

/// Kunde, verknüpft mit `mac-contacts`/`id`; aktive Quelle ist `mac-contacts`.
fn linked(t: &common::TestCore, id: &str, org: &str, email: &str) -> Customer {
    let old = MemoryContacts::new(
        "mac-contacts",
        vec![contact("mac-contacts", id, org, email)],
    );
    t.core
        .contacts()
        .set_active_source(Some("mac-contacts"))
        .unwrap();
    t.core
        .contacts()
        .create_customer(&old, id, LinkChoice::default(), CustomerExtras::default())
        .unwrap()
}

fn carddav(contacts: Vec<Contact>) -> MemoryContacts {
    MemoryContacts::new("carddav", contacts)
}

#[test]
fn relinks_by_uid_prefix() {
    let t = common::core();
    account(&t);
    let c = linked(&t, "ABC-1:ABPerson", "Beispiel GmbH", "a@x.de");
    let new = carddav(vec![contact("carddav", "ABC-1", "Beispiel GmbH", "a@x.de")]);
    let r = t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(r.relinked, 1);
    assert!(r.released.is_empty());
    let l = t.core.contacts().link_of(c.id).unwrap().unwrap();
    assert_eq!(
        (l.source.as_str(), l.external_id.as_str()),
        ("carddav", "ABC-1")
    );
}

#[test]
fn relinks_when_suffix_is_added_or_unchanged() {
    let t = common::core();
    account(&t);
    let a = linked(&t, "U-1", "Eins", "a@x.de");
    let new = carddav(vec![contact("carddav", "U-1", "Eins", "a@x.de")]);
    t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(
        t.core
            .contacts()
            .link_of(a.id)
            .unwrap()
            .unwrap()
            .external_id,
        "U-1"
    );
    // Rückrichtung: neue Quelle kennt nur die ID mit Suffix.
    let t = common::core();
    account(&t);
    let b = linked(&t, "U-2", "Zwei", "b@x.de");
    let new = carddav(vec![contact("carddav", "U-2:ABPerson", "Zwei", "b@x.de")]);
    t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(
        t.core
            .contacts()
            .link_of(b.id)
            .unwrap()
            .unwrap()
            .external_id,
        "U-2:ABPerson"
    );
}

#[test]
fn relinks_by_email() {
    let t = common::core();
    account(&t);
    let c = linked(&t, "OLD-1", "Beispiel GmbH", "Büro@Example.org");
    let new = carddav(vec![
        contact("carddav", "N-1", "Beispiel GmbH", "büro@example.org"),
        contact("carddav", "N-2", "Beispiel Nachbar", "andere@example.org"),
    ]);
    let r = t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(r.relinked, 1);
    let l = t.core.contacts().link_of(c.id).unwrap().unwrap();
    assert_eq!(
        (l.source.as_str(), l.external_id.as_str()),
        ("carddav", "N-1")
    );
}

#[test]
fn ambiguous_or_missing_is_released() {
    let t = common::core();
    account(&t);
    let dup = linked(&t, "OLD-1", "Beispiel GmbH", "x@x.de");
    let gone = linked(&t, "OLD-2", "Andere GmbH", "y@x.de");
    let new = carddav(vec![
        contact("carddav", "N-1", "Beispiel GmbH", "x@x.de"),
        contact("carddav", "N-2", "Beispiel GmbH Zweig", "x@x.de"),
    ]);
    let r = t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(r.relinked, 0);
    let mut ids: Vec<_> = r.released.iter().map(|x| x.customer_id).collect();
    ids.sort();
    let mut want = vec![dup.id, gone.id];
    want.sort();
    assert_eq!(ids, want);
    assert!(
        r.released
            .iter()
            .any(|x| x.customer_name == dup.display_name())
    );
    assert!(t.core.contacts().link_of(dup.id).unwrap().is_none());
    assert!(t.core.contacts().link_of(gone.id).unwrap().is_none());
    let after = t.core.customers().get(dup.id).unwrap();
    assert_eq!(after.city, dup.city);
    assert_eq!(after.email, dup.email);
}

#[test]
fn relinked_keeps_old_base() {
    let t = common::core();
    account(&t);
    let c = linked(&t, "ABC-1:ABPerson", "Beispiel GmbH", "a@x.de");
    let mut moved = contact("carddav", "ABC-1", "Beispiel GmbH", "a@x.de");
    moved.addresses[0].city = "Hamburg".into();
    let new = carddav(vec![moved]);
    t.core.contacts().switch_source(Some(&new)).unwrap();
    let ch = t.core.contacts().check(&new).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].customer_id, c.id);
    assert_eq!(ch[0].status, ChangeStatus::Changed);
    assert_eq!(ch[0].fields[0].contact, "Hamburg");
}

#[test]
fn switch_to_none_releases_all() {
    let t = common::core();
    let c = linked(&t, "ABC-1", "Beispiel GmbH", "a@x.de");
    let r = t.core.contacts().switch_source(None).unwrap();
    assert_eq!(r.relinked, 0);
    assert_eq!(r.released.len(), 1);
    assert_eq!(r.released[0].customer_id, c.id);
    assert!(t.core.contacts().link_of(c.id).unwrap().is_none());
    assert_eq!(t.core.contacts().active_source(Some("x")).unwrap(), None);
}

struct Unavailable;
impl ContactSource for Unavailable {
    fn id(&self) -> &'static str {
        "carddav"
    }
    fn name(&self) -> String {
        "x".into()
    }
    fn availability(&self) -> Availability {
        Availability::NeedsPermission
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::NeedsPermission)
    }
    fn search(&self, _: &str, _: usize) -> Result<Vec<ContactSummary>, ContactError> {
        Ok(vec![])
    }
    fn get(&self, _: &str) -> Result<Option<Contact>, ContactError> {
        Ok(None)
    }
    fn open_in_app(&self, _: &str) -> Result<(), ContactError> {
        Ok(())
    }
}

struct Failing(MemoryContacts);
impl ContactSource for Failing {
    fn id(&self) -> &'static str {
        "carddav"
    }
    fn name(&self) -> String {
        "x".into()
    }
    fn availability(&self) -> Availability {
        Availability::Available
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::Available)
    }
    fn search(&self, q: &str, l: usize) -> Result<Vec<ContactSummary>, ContactError> {
        self.0.search(q, l)
    }
    fn get(&self, id: &str) -> Result<Option<Contact>, ContactError> {
        if id == "OLD-2" {
            Err(ContactError::Unavailable)
        } else {
            self.0.get(id)
        }
    }
    fn open_in_app(&self, _: &str) -> Result<(), ContactError> {
        Ok(())
    }
}

#[test]
fn switch_refused_when_new_source_unavailable() {
    let t = common::core();
    account(&t);
    let c = linked(&t, "ABC-1", "Beispiel GmbH", "a@x.de");
    let e = t
        .core
        .contacts()
        .switch_source(Some(&Unavailable))
        .unwrap_err();
    assert!(matches!(e, CoreError::Contacts(_)));
    assert_eq!(
        t.core.contacts().link_of(c.id).unwrap().unwrap().source,
        "mac-contacts"
    );
    assert_eq!(
        t.core.contacts().active_source(None).unwrap().as_deref(),
        Some("mac-contacts")
    );
}

#[test]
fn query_error_aborts_without_changes() {
    let t = common::core();
    account(&t);
    let a = linked(&t, "OLD-1", "Eins", "a@x.de");
    let b = linked(&t, "OLD-2", "Zwei", "b@x.de");
    let new = Failing(carddav(vec![contact("carddav", "OLD-1", "Eins", "a@x.de")]));
    assert!(t.core.contacts().switch_source(Some(&new)).is_err());
    for c in [a, b] {
        assert_eq!(
            t.core.contacts().link_of(c.id).unwrap().unwrap().source,
            "mac-contacts"
        );
    }
    assert_eq!(
        t.core.contacts().active_source(None).unwrap().as_deref(),
        Some("mac-contacts")
    );
}

#[test]
fn switch_sets_active_source() {
    let t = common::core();
    account(&t);
    let new = carddav(vec![]);
    t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(
        t.core.contacts().active_source(None).unwrap().as_deref(),
        Some("carddav")
    );
}

#[test]
fn switching_to_active_source_keeps_links() {
    let t = common::core();
    account(&t);
    let new = carddav(vec![contact("carddav", "N-1", "Eins", "a@x.de")]);
    t.core
        .contacts()
        .set_active_source(Some("carddav"))
        .unwrap();
    let c = t
        .core
        .contacts()
        .create_customer(
            &new,
            "N-1",
            LinkChoice::default(),
            CustomerExtras::default(),
        )
        .unwrap();
    let r = t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(r.relinked, 0);
    assert!(r.released.is_empty());
    assert_eq!(
        t.core
            .contacts()
            .link_of(c.id)
            .unwrap()
            .unwrap()
            .external_id,
        "N-1"
    );
}

/// Quelle, deren Suche nur über E-Mail-Adressen trifft.
struct EmailSearch(MemoryContacts);
impl ContactSource for EmailSearch {
    fn id(&self) -> &'static str {
        "carddav"
    }
    fn name(&self) -> String {
        "x".into()
    }
    fn availability(&self) -> Availability {
        Availability::Available
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::Available)
    }
    fn search(&self, q: &str, l: usize) -> Result<Vec<ContactSummary>, ContactError> {
        let all = self.0.search("", 100)?;
        let mut out = Vec::new();
        for s in all {
            let c = self.0.get(&s.reference.external_id)?.unwrap();
            if c.emails.iter().any(|e| e.address.eq_ignore_ascii_case(q)) {
                out.push(s);
            }
        }
        out.truncate(l);
        Ok(out)
    }
    fn get(&self, id: &str) -> Result<Option<Contact>, ContactError> {
        self.0.get(id)
    }
    fn open_in_app(&self, _: &str) -> Result<(), ContactError> {
        Ok(())
    }
}

#[test]
fn relinks_via_email_search_only() {
    let t = common::core();
    account(&t);
    let c = linked(&t, "OLD-1", "Alter Name", "a@x.de");
    let new = EmailSearch(carddav(vec![contact(
        "carddav",
        "N-9",
        "Ganz Anders",
        "A@x.de",
    )]));
    let r = t.core.contacts().switch_source(Some(&new)).unwrap();
    assert_eq!(r.relinked, 1);
    assert_eq!(
        t.core
            .contacts()
            .link_of(c.id)
            .unwrap()
            .unwrap()
            .external_id,
        "N-9"
    );
}
