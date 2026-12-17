mod common;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::{ContactSource, LinkChoice};
use billings_core::error::CoreError;
use billings_core::model::customer::{Customer, CustomerInput};
use billings_core::services::contact::CustomerExtras;

fn src() -> MemoryContacts {
    MemoryContacts::new(
        "memory",
        vec![common::contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    )
}

fn create(t: &common::TestCore, s: &dyn ContactSource, id: &str) -> Result<Customer, CoreError> {
    t.core
        .contacts()
        .create_customer(s, id, LinkChoice::default(), CustomerExtras::default())
}

#[test]
fn create_customer_copies_contact_fields_and_links() {
    let t = common::core();
    let c = create(&t, &src(), "c-1").unwrap();
    assert_eq!(c.company_name, "Beispiel GmbH");
    // Firmen tragen keinen Ansprechpartner mehr in `contact_name` (abgeleitet: leer).
    assert_eq!(c.contact_name, "");
    assert_eq!(
        (c.street.as_str(), c.city.as_str()),
        ("Werkstraße 2", "Kiel")
    );
    assert_eq!(c.email, "büro@example.org");
    let link = t.core.contacts().link_of(c.id).unwrap().unwrap();
    assert_eq!(
        (link.source.as_str(), link.external_id.as_str()),
        ("memory", "c-1")
    );
}

#[test]
fn contact_without_address_is_refused() {
    let t = common::core();
    let mut contact = common::contact_sample("c-2", "Ohne Adresse AG", "Kiel");
    contact.addresses.clear();
    let s = MemoryContacts::new("memory", vec![contact]);
    match create(&t, &s, "c-2") {
        Err(CoreError::Validation(i)) => {
            let f: Vec<_> = i.iter().map(|i| i.field.as_str()).collect();
            assert!(
                f.contains(&"street") && f.contains(&"postalCode") && f.contains(&"city"),
                "{f:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(t.core.customers().list(None).unwrap().is_empty());
}

#[test]
fn same_contact_cannot_be_linked_twice() {
    let t = common::core();
    let s = src();
    let first = create(&t, &s, "c-1").unwrap();
    assert!(create(&t, &s, "c-1").is_err());
    assert_eq!(t.core.customers().list(None).unwrap().len(), 1);
    assert!(t.core.contacts().link_of(first.id).unwrap().is_some());
}

#[test]
fn linked_customer_contact_fields_are_locked() {
    let t = common::core();
    let c = create(&t, &src(), "c-1").unwrap();
    let mut input = CustomerInput::from(&c);
    input.city = "Hamburg".into();
    match t.core.customers().update(c.id, input) {
        Err(CoreError::Validation(i)) => {
            assert_eq!(i[0].field, "city");
            assert_eq!(i[0].message, "Wird vom Adressbuch geführt");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn linked_customer_other_fields_stay_editable() {
    let t = common::core();
    let c = create(&t, &src(), "c-1").unwrap();
    let mut input = CustomerInput::from(&c);
    input.vat_id = "DE123456789".into();
    input.note = "Stammkunde".into();
    let u = t.core.customers().update(c.id, input).unwrap();
    assert_eq!(u.vat_id, "DE123456789");
}

#[test]
fn unlink_unlocks_fields() {
    let t = common::core();
    let c = create(&t, &src(), "c-1").unwrap();
    t.core.contacts().unlink(c.id).unwrap();
    assert!(t.core.contacts().link_of(c.id).unwrap().is_none());
    let mut input = CustomerInput::from(&c);
    input.city = "Hamburg".into();
    assert_eq!(
        t.core.customers().update(c.id, input).unwrap().city,
        "Hamburg"
    );
}

#[test]
fn link_overwrites_contact_fields_on_existing_customer() {
    let t = common::core();
    let existing = t
        .core
        .customers()
        .create(common::customer_input("Alt GmbH"))
        .unwrap();
    let updated = t
        .core
        .contacts()
        .link(existing.id, &src(), "c-1", LinkChoice::default())
        .unwrap();
    assert_eq!(updated.company_name, "Beispiel GmbH");
    assert_eq!(updated.city, "Kiel");
    assert_eq!(updated.customer_number, existing.customer_number);
}

#[test]
fn link_requires_existing_contact() {
    let t = common::core();
    let existing = t
        .core
        .customers()
        .create(common::customer_input("Alt GmbH"))
        .unwrap();
    assert!(
        t.core
            .contacts()
            .link(existing.id, &src(), "gone", LinkChoice::default())
            .is_err()
    );
    assert!(t.core.contacts().link_of(existing.id).unwrap().is_none());
}

#[test]
fn deleted_customer_releases_its_contact() {
    let t = common::core();
    let s = src();
    let first = create(&t, &s, "c-1").unwrap();
    t.core.customers().delete(first.id).unwrap();
    let second = create(&t, &s, "c-1").unwrap();
    assert_ne!(first.id, second.id);
    assert!(t.core.contacts().link_of(second.id).unwrap().is_some());
}

#[test]
fn contact_with_country_name_maps_to_iso_code() {
    let t = common::core();
    let mut c = common::contact_sample("c-3", "Name AG", "Wien");
    c.addresses[0].country = "Österreich".into();
    let s = MemoryContacts::new("memory", vec![c]);
    assert_eq!(create(&t, &s, "c-3").unwrap().country, "AT");
}

#[test]
fn contact_with_unknown_country_is_refused_with_a_field_error() {
    let t = common::core();
    let mut c = common::contact_sample("c-4", "Utopia AG", "Nirgendwo");
    c.addresses[0].country = "Utopia".into();
    let s = MemoryContacts::new("memory", vec![c]);
    match create(&t, &s, "c-4") {
        Err(CoreError::Validation(i)) => assert!(i.iter().any(|i| i.field == "country")),
        other => panic!("{other:?}"),
    }
    assert!(t.core.customers().list(None).unwrap().is_empty());
}

#[test]
fn link_refuses_to_blank_existing_customer_data() {
    let t = common::core();
    let mut input = common::customer_input("Müller GmbH");
    input.email = "info@mueller.example".into();
    let existing = t.core.customers().create(input).unwrap();
    let mut card = common::contact_sample("c-5", "", "Kiel");
    card.emails.clear();
    let s = MemoryContacts::new("memory", vec![card]);
    match t
        .core
        .contacts()
        .link(existing.id, &s, "c-5", LinkChoice::default())
    {
        Err(CoreError::Validation(i)) => {
            let f: Vec<_> = i.iter().map(|i| i.field.as_str()).collect();
            assert!(f.contains(&"companyName") && f.contains(&"email"), "{f:?}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        t.core.customers().get(existing.id).unwrap().email,
        "info@mueller.example"
    );
    assert!(t.core.contacts().link_of(existing.id).unwrap().is_none());
}

#[test]
fn link_to_a_contact_held_by_another_customer_is_refused() {
    let t = common::core();
    let s = src();
    let holder = create(&t, &s, "c-1").unwrap();
    let other = t
        .core
        .customers()
        .create(common::customer_input("Anderer"))
        .unwrap();
    assert!(
        t.core
            .contacts()
            .link(other.id, &s, "c-1", LinkChoice::default())
            .is_err()
    );
    assert!(t.core.contacts().link_of(holder.id).unwrap().is_some());
    assert!(t.core.contacts().link_of(other.id).unwrap().is_none());
}

#[test]
fn link_with_incomplete_address_is_refused_and_leaves_customer_unchanged() {
    let t = common::core();
    let existing = t
        .core
        .customers()
        .create(common::customer_input("Alt GmbH"))
        .unwrap();
    let mut c = common::contact_sample("c-6", "Neu AG", "Kiel");
    c.addresses.clear();
    let s = MemoryContacts::new("memory", vec![c]);
    assert!(
        t.core
            .contacts()
            .link(existing.id, &s, "c-6", LinkChoice::default())
            .is_err()
    );
    assert_eq!(
        t.core.customers().get(existing.id).unwrap().company_name,
        "Alt GmbH"
    );
}
