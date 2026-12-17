use super::*;
use billings_core::error::CoreError;
use billings_core::model::offer::{
    Offer, OfferInput, OfferLineInput, OfferLineKind, PaymentPlanItem,
};
use billings_core::model::project::ProjectInput;
use rust_decimal::Decimal;

pub fn item(title: &str, qty: Decimal, price: Decimal, rate: Decimal) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: rate,
        optional: false,
    }
}

pub fn plan(items: &[(&str, Decimal)]) -> Vec<PaymentPlanItem> {
    items
        .iter()
        .map(|(label, percent)| PaymentPlanItem {
            label: (*label).into(),
            percent: *percent,
        })
        .collect()
}

pub fn offer_input(
    o: &Offer,
    lines: Vec<OfferLineInput>,
    plan: Vec<PaymentPlanItem>,
) -> OfferInput {
    OfferInput {
        customer_id: o.customer_id,
        project_id: o.project_id,
        offer_date: o.offer_date,
        valid_until: o.valid_until,
        title: String::new(),
        intro_text: String::new(),
        closing_text: String::new(),
        lines,
        payment_plan: plan,
        expected_updated_at: None,
        attention_id: o.attention_id,
        custom: None,
    }
}

/// Offenes Angebot (abgeschlossen, nicht angenommen) für ACME mit Projekt.
pub fn open_offer(t: &TestCore, lines: Vec<OfferLineInput>, plan: Vec<PaymentPlanItem>) -> Offer {
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let p = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: c,
            name: "Relaunch".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    let mut input = offer_input(&o, lines, plan);
    input.project_id = Some(p);
    t.core.offers().update_draft(o.id, input).unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap()
}

pub fn accepted_offer(
    t: &TestCore,
    lines: Vec<OfferLineInput>,
    plan: Vec<PaymentPlanItem>,
) -> Offer {
    let o = open_offer(t, lines, plan);
    t.core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap()
}

pub fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}
