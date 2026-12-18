mod common;

use billings_core::error::CoreError;
use billings_core::model::invoice::InvoiceStatus;
use billings_core::model::offer::{Offer, OfferInput, OfferLineInput, OfferLineKind};
use billings_core::model::project::{ProjectInput, ProjectStatus};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn item(title: &str, price: Decimal, optional: bool) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: dec!(1),
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

fn input(o: &Offer, project_id: Option<Uuid>, lines: Vec<OfferLineInput>) -> OfferInput {
    OfferInput {
        customer_id: o.customer_id,
        project_id,
        offer_date: o.offer_date,
        valid_until: o.valid_until,
        title: String::new(),
        intro_text: String::new(),
        closing_text: String::new(),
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

fn setup(t: &TestCore) -> (Uuid, Uuid) {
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
    (c, p)
}

fn offer(t: &TestCore, c: Uuid, p: Option<Uuid>, lines: Vec<OfferLineInput>) -> Offer {
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .update_draft(o.id, input(&o, p, lines))
        .unwrap()
}

#[test]
fn project_with_offer_cannot_be_deleted() {
    let t = core();
    let (c, p) = setup(&t);
    offer(&t, c, Some(p), vec![item("A", dec!(100), false)]);
    assert_eq!(
        messages(t.core.projects().delete(p).unwrap_err()),
        [(
            "id".to_string(),
            "Projekt hat Angebote – stattdessen abschließen".to_string()
        )]
    );
}

#[test]
fn project_customer_change_blocked_with_offers() {
    let t = core();
    let (c, p) = setup(&t);
    let other = t
        .core
        .customers()
        .create(customer_input("Andere"))
        .unwrap()
        .id;
    offer(&t, c, Some(p), vec![item("A", dec!(100), false)]);
    let err = t
        .core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: other,
                name: "Relaunch".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(messages(err)[0].0, "customerId");
}

#[test]
fn concurrent_create_invoice_makes_one_draft() {
    for _ in 0..10 {
        let t = issuable_core();
        let (c, _) = setup(&t);
        let o = offer(&t, c, None, vec![item("A", dec!(100), false)]);
        t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
        t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 2))
            .unwrap();
        let results: Vec<bool> = std::thread::scope(|s| {
            let a = s.spawn(|| t.core.offers().create_invoice(o.id, d(2026, 12, 3)).is_ok());
            let b = s.spawn(|| t.core.offers().create_invoice(o.id, d(2026, 12, 3)).is_ok());
            vec![a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|ok| **ok).count(), 1, "{results:?}");
        let drafts = t.core.invoices().list(Some(InvoiceStatus::Draft)).unwrap();
        assert_eq!(drafts.len(), 1, "no second or orphan draft");
    }
}

#[test]
fn accepted_offer_pdf_shows_offered_totals() {
    let t = issuable_core();
    let (c, _) = setup(&t);
    let o = offer(
        &t,
        c,
        None,
        vec![
            item("Basis", dec!(1000), false),
            item("Extra", dec!(200), true),
        ],
    );
    let o = t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .accept(o.id, vec![o.lines[1].id], d(2026, 12, 2))
        .unwrap();
    let pdf = t.core.offers().preview_pdf(o.id).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("Nettobetrag 1.000,00"), "{text}");
    assert!(text.contains("(200,00)"), "{text}");
}

#[test]
fn offer_with_closed_project_still_saves() {
    let t = core();
    let (c, p) = setup(&t);
    let o = offer(&t, c, Some(p), vec![item("A", dec!(100), false)]);
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: c,
                name: "Relaunch".into(),
                status: ProjectStatus::Closed,
                ..Default::default()
            },
        )
        .unwrap();
    let saved = t
        .core
        .offers()
        .update_draft(o.id, input(&o, Some(p), vec![item("B", dec!(50), false)]))
        .unwrap();
    assert_eq!(saved.project_id, Some(p));
}

#[test]
fn finalize_requires_priced_and_titled_items() {
    let t = core();
    let (c, _) = setup(&t);
    let zero = offer(&t, c, None, vec![item("Gratis", dec!(0), false)]);
    assert_eq!(
        messages(
            t.core
                .offers()
                .finalize(zero.id, d(2026, 12, 2))
                .unwrap_err()
        )[0]
        .1,
        "Das Angebot braucht mindestens eine Position mit Preis"
    );
    let untitled = offer(
        &t,
        c,
        None,
        vec![item("A", dec!(100), false), item("  ", dec!(10), false)],
    );
    assert_eq!(
        messages(
            t.core
                .offers()
                .finalize(untitled.id, d(2026, 12, 2))
                .unwrap_err()
        ),
        [("lines.1.title".to_string(), "Bezeichnung fehlt".to_string())]
    );
}
