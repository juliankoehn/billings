mod common;

use billings_core::model::invoice::{Invoice, ServiceTime};
use billings_core::model::offer::{InstallmentInput, Offer};
use common::offer_setup::*;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn thousand(t: &TestCore) -> Offer {
    accepted_offer(
        t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    )
}

fn installment(t: &TestCore, o: &Offer, percent: Decimal) -> Invoice {
    t.core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(percent),
                net: None,
                service_time: ServiceTime::Period {
                    from: d(2026, 12, 1),
                    to: d(2026, 12, 31),
                },
            },
            d(2026, 12, 5),
        )
        .unwrap()
}

fn paid(t: &TestCore, inv: &Invoice) -> Invoice {
    let inv = t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap();
    t.core.invoices().mark_paid(inv.id, d(2026, 12, 6)).unwrap()
}

fn text(t: &TestCore, id: Uuid) -> String {
    let pdf = t.core.invoices().preview_pdf(id).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn installment_pdf_title_and_planned_period() {
    let t = issuable_core();
    let o = thousand(&t);
    let inv = t
        .core
        .invoices()
        .issue(installment(&t, &o, dec!(30)).id, d(2026, 12, 5))
        .unwrap();
    let s = text(&t, inv.id);
    assert!(
        s.contains(&format!("Abschlagsrechnung {}", inv.number.unwrap())),
        "{s}"
    );
    assert!(s.contains("Leistungszeitraum (geplant)"), "{s}");
}

#[test]
fn final_pdf_shows_deductions_and_amount_due() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let s = text(&t, fin.id);
    assert!(s.contains("Schlussrechnung"), "{s}");
    assert!(s.contains("Abzüglich Abschläge"), "{s}");
    assert!(
        s.contains(&format!(
            "Abschlag {} vom 05.12.2026, bezahlt am 06.12.2026",
            first.number.unwrap()
        )),
        "{s}"
    );
    assert!(s.contains("Zahlbetrag 833,00"), "{s}");
    let snap = fin.snapshot.unwrap();
    let qr = snap.payments[0].qr_payload.clone().unwrap();
    assert!(qr.contains("EUR833.00"), "{qr}");
}

#[test]
fn fully_settled_final_says_so() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(100)));
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let s = text(&t, fin.id);
    assert!(s.contains("vollständig beglichen"), "{s}");
    assert!(
        fin.snapshot
            .unwrap()
            .payments
            .iter()
            .all(|p| p.qr_payload.is_none())
    );
}

#[test]
fn offer_pdf_shows_payment_plan() {
    let t = issuable_core();
    let o = open_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        plan(&[("bei Auftrag", dec!(30)), ("bei Abnahme", dec!(70))]),
    );
    let pdf = t.core.offers().preview_pdf(o.id).unwrap();
    let s = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(s.contains("Zahlungsplan"), "{s}");
    assert!(s.contains("bei Auftrag 30 % · 300,00 €"), "{s}");
    assert!(s.contains("bei Abnahme 70 % · 700,00 €"), "{s}");
}

#[test]
fn settled_final_storno_does_not_claim_settlement() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(100)));
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let storno = t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    let s = text(&t, storno.id);
    assert!(!s.contains("vollständig beglichen"), "{s}");
    assert!(
        s.contains("Hiermit stornieren wir die Schlussrechnung"),
        "{s}"
    );
}
