mod common;

use billings_core::error::CoreError;
use billings_core::model::offer::{OfferInput, OfferLineInput, OfferLineKind, OfferStatus};
use billings_core::model::project::ProjectInput;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

pub fn item(title: &str, qty: Decimal, price: Decimal) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional: false,
    }
}

fn block(kind: OfferLineKind, title: &str) -> OfferLineInput {
    OfferLineInput {
        kind,
        ..item(title, dec!(0), dec!(0))
    }
}

fn input_of(o: &billings_core::model::offer::Offer, lines: Vec<OfferLineInput>) -> OfferInput {
    OfferInput {
        customer_id: o.customer_id,
        project_id: o.project_id,
        offer_date: o.offer_date,
        valid_until: o.valid_until,
        title: o.title.clone(),
        intro_text: o.intro_text.clone(),
        closing_text: o.closing_text.clone(),
        lines,
        payment_plan: Vec::new(),
        expected_updated_at: None,
        attention_id: None,
        custom: None,
    }
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

fn customer(t: &TestCore) -> Uuid {
    t.core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id
}

#[test]
fn create_draft_uses_settings() {
    let t = core();
    let mut s = t.core.settings().get().unwrap();
    s.offer_intro_text = "Gerne bieten wir an:".into();
    t.core.settings().save(s).unwrap();
    let o = t
        .core
        .offers()
        .create_draft(customer(&t), d(2026, 12, 2))
        .unwrap();
    assert_eq!(o.status, OfferStatus::Draft);
    assert_eq!(o.number, None);
    assert_eq!(o.offer_date, d(2026, 12, 2));
    assert_eq!(o.valid_until, d(2027, 1, 1));
    assert_eq!(o.intro_text, "Gerne bieten wir an:");
    assert_eq!(o.customer_name, "ACME GmbH");
}

#[test]
fn totals_skip_optional_and_text_lines() {
    let t = core();
    let o = t
        .core
        .offers()
        .create_draft(customer(&t), d(2026, 12, 2))
        .unwrap();
    let mut optional = item("Wartung", dec!(5), dec!(100));
    optional.optional = true;
    let lines = vec![
        block(OfferLineKind::Heading, "Phase 1"),
        item("Konzept", dec!(10), dec!(100)),
        optional,
        block(OfferLineKind::Text, "Alle Preise netto."),
    ];
    let saved = t
        .core
        .offers()
        .update_draft(o.id, input_of(&o, lines))
        .unwrap();
    assert_eq!(saved.totals.net_total, dec!(1000));
    assert_eq!(saved.totals.gross_total, dec!(1190));
    assert_eq!(saved.lines[2].net, dec!(500));
    assert_eq!(saved.lines[0].kind, OfferLineKind::Heading);
    assert_eq!(saved.lines[0].quantity, dec!(0));
}

#[test]
fn update_validates() {
    let t = core();
    let c = customer(&t);
    let other = t
        .core
        .customers()
        .create(customer_input("Andere"))
        .unwrap()
        .id;
    let foreign = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: other,
            name: "Fremd".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    let mut bad = item("X", dec!(1), dec!(10));
    bad.tax_rate = dec!(13);
    let mut input = input_of(&o, vec![bad]);
    input.valid_until = d(2026, 12, 1);
    input.project_id = Some(foreign);
    let issues = messages(t.core.offers().update_draft(o.id, input).unwrap_err());
    let has = |f: &str, m: &str| issues.iter().any(|(a, b)| a == f && b == m);
    assert!(
        has("lines.0.taxRate", "unbekannter Steuersatz"),
        "{issues:?}"
    );
    assert!(
        has("validUntil", "Gültig bis liegt vor dem Angebotsdatum"),
        "{issues:?}"
    );
    assert!(
        has("projectId", "Projekt gehört zu einem anderen Kunden"),
        "{issues:?}"
    );
}

#[test]
fn delete_only_drafts() {
    let t = core();
    let o = t
        .core
        .offers()
        .create_draft(customer(&t), d(2026, 12, 2))
        .unwrap();
    t.core.offers().delete_draft(o.id).unwrap();
    assert!(matches!(
        t.core.offers().get(o.id),
        Err(CoreError::NotFound)
    ));
}

#[test]
fn stale_offer_save_is_rejected() {
    let t = core();
    let o = t
        .core
        .offers()
        .create_draft(customer(&t), d(2026, 12, 2))
        .unwrap();
    let mut first = input_of(&o, vec![item("Neu", dec!(1), dec!(10))]);
    first.expected_updated_at = Some(o.updated_at);
    t.core.offers().update_draft(o.id, first).unwrap();
    let mut stale = input_of(&o, vec![item("Alt", dec!(1), dec!(10))]);
    stale.expected_updated_at = Some(o.updated_at);
    assert_eq!(
        messages(t.core.offers().update_draft(o.id, stale).unwrap_err()),
        [(
            "updatedAt".to_string(),
            "Das Angebot wurde inzwischen geändert – bitte neu laden".to_string()
        )]
    );
}

#[test]
fn offer_of_deleted_customer_still_loads() {
    let t = core();
    let c = customer(&t);
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    t.core.customers().delete(c).unwrap();
    assert_eq!(
        t.core.offers().get(o.id).unwrap().customer_name,
        "ACME GmbH"
    );
}

#[test]
fn settings_number_ranges_validated() {
    let t = core();
    let mut s = t.core.settings().get().unwrap();
    s.offer_number_format = "AN-".into();
    assert_eq!(
        messages(t.core.settings().save(s).unwrap_err())[0].0,
        "offerNumberFormat"
    );
    let mut s = t.core.settings().get().unwrap();
    s.confirmation_number_format = "AB".into();
    assert_eq!(
        messages(t.core.settings().save(s).unwrap_err())[0].0,
        "confirmationNumberFormat"
    );
    let mut s = t.core.settings().get().unwrap();
    s.offer_valid_days = 0;
    assert_eq!(
        messages(t.core.settings().save(s).unwrap_err()),
        [(
            "offerValidDays".to_string(),
            "Zwischen 1 und 365 Tagen".to_string()
        )]
    );
}

#[test]
fn old_settings_get_offer_defaults() {
    let s: billings_core::model::settings::Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(s.offer_number_format, "AN-{YYYY}-{NNNN}");
    assert_eq!(s.confirmation_number_format, "AB-{YYYY}-{NNNN}");
    assert_eq!(
        (
            s.next_offer_number,
            s.next_confirmation_number,
            s.offer_valid_days
        ),
        (1, 1, 30)
    );
    assert!(s.confirmation_intro_text.contains("{Nummer}"));
}
