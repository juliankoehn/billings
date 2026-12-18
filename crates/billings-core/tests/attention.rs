mod common;

use billings_core::einvoice::{Profile, cii_xml};
use billings_core::error::CoreError;
use billings_core::model::custom::{
    AppliesTo, CustomModel, CustomValue, CustomValues, FieldInput, FieldPatch, FieldType,
};
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::invoice::Invoice;
use billings_core::model::offer::{Offer, OrderConfirmationInput};
use common::offer_setup::{item, offer_input};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

struct Setup {
    t: TestCore,
    acme: Uuid,
    max: Uuid,
    other: Uuid,
    foreign: Uuid,
}

fn person(first: &str, last: &str, company: Option<Uuid>, email: &str) -> CustomerInput {
    CustomerInput {
        kind: CustomerKind::Person,
        first_name: first.into(),
        last_name: last.into(),
        company_id: company,
        email: email.into(),
        ..Default::default()
    }
}

fn setup() -> Setup {
    let t = issuable_core();
    let customers = t.core.customers();
    let mut acme = customer_input("ACME GmbH");
    acme.email = "info@acme.example".into();
    let acme = customers.create(acme).unwrap().id;
    let other = customers.create(customer_input("Other AG")).unwrap().id;
    let max = customers
        .create(person("Max", "Mustermann", Some(acme), "max@acme.example"))
        .unwrap()
        .id;
    let foreign = customers
        .create(person("Erika", "Fremd", Some(other), "erika@other.example"))
        .unwrap()
        .id;
    Setup {
        t,
        acme,
        max,
        other,
        foreign,
    }
}

fn issues(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(v) => v.into_iter().map(|i| (i.field, i.message)).collect(),
        e => panic!("kein Validierungsfehler: {e:?}"),
    }
}

fn fields(err: CoreError) -> Vec<String> {
    issues(err).into_iter().map(|(f, _)| f).collect()
}

fn line_items() -> Vec<billings_core::model::invoice::LineInput> {
    vec![line("Beratung", dec!(2), dec!(100), dec!(19))]
}

/// Rechnungsentwurf mit Positionen für `customer`, optional mit Ansprechpartner.
fn draft(s: &Setup, customer: Uuid, attention: Option<Uuid>, intro: &str) -> Invoice {
    let inv =
        s.t.core
            .invoices()
            .create_draft(customer, d(2026, 12, 1))
            .unwrap();
    let mut input = draft_input(&inv, line_items());
    input.attention_id = attention;
    input.intro_text = intro.into();
    s.t.core.invoices().update_draft(inv.id, input).unwrap()
}

fn address(c: &mut CustomerInput) {
    c.street = "Gartenweg 3".into();
    c.postal_code = "20095".into();
    c.city = "Hamburg".into();
    c.country = "DE".into();
}

#[test]
fn person_with_company_cannot_be_recipient() {
    let s = setup();
    let err =
        s.t.core
            .invoices()
            .create_draft(s.max, d(2026, 12, 1))
            .unwrap_err();
    assert_eq!(fields(err), vec!["customerId"]);

    let inv = draft(&s, s.acme, None, "");
    let mut input = draft_input(&inv, line_items());
    input.customer_id = s.max;
    let err = s.t.core.invoices().update_draft(inv.id, input).unwrap_err();
    assert_eq!(fields(err), vec!["customerId"]);

    let err =
        s.t.core
            .offers()
            .create_draft(s.max, d(2026, 12, 1))
            .unwrap_err();
    assert_eq!(fields(err), vec!["customerId"]);

    let err =
        s.t.core
            .projects()
            .create(billings_core::model::project::ProjectInput {
                customer_id: s.max,
                name: "Relaunch".into(),
                ..Default::default()
            })
            .unwrap_err();
    assert_eq!(fields(err), vec!["customerId"]);
}

#[test]
fn foreign_attention_is_rejected() {
    let s = setup();
    let inv = draft(&s, s.acme, None, "");
    let mut input = draft_input(&inv, line_items());
    input.attention_id = Some(s.foreign);
    let err = s.t.core.invoices().update_draft(inv.id, input).unwrap_err();
    assert_eq!(fields(err), vec!["attentionId"]);

    let o =
        s.t.core
            .offers()
            .create_draft(s.acme, d(2026, 12, 1))
            .unwrap();
    let mut input = offer_input(&o, vec![], vec![]);
    input.attention_id = Some(s.foreign);
    let err = s.t.core.offers().update_draft(o.id, input).unwrap_err();
    assert_eq!(fields(err), vec!["attentionId"]);

    let mut input = offer_input(&o, vec![], vec![]);
    input.attention_id = Some(s.max);
    let o = s.t.core.offers().update_draft(o.id, input).unwrap();
    assert_eq!(o.attention_id, Some(s.max));
}

#[test]
fn changing_recipient_clears_attention() {
    let s = setup();
    let inv = draft(&s, s.acme, Some(s.max), "");
    assert_eq!(inv.attention_id, Some(s.max));
    let mut input = draft_input(&inv, line_items());
    input.customer_id = s.other;
    let inv = s.t.core.invoices().update_draft(inv.id, input).unwrap();
    assert_eq!(inv.customer_id, s.other);
    assert_eq!(inv.attention_id, None);
}

fn offer_with_attention(s: &Setup) -> Offer {
    let offers = s.t.core.offers();
    let o = offers.create_draft(s.acme, d(2026, 12, 2)).unwrap();
    let mut input = offer_input(
        &o,
        vec![item("Basis", dec!(1), dec!(500), dec!(19))],
        vec![],
    );
    input.attention_id = Some(s.max);
    offers.update_draft(o.id, input).unwrap();
    offers.finalize(o.id, d(2026, 12, 2)).unwrap()
}

#[test]
fn invoice_from_offer_inherits_attention() {
    let s = setup();
    let o = offer_with_attention(&s);
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    assert_eq!(o.attention_id, Some(s.max));
    let inv =
        s.t.core
            .offers()
            .create_invoice(o.id, d(2026, 12, 4))
            .unwrap();
    assert_eq!(inv.attention_id, Some(s.max));
}

#[test]
fn issued_invoice_names_contact_person() {
    let s = setup();
    let inv = draft(&s, s.acme, Some(s.max), "");
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let snap = inv.snapshot.as_ref().unwrap();
    assert_eq!(snap.buyer.company_name, "ACME GmbH");
    assert_eq!(snap.buyer.contact_name, "Max Mustermann");
    assert_eq!(snap.buyer.email, "max@acme.example");
    let xml = cii_xml(snap, Profile::En16931);
    assert!(
        xml.contains("<ram:PersonName>Max Mustermann</ram:PersonName>"),
        "{xml}"
    );

    // Ohne Ansprechpartner bleibt die Firmen-E-Mail, und es gibt keine Kontaktperson.
    let plain = draft(&s, s.acme, None, "");
    let plain = s.t.core.invoices().issue(plain.id, d(2026, 12, 1)).unwrap();
    let snap = plain.snapshot.as_ref().unwrap();
    assert_eq!(snap.buyer.contact_name, "");
    assert_eq!(snap.buyer.email, "info@acme.example");
}

#[test]
fn private_person_needs_address_when_issuing() {
    let s = setup();
    let input = person("Paula", "Privat", None, "paula@example.org");
    let paula = s.t.core.customers().create(input.clone()).unwrap();
    let inv = draft(&s, paula.id, None, "");
    let err =
        s.t.core
            .invoices()
            .issue(inv.id, d(2026, 12, 1))
            .unwrap_err();
    let found = issues(err);
    assert!(
        found
            .iter()
            .any(|(f, m)| f == "customerId" && m.contains("Adresse") && m.contains("Paula Privat")),
        "{found:?}"
    );
    let mut with_address = input;
    address(&mut with_address);
    s.t.core.customers().update(paula.id, with_address).unwrap();
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    assert_eq!(inv.snapshot.unwrap().buyer.contact_name, "Paula Privat");
}

#[test]
fn private_person_needs_address_for_offers_and_confirmations() {
    let s = setup();
    let offers = s.t.core.offers();
    let bare = person("Paula", "Privat", None, "");
    let mut full = bare.clone();
    address(&mut full);
    let paula = s.t.core.customers().create(bare.clone()).unwrap().id;
    let o = offers.create_draft(paula, d(2026, 12, 2)).unwrap();
    offers
        .update_draft(
            o.id,
            offer_input(
                &o,
                vec![item("Basis", dec!(1), dec!(500), dec!(19))],
                vec![],
            ),
        )
        .unwrap();
    let has_address_issue = |err: CoreError| {
        issues(err)
            .iter()
            .any(|(f, m)| f == "customerId" && m.contains("Adresse"))
    };
    assert!(has_address_issue(
        offers.finalize(o.id, d(2026, 12, 2)).unwrap_err()
    ));
    s.t.core.customers().update(paula, full.clone()).unwrap();
    offers.finalize(o.id, d(2026, 12, 2)).unwrap();

    s.t.core.customers().update(paula, bare.clone()).unwrap();
    assert!(has_address_issue(
        offers.accept(o.id, vec![], d(2026, 12, 3)).unwrap_err()
    ));
    s.t.core.customers().update(paula, full).unwrap();
    offers.accept(o.id, vec![], d(2026, 12, 3)).unwrap();

    // Eingefrorener Stand ohne Anschrift (z. B. aus einer älteren Version): keine AB.
    {
        let conn = rusqlite::Connection::open(s.t.core.db_path()).unwrap();
        let json: String = conn
            .query_row(
                "SELECT snapshot FROM offers WHERE id = ?1",
                [o.id.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        let mut snap: serde_json::Value = serde_json::from_str(&json).unwrap();
        snap["customer"]["street"] = "".into();
        conn.execute(
            "UPDATE offers SET snapshot = ?2 WHERE id = ?1",
            rusqlite::params![o.id.to_string(), snap.to_string()],
        )
        .unwrap();
    }
    let err = offers
        .confirm(
            o.id,
            OrderConfirmationInput {
                date: d(2026, 12, 4),
                intro_text: String::new(),
                closing_text: String::new(),
            },
        )
        .unwrap_err();
    assert!(has_address_issue(err));
}

fn has_company_address_issue(err: CoreError, name: &str) -> bool {
    issues(err)
        .iter()
        .any(|(f, m)| f == "customerId" && m.contains("Adresse") && m.contains(name))
}

fn no_address(name: &str) -> CustomerInput {
    let mut c = customer_input(name);
    c.street.clear();
    c.postal_code = "  ".into();
    c.city.clear();
    c
}

#[test]
fn company_without_address_saves_but_cannot_be_issued() {
    let s = setup();
    let bare = no_address("Leer GmbH");
    let leer = s.t.core.customers().create(bare.clone()).unwrap();
    assert_eq!(leer.kind, CustomerKind::Company);
    assert!(!leer.has_address());
    // Nur ein leeres Feld genügt schon.
    let mut partial = customer_input("Leer GmbH");
    partial.city = " ".into();
    s.t.core.customers().update(leer.id, partial).unwrap();

    let inv = draft(&s, leer.id, None, "");
    let err =
        s.t.core
            .invoices()
            .issue(inv.id, d(2026, 12, 1))
            .unwrap_err();
    assert!(has_company_address_issue(err, "Leer GmbH"));
    let check =
        s.t.core
            .invoices()
            .issue_check(inv.id, d(2026, 12, 1))
            .unwrap();
    assert!(
        check
            .issues
            .iter()
            .any(|i| i.field == "customerId" && i.message.contains("Leer GmbH")),
        "{check:?}"
    );
    // Keine einzelnen Adressfelder mehr als Pflichtfeld der Firma.
    assert!(
        !check
            .issues
            .iter()
            .any(|i| i.field.starts_with("customer.")),
        "{check:?}"
    );

    s.t.core
        .customers()
        .update(leer.id, customer_input("Leer GmbH"))
        .unwrap();
    s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
}

#[test]
fn company_without_address_blocks_offers_and_confirmations() {
    let s = setup();
    let offers = s.t.core.offers();
    let bare = no_address("Leer GmbH");
    let full = customer_input("Leer GmbH");
    let leer = s.t.core.customers().create(bare.clone()).unwrap().id;
    let o = offers.create_draft(leer, d(2026, 12, 2)).unwrap();
    offers
        .update_draft(
            o.id,
            offer_input(
                &o,
                vec![item("Basis", dec!(1), dec!(500), dec!(19))],
                vec![],
            ),
        )
        .unwrap();
    assert!(has_company_address_issue(
        offers.finalize(o.id, d(2026, 12, 2)).unwrap_err(),
        "Leer GmbH"
    ));
    s.t.core.customers().update(leer, full.clone()).unwrap();
    offers.finalize(o.id, d(2026, 12, 2)).unwrap();

    s.t.core.customers().update(leer, bare.clone()).unwrap();
    assert!(has_company_address_issue(
        offers.accept(o.id, vec![], d(2026, 12, 3)).unwrap_err(),
        "Leer GmbH"
    ));
    s.t.core.customers().update(leer, full).unwrap();
    offers.accept(o.id, vec![], d(2026, 12, 3)).unwrap();

    // Eingefrorener Stand ohne Anschrift: keine AB.
    {
        let conn = rusqlite::Connection::open(s.t.core.db_path()).unwrap();
        let json: String = conn
            .query_row(
                "SELECT snapshot FROM offers WHERE id = ?1",
                [o.id.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        let mut snap: serde_json::Value = serde_json::from_str(&json).unwrap();
        snap["customer"]["postalCode"] = "".into();
        conn.execute(
            "UPDATE offers SET snapshot = ?2 WHERE id = ?1",
            rusqlite::params![o.id.to_string(), snap.to_string()],
        )
        .unwrap();
    }
    let err = offers
        .confirm(
            o.id,
            OrderConfirmationInput {
                date: d(2026, 12, 4),
                intro_text: String::new(),
                closing_text: String::new(),
            },
        )
        .unwrap_err();
    assert!(has_company_address_issue(err, "Leer GmbH"));
}

#[test]
fn removing_company_address_keeps_frozen_documents() {
    let s = setup();
    let inv = draft(&s, s.acme, None, "");
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let mut acme = customer_input("ACME GmbH");
    acme.email = "info@acme.example".into();
    acme.street.clear();
    acme.postal_code.clear();
    acme.city.clear();
    s.t.core.customers().update(s.acme, acme).unwrap();
    let again = s.t.core.invoices().get(inv.id).unwrap();
    assert_eq!(again.snapshot, inv.snapshot);
    assert_eq!(again.snapshot.unwrap().buyer.street, "Hauptstraße 1");
}
#[test]
fn attention_placeholders_resolve_or_drop_the_line() {
    let s = setup();
    let intro = "Hallo\nz. Hd. {ansprechpartner.name}\n{ansprechpartner.email}\nEnde";
    let inv = draft(&s, s.acme, Some(s.max), intro);
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    assert_eq!(
        inv.snapshot.unwrap().intro_text,
        "Hallo\nz. Hd. Max Mustermann\nmax@acme.example\nEnde"
    );

    let inv = draft(&s, s.acme, None, intro);
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    assert_eq!(inv.snapshot.unwrap().intro_text, "Hallo\nEnde");
}

#[test]
fn attention_custom_field_placeholder() {
    let s = setup();
    let field =
        s.t.core
            .custom_fields()
            .create_field(
                CustomModel::Customer,
                FieldInput {
                    label: "Durchwahl".into(),
                    key: None,
                    field_type: FieldType::Text,
                    required: false,
                    options: Vec::new(),
                    link_model: None,
                    show_on_documents: false,
                    applies_to: Some(AppliesTo::Person),
                },
            )
            .unwrap();
    let mut max = CustomerInput::from(&s.t.core.customers().get(s.max).unwrap());
    max.custom = Some(CustomValues::from([(
        field.id.to_string(),
        CustomValue::Text("-42".into()),
    )]));
    s.t.core.customers().update(s.max, max).unwrap();
    let inv = draft(
        &s,
        s.acme,
        Some(s.max),
        "Durchwahl {ansprechpartner.durchwahl}",
    );
    let inv = s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    assert_eq!(inv.snapshot.unwrap().intro_text, "Durchwahl -42");

    // Ein neuer Schlüssel wird auch in `{ansprechpartner.x}` nachgezogen.
    let mut settings = s.t.core.settings().get().unwrap();
    settings.intro_text = "Durchwahl {ansprechpartner.durchwahl} / {kunde.durchwahl}".into();
    s.t.core.settings().save(settings).unwrap();
    s.t.core
        .custom_fields()
        .update_field(
            field.id,
            FieldPatch {
                label: field.label.clone(),
                key: "direkt".into(),
                required: false,
                options: Vec::new(),
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    assert_eq!(
        s.t.core.settings().get().unwrap().intro_text,
        "Durchwahl {ansprechpartner.direkt} / {kunde.direkt}"
    );
}

#[test]
fn company_only_field_is_ignored_for_persons() {
    let s = setup();
    let field =
        s.t.core
            .custom_fields()
            .create_field(
                CustomModel::Customer,
                FieldInput {
                    label: "Branche".into(),
                    key: None,
                    field_type: FieldType::Text,
                    required: true,
                    options: Vec::new(),
                    link_model: None,
                    show_on_documents: true,
                    applies_to: Some(AppliesTo::Company),
                },
            )
            .unwrap();
    assert_eq!(field.applies_to, Some(AppliesTo::Company));
    assert_eq!(field.model, CustomModel::Company);

    // Person: kein Pflichtfehler.
    let mut p = person("Paula", "Privat", None, "");
    p.custom = Some(CustomValues::new());
    s.t.core.customers().create(p).unwrap();

    // Firma: Pflichtfeld greift.
    let mut c = customer_input("Neu GmbH");
    c.custom = Some(CustomValues::new());
    let err = s.t.core.customers().create(c.clone()).unwrap_err();
    assert_eq!(fields(err), vec![format!("custom.{}", field.id)]);

    // Firma mit Wert, dann zur Person gemacht: der Wert erscheint nicht mehr.
    c.custom = Some(CustomValues::from([(
        field.id.to_string(),
        CustomValue::Text("Handel".into()),
    )]));
    let company = s.t.core.customers().create(c).unwrap();
    assert_eq!(
        s.t.core
            .custom_fields()
            .values(CustomModel::Customer, company.id)
            .unwrap()
            .len(),
        1
    );
    let mut as_person = person("Hans", "Handel", None, "");
    as_person.custom = None;
    s.t.core.customers().update(company.id, as_person).unwrap();
    assert!(
        s.t.core
            .custom_fields()
            .values(CustomModel::Customer, company.id)
            .unwrap()
            .is_empty()
    );
    assert!(
        !s.t.core
            .custom_fields()
            .all_values(CustomModel::Customer)
            .unwrap()
            .contains_key(&company.id)
    );
    // Filter auf das Firmenfeld findet keine Personen.
    let empty =
        s.t.core
            .custom_fields()
            .filter_ids(
                CustomModel::Customer,
                vec![billings_core::model::custom::FieldFilter {
                    field_id: field.id,
                    op: billings_core::model::custom::FilterOp::Empty(true),
                }],
            )
            .unwrap();
    assert!(!empty.contains(&s.max));
    assert!(!empty.contains(&company.id));
    assert!(empty.contains(&s.acme));
}

#[test]
fn applies_to_is_none_outside_customers() {
    let s = setup();
    let field =
        s.t.core
            .custom_fields()
            .create_field(
                CustomModel::Invoice,
                FieldInput {
                    label: "Kostenstelle".into(),
                    key: None,
                    field_type: FieldType::Text,
                    required: false,
                    options: Vec::new(),
                    link_model: None,
                    show_on_documents: false,
                    applies_to: Some(AppliesTo::Company),
                },
            )
            .unwrap();
    assert_eq!(field.applies_to, None);
}

#[test]
fn deleting_person_clears_attention_on_open_documents() {
    let s = setup();
    let inv = draft(&s, s.acme, Some(s.max), "");
    let o = offer_with_attention(&s);
    s.t.core.customers().delete(s.max).unwrap();
    assert_eq!(s.t.core.invoices().get(inv.id).unwrap().attention_id, None);
    assert_eq!(s.t.core.offers().get(o.id).unwrap().attention_id, None);
    // Der Entwurf behält seinen Empfänger.
    assert_eq!(s.t.core.invoices().get(inv.id).unwrap().customer_id, s.acme);
}

/// Privatkontakt mit Anschrift und Kundennummer.
fn private(s: &Setup, first: &str) -> (Uuid, CustomerInput) {
    let mut input = person(first, "Privat", None, "");
    address(&mut input);
    let id = s.t.core.customers().create(input.clone()).unwrap().id;
    (id, input)
}

fn joining(input: &CustomerInput, company: Uuid) -> CustomerInput {
    CustomerInput {
        company_id: Some(company),
        ..input.clone()
    }
}

fn db(s: &Setup) -> rusqlite::Connection {
    rusqlite::Connection::open(s.t.core.db_path()).unwrap()
}

#[test]
fn recipient_of_open_documents_cannot_join_a_company() {
    let s = setup();
    let customers = s.t.core.customers();
    let join_err = |id: Uuid, input: &CustomerInput| {
        let found = issues(customers.update(id, joining(input, s.acme)).unwrap_err());
        assert!(
            found
                .iter()
                .any(|(f, m)| f == "companyId" && m.contains("Empfänger")),
            "{found:?}"
        );
        assert_eq!(
            customers.get(id).unwrap().company_id,
            None,
            "nichts gespeichert"
        );
    };

    // Rechnungsentwurf
    let (erika, input) = private(&s, "Erika");
    let inv = draft(&s, erika, None, "");
    join_err(erika, &input);
    // Nach dem Stellen ist nichts mehr offen: die Zuordnung geht.
    s.t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    customers.update(erika, joining(&input, s.acme)).unwrap();

    // Angebot ohne Snapshot (abgelehnt, kann wieder geöffnet werden)
    let (olga, input) = private(&s, "Olga");
    let offers = s.t.core.offers();
    let o = offers.create_draft(olga, d(2026, 12, 2)).unwrap();
    offers
        .update_draft(
            o.id,
            offer_input(
                &o,
                vec![item("Basis", dec!(1), dec!(500), dec!(19))],
                vec![],
            ),
        )
        .unwrap();
    offers.finalize(o.id, d(2026, 12, 2)).unwrap();
    offers.reject(o.id).unwrap();
    join_err(olga, &input);

    // Laufendes Projekt
    let (paul, input) = private(&s, "Paul");
    s.t.core
        .projects()
        .create(billings_core::model::project::ProjectInput {
            customer_id: paul,
            name: "Relaunch".into(),
            ..Default::default()
        })
        .unwrap();
    join_err(paul, &input);
}

#[test]
fn customer_number_survives_joining_and_leaving_a_company() {
    let s = setup();
    let customers = s.t.core.customers();
    let (erika, input) = private(&s, "Erika");
    let number = customers.get(erika).unwrap().customer_number;
    assert!(!number.is_empty());
    let joined = customers.update(erika, joining(&input, s.acme)).unwrap();
    assert_eq!(joined.company_id, Some(s.acme));
    assert_eq!(joined.customer_number, number);
    let left = customers.update(erika, input).unwrap();
    assert_eq!(left.customer_number, number, "keine neue Nummer");
    // Neue Personen einer Firma bekommen weiterhin keine Nummer.
    assert_eq!(customers.get(s.max).unwrap().customer_number, "");
}

#[test]
fn issuing_requires_a_billable_recipient() {
    let s = setup();
    let (erika, _) = private(&s, "Erika");
    let inv = draft(&s, erika, None, "");
    let offers = s.t.core.offers();
    let o = offers.create_draft(erika, d(2026, 12, 2)).unwrap();
    offers
        .update_draft(
            o.id,
            offer_input(
                &o,
                vec![item("Basis", dec!(1), dec!(500), dec!(19))],
                vec![],
            ),
        )
        .unwrap();
    let open = offers.create_draft(erika, d(2026, 12, 2)).unwrap();
    offers
        .update_draft(
            open.id,
            offer_input(
                &open,
                vec![item("Basis", dec!(1), dec!(500), dec!(19))],
                vec![],
            ),
        )
        .unwrap();
    offers.finalize(open.id, d(2026, 12, 2)).unwrap();
    // Am Service vorbei (z. B. ältere Version): Erika gehört jetzt zu ACME.
    db(&s)
        .execute(
            "UPDATE customers SET company_id = ?2 WHERE id = ?1",
            rusqlite::params![erika.to_string(), s.acme.to_string()],
        )
        .unwrap();
    let check =
        s.t.core
            .invoices()
            .issue_check(inv.id, d(2026, 12, 1))
            .unwrap();
    assert!(
        check.issues.iter().any(|i| i.field == "customerId"),
        "{:?}",
        check.issues
    );
    let err =
        s.t.core
            .invoices()
            .issue(inv.id, d(2026, 12, 1))
            .unwrap_err();
    assert!(fields(err).contains(&"customerId".to_string()));
    let err = offers.finalize(o.id, d(2026, 12, 2)).unwrap_err();
    assert!(fields(err).contains(&"customerId".to_string()));
    let err = offers.accept(open.id, vec![], d(2026, 12, 3)).unwrap_err();
    assert!(fields(err).contains(&"customerId".to_string()));
}

#[test]
fn moving_a_contact_clears_attention_at_the_old_company() {
    let s = setup();
    let inv = draft(&s, s.acme, Some(s.max), "");
    let open = offer_with_attention(&s);
    let accepted = offer_with_attention(&s);
    let accepted =
        s.t.core
            .offers()
            .accept(accepted.id, vec![], d(2026, 12, 3))
            .unwrap();
    let customers = s.t.core.customers();
    let mut max = person("Max", "Mustermann", Some(s.other), "max@other.example");
    max.custom = None;
    customers.update(s.max, max).unwrap();
    assert_eq!(s.t.core.invoices().get(inv.id).unwrap().attention_id, None);
    assert_eq!(s.t.core.offers().get(open.id).unwrap().attention_id, None);
    // Eingefrorenes bleibt.
    assert_eq!(
        s.t.core.offers().get(accepted.id).unwrap().attention_id,
        Some(s.max)
    );
    // Unveränderte Firma: nichts wird geleert.
    let inv2 = draft(&s, s.other, Some(s.max), "");
    customers
        .update(s.max, person("Maximilian", "Mustermann", Some(s.other), ""))
        .unwrap();
    assert_eq!(
        s.t.core.invoices().get(inv2.id).unwrap().attention_id,
        Some(s.max)
    );
}

#[test]
fn issuing_rejects_attention_of_another_company() {
    let s = setup();
    let inv = draft(&s, s.acme, Some(s.max), "");
    let open = offer_with_attention(&s);
    // Am Service vorbei: Max gehört jetzt zu Other, die Dokumente zeigen noch auf ihn.
    db(&s)
        .execute(
            "UPDATE customers SET company_id = ?2 WHERE id = ?1",
            rusqlite::params![s.max.to_string(), s.other.to_string()],
        )
        .unwrap();
    let err =
        s.t.core
            .invoices()
            .issue(inv.id, d(2026, 12, 1))
            .unwrap_err();
    assert!(fields(err).contains(&"attentionId".to_string()));
    let err =
        s.t.core
            .offers()
            .accept(open.id, vec![], d(2026, 12, 3))
            .unwrap_err();
    assert!(fields(err).contains(&"attentionId".to_string()));
}

fn customer_field(
    s: &Setup,
    label: &str,
    key: Option<&str>,
) -> billings_core::model::custom::CustomField {
    s.t.core
        .custom_fields()
        .create_field(
            CustomModel::Customer,
            FieldInput {
                label: label.into(),
                key: key.map(Into::into),
                field_type: FieldType::Text,
                required: false,
                options: Vec::new(),
                link_model: None,
                show_on_documents: false,
                // Kontaktfeld: hat `{kunde.x}` und `{ansprechpartner.x}`.
                applies_to: Some(AppliesTo::Person),
            },
        )
        .unwrap()
}

fn rename(
    s: &Setup,
    field: &billings_core::model::custom::CustomField,
    key: &str,
) -> billings_core::error::Result<billings_core::model::custom::CustomField> {
    s.t.core.custom_fields().update_field(
        field.id,
        FieldPatch {
            label: field.label.clone(),
            key: key.into(),
            required: false,
            options: Vec::new(),
            show_on_documents: false,
            applies_to: None,
        },
    )
}

#[test]
fn renaming_to_a_fixed_attention_key_is_refused() {
    let s = setup();
    let field = customer_field(&s, "Durchwahl", None);
    let text = "{ansprechpartner.durchwahl} / {kunde.durchwahl}";
    let mut settings = s.t.core.settings().get().unwrap();
    settings.intro_text = text.into();
    s.t.core.settings().save(settings).unwrap();
    for fixed in ["telefon", "name", "email", "position"] {
        let found = issues(rename(&s, &field, fixed).unwrap_err());
        assert!(
            found
                .iter()
                .any(|(f, m)| f == "key" && m.contains("Ansprechpartner")),
            "{found:?}"
        );
    }
    assert_eq!(s.t.core.settings().get().unwrap().intro_text, text);
}

#[test]
fn renaming_away_from_a_fixed_key_keeps_the_fixed_placeholder() {
    let s = setup();
    // Ein Kundenfeld mit festem Schlüssel: `{ansprechpartner.email}` meint den festen Wert.
    let field = customer_field(&s, "E-Mail", Some("email"));
    let mut settings = s.t.core.settings().get().unwrap();
    settings.intro_text = "{kunde.email} / {ansprechpartner.email}".into();
    s.t.core.settings().save(settings).unwrap();
    rename(&s, &field, "mail2").unwrap();
    assert_eq!(
        s.t.core.settings().get().unwrap().intro_text,
        "{kunde.mail2} / {ansprechpartner.email}"
    );
}
