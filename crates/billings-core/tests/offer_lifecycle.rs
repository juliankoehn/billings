mod common;

use billings_core::error::CoreError;
use billings_core::model::offer::{
    Offer, OfferInput, OfferLineInput, OfferLineKind, OfferState, OfferStatus,
};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn item(title: &str, qty: Decimal, price: Decimal, optional: bool) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

fn input_of(o: &Offer, lines: Vec<OfferLineInput>) -> OfferInput {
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

const TODAY: (i32, u32, u32) = (2026, 12, 2);

fn today() -> chrono::NaiveDate {
    d(TODAY.0, TODAY.1, TODAY.2)
}

fn offer(t: &TestCore, lines: Vec<OfferLineInput>) -> Offer {
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, today()).unwrap();
    t.core
        .offers()
        .update_draft(o.id, input_of(&o, lines))
        .unwrap()
}

fn year() -> String {
    today().format("%Y").to_string()
}

#[test]
fn finalize_assigns_numbers() {
    let t = core();
    let a = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let b = offer(&t, vec![item("B", dec!(1), dec!(100), false)]);
    let a = t.core.offers().finalize(a.id, today()).unwrap();
    let b = t.core.offers().finalize(b.id, today()).unwrap();
    assert_eq!(
        a.number.as_deref(),
        Some(format!("AN-{}-0001", year()).as_str())
    );
    assert_eq!(
        b.number.as_deref(),
        Some(format!("AN-{}-0002", year()).as_str())
    );
    assert_eq!(a.status, OfferStatus::Open);
    assert_eq!(t.core.settings().get().unwrap().next_offer_number, 3);
}

#[test]
fn finalize_needs_a_priced_item() {
    let t = core();
    let o = offer(&t, vec![item("Nur optional", dec!(1), dec!(100), true)]);
    assert_eq!(
        messages(t.core.offers().finalize(o.id, today()).unwrap_err()),
        [(
            "lines".to_string(),
            "Das Angebot braucht mindestens eine Position mit Preis".to_string()
        )]
    );
}

#[test]
fn open_offer_stays_editable_and_keeps_number() {
    let t = core();
    let o = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    let edited = t
        .core
        .offers()
        .update_draft(
            o.id,
            input_of(&o, vec![item("A", dec!(2), dec!(100), false)]),
        )
        .unwrap();
    assert_eq!(edited.number, o.number);
    assert_eq!(edited.totals.net_total, dec!(200));
}

#[test]
fn accept_with_optional_selection() {
    let t = core();
    let o = offer(
        &t,
        vec![
            item("Basis", dec!(1), dec!(1000), false),
            item("Option A", dec!(1), dec!(200), true),
            item("Option B", dec!(1), dec!(300), true),
        ],
    );
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    let chosen = o.lines[1].id;
    let accepted = t.core.offers().accept(o.id, vec![chosen], today()).unwrap();
    assert_eq!(accepted.status, OfferStatus::Accepted);
    assert_eq!(accepted.state, OfferState::Accepted);
    assert_eq!(accepted.totals.net_total, dec!(1200));
    assert!(accepted.lines[1].accepted);
    assert!(!accepted.lines[2].accepted);
    assert!(accepted.accepted_at.is_some());
}

#[test]
fn accepted_offer_is_frozen() {
    let t = core();
    let o = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    let o = t.core.offers().accept(o.id, vec![], today()).unwrap();
    let err = t
        .core
        .offers()
        .update_draft(o.id, input_of(&o, vec![item("B", dec!(9), dec!(9), false)]))
        .unwrap_err();
    assert_eq!(messages(err)[0].0, "status");
    let mut renamed = customer_input("Neuer Name GmbH");
    renamed.customer_number = t
        .core
        .customers()
        .get(o.customer_id)
        .unwrap()
        .customer_number;
    t.core.customers().update(o.customer_id, renamed).unwrap();
    let again = t.core.offers().get(o.id).unwrap();
    assert_eq!(again.customer_name, "ACME GmbH");
    assert_eq!(again.lines[0].title, "A");
}

#[test]
fn expired_is_derived() {
    let t = core();
    let o = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    let list = |day| t.core.offers().list(None, None, None, day).unwrap()[0].state;
    assert_eq!(list(o.valid_until), OfferState::Open);
    assert_eq!(
        list(o.valid_until + chrono::Days::new(1)),
        OfferState::Expired
    );
}

#[test]
fn reject_and_reopen() {
    let t = core();
    let o = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    assert_eq!(
        t.core.offers().reject(o.id).unwrap().status,
        OfferStatus::Rejected
    );
    assert_eq!(
        t.core.offers().reopen(o.id).unwrap().status,
        OfferStatus::Open
    );
    t.core.offers().accept(o.id, vec![], today()).unwrap();
    let back = t.core.offers().reopen(o.id).unwrap();
    assert_eq!(back.status, OfferStatus::Open);
    assert!(back.accepted_at.is_none());
}

#[test]
fn duplicate_starts_fresh_draft() {
    let t = core();
    let o = offer(
        &t,
        vec![
            item("A", dec!(1), dec!(100), false),
            item("Opt", dec!(1), dec!(50), true),
        ],
    );
    let o = t.core.offers().finalize(o.id, today()).unwrap();
    t.core
        .offers()
        .accept(o.id, vec![o.lines[1].id], today())
        .unwrap();
    let dup = t.core.offers().duplicate(o.id, d(2026, 12, 10)).unwrap();
    assert_eq!(dup.status, OfferStatus::Draft);
    assert_eq!(dup.number, None);
    assert_eq!(dup.offer_date, d(2026, 12, 10));
    assert_eq!(dup.lines.len(), 2);
    assert!(!dup.lines[1].accepted);
    assert_eq!(dup.totals.net_total, dec!(100));
}

#[test]
fn list_filters_state_customer_project() {
    let t = core();
    let a = offer(&t, vec![item("A", dec!(1), dec!(100), false)]);
    let b = offer(&t, vec![item("B", dec!(1), dec!(200), false)]);
    t.core.offers().finalize(b.id, today()).unwrap();
    let all = t.core.offers().list(None, None, None, today()).unwrap();
    assert_eq!(all.len(), 2);
    let drafts = t
        .core
        .offers()
        .list(Some(OfferState::Draft), None, None, today())
        .unwrap();
    assert_eq!(drafts.iter().map(|o| o.id).collect::<Vec<Uuid>>(), [a.id]);
    let mine = t
        .core
        .offers()
        .list(None, Some(b.customer_id), None, today())
        .unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].net_total, dec!(200));
}
