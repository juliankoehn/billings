mod common;

use billings_core::model::invoice::{InvoiceKind, ServiceTime};
use billings_core::model::offer::{BillingMode, InstallmentInput, PositionQuantity};
use common::offer_setup::*;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

#[test]
fn kind_round_trips() {
    assert_eq!(InvoiceKind::parse("installment"), InvoiceKind::Installment);
    assert_eq!(InvoiceKind::parse("final"), InvoiceKind::Final);
    assert_eq!(InvoiceKind::Installment.as_str(), "installment");
    assert_eq!(InvoiceKind::Final.as_str(), "final");
    assert_eq!(InvoiceKind::parse("x"), InvoiceKind::Invoice);
}

#[test]
fn payment_plan_is_saved_and_frozen_on_accept() {
    let t = issuable_core();
    let p = plan(&[("bei Auftrag", dec!(30)), ("bei Abnahme", dec!(70))]);
    let o = open_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        p.clone(),
    );
    assert_eq!(o.payment_plan, p);
    let accepted = t
        .core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap();
    assert_eq!(accepted.payment_plan, p);
    let err = t
        .core
        .offers()
        .update_draft(o.id, offer_input(&o, Vec::new(), Vec::new()))
        .unwrap_err();
    assert_eq!(messages(err)[0].0, "status");
    assert_eq!(t.core.offers().get(o.id).unwrap().payment_plan, p);
}

#[test]
fn duplicate_keeps_payment_plan() {
    let t = issuable_core();
    let p = plan(&[("bei Auftrag", dec!(30))]);
    let o = open_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        p.clone(),
    );
    let copy = t.core.offers().duplicate(o.id, d(2026, 12, 4)).unwrap();
    assert_eq!(copy.payment_plan, p);
}

#[test]
fn payment_plan_validation() {
    let t = issuable_core();
    let o = open_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    );
    let bad = plan(&[(" ", dec!(30)), ("Mitte", dec!(0)), ("Ende", dec!(80))]);
    let err = t
        .core
        .offers()
        .update_draft(
            o.id,
            offer_input(&o, vec![item("A", dec!(1), dec!(1), dec!(19))], bad),
        )
        .unwrap_err();
    let m = messages(err);
    assert!(
        m.contains(&("paymentPlan.0.label".into(), "Bezeichnung fehlt".into())),
        "{m:?}"
    );
    assert!(
        m.contains(&(
            "paymentPlan.1.percent".into(),
            "Zwischen 0 und 100 %".into()
        )),
        "{m:?}"
    );
    assert!(
        m.contains(&("paymentPlan".into(), "Zusammen mehr als 100 %".into())),
        "{m:?}"
    );
}

fn by_percent(p: Decimal) -> InstallmentInput {
    InstallmentInput {
        label: "Abschlag".into(),
        percent: Some(p),
        net: None,
        service_time: ServiceTime::Period {
            from: d(2026, 12, 1),
            to: d(2026, 12, 31),
        },
    }
}

fn thousand(t: &TestCore) -> billings_core::model::offer::Offer {
    accepted_offer(
        t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    )
}

#[test]
fn installment_from_percent() {
    let t = issuable_core();
    let o = thousand(&t);
    let inv = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(30)), d(2026, 12, 5))
        .unwrap();
    assert_eq!(inv.kind, InvoiceKind::Installment);
    assert_eq!(inv.offer_id, Some(o.id));
    assert_eq!(inv.project_id, o.project_id);
    assert_eq!(inv.lines.len(), 1);
    assert_eq!(
        inv.lines[0].title,
        format!(
            "Abschlag 1 gemäß Angebot {} (30 %)",
            o.number.clone().unwrap()
        )
    );
    assert_eq!(inv.lines[0].unit_code, "C62");
    assert_eq!(inv.totals.net_total, dec!(300));
    assert_eq!(
        inv.intro_text,
        format!(
            "Abschlag zu Angebot {}; die Endabrechnung erfolgt mit der Schlussrechnung.",
            o.number.clone().unwrap()
        )
    );
    assert_eq!(
        inv.service_time,
        ServiceTime::Period {
            from: d(2026, 12, 1),
            to: d(2026, 12, 31)
        }
    );
    let o = t.core.offers().get(o.id).unwrap();
    assert_eq!(o.billing_mode, Some(BillingMode::Installments));
}

#[test]
fn installment_split_by_tax_rate_rounds_to_largest() {
    let t = issuable_core();
    let o = accepted_offer(
        &t,
        vec![
            item("A", dec!(1), dec!(100.01), dec!(19)),
            item("B", dec!(1), dec!(100.01), dec!(7)),
        ],
        Vec::new(),
    );
    let inv = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(50)), d(2026, 12, 5))
        .unwrap();
    let net = |rate: Decimal| {
        inv.lines
            .iter()
            .find(|l| l.tax_rate == rate)
            .unwrap()
            .unit_price
    };
    let total = billings_core::money::round2(dec!(200.02) * dec!(0.5));
    let seven = billings_core::money::round2(dec!(100.01) * dec!(0.5));
    assert_eq!(net(dec!(7)), seven);
    assert_eq!(net(dec!(19)), total - seven);
    assert_eq!(inv.totals.net_total, total);
}

#[test]
fn installment_from_net_amount() {
    let t = issuable_core();
    let o = thousand(&t);
    let inv = t
        .core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                net: Some(dec!(250)),
                percent: None,
                ..by_percent(dec!(1))
            },
            d(2026, 12, 5),
        )
        .unwrap();
    assert!(
        inv.lines[0].title.ends_with("(25 %)"),
        "{}",
        inv.lines[0].title
    );
    assert_eq!(inv.totals.net_total, dec!(250));
}

#[test]
fn installment_numbering_skips_cancelled() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(30)), d(2026, 12, 5))
        .unwrap();
    t.core.invoices().issue(first.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().cancel(first.id, d(2026, 12, 6)).unwrap();
    let again = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(30)), d(2026, 12, 6))
        .unwrap();
    assert!(
        again.lines[0].title.starts_with("Abschlag 1 "),
        "{}",
        again.lines[0].title
    );
    let second = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(20)), d(2026, 12, 6))
        .unwrap();
    assert!(
        second.lines[0].title.starts_with("Abschlag 2 "),
        "{}",
        second.lines[0].title
    );
}

#[test]
fn installments_do_not_mix_with_full_or_positions() {
    let t = issuable_core();
    let o = thousand(&t);
    t.core
        .offers()
        .create_installment(o.id, by_percent(dec!(30)), d(2026, 12, 5))
        .unwrap();
    let err = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Zu diesem Angebot gibt es bereits eine Rechnung"
    );
    let q = vec![PositionQuantity {
        offer_line_id: o.lines[0].id,
        quantity: dec!(1),
    }];
    let err = t
        .core
        .offers()
        .bill_positions(o.id, q, d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Das Angebot wird bereits in Abschlägen abgerechnet"
    );

    let full = thousand(&t);
    t.core
        .offers()
        .create_invoice(full.id, d(2026, 12, 5))
        .unwrap();
    let err = t
        .core
        .offers()
        .create_installment(full.id, by_percent(dec!(30)), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Das Angebot wird bereits als Ganzes abgerechnet"
    );

    let pos = thousand(&t);
    let q = vec![PositionQuantity {
        offer_line_id: pos.lines[0].id,
        quantity: dec!(1),
    }];
    t.core
        .offers()
        .bill_positions(pos.id, q, d(2026, 12, 5))
        .unwrap();
    let err = t
        .core
        .offers()
        .create_installment(pos.id, by_percent(dec!(30)), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Das Angebot wird bereits nach Positionen abgerechnet"
    );
}

#[test]
fn installment_input_validation() {
    let t = issuable_core();
    let o = thousand(&t);
    let try_input = |input: InstallmentInput| {
        messages(
            t.core
                .offers()
                .create_installment(o.id, input, d(2026, 12, 5))
                .unwrap_err(),
        )
    };
    let neither = InstallmentInput {
        percent: None,
        net: None,
        ..by_percent(dec!(1))
    };
    assert_eq!(
        try_input(neither)[0],
        ("percent".into(), "Prozent oder Betrag angeben".into())
    );
    let both = InstallmentInput {
        net: Some(dec!(10)),
        ..by_percent(dec!(10))
    };
    assert_eq!(
        try_input(both)[0],
        ("percent".into(), "Prozent oder Betrag angeben".into())
    );
    assert_eq!(
        try_input(by_percent(dec!(0)))[0],
        ("percent".into(), "Zwischen 0 und 100 %".into())
    );
    assert_eq!(
        try_input(by_percent(dec!(120)))[0],
        ("percent".into(), "Zwischen 0 und 100 %".into())
    );
    let zero = InstallmentInput {
        percent: None,
        net: Some(dec!(0)),
        ..by_percent(dec!(1))
    };
    assert_eq!(
        try_input(zero)[0],
        ("net".into(), "Betrag muss größer als 0 sein".into())
    );
    assert!(t.core.invoices().list(None).unwrap().is_empty());
}

#[test]
fn installments_cannot_exceed_the_offer() {
    let t = issuable_core();
    let o = thousand(&t);
    t.core
        .offers()
        .create_installment(o.id, by_percent(dec!(60)), d(2026, 12, 5))
        .unwrap();
    let err = t
        .core
        .offers()
        .create_installment(o.id, by_percent(dec!(50)), d(2026, 12, 5))
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "percent".to_string(),
            "Übersteigt den offenen Betrag von 400,00 €".to_string()
        )]
    );
    let err = t
        .core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                percent: None,
                net: Some(dec!(400.01)),
                ..by_percent(dec!(1))
            },
            d(2026, 12, 5),
        )
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "net".to_string(),
            "Übersteigt den offenen Betrag von 400,00 €".to_string()
        )]
    );
    t.core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                percent: None,
                net: Some(dec!(400)),
                ..by_percent(dec!(1))
            },
            d(2026, 12, 5),
        )
        .unwrap();
}
