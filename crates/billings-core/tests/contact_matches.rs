mod common;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::{Contact, ContactField, LabeledEmail, LinkChoice};
use billings_core::error::CoreError;
use billings_core::model::customer::{Customer, CustomerInput};
use billings_core::services::contact::{CustomerExtras, FieldChange, MatchReason};

fn mk(t: &common::TestCore, f: impl FnOnce(&mut CustomerInput)) -> Customer {
    let mut i = common::customer_input("Irgendwer");
    f(&mut i);
    t.core.customers().create(i).unwrap()
}

fn email(a: &str) -> LabeledEmail {
    LabeledEmail {
        label: "work".into(),
        address: a.into(),
    }
}

fn contact(org: &str, plz: &str, emails: &[&str]) -> Contact {
    let mut c = common::contact_sample("c-1", org, "Köln");
    c.addresses[0].postal_code = plz.into();
    c.emails = emails.iter().map(|e| email(e)).collect();
    c
}

#[test]
fn matches_by_any_email_case_insensitive() {
    let t = common::core();
    let c = mk(&t, |i| i.email = "Info@Max.de ".into());
    let ct = contact("Anders AG", "99999", &["privat@x.de", "info@max.de"]);
    let m = t
        .core
        .contacts()
        .matches(&ct, LinkChoice::default())
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].customer_id, c.id);
    assert_eq!(m[0].reason, MatchReason::Email);
    assert_eq!(m[0].customer_number, c.customer_number);
}

#[test]
fn matches_by_name_and_postal_code() {
    let t = common::core();
    let c = mk(&t, |i| {
        i.company_name = "Max  GmbH".into();
        i.postal_code = "50667".into();
    });
    let svc = t.core.contacts();
    let m = svc
        .matches(&contact("max gmbh", "50667", &[]), LinkChoice::default())
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].customer_id, c.id);
    assert_eq!(m[0].reason, MatchReason::NameAndPostalCode);
    assert!(
        svc.matches(&contact("max gmbh", "12345", &[]), LinkChoice::default())
            .unwrap()
            .is_empty()
    );

    // Ohne Firma wird der Ansprechpartner verglichen.
    let p = mk(&t, |i| {
        i.company_name = String::new();
        i.contact_name = "Erika Beispiel".into();
        i.postal_code = "24103".into();
    });
    let m = svc
        .matches(&contact("", "24103", &[]), LinkChoice::default())
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].customer_id, p.id);
}

#[test]
fn matches_excludes_linked_and_deleted() {
    let t = common::core();
    let linked = mk(&t, |i| i.email = "a@x.de".into());
    let deleted = mk(&t, |i| i.email = "a@x.de".into());
    let free = mk(&t, |i| i.email = "a@x.de".into());
    let s = MemoryContacts::new("memory", vec![common::contact_sample("o-1", "Org", "Köln")]);
    t.core
        .contacts()
        .link(linked.id, &s, "o-1", LinkChoice::default())
        .unwrap();
    t.core.customers().delete(deleted.id).unwrap();
    let m = t
        .core
        .contacts()
        .matches(&contact("Zzz", "1", &["a@x.de"]), LinkChoice::default())
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].customer_id, free.id);
}

#[test]
fn matches_orders_email_first_and_caps_at_5() {
    let t = common::core();
    // Erst fünf reine Namenstreffer, dann zwei E-Mail-Treffer, einer davon passt doppelt.
    for _ in 0..5 {
        mk(&t, |i| {
            i.company_name = "Max GmbH".into();
            i.postal_code = "50667".into();
        });
    }
    let both = mk(&t, |i| {
        i.company_name = "Max GmbH".into();
        i.postal_code = "50667".into();
        i.email = "info@max.de".into();
    });
    let mail = mk(&t, |i| i.email = "info@max.de".into());
    let m = t
        .core
        .contacts()
        .matches(
            &contact("Max GmbH", "50667", &["info@max.de"]),
            LinkChoice::default(),
        )
        .unwrap();
    assert_eq!(m.len(), 5);
    let ids: Vec<_> = m.iter().map(|x| x.customer_id).collect();
    assert!(ids[..2].contains(&both.id) && ids[..2].contains(&mail.id));
    assert!(m[..2].iter().all(|x| x.reason == MatchReason::Email));
    assert!(
        m[2..]
            .iter()
            .all(|x| x.reason == MatchReason::NameAndPostalCode)
    );
    assert_eq!(ids.iter().filter(|i| **i == both.id).count(), 1);
}

#[test]
fn link_keeping_leaves_customer_untouched() {
    let t = common::core();
    let c = t
        .core
        .contacts()
        .create_customer(
            &MemoryContacts::new("memory", vec![common::contact_sample("c-1", "Org", "Köln")]),
            "c-1",
            LinkChoice::default(),
            CustomerExtras::default(),
        )
        .unwrap();
    t.core.contacts().unlink(c.id).unwrap();
    let s = MemoryContacts::new("memory", vec![common::contact_sample("c-1", "Org", "Bonn")]);
    let u = t
        .core
        .contacts()
        .link_keeping(c.id, &s, "c-1", LinkChoice::default())
        .unwrap();
    assert_eq!(u.city, "Köln");
    assert!(t.core.contacts().link_of(c.id).unwrap().is_some());
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(
        ch[0].fields,
        vec![FieldChange {
            field: ContactField::City,
            billings: "Köln".into(),
            contact: "Bonn".into()
        }]
    );
}

#[test]
fn link_keeping_respects_unique_contact() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![common::contact_sample("c-1", "Org", "Köln")]);
    t.core
        .contacts()
        .create_customer(&s, "c-1", LinkChoice::default(), CustomerExtras::default())
        .unwrap();
    let other = mk(&t, |_| {});
    let err = t
        .core
        .contacts()
        .link_keeping(other.id, &s, "c-1", LinkChoice::default())
        .unwrap_err();
    match err {
        CoreError::Validation(i) => {
            assert!(i.iter().any(|i| i.field == "externalId"
                && i.message.contains("bereits mit einem Kunden verknüpft")))
        }
        e => panic!("unexpected: {e:?}"),
    }
}

#[test]
fn name_match_uses_display_name_on_both_sides() {
    let t = common::core();
    let svc = t.core.contacts();
    // Kontakt-Firma gegen Kunde ohne Firma, dessen Ansprechpartner so heißt.
    let person = mk(&t, |i| {
        i.company_name = String::new();
        i.contact_name = "X".into();
        i.postal_code = "50667".into();
    });
    let m = svc
        .matches(&contact("X", "50667", &[]), LinkChoice::default())
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].customer_id, person.id);

    // Reiner Personenkontakt gegen Kunde mit Firma: kein Treffer über den Ansprechpartner.
    let t = common::core();
    mk(&t, |i| {
        i.company_name = "Foo GmbH".into();
        i.contact_name = "Erika Beispiel".into();
        i.postal_code = "24103".into();
    });
    assert!(
        t.core
            .contacts()
            .matches(&contact("", "24103", &[]), LinkChoice::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn no_name_match_without_postal_code_or_name() {
    let t = common::core();
    mk(&t, |i| {
        i.company_name = "Max GmbH".into();
        i.postal_code = "50667".into();
    });
    let svc = t.core.contacts();
    assert!(
        svc.matches(&contact("Max GmbH", "", &[]), LinkChoice::default())
            .unwrap()
            .is_empty()
    );
    let mut nameless = contact("", "50667", &[]);
    nameless.given_name.clear();
    nameless.family_name.clear();
    assert!(
        svc.matches(&nameless, LinkChoice::default())
            .unwrap()
            .is_empty()
    );
}
