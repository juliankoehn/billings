mod common;

use billings_core::model::invoice::InvoiceStatus;
use billings_core::model::invoice::{DraftInput, Invoice, LineInput};
use billings_core::model::offer::{
    BillingMode, Offer, OfferInput, OfferLineInput, OfferLineKind, OfferState,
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

/// Rechnungsentwurf über Teilmengen (Index der Angebotsposition, Menge).
fn positions_invoice(t: &TestCore, o: &Offer, picks: &[(usize, Decimal)]) -> Invoice {
    let draft = t
        .core
        .invoices()
        .create_draft(o.customer_id, d(2026, 12, 5))
        .unwrap();
    let lines = picks
        .iter()
        .map(|(i, qty)| {
            let l = &o.lines[*i];
            LineInput {
                article_id: None,
                title: l.title.clone(),
                description: String::new(),
                quantity: *qty,
                unit_code: l.unit_code.clone(),
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                time_entry_ids: Vec::new(),
                offer_line_id: Some(l.id),
            }
        })
        .collect();
    let inv = t
        .core
        .invoices()
        .update_draft(draft.id, draft_input(&draft, lines))
        .unwrap();
    let conn = rusqlite::Connection::open(t.dir.path().join("billings.sqlite3")).unwrap();
    conn.execute(
        "UPDATE invoices SET offer_id = ?2 WHERE id = ?1",
        [inv.id.to_string(), o.id.to_string()],
    )
    .unwrap();
    conn.execute(
        "UPDATE offers SET billing_mode = 'positions' WHERE id = ?1",
        [o.id.to_string()],
    )
    .unwrap();
    inv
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
