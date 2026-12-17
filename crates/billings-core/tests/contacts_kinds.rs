//! Adressbuch-Karten als Personen und Firmen (Task 3).
mod common;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::{
    CompanyChoice, Contact, ContactField, ContactRef, LabeledEmail, LabeledPhone, LinkChoice,
    PostalAddress,
};
use billings_core::error::CoreError;
use billings_core::model::customer::{Customer, CustomerInput, CustomerKind};
use billings_core::services::contact::{CustomerExtras, FieldDecision, MatchReason};

fn card(id: &str, given: &str, family: &str, org: &str) -> Contact {
    Contact {
        reference: ContactRef {
            source: "memory".into(),
            external_id: id.into(),
        },
        given_name: given.into(),
        family_name: family.into(),
        organization: org.into(),
        addresses: vec![PostalAddress {
            label: "work".into(),
            street: "Werkstraße 2".into(),
            postal_code: "24103".into(),
            city: "Kiel".into(),
            country: "DE".into(),
        }],
        emails: vec![LabeledEmail {
            label: "work".into(),
            address: "max@acme.example".into(),
        }],
        phones: vec![
            LabeledPhone {
                label: "mobile".into(),
                number: "+49 170 1".into(),
            },
            LabeledPhone {
                label: "work".into(),
                number: "+49 431 2".into(),
            },
        ],
        is_company: false,
    }
}

fn max() -> Contact {
    card("c-max", "Max", "Mustermann", "ACME")
}

fn choice(company: CompanyChoice) -> LinkChoice {
    LinkChoice {
        company,
        ..Default::default()
    }
}

fn create(
    t: &common::TestCore,
    s: &MemoryContacts,
    id: &str,
    company: CompanyChoice,
) -> Result<Customer, CoreError> {
    t.core
        .contacts()
        .create_customer(s, id, choice(company), CustomerExtras::default())
}

fn person(t: &common::TestCore, first: &str, last: &str, company: Option<uuid::Uuid>) -> Customer {
    t.core
        .customers()
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: first.into(),
            last_name: last.into(),
            company_id: company,
            ..Default::default()
        })
        .unwrap()
}

fn issue_fields(e: CoreError) -> Vec<String> {
    match e {
        CoreError::Validation(i) => i.into_iter().map(|i| i.field).collect(),
        e => panic!("unexpected: {e:?}"),
    }
}

#[test]
fn person_card_fields() {
    let f = max().fields(&LinkChoice::default());
    assert_eq!(f.first_name, "Max");
    assert_eq!(f.last_name, "Mustermann");
    assert_eq!(f.contact_name, "Max Mustermann");
    assert_eq!(f.company_name, "ACME");
    assert_eq!(f.phone, "+49 431 2", "work number preferred");
    assert!(!f.is_company);
}

#[test]
fn company_card_detection() {
    let mut c = card("c-1", " ", "", "ACME");
    assert!(
        c.fields(&LinkChoice::default()).is_company,
        "N empty, ORG set"
    );
    c.organization.clear();
    c.family_name = "Nur Name".into();
    assert!(!c.fields(&LinkChoice::default()).is_company);
    let mut flagged = max();
    flagged.is_company = true;
    assert!(flagged.fields(&LinkChoice::default()).is_company);
}

#[test]
fn contact_sent_to_ui_carries_derived_is_company() {
    // Die Oberfläche entscheidet nicht selbst: `isCompany` ist die abgeleitete Einordnung.
    let unflagged = card("c-1", " ", "", "ACME");
    assert!(!unflagged.is_company);
    let json = serde_json::to_value(&unflagged).unwrap();
    assert_eq!(json["isCompany"], true);
    let json = serde_json::to_value(max()).unwrap();
    assert_eq!(json["isCompany"], false);
    let mut flagged = max();
    flagged.is_company = true;
    assert_eq!(serde_json::to_value(&flagged).unwrap()["isCompany"], true);
    // Wieder eingelesen bleibt die Einordnung gleich.
    let back: Contact = serde_json::from_value(serde_json::to_value(&unflagged).unwrap()).unwrap();
    assert!(back.is_company());
}

#[test]
fn link_choice_company_defaults_to_none() {
    let c: LinkChoice = serde_json::from_str(r#"{"addressIndex":1,"emailIndex":0}"#).unwrap();
    assert_eq!(c.company, CompanyChoice::None);
    assert_eq!(c.address_index, 1);
    let id = uuid::Uuid::now_v7();
    let c: LinkChoice = serde_json::from_value(serde_json::json!({
        "addressIndex": 0, "emailIndex": 0, "company": {"kind": "existing", "id": id}
    }))
    .unwrap();
    assert_eq!(c.company, CompanyChoice::Existing { id });
    let c: LinkChoice = serde_json::from_value(serde_json::json!({
        "addressIndex": 0, "emailIndex": 0, "company": {"kind": "create"}
    }))
    .unwrap();
    assert_eq!(c.company, CompanyChoice::Create);
}

#[test]
fn create_with_new_company() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![max()]);
    let p = create(&t, &s, "c-max", CompanyChoice::Create).unwrap();
    assert_eq!(p.kind, CustomerKind::Person);
    assert_eq!(
        (p.first_name.as_str(), p.last_name.as_str()),
        ("Max", "Mustermann")
    );
    assert_eq!(p.contact_name, "Max Mustermann");
    assert_eq!(p.email, "max@acme.example");
    assert_eq!(p.phone, "+49 431 2");
    assert!(!p.has_address() && p.street.is_empty());
    assert_eq!(p.customer_number, "");
    let company = t.core.customers().get(p.company_id.unwrap()).unwrap();
    assert_eq!(company.kind, CustomerKind::Company);
    assert_eq!(company.company_name, "ACME");
    assert_eq!(
        (
            company.street.as_str(),
            company.postal_code.as_str(),
            company.city.as_str()
        ),
        ("Werkstraße 2", "24103", "Kiel")
    );
    assert_eq!(company.email, "");
    assert!(!company.customer_number.is_empty());
    // Die Verknüpfung hängt an der Person.
    assert!(t.core.contacts().link_of(p.id).unwrap().is_some());
    assert!(t.core.contacts().link_of(company.id).unwrap().is_none());
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn create_company_without_org_fails_atomically() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![card("c-1", "Max", "M", "")]);
    let e = create(&t, &s, "c-1", CompanyChoice::Create).unwrap_err();
    assert!(issue_fields(e).contains(&"companyName".to_string()));
    assert!(t.core.customers().list(None).unwrap().is_empty());
    assert!(t.core.contacts().list_links().unwrap().is_empty());
}

#[test]
fn create_company_without_address() {
    // Firmen brauchen die Anschrift erst, wenn ein Dokument das Haus verlässt.
    let t = common::core();
    let mut no_addr = max();
    no_addr.addresses.clear();
    let s = MemoryContacts::new("memory", vec![no_addr]);
    let p = create(&t, &s, "c-max", CompanyChoice::Create).unwrap();
    assert_eq!(p.kind, CustomerKind::Person);
    let company = t.core.customers().get(p.company_id.unwrap()).unwrap();
    assert_eq!(company.kind, CustomerKind::Company);
    assert_eq!(company.company_name, "ACME");
    assert!(!company.has_address());
    assert_eq!(t.core.customers().list(None).unwrap().len(), 2);
    assert!(t.core.contacts().link_of(p.id).unwrap().is_some());
}

#[test]
fn create_into_existing_company() {
    let t = common::core();
    let acme = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let s = MemoryContacts::new("memory", vec![max()]);
    let p = create(&t, &s, "c-max", CompanyChoice::Existing { id: acme.id }).unwrap();
    assert_eq!(p.company_id, Some(acme.id));
    assert!(p.street.is_empty());
    let unchanged = t.core.customers().get(acme.id).unwrap();
    assert_eq!(unchanged.street, "Hauptstraße 1");
    assert_eq!(t.core.customers().list(None).unwrap().len(), 2);
}

#[test]
fn create_into_non_company_is_rejected() {
    let t = common::core();
    let other = person(&t, "Erika", "Beispiel", None);
    let s = MemoryContacts::new("memory", vec![max()]);
    let e = create(&t, &s, "c-max", CompanyChoice::Existing { id: other.id }).unwrap_err();
    assert!(issue_fields(e).contains(&"companyId".to_string()));
    assert_eq!(t.core.customers().list(None).unwrap().len(), 1);
    assert!(t.core.contacts().list_links().unwrap().is_empty());
}

#[test]
fn create_without_company_keeps_address() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![max()]);
    let p = create(&t, &s, "c-max", CompanyChoice::None).unwrap();
    assert_eq!(p.kind, CustomerKind::Person);
    assert_eq!(p.company_id, None);
    assert_eq!(p.company_name, "");
    assert_eq!(p.city, "Kiel");
    assert!(!p.customer_number.is_empty());
    assert_eq!(t.core.customers().list(None).unwrap().len(), 1);
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn company_card_becomes_company() {
    let t = common::core();
    let mut c = card("c-acme", "", "", "ACME");
    c.is_company = true;
    let s = MemoryContacts::new("memory", vec![c]);
    let co = create(&t, &s, "c-acme", CompanyChoice::Create).unwrap();
    assert_eq!(co.kind, CustomerKind::Company);
    assert_eq!(co.company_name, "ACME");
    assert_eq!(co.contact_name, "");
    assert_eq!(co.email, "max@acme.example");
    assert_eq!(co.phone, "+49 431 2");
    assert_eq!(co.city, "Kiel");
    assert_eq!(t.core.customers().list(None).unwrap().len(), 1);
    assert!(t.core.contacts().link_of(co.id).unwrap().is_some());
    assert!(t.core.contacts().check(&s).unwrap().is_empty());

    let mut renamed = card("c-acme", "", "", "ACME Holding");
    renamed.addresses[0].city = "Bonn".into();
    renamed.phones[1].number = "+49 228 3".into();
    s.set(renamed);
    let ch = t.core.contacts().check(&s).unwrap();
    let fields: Vec<_> = ch[0].fields.iter().map(|f| f.field).collect();
    assert_eq!(
        fields,
        vec![
            ContactField::CompanyName,
            ContactField::City,
            ContactField::Phone
        ]
    );
}

#[test]
fn check_person_with_company_ignores_address() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![max()]);
    let p = create(&t, &s, "c-max", CompanyChoice::Create).unwrap();
    let mut moved = max();
    moved.addresses[0].city = "Bonn".into();
    moved.organization = "ACME Neu".into();
    s.set(moved.clone());
    assert!(t.core.contacts().check(&s).unwrap().is_empty());

    moved.given_name = "Moritz".into();
    moved.phones[1].number = "+49 431 9".into();
    moved.emails[0].address = "moritz@acme.example".into();
    s.set(moved);
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].customer_id, p.id);
    assert_eq!(ch[0].customer_name, "Max Mustermann");
    let fields: Vec<_> = ch[0].fields.iter().map(|f| f.field).collect();
    assert_eq!(
        fields,
        vec![
            ContactField::FirstName,
            ContactField::Email,
            ContactField::Phone
        ]
    );

    let r = t
        .core
        .contacts()
        .resolve(
            p.id,
            &s,
            vec![FieldDecision {
                field: ContactField::FirstName,
                take: true,
            }],
        )
        .unwrap();
    assert_eq!(r.first_name, "Moritz");
    assert_eq!(r.contact_name, "Moritz Mustermann");
    assert_eq!(r.email, "max@acme.example");
    assert!(
        r.street.is_empty(),
        "Person mit Firma bekommt keine Adresse"
    );
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn check_person_without_company_compares_address() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![max()]);
    create(&t, &s, "c-max", CompanyChoice::None).unwrap();
    let mut moved = max();
    moved.addresses[0].city = "Bonn".into();
    moved.organization = "Egal".into();
    s.set(moved);
    let ch = t.core.contacts().check(&s).unwrap();
    let fields: Vec<_> = ch[0].fields.iter().map(|f| f.field).collect();
    assert_eq!(fields, vec![ContactField::City]);
}

#[test]
fn linked_person_locks_person_fields_only() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![max()]);
    let p = create(&t, &s, "c-max", CompanyChoice::Create).unwrap();
    let mut input = CustomerInput::from(&p);
    input.first_name = "Anders".into();
    input.phone = "0".into();
    let f = issue_fields(t.core.customers().update(p.id, input).unwrap_err());
    assert!(f.contains(&"firstName".to_string()) && f.contains(&"phone".to_string()));
    let mut input = CustomerInput::from(&p);
    input.position = "Einkauf".into();
    assert_eq!(
        t.core.customers().update(p.id, input).unwrap().position,
        "Einkauf"
    );
}

#[test]
fn link_existing_person_splits_name_from_card() {
    let t = common::core();
    let p = person(&t, "Max", "Mustermann", None);
    let s = MemoryContacts::new(
        "memory",
        vec![card("c-1", "Max Peter", "von Mustermann", "ACME")],
    );
    let l = t
        .core
        .contacts()
        .link(p.id, &s, "c-1", LinkChoice::default())
        .unwrap();
    assert_eq!(l.kind, CustomerKind::Person);
    assert_eq!(l.first_name, "Max Peter");
    assert_eq!(l.last_name, "von Mustermann");
    assert_eq!(l.contact_name, "Max Peter von Mustermann");
    assert_eq!(l.company_name, "");
    assert_eq!(l.phone, "+49 431 2");
    assert_eq!(l.city, "Kiel");
    assert!(t.core.contacts().check(&s).unwrap().is_empty());
}

#[test]
fn legacy_base_without_name_parts_reports_nothing() {
    let t = common::core();
    // Name im Adressbuch anders geteilt als die Migration es tat.
    let s = MemoryContacts::new("memory", vec![card("c-1", "Max", "von Müller", "")]);
    let p = person(&t, "Max von", "Müller", None);
    t.core
        .contacts()
        .link_keeping(p.id, &s, "c-1", LinkChoice::default())
        .unwrap();
    // Direkt in der Datenbank: Kunde und Basisstand wie vor Task 3.
    let conn = rusqlite::Connection::open(t.dir.path().join("billings.sqlite3")).unwrap();
    conn.execute(
        "UPDATE customers SET street='Werkstraße 2', postal_code='24103', city='Kiel', country='DE',
         email='max@acme.example' WHERE id = ?1",
        [p.id.to_string()],
    )
    .unwrap();
    let legacy = serde_json::json!({
        "companyName": "", "contactName": "Max von Müller", "street": "Werkstraße 2",
        "postalCode": "24103", "city": "Kiel", "country": "DE", "email": "max@acme.example"
    });
    conn.execute("UPDATE contact_links SET base = ?1", [legacy.to_string()])
        .unwrap();
    assert!(t.core.contacts().check(&s).unwrap().is_empty());

    // Echte Namensänderung danach wird gemeldet.
    s.set(card("c-1", "Moritz", "von Müller", ""));
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch[0].fields[0].field, ContactField::FirstName);
}

#[test]
fn legacy_base_reports_later_phone_change() {
    let t = common::core();
    let s = MemoryContacts::new("memory", vec![card("c-1", "Max", "Müller", "")]);
    let p = person(&t, "Max", "Müller", None);
    t.core
        .contacts()
        .link_keeping(p.id, &s, "c-1", LinkChoice::default())
        .unwrap();
    let conn = rusqlite::Connection::open(t.dir.path().join("billings.sqlite3")).unwrap();
    conn.execute(
        "UPDATE customers SET street='Werkstraße 2', postal_code='24103', city='Kiel', country='DE',
         email='max@acme.example', phone='+49 431 2' WHERE id = ?1",
        [p.id.to_string()],
    )
    .unwrap();
    let legacy = serde_json::json!({
        "companyName": "", "contactName": "Max Müller", "street": "Werkstraße 2",
        "postalCode": "24103", "city": "Kiel", "country": "DE", "email": "max@acme.example"
    });
    conn.execute("UPDATE contact_links SET base = ?1", [legacy.to_string()])
        .unwrap();
    assert!(t.core.contacts().check(&s).unwrap().is_empty());

    // Der hochgestufte Stand ist gespeichert: eine spätere Telefonänderung wird gemeldet.
    let mut changed = card("c-1", "Max", "Müller", "");
    for p in changed.phones.iter_mut() {
        p.number = p.number.replace("431 2", "431 9");
    }
    s.set(changed);
    let ch = t.core.contacts().check(&s).unwrap();
    assert_eq!(ch.len(), 1, "{ch:?}");
    assert!(
        ch[0].fields.iter().any(|f| f.field == ContactField::Phone),
        "{ch:?}"
    );
}

#[test]
fn suggest_company_folds_case() {
    let t = common::core();
    let co = t
        .core
        .customers()
        .create(common::customer_input("Müller & Straße GmbH"))
        .unwrap();
    let svc = t.core.contacts();
    assert_eq!(
        svc.suggest_company("  MÜLLER & STRASSE  GMBH ")
            .unwrap()
            .map(|c| c.id),
        Some(co.id)
    );
    assert!(svc.suggest_company("Andere GmbH").unwrap().is_none());
    assert!(svc.suggest_company("  ").unwrap().is_none());
    // Personen und gelöschte Firmen werden nicht vorgeschlagen.
    person(&t, "", "Andere GmbH", None);
    assert!(svc.suggest_company("Andere GmbH").unwrap().is_none());
    t.core.customers().delete(co.id).unwrap();
    assert!(
        svc.suggest_company("Müller & Straße GmbH")
            .unwrap()
            .is_none()
    );
}

#[test]
fn duplicates_person_by_email_or_name_and_company() {
    let t = common::core();
    let acme = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let same = person(&t, "max", "MUSTERMANN", Some(acme.id));
    let other_company = t
        .core
        .customers()
        .create(common::customer_input("Beta"))
        .unwrap();
    person(&t, "Max", "Mustermann", Some(other_company.id));
    let mut by_mail = CustomerInput {
        kind: CustomerKind::Person,
        last_name: "Ganz Anders".into(),
        email: "MAX@acme.example".into(),
        ..Default::default()
    };
    by_mail.first_name = "X".into();
    let by_mail = t.core.customers().create(by_mail).unwrap();
    let m = t
        .core
        .contacts()
        .matches(&max(), LinkChoice::default())
        .unwrap();
    let got: Vec<_> = m.iter().map(|m| (m.customer_id, m.reason)).collect();
    assert_eq!(
        got,
        vec![
            (by_mail.id, MatchReason::Email),
            (same.id, MatchReason::NameAndCompany)
        ]
    );
}

#[test]
fn duplicates_company_by_name_and_postal_code() {
    let t = common::core();
    let mut i = common::customer_input("Straße AG");
    i.postal_code = "24103".into();
    let co = t.core.customers().create(i).unwrap();
    let mut i = common::customer_input("Straße AG");
    i.postal_code = "99999".into();
    t.core.customers().create(i).unwrap();
    // Person gleichen Namens ist keine Firmen-Dublette.
    person(&t, "", "STRASSE AG", None);
    let mut c = card("c-1", "", "", "STRASSE AG");
    c.emails.clear();
    let m = t
        .core
        .contacts()
        .matches(&c, LinkChoice::default())
        .unwrap();
    let got: Vec<_> = m.iter().map(|m| (m.customer_id, m.reason)).collect();
    assert_eq!(got, vec![(co.id, MatchReason::NameAndPostalCode)]);
}
