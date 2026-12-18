mod common;

use billings_core::model::article::ArticleInput;
use billings_core::model::invoice::{Invoice, InvoiceKind, LineInput, ServiceTime};
use billings_core::model::offer::InstallmentInput;
use billings_core::model::report::{BookingKind, ReportBasis, ReportFilter};
use chrono::NaiveDate;
use common::offer_setup::*;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn filter(from: NaiveDate, to: NaiveDate, basis: ReportBasis) -> ReportFilter {
    ReportFilter {
        from,
        to,
        basis,
        article_ids: Vec::new(),
        customer_ids: Vec::new(),
        project_ids: Vec::new(),
    }
}

fn year(y: i32) -> ReportFilter {
    filter(d(y, 1, 1), d(y, 12, 31), ReportBasis::InvoiceDate)
}

fn product(t: &TestCore, title: &str, unit: &str) -> Uuid {
    t.core
        .articles()
        .create(ArticleInput {
            title: title.into(),
            description: String::new(),
            unit_code: unit.into(),
            unit_price: dec!(100),
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id
}

fn pos(title: &str, qty: Decimal, price: Decimal, unit: &str, article: Option<Uuid>) -> LineInput {
    LineInput {
        article_id: article,
        unit_code: unit.into(),
        ..line(title, qty, price, dec!(19))
    }
}

/// Gestellte Rechnung für einen Kunden an einem Datum.
fn invoice(t: &TestCore, customer: Uuid, date: NaiveDate, lines: Vec<LineInput>) -> Invoice {
    let draft = t.core.invoices().create_draft(customer, date).unwrap();
    let draft = t
        .core
        .invoices()
        .update_draft(draft.id, draft_input(&draft, lines))
        .unwrap();
    t.core.invoices().issue(draft.id, date).unwrap()
}

fn customer(t: &TestCore, name: &str) -> Uuid {
    t.core.customers().create(customer_input(name)).unwrap().id
}

#[test]
fn invoice_date_counts_issued_paid_and_cancelled() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    let a = invoice(
        &t,
        c,
        d(2026, 11, 2),
        vec![pos("A", dec!(1), dec!(100), "C62", None)],
    );
    invoice(
        &t,
        c,
        d(2026, 11, 3),
        vec![pos("B", dec!(2), dec!(50), "C62", None)],
    );
    t.core.invoices().mark_paid(a.id, d(2026, 11, 4)).unwrap();
    let draft = t.core.invoices().create_draft(c, d(2026, 11, 5)).unwrap();
    t.core
        .invoices()
        .update_draft(
            draft.id,
            draft_input(&draft, vec![pos("D", dec!(1), dec!(999), "C62", None)]),
        )
        .unwrap();
    let r = t
        .core
        .reports()
        .run(&filter(
            d(2026, 11, 1),
            d(2026, 11, 30),
            ReportBasis::InvoiceDate,
        ))
        .unwrap();
    assert_eq!(r.totals.invoices, 2);
    assert_eq!(r.totals.net, dec!(200));
    assert_eq!(r.totals.tax, Some(dec!(38)));
    assert_eq!(r.totals.gross, Some(dec!(238)));
    assert_eq!(r.bookings.len(), 2);
    assert_eq!(r.bookings[0].invoice_number, a.number.unwrap());
}

#[test]
fn storno_same_period_cancels_out() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    let inv = invoice(
        &t,
        c,
        d(2026, 11, 2),
        vec![pos("A", dec!(1), dec!(100), "C62", None)],
    );
    t.core.invoices().cancel(inv.id, d(2026, 11, 20)).unwrap();
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.totals.net, dec!(0));
    assert_eq!(r.totals.invoices, 0);
    assert_eq!(r.totals.gross, Some(dec!(0)));
    let nets: Vec<Decimal> = r.bookings.iter().map(|b| b.net).collect();
    assert_eq!(nets, [dec!(100), dec!(-100)]);
    assert_eq!(r.bookings[1].invoice_kind, InvoiceKind::Cancellation);
}

#[test]
fn storno_across_years() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    let inv = invoice(
        &t,
        c,
        d(2026, 11, 2),
        vec![pos("A", dec!(1), dec!(100), "C62", None)],
    );
    t.core
        .invoices()
        .mark_paid(inv.id, d(2026, 11, 10))
        .unwrap();
    t.core.invoices().cancel(inv.id, d(2027, 1, 5)).unwrap();
    let y26 = t.core.reports().run(&year(2026)).unwrap();
    let y27 = t.core.reports().run(&year(2027)).unwrap();
    assert_eq!((y26.totals.net, y26.totals.invoices), (dec!(100), 1));
    assert_eq!((y27.totals.net, y27.totals.invoices), (dec!(-100), -1));
    let paid = t
        .core
        .reports()
        .run(&filter(
            d(2026, 1, 1),
            d(2026, 12, 31),
            ReportBasis::PaymentDate,
        ))
        .unwrap();
    assert_eq!(paid.totals.net, dec!(0));
    assert!(paid.bookings.is_empty());
}

#[test]
fn payment_basis_uses_paid_on() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    let inv = invoice(
        &t,
        c,
        d(2026, 11, 28),
        vec![pos("A", dec!(1), dec!(100), "C62", None)],
    );
    t.core.invoices().mark_paid(inv.id, d(2026, 12, 3)).unwrap();
    let nov = t
        .core
        .reports()
        .run(&filter(
            d(2026, 11, 1),
            d(2026, 11, 30),
            ReportBasis::PaymentDate,
        ))
        .unwrap();
    assert!(nov.bookings.is_empty());
    let dec_ = t
        .core
        .reports()
        .run(&filter(
            d(2026, 12, 1),
            d(2026, 12, 31),
            ReportBasis::PaymentDate,
        ))
        .unwrap();
    assert_eq!(dec_.totals.net, dec!(100));
    assert_eq!(dec_.bookings[0].date, d(2026, 12, 3));
    assert_eq!(dec_.by_month[0].key, "2026-12");
    assert_eq!(dec_.by_month[0].label, "Dezember 2026");
}

#[test]
fn service_groups_follow_article_id() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    let p = product(&t, "Beratung", "HUR");
    invoice(
        &t,
        c,
        d(2026, 11, 2),
        vec![
            pos("Workshop", dec!(2), dec!(100), "HUR", Some(p)),
            pos("Nachbereitung", dec!(1), dec!(100), "HUR", Some(p)),
            pos("Reisekosten", dec!(1), dec!(50), "C62", None),
        ],
    );
    let mut input = ArticleInput {
        title: "Consulting".into(),
        description: String::new(),
        unit_code: "HUR".into(),
        unit_price: dec!(100),
        tax_rate: dec!(19),
        custom: None,
    };
    t.core.articles().update(p, input.clone()).unwrap();
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.by_service.len(), 2);
    assert_eq!(r.by_service[0].key, p.to_string());
    assert_eq!(r.by_service[0].label, "Consulting");
    assert_eq!(r.by_service[0].net, dec!(300));
    assert_eq!(r.by_service[0].share, dec!(85.7));
    assert_eq!(r.by_service[1].key, "none");
    assert_eq!(r.by_service[1].label, "Ohne Produkt");
    input.title = "egal".into();
    t.core.articles().delete(p).unwrap();
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.by_service[0].key, p.to_string());
    assert_eq!(r.by_service[0].label, "Workshop");
}

#[test]
fn hours_count_hur_only() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH");
    invoice(
        &t,
        c,
        d(2026, 11, 2),
        vec![
            pos("A", dec!(3), dec!(100), "HUR", None),
            pos("B", dec!(2), dec!(10), "C62", None),
        ],
    );
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.totals.hours, dec!(3));
}

#[test]
fn filters_narrow_bookings() {
    let t = issuable_core();
    let a = customer(&t, "ACME GmbH");
    let b = customer(&t, "Beta AG");
    let p = product(&t, "Beratung", "HUR");
    invoice(
        &t,
        a,
        d(2026, 11, 2),
        vec![
            pos("Beratung", dec!(1), dec!(100), "HUR", Some(p)),
            pos("Sonst", dec!(1), dec!(50), "C62", None),
        ],
    );
    invoice(
        &t,
        b,
        d(2026, 11, 3),
        vec![pos("Sonst", dec!(1), dec!(70), "C62", None)],
    );
    let mut f = year(2026);
    f.customer_ids = vec![a];
    let r = t.core.reports().run(&f).unwrap();
    assert_eq!((r.totals.net, r.totals.invoices), (dec!(150), 1));
    assert_eq!(r.totals.gross, Some(dec!(178.5)));
    let mut f = year(2026);
    f.article_ids = vec![p];
    let r = t.core.reports().run(&f).unwrap();
    assert_eq!((r.totals.net, r.totals.invoices), (dec!(100), 1));
    assert_eq!((r.totals.tax, r.totals.gross), (None, None));
    let proj = t
        .core
        .projects()
        .create(billings_core::model::project::ProjectInput {
            customer_id: b,
            name: "Relaunch".into(),
            ..Default::default()
        })
        .unwrap();
    let mut f = year(2026);
    f.project_ids = vec![proj.id];
    assert!(t.core.reports().run(&f).unwrap().bookings.is_empty());
}

#[test]
fn final_invoice_nets_installments() {
    let t = issuable_core();
    let o = accepted_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    );
    let inst = t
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
    let inst = t.core.invoices().issue(inst.id, d(2026, 12, 5)).unwrap();
    t.core
        .invoices()
        .mark_paid(inst.id, d(2026, 12, 6))
        .unwrap();
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.totals.net, dec!(1000));
    assert_eq!(r.totals.invoices, 2);
    assert_eq!(r.totals.gross, Some(dec!(1190)));
    let inst_group = r
        .by_service
        .iter()
        .find(|g| g.key == "installments")
        .unwrap();
    assert_eq!(inst_group.label, "Abschläge (verrechnet)");
    assert_eq!(inst_group.net, dec!(0));
    assert!(
        r.bookings
            .iter()
            .any(|b| b.kind == BookingKind::Deduction && b.net == dec!(-300))
    );
    let mut f = year(2026);
    f.article_ids = vec![Uuid::nil()];
    assert!(t.core.reports().run(&f).unwrap().bookings.is_empty());
}

#[test]
fn empty_period_is_zero() {
    let t = issuable_core();
    let r = t.core.reports().run(&year(2026)).unwrap();
    assert_eq!(r.totals.net, dec!(0));
    assert_eq!(r.totals.invoices, 0);
    assert_eq!(r.totals.gross, Some(dec!(0)));
    assert!(r.by_service.is_empty() && r.by_customer.is_empty() && r.by_month.is_empty());
}

#[test]
fn invalid_period() {
    let t = issuable_core();
    let err = t
        .core
        .reports()
        .run(&filter(
            d(2026, 12, 1),
            d(2026, 11, 1),
            ReportBasis::InvoiceDate,
        ))
        .unwrap_err();
    assert_eq!(
        messages(err),
        [("to".to_string(), "Ende liegt vor dem Anfang".to_string())]
    );
}
