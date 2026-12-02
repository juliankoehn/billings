mod common;

use billings_core::model::invoice::{DraftInput, Invoice, LineInput};
use billings_core::model::offer::{Offer, OfferInput, OfferLineInput, OfferLineKind};
use billings_core::model::project::ProjectInput;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn item(title: &str, qty: Decimal, unit: &str, price: Decimal, optional: bool) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: unit.into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

/// Angenommenes Angebot: Konzept 10 h à 100 €, Lizenz 1 Stk à 500 €.
fn accepted_offer(t: &TestCore) -> Offer {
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
    t.core
        .offers()
        .update_draft(
            o.id,
            OfferInput {
                customer_id: c,
                project_id: Some(p),
                offer_date: o.offer_date,
                valid_until: o.valid_until,
                title: String::new(),
                intro_text: String::new(),
                closing_text: String::new(),
                lines: vec![
                    item("Konzept", dec!(10), "HUR", dec!(100), false),
                    item("Lizenz", dec!(1), "C62", dec!(500), false),
                ],
                expected_updated_at: None,
            },
        )
        .unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap()
}

fn draft_input(inv: &Invoice, lines: Vec<LineInput>) -> DraftInput {
    DraftInput {
        customer_id: inv.customer_id,
        invoice_date: inv.invoice_date,
        service_time: inv.service_time.clone(),
        payment_days: inv.payment_days,
        buyer_reference: inv.buyer_reference.clone(),
        order_reference: inv.order_reference.clone(),
        intro_text: inv.intro_text.clone(),
        closing_text: inv.closing_text.clone(),
        lines,
        payment_method_ids: inv.payment_method_ids.clone(),
        project_id: inv.project_id,
        time_report: false,
        expected_updated_at: None,
    }
}

fn as_input(inv: &Invoice) -> Vec<LineInput> {
    inv.lines
        .iter()
        .map(|l| LineInput {
            article_id: l.article_id,
            title: l.title.clone(),
            description: l.description.clone(),
            quantity: l.quantity,
            unit_code: l.unit_code.clone(),
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
            time_entry_ids: Vec::new(),
            offer_line_id: l.offer_line_id,
        })
        .collect()
}

#[test]
fn full_invoice_lines_reference_offer_lines() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    let ids: Vec<_> = inv.lines.iter().map(|l| l.offer_line_id).collect();
    assert_eq!(ids, [Some(o.lines[0].id), Some(o.lines[1].id)]);
}

#[test]
fn offer_line_ids_survive_draft_edit() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    let mut lines = as_input(&inv);
    lines[0].quantity = dec!(4);
    lines.push(LineInput {
        article_id: None,
        title: "Zusatz".into(),
        description: String::new(),
        quantity: dec!(1),
        unit_code: "C62".into(),
        unit_price: dec!(50),
        tax_rate: dec!(19),
        time_entry_ids: Vec::new(),
        offer_line_id: None,
    });
    let saved = t
        .core
        .invoices()
        .update_draft(inv.id, draft_input(&inv, lines))
        .unwrap();
    assert_eq!(saved.lines[0].offer_line_id, Some(o.lines[0].id));
    assert_eq!(saved.lines[0].quantity, dec!(4));
    assert_eq!(saved.lines[2].offer_line_id, None);
}

#[test]
fn issued_snapshot_keeps_offer_line_id() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    let snap = issued.snapshot.unwrap();
    assert_eq!(snap.lines[0].offer_line_id, Some(o.lines[0].id));
    let cancel = t.core.invoices().cancel(inv.id, d(2026, 12, 6)).unwrap();
    assert!(cancel.lines.iter().all(|l| l.offer_line_id.is_none()));
}
