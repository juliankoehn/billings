mod common;

use billings_core::model::invoice::{Invoice, ServiceTime};
use billings_core::model::offer::{InstallmentInput, Offer};
use common::offer_setup::*;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn thousand(t: &TestCore) -> Offer {
    accepted_offer(
        t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    )
}

fn paid_installment(t: &TestCore, o: &Offer, percent: Decimal) -> Invoice {
    let inv = t
        .core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(percent),
                net: None,
                service_time: ServiceTime::Date {
                    date: d(2026, 12, 5),
                },
            },
            d(2026, 12, 5),
        )
        .unwrap();
    let inv = t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().mark_paid(inv.id, d(2026, 12, 6)).unwrap()
}

fn issued_final(t: &TestCore, o: &Offer) -> Invoice {
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap()
}

#[test]
fn project_billed_net_does_not_double_count() {
    let t = issuable_core();
    let o = thousand(&t);
    paid_installment(&t, &o, dec!(30));
    issued_final(&t, &o);
    let stats = t
        .core
        .projects()
        .stats(o.project_id.unwrap(), d(2026, 12, 10))
        .unwrap();
    assert_eq!(stats.billed_net, dec!(1000));
    assert_eq!(stats.open_gross, dec!(833));
}

#[test]
fn planned_net_of_final_draft_is_the_remainder() {
    let t = issuable_core();
    let o = thousand(&t);
    paid_installment(&t, &o, dec!(30));
    t.core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    let stats = t
        .core
        .projects()
        .stats(o.project_id.unwrap(), d(2026, 12, 10))
        .unwrap();
    assert_eq!(stats.billed_net, dec!(300));
    assert_eq!(stats.planned_net, dec!(700));
}

#[test]
fn invoice_list_shows_amount_due_for_final() {
    let t = issuable_core();
    let o = thousand(&t);
    paid_installment(&t, &o, dec!(30));
    let fin = issued_final(&t, &o);
    let list = t.core.invoices().list(None).unwrap();
    let row = list.iter().find(|i| i.id == fin.id).unwrap();
    assert_eq!(row.gross_total, dec!(833));
    let offer = t.core.offers().get(o.id).unwrap();
    let r = offer.invoices.iter().find(|i| i.id == fin.id).unwrap();
    assert_eq!(r.net_total, dec!(700));
}

#[test]
fn final_storno_metrics_return_to_installments() {
    let t = issuable_core();
    let o = thousand(&t);
    paid_installment(&t, &o, dec!(30));
    let fin = issued_final(&t, &o);
    t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    let stats = t
        .core
        .projects()
        .stats(o.project_id.unwrap(), d(2026, 12, 10))
        .unwrap();
    assert_eq!(stats.billed_net, dec!(300));
    assert_eq!(stats.open_gross, dec!(0));
}

#[test]
fn issued_installment_counts_as_open() {
    let t = issuable_core();
    let o = thousand(&t);
    let inv = t
        .core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(dec!(30)),
                net: None,
                service_time: ServiceTime::Date {
                    date: d(2026, 12, 5),
                },
            },
            d(2026, 12, 5),
        )
        .unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    let stats = t
        .core
        .projects()
        .stats(o.project_id.unwrap(), d(2026, 12, 10))
        .unwrap();
    assert_eq!(stats.open_gross, dec!(357));
}
