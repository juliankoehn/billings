mod common;

use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::offer::{Offer, OfferState, OfferStatus};
use billings_core::model::project::{Project, ProjectInput};
use billings_core::model::recurring::{PeriodMode, RecurringInput};
use common::offer_setup::{accepted_offer, item, messages, offer_input, open_offer};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn setup() -> (TestCore, Offer, Uuid) {
    let t = issuable_core();
    let o = open_offer(
        &t,
        vec![item("Basis", dec!(1), dec!(500), dec!(19))],
        vec![],
    );
    let other = t
        .core
        .customers()
        .create(customer_input("Neu GmbH"))
        .unwrap()
        .id;
    (t, o, other)
}

fn moved_to(t: &TestCore, offer: &Offer, customer_id: Uuid, move_offers: bool) -> ProjectInput {
    let p: Project = t.core.projects().get(offer.project_id.unwrap()).unwrap();
    ProjectInput {
        customer_id,
        name: p.name,
        move_offers,
        ..Default::default()
    }
}

fn update(
    t: &TestCore,
    offer: &Offer,
    input: ProjectInput,
) -> Result<Project, billings_core::error::CoreError> {
    t.core.projects().update(offer.project_id.unwrap(), input)
}

#[test]
fn offers_block_the_move_unless_requested() {
    let (t, o, other) = setup();
    let err = update(&t, &o, moved_to(&t, &o, other, false)).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "customerId".to_string(),
            "Projekt hat Angebote – Kunde kann nicht mehr geändert werden".to_string()
        )]
    );
}

#[test]
fn move_takes_open_offers_along() {
    let (t, o, other) = setup();
    let p = update(&t, &o, moved_to(&t, &o, other, true)).unwrap();
    assert_eq!(p.customer_id, other);
    let moved = t.core.offers().get(o.id).unwrap();
    assert_eq!(moved.customer_id, other);
    assert_eq!(moved.customer_name, "Neu GmbH");
    assert_eq!(moved.project_id, o.project_id);
    assert_eq!(moved.number, o.number);
    assert_eq!(moved.status, OfferStatus::Open);
    assert_eq!(moved.totals.net_total, dec!(500));
    assert_ne!(moved.updated_at, o.updated_at);
}

#[test]
fn move_clears_attention_of_moved_offers() {
    let (t, o, other) = setup();
    let max = t
        .core
        .customers()
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Max".into(),
            last_name: "Muster".into(),
            company_id: Some(o.customer_id),
            ..Default::default()
        })
        .unwrap()
        .id;
    let mut input = offer_input(
        &o,
        vec![item("Basis", dec!(1), dec!(500), dec!(19))],
        vec![],
    );
    input.attention_id = Some(max);
    t.core.offers().update_draft(o.id, input).unwrap();
    update(&t, &o, moved_to(&t, &o, other, true)).unwrap();
    assert_eq!(t.core.offers().get(o.id).unwrap().attention_id, None);
}

#[test]
fn accepted_offer_blocks_the_move() {
    let t = issuable_core();
    let o = accepted_offer(
        &t,
        vec![item("Basis", dec!(1), dec!(500), dec!(19))],
        vec![],
    );
    let other = t
        .core
        .customers()
        .create(customer_input("Neu GmbH"))
        .unwrap()
        .id;
    let err = update(&t, &o, moved_to(&t, &o, other, true)).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "customerId".to_string(),
            "Projekt hat angenommene Angebote – Kunde kann nicht mehr geändert werden".to_string()
        )]
    );
    assert_eq!(
        t.core.offers().get(o.id).unwrap().customer_id,
        o.customer_id
    );
}

#[test]
fn draft_invoice_blocks_the_move() {
    let (t, o, other) = setup();
    draft_with(
        &t,
        o.customer_id,
        o.project_id,
        vec![line("A", dec!(1), dec!(10), dec!(19))],
    );
    let err = update(&t, &o, moved_to(&t, &o, other, true)).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "customerId".to_string(),
            "Projekt hat Rechnungen – Kunde kann nicht mehr geändert werden".to_string()
        )]
    );
}

#[test]
fn recurring_invoice_blocks_the_move() {
    let (t, o, other) = setup();
    t.core
        .recurring()
        .create(RecurringInput {
            name: "Wartung".into(),
            customer_id: o.customer_id,
            attention_id: None,
            project_id: o.project_id,
            lines: vec![line("Wartung", dec!(1), dec!(100), dec!(19))],
            intro_text: String::new(),
            closing_text: String::new(),
            payment_days: 14,
            payment_method_ids: Vec::new(),
            buyer_reference: String::new(),
            order_reference: String::new(),
            interval_months: 1,
            day: Some(1),
            next_date: d(2027, 1, 1),
            end_date: None,
            active: true,
            period_mode: PeriodMode::Previous,
        })
        .unwrap();
    let err = update(&t, &o, moved_to(&t, &o, other, true)).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "customerId".to_string(),
            "Projekt hat wiederkehrende Rechnungen – Kunde kann nicht mehr geändert werden"
                .to_string()
        )]
    );
}

#[test]
fn move_takes_expired_offers_along() {
    let (t, o, other) = setup();
    // „Abgelaufen“ ist kein eigener Status: offen, aber nicht mehr gültig.
    let mut past = offer_input(
        &o,
        vec![item("Basis", dec!(1), dec!(500), dec!(19))],
        vec![],
    );
    past.offer_date = d(2020, 1, 1);
    past.valid_until = d(2020, 1, 31);
    t.core.offers().update_draft(o.id, past).unwrap();
    assert_eq!(
        t.core.offers().get(o.id).unwrap().state,
        OfferState::Expired
    );
    update(&t, &o, moved_to(&t, &o, other, true)).unwrap();
    let moved = t.core.offers().get(o.id).unwrap();
    assert_eq!(moved.customer_id, other);
    assert_eq!(moved.state, OfferState::Expired);
}
