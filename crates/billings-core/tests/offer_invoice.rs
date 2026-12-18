mod common;

use billings_core::error::CoreError;
use billings_core::model::invoice::InvoiceStatus;
use billings_core::model::offer::{Offer, OfferInput, OfferLineInput, OfferLineKind, OfferState};
use billings_core::model::project::ProjectInput;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn line(
    kind: OfferLineKind,
    title: &str,
    qty: Decimal,
    price: Decimal,
    optional: bool,
) -> OfferLineInput {
    OfferLineInput {
        kind,
        article_id: None,
        title: title.into(),
        description: "Beschreibung".into(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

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
    let o = t
        .core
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
                    line(OfferLineKind::Heading, "Phase 1", dec!(0), dec!(0), false),
                    line(OfferLineKind::Item, "Konzept", dec!(10), dec!(100), false),
                    line(OfferLineKind::Item, "Extra", dec!(1), dec!(500), true),
                    line(
                        OfferLineKind::Item,
                        "Nicht gewählt",
                        dec!(1),
                        dec!(900),
                        true,
                    ),
                    line(OfferLineKind::Text, "Hinweis", dec!(0), dec!(0), false),
                ],
                payment_plan: Vec::new(),
                expected_updated_at: None,
                attention_id: None,
                custom: None,
            },
        )
        .unwrap();
    let o = t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let extra = o.lines[2].id;
    t.core
        .offers()
        .accept(o.id, vec![extra], d(2026, 12, 3))
        .unwrap()
}

fn state(t: &TestCore, o: &Offer) -> OfferState {
    t.core.offers().get(o.id).unwrap().state
}

#[test]
fn create_invoice_copies_ordered_items() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    assert_eq!(inv.status, InvoiceStatus::Draft);
    assert_eq!(inv.customer_id, o.customer_id);
    assert_eq!(inv.project_id, o.project_id);
    assert_eq!(inv.offer_id, Some(o.id));
    let titles: Vec<&str> = inv.lines.iter().map(|l| l.title.as_str()).collect();
    assert_eq!(titles, ["Konzept", "Extra"]);
    assert_eq!(inv.totals.net_total, dec!(1500));
    assert_eq!(inv.totals.net_total, o.totals.net_total);
}

#[test]
fn state_follows_invoice() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    assert_eq!(state(&t, &o), OfferState::InBilling);
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    assert_eq!(state(&t, &o), OfferState::Billed);
    assert_eq!(t.core.offers().get(o.id).unwrap().invoice_ids, vec![inv.id]);
}

#[test]
fn cancelled_invoice_reopens_offer() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().cancel(inv.id, d(2026, 12, 6)).unwrap();
    assert_eq!(state(&t, &o), OfferState::Accepted);
    let again = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    assert_eq!(again.offer_id, Some(o.id));
}

#[test]
fn second_invoice_blocked() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    t.core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    match t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap_err()
    {
        CoreError::Validation(i) => assert_eq!(
            (i[0].field.as_str(), i[0].message.as_str()),
            ("status", "Zu diesem Angebot gibt es bereits eine Rechnung")
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_accepted_offers_can_be_billed() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let draft = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    assert!(
        t.core
            .offers()
            .create_invoice(draft.id, d(2026, 12, 2))
            .is_err()
    );
}

#[test]
fn offers_never_count_as_invoices() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    assert!(t.core.invoices().list(None).unwrap().is_empty());
    let pid = o.project_id.unwrap();
    let s = t.core.projects().stats(pid, d(2026, 12, 5)).unwrap();
    assert_eq!(
        (s.billed_net, s.planned_net, s.open_gross),
        (dec!(0), dec!(0), dec!(0))
    );
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    assert_eq!(t.core.invoices().list(None).unwrap().len(), 1);
    let s = t.core.projects().stats(pid, d(2026, 12, 5)).unwrap();
    assert_eq!(s.billed_net, dec!(1500));
}

#[test]
fn invoice_pdf_shows_offer_number() {
    let t = issuable_core();
    let o = accepted_offer(&t);
    let inv = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    let snap = issued.snapshot.clone().unwrap();
    assert_eq!(snap.offer_number, o.number);
    let pdf = std::fs::read(t.dir.path().join(issued.pdf_file.unwrap())).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        text.contains(&format!("Angebot {}", o.number.unwrap())),
        "{text}"
    );
}
