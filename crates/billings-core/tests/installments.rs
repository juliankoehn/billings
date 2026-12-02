mod common;

use billings_core::model::invoice::InvoiceKind;
use common::offer_setup::*;
use common::*;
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
