mod common;

use billings_core::error::CoreError;

use billings_core::model::invoice::InvoiceStatus;
use billings_core::model::invoice::{DraftInput, Invoice, LineInput};
use billings_core::model::offer::{
    BillingMode, Offer, OfferInput, OfferLineInput, OfferLineKind, OfferState, PositionQuantity,
};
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
                payment_plan: Vec::new(),
                expected_updated_at: None,
                attention_id: None,
                custom: None,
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
        attention_id: None,
        custom: None,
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
            quantity_locked: false,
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
        quantity_locked: false,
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

/// Rechnungsentwurf über Teilmengen (Index der Angebotsposition, Menge).
fn positions_invoice(t: &TestCore, o: &Offer, picks: &[(usize, Decimal)]) -> Invoice {
    t.core
        .offers()
        .bill_positions(o.id, quantities(o, picks), d(2026, 12, 5))
        .unwrap()
}

fn quantities(o: &Offer, picks: &[(usize, Decimal)]) -> Vec<PositionQuantity> {
    picks
        .iter()
        .map(|(i, qty)| PositionQuantity {
            offer_line_id: o.lines[*i].id,
            quantity: *qty,
        })
        .collect()
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

fn reload(t: &TestCore, o: &Offer) -> Offer {
    t.core.offers().get(o.id).unwrap()
}

#[test]
fn billing_shows_offered_billed_open() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    positions_invoice(&t, &o, &[(0, dec!(4))]);
    let o = reload(&t, &o);
    assert_eq!(o.billing.len(), 2);
    let a = &o.billing[0];
    assert_eq!(
        (a.offered, a.billed, a.open, a.over),
        (dec!(10), dec!(4), dec!(6), false)
    );
    assert_eq!(a.title, "Konzept");
    assert_eq!(a.unit_code, "HUR");
    let b = &o.billing[1];
    assert_eq!((b.billed, b.open), (dec!(0), dec!(1)));
    assert_eq!(o.state, OfferState::PartiallyBilled);
    assert_eq!(o.billing_mode, Some(BillingMode::Positions));
    assert_eq!(o.invoices.len(), 1);
    assert_eq!(o.invoices[0].status, InvoiceStatus::Draft);
    assert_eq!(o.invoices[0].net_total, dec!(400));
}

#[test]
fn draft_reserves_until_deleted() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = positions_invoice(&t, &o, &[(0, dec!(4))]);
    assert_eq!(reload(&t, &o).billing[0].billed, dec!(4));
    t.core.invoices().delete_draft(inv.id).unwrap();
    let o = reload(&t, &o);
    assert_eq!(o.billing[0].billed, dec!(0));
    assert_eq!(o.state, OfferState::Accepted);
    assert_eq!(o.billing_mode, None);
}

#[test]
fn cancelled_positions_invoice_frees_quantities() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = positions_invoice(&t, &o, &[(0, dec!(4))]);
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().cancel(inv.id, d(2026, 12, 6)).unwrap();
    let o = reload(&t, &o);
    assert_eq!(o.billing[0].billed, dec!(0));
    assert_eq!(o.state, OfferState::Accepted);
    assert_eq!(o.invoices.len(), 1);
    assert_eq!(o.invoices[0].status, InvoiceStatus::Cancelled);
    assert!(o.invoices[0].number.is_some());
}

#[test]
fn over_billing_is_flagged() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = positions_invoice(&t, &o, &[(0, dec!(10.5)), (1, dec!(1))]);
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    let o = reload(&t, &o);
    assert_eq!(o.billing[0].open, dec!(-0.5));
    assert!(o.billing[0].over);
    assert!(!o.billing[1].over);
    assert_eq!(o.state, OfferState::Billed);
}

#[test]
fn fully_billed_with_draft_stays_partial() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let first = positions_invoice(&t, &o, &[(0, dec!(10))]);
    t.core.invoices().issue(first.id, d(2026, 12, 5)).unwrap();
    positions_invoice(&t, &o, &[(1, dec!(1))]);
    assert_eq!(reload(&t, &o).state, OfferState::PartiallyBilled);
}

#[test]
fn bill_positions_creates_draft_with_quantities() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = positions_invoice(&t, &o, &[(0, dec!(4))]);
    assert_eq!(inv.status, InvoiceStatus::Draft);
    assert_eq!(inv.offer_id, Some(o.id));
    assert_eq!(inv.project_id, o.project_id);
    assert_eq!(inv.lines.len(), 1);
    assert_eq!(inv.lines[0].title, "Konzept");
    assert_eq!(inv.lines[0].quantity, dec!(4));
    assert_eq!(inv.lines[0].offer_line_id, Some(o.lines[0].id));
    assert_eq!(reload(&t, &o).billing_mode, Some(BillingMode::Positions));
}

#[test]
fn second_partial_invoice_bills_the_rest() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    positions_invoice(&t, &o, &[(0, dec!(4))]);
    let second = positions_invoice(&t, &o, &[(1, dec!(1)), (0, dec!(6))]);
    let titles: Vec<&str> = second.lines.iter().map(|l| l.title.as_str()).collect();
    assert_eq!(titles, ["Konzept", "Lizenz"], "offer order");
    assert!(reload(&t, &o).billing.iter().all(|b| b.open == dec!(0)));
}

#[test]
fn modes_do_not_mix() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let full = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    let err = t
        .core
        .offers()
        .bill_positions(o.id, quantities(&o, &[(0, dec!(1))]), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Das Angebot wird bereits als Ganzes abgerechnet"
    );
    t.core.invoices().issue(full.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().cancel(full.id, d(2026, 12, 6)).unwrap();
    positions_invoice(&t, &o, &[(0, dec!(1))]);

    let other = accepted_offer(&t);
    positions_invoice(&t, &other, &[(0, dec!(1))]);
    let err = t
        .core
        .offers()
        .create_invoice(other.id, d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Zu diesem Angebot gibt es bereits eine Rechnung"
    );
}

#[test]
fn concurrent_full_and_positions_make_one_mode() {
    for _ in 0..10 {
        let t = issuable_core();
        let o = accepted_offer(&t);
        let results: Vec<bool> = std::thread::scope(|s| {
            let a = s.spawn(|| t.core.offers().create_invoice(o.id, d(2026, 12, 5)).is_ok());
            let b = s.spawn(|| {
                t.core
                    .offers()
                    .bill_positions(o.id, quantities(&o, &[(0, dec!(1))]), d(2026, 12, 5))
                    .is_ok()
            });
            vec![a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|ok| **ok).count(), 1, "{results:?}");
        let drafts = t.core.invoices().list(Some(InvoiceStatus::Draft)).unwrap();
        assert_eq!(drafts.len(), 1);
    }
}

#[test]
fn unchosen_optional_line_is_not_billable() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("Beta AG"))
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .update_draft(
            o.id,
            OfferInput {
                customer_id: c,
                project_id: None,
                offer_date: o.offer_date,
                valid_until: o.valid_until,
                title: String::new(),
                intro_text: String::new(),
                closing_text: String::new(),
                lines: vec![
                    item("Basis", dec!(1), "C62", dec!(1000), false),
                    item("Extra", dec!(1), "C62", dec!(200), true),
                ],
                payment_plan: Vec::new(),
                expected_updated_at: None,
                attention_id: None,
                custom: None,
            },
        )
        .unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let o = t
        .core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap();
    assert_eq!(o.billing.len(), 1);
    let err = t
        .core
        .offers()
        .bill_positions(o.id, quantities(&o, &[(1, dec!(1))]), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "quantities.0".to_string(),
            "Position gehört nicht zum Angebot".to_string()
        )]
    );
}

#[test]
fn bill_positions_validates_input() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let bill = |picks: &[(usize, Decimal)]| {
        messages(
            t.core
                .offers()
                .bill_positions(o.id, quantities(&o, picks), d(2026, 12, 5))
                .unwrap_err(),
        )
    };
    assert_eq!(
        bill(&[(0, dec!(1)), (1, dec!(-1))]),
        [(
            "quantities.1".to_string(),
            "Menge muss größer als 0 sein".to_string()
        )]
    );
    assert_eq!(
        bill(&[(0, dec!(0))]),
        [(
            "quantities".to_string(),
            "Mindestens eine Position mit Menge angeben".to_string()
        )]
    );
    let c = t
        .core
        .customers()
        .create(customer_input("Gamma"))
        .unwrap()
        .id;
    let draft = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    let err = t
        .core
        .offers()
        .bill_positions(draft.id, Vec::new(), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "status".to_string(),
            "Nur angenommene Angebote können abgerechnet werden".to_string()
        )]
    );
    assert!(
        t.core
            .invoices()
            .list(Some(InvoiceStatus::Draft))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn over_quantity_is_allowed() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    positions_invoice(&t, &o, &[(0, dec!(12))]);
    let o = reload(&t, &o);
    assert!(o.billing[0].over);
    assert_eq!(o.billing[0].open, dec!(-2));
}

#[test]
fn duplicated_positions_invoice_stays_linked() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let first = positions_invoice(&t, &o, &[(0, dec!(10))]);
    t.core.invoices().issue(first.id, d(2026, 12, 5)).unwrap();
    let copy = t
        .core
        .invoices()
        .duplicate(first.id, d(2027, 1, 5))
        .unwrap();
    assert_eq!(copy.offer_id, Some(o.id));
    assert_eq!(copy.lines[0].offer_line_id, Some(o.lines[0].id));
    assert_eq!(reload(&t, &o).billing[0].billed, dec!(20));
}

#[test]
fn duplicate_after_cancellation_is_billed_again() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let first = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    t.core.invoices().issue(first.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().cancel(first.id, d(2026, 12, 6)).unwrap();
    let copy = t
        .core
        .invoices()
        .duplicate(first.id, d(2026, 12, 6))
        .unwrap();
    assert_eq!(copy.offer_id, Some(o.id));
    let o = reload(&t, &o);
    assert_eq!(o.state, OfferState::InBilling);
    assert_eq!(o.billing[0].billed, dec!(10));
}

#[test]
fn duplicated_full_invoice_is_unlinked_while_original_counts() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let first = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    t.core.invoices().issue(first.id, d(2026, 12, 5)).unwrap();
    let copy = t
        .core
        .invoices()
        .duplicate(first.id, d(2027, 1, 5))
        .unwrap();
    assert_eq!(copy.offer_id, None);
    assert!(copy.lines.iter().all(|l| l.offer_line_id.is_none()));
    assert_eq!(reload(&t, &o).billing[0].billed, dec!(10));
}
