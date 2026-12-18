mod common;
use billings_core::error::CoreError;
use billings_core::model::customer::{Customer, CustomerFilter, CustomerInput, CustomerKind};
use uuid::Uuid;

fn person(first: &str, last: &str, company: Option<Uuid>) -> CustomerInput {
    CustomerInput {
        kind: CustomerKind::Person,
        first_name: first.into(),
        last_name: last.into(),
        company_id: company,
        ..Default::default()
    }
}

fn fields(err: CoreError) -> Vec<String> {
    match err {
        CoreError::Validation(v) => v.into_iter().map(|i| i.field).collect(),
        e => panic!("kein Validierungsfehler: {e:?}"),
    }
}

fn ids(list: &[Customer]) -> Vec<Uuid> {
    list.iter().map(|c| c.id).collect()
}

#[test]
fn person_needs_a_name() {
    let t = common::core();
    let err = t
        .core
        .customers()
        .create(person(" ", "", None))
        .unwrap_err();
    assert_eq!(fields(err), vec!["lastName"]);
    // Ein Teil des Namens genügt.
    t.core
        .customers()
        .create(person("", "Muster", None))
        .unwrap();
    t.core
        .customers()
        .create(person("Erika", "", None))
        .unwrap();
}

#[test]
fn address_not_required_when_saving() {
    // Die Anschrift wird erst Pflicht, wenn ein Dokument das Haus verlässt.
    let t = common::core();
    let c = t.core.customers();
    let mut acme = common::customer_input("ACME");
    acme.street.clear();
    acme.postal_code.clear();
    acme.city.clear();
    let acme = c.create(acme).unwrap();
    assert!(!acme.has_address());
    assert_eq!(acme.country, "DE");
    let p = c.create(person("Erika", "Muster", None)).unwrap();
    assert!(!p.has_address());
}

#[test]
fn company_id_must_point_to_live_company() {
    let t = common::core();
    let c = t.core.customers();
    let erika = c.create(person("Erika", "Muster", None)).unwrap();
    let err = c.create(person("Max", "M", Some(erika.id))).unwrap_err();
    assert_eq!(fields(err), vec!["companyId"]);

    let gone = c.create(common::customer_input("Alt AG")).unwrap();
    c.delete(gone.id).unwrap();
    let err = c.create(person("Max", "M", Some(gone.id))).unwrap_err();
    assert_eq!(fields(err), vec!["companyId"]);

    let err = c
        .create(person("Max", "M", Some(Uuid::now_v7())))
        .unwrap_err();
    assert_eq!(fields(err), vec!["companyId"]);

    // Eine Firma gehört zu keiner Firma.
    let acme = c.create(common::customer_input("ACME")).unwrap();
    let mut sub = common::customer_input("Tochter");
    sub.company_id = Some(acme.id);
    assert_eq!(fields(c.create(sub).unwrap_err()), vec!["companyId"]);
}

#[test]
fn contact_name_is_derived() {
    let t = common::core();
    let c = t.core.customers();
    let mut input = person("  Max ", " Mustermann", None);
    input.contact_name = "Falsch".into();
    input.company_name = "Ignoriert GmbH".into();
    let p = c.create(input).unwrap();
    assert_eq!(p.contact_name, "Max Mustermann");
    assert_eq!(p.company_name, "");
    assert_eq!(p.display_name(), "Max Mustermann");

    let mut acme = common::customer_input("ACME");
    acme.contact_name = "Max Mustermann".into();
    let acme = c.create(acme).unwrap();
    assert_eq!(acme.contact_name, "");
    assert_eq!(acme.display_name(), "ACME");

    let mut upd = CustomerInput::from(&p);
    upd.first_name = "Moritz".into();
    let p = c.update(p.id, upd).unwrap();
    assert_eq!(p.contact_name, "Moritz Mustermann");
}

#[test]
fn legacy_private_customer_input_becomes_person() {
    let t = common::core();
    let mut input = common::customer_input("");
    input.contact_name = "Dr. Max von Müller".into();
    let p = t.core.customers().create(input).unwrap();
    assert_eq!(p.kind, CustomerKind::Person);
    assert_eq!(
        (p.first_name.as_str(), p.last_name.as_str()),
        ("Dr. Max von", "Müller")
    );
    assert_eq!(p.contact_name, "Dr. Max von Müller");
}

#[test]
fn only_billable_records_get_numbers() {
    let t = common::core();
    let c = t.core.customers();
    let acme = c.create(common::customer_input("ACME")).unwrap();
    assert!(!acme.customer_number.is_empty());
    let next_before = t.core.settings().get().unwrap().next_customer_number;

    let mut input = person("Max", "Mustermann", Some(acme.id));
    input.customer_number = "K-99".into();
    let max = c.create(input).unwrap();
    assert_eq!(max.customer_number, "");
    assert!(!max.is_billable());
    assert_eq!(
        t.core.settings().get().unwrap().next_customer_number,
        next_before
    );

    let erika = c.create(person("Erika", "Muster", None)).unwrap();
    assert!(erika.is_billable());
    assert!(!erika.customer_number.is_empty());
    assert_ne!(erika.customer_number, acme.customer_number);
    assert_eq!(
        t.core.settings().get().unwrap().next_customer_number,
        next_before + 1
    );

    // Von der Firma gelöst: beim nächsten Speichern eine Nummer.
    let mut detach = CustomerInput::from(&max);
    detach.company_id = None;
    let max = c.update(max.id, detach).unwrap();
    assert!(!max.customer_number.is_empty());
}

#[test]
fn deleting_company_releases_its_contacts() {
    let t = common::core();
    let c = t.core.customers();
    let acme = c.create(common::customer_input("ACME")).unwrap();
    let max = c
        .create(person("Max", "Mustermann", Some(acme.id)))
        .unwrap();
    let eva = c.create(person("Eva", "Beispiel", Some(acme.id))).unwrap();
    assert_eq!(ids(&c.contacts_of(acme.id).unwrap()), vec![eva.id, max.id]);

    c.delete(acme.id).unwrap();
    for id in [max.id, eva.id] {
        let p = c.get(id).unwrap();
        assert_eq!(p.company_id, None);
        assert!(!p.customer_number.is_empty());
        assert!(p.is_billable());
    }
    assert_ne!(
        c.get(max.id).unwrap().customer_number,
        c.get(eva.id).unwrap().customer_number
    );
    assert!(c.contacts_of(acme.id).unwrap().is_empty());
}

#[test]
fn company_with_contacts_cannot_become_person() {
    let t = common::core();
    let c = t.core.customers();
    let acme = c.create(common::customer_input("ACME")).unwrap();
    c.create(person("Max", "Mustermann", Some(acme.id)))
        .unwrap();
    let mut input = CustomerInput::from(&acme);
    input.kind = CustomerKind::Person;
    input.last_name = "ACME".into();
    assert_eq!(fields(c.update(acme.id, input).unwrap_err()), vec!["kind"]);
}

#[test]
fn list_filtered_by_kind_company_and_billable() {
    let t = common::core();
    let c = t.core.customers();
    let acme = c.create(common::customer_input("ACME")).unwrap();
    let beta = c.create(common::customer_input("Beta")).unwrap();
    let max = c
        .create(person("Max", "Mustermann", Some(acme.id)))
        .unwrap();
    let bob = c.create(person("Bob", "Beta", Some(beta.id))).unwrap();
    let erika = c.create(person("Erika", "Muster", None)).unwrap();

    let list = |f: CustomerFilter| ids(&c.list_filtered(f).unwrap());
    assert_eq!(
        list(CustomerFilter {
            kind: Some(CustomerKind::Company),
            ..Default::default()
        }),
        vec![acme.id, beta.id]
    );
    assert_eq!(
        list(CustomerFilter {
            kind: Some(CustomerKind::Person),
            ..Default::default()
        }),
        vec![bob.id, erika.id, max.id]
    );
    assert_eq!(
        list(CustomerFilter {
            company_id: Some(acme.id),
            ..Default::default()
        }),
        vec![max.id]
    );
    assert_eq!(
        list(CustomerFilter {
            billable_only: true,
            ..Default::default()
        }),
        vec![acme.id, beta.id, erika.id]
    );
    assert_eq!(
        list(CustomerFilter {
            query: Some("muster".into()),
            ..Default::default()
        }),
        vec![erika.id, max.id]
    );
    assert_eq!(ids(&c.list(None).unwrap()).len(), 5);
}
