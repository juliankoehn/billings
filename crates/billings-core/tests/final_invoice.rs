mod common;

use billings_core::model::invoice::{Invoice, InvoiceKind, InvoiceStatus, ServiceTime};
use billings_core::model::offer::{InstallmentInput, Offer, OfferState};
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

fn installment(t: &TestCore, o: &Offer, percent: Decimal) -> Invoice {
    t.core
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
        .unwrap()
}

fn issued(t: &TestCore, inv: &Invoice) -> Invoice {
    t.core.invoices().issue(inv.id, d(2026, 12, 5)).unwrap()
}

fn paid(t: &TestCore, inv: &Invoice) -> Invoice {
    let inv = issued(t, inv);
    t.core.invoices().mark_paid(inv.id, d(2026, 12, 6)).unwrap()
}

fn final_draft(t: &TestCore, o: &Offer) -> Invoice {
    t.core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap()
}

fn state(t: &TestCore, o: &Offer) -> OfferState {
    t.core.offers().get(o.id).unwrap().state
}

#[test]
fn final_requires_settled_installments() {
    let t = issuable_core();
    let o = thousand(&t);
    let draft = installment(&t, &o, dec!(30));
    let err = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Abschlag im Entwurf – erst stellen oder löschen"
    );
    let open = issued(&t, &draft);
    let err = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap_err();
    let number = open.number.clone().unwrap();
    assert_eq!(
        messages(err)[0].1,
        format!("Abschlag {number} ist noch offen – als bezahlt markieren oder stornieren")
    );
    assert_eq!(state(&t, &o), OfferState::PartiallyBilled);
    t.core
        .invoices()
        .mark_paid(open.id, d(2026, 12, 6))
        .unwrap();
    let fin = final_draft(&t, &o);
    assert_eq!(fin.kind, InvoiceKind::Final);
    assert_eq!(fin.offer_id, Some(o.id));
    assert_eq!(fin.lines[0].offer_line_id, Some(o.lines[0].id));
    let err = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Zu diesem Angebot gibt es bereits eine Schlussrechnung"
    );
}

#[test]
fn final_without_installments_is_refused() {
    let t = issuable_core();
    let o = thousand(&t);
    let err = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Ohne Abschläge bitte „Rechnung erstellen“ verwenden"
    );
}

#[test]
fn final_deducts_paid_installments() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    assert_eq!(fin.totals.gross_total, dec!(1190));
    assert_eq!(fin.deductions.len(), 1);
    let dd = &fin.deductions[0];
    assert_eq!(dd.invoice_id, first.id);
    assert_eq!(dd.number, first.number.clone().unwrap());
    assert_eq!(dd.paid_on, d(2026, 12, 6));
    assert_eq!((dd.net, dd.gross), (dec!(300), dec!(357)));
    assert_eq!(dd.groups.len(), 1);
    assert_eq!(fin.amount_due, dec!(833));
}

#[test]
fn issue_freezes_deductions_and_rechecks() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    t.core.invoices().mark_unpaid(first.id).unwrap();
    let err = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        format!(
            "Abschlag {} ist noch offen – als bezahlt markieren oder stornieren",
            first.number.clone().unwrap()
        )
    );
    t.core
        .invoices()
        .mark_paid(first.id, d(2026, 12, 6))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let snap = fin.snapshot.clone().unwrap();
    assert_eq!(snap.deductions.len(), 1);
    assert_eq!(snap.amount_due(), dec!(833));
    assert_eq!(fin.amount_due, dec!(833));
    assert_eq!(state(&t, &o), OfferState::Billed);
}

#[test]
fn installments_and_final_sum_to_offer_volume() {
    let t = issuable_core();
    let o = accepted_offer(
        &t,
        vec![
            item("A", dec!(3), dec!(333.33), dec!(19)),
            item("B", dec!(7), dec!(14.29), dec!(7)),
        ],
        Vec::new(),
    );
    let parts: Vec<Invoice> = [dec!(30), dec!(30), dec!(40)]
        .into_iter()
        .map(|p| paid(&t, &installment(&t, &o, p)))
        .collect();
    let sum: Decimal = parts.iter().map(|p| p.totals.net_total).sum();
    assert_eq!(sum, o.totals.net_total);
    let fin = final_draft(&t, &o);
    assert_eq!(fin.deductions.len(), 3);
    assert_eq!(
        fin.amount_due,
        fin.totals.gross_total - parts.iter().map(|p| p.totals.gross_total).sum::<Decimal>()
    );
    assert_eq!(fin.amount_due, dec!(0));
    assert_eq!(fin.totals.gross_total, o.totals.gross_total);
}

#[test]
fn deducted_installment_cannot_be_marked_unpaid() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    t.core.invoices().mark_unpaid(first.id).unwrap();
    t.core
        .invoices()
        .mark_paid(first.id, d(2026, 12, 6))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    let err = t.core.invoices().mark_unpaid(first.id).unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        format!(
            "Abschlag ist in Schlussrechnung {} abgezogen",
            fin.number.unwrap()
        )
    );
}

#[test]
fn installment_cancel_blocked_by_final() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    let err = t
        .core
        .invoices()
        .cancel(first.id, d(2026, 12, 8))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Erst den Entwurf der Schlussrechnung löschen"
    );
    let fin = issued(&t, &fin);
    let err = t
        .core
        .invoices()
        .cancel(first.id, d(2026, 12, 8))
        .unwrap_err();
    assert_eq!(messages(err)[0].1, "Erst die Schlussrechnung stornieren");
    t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    t.core.invoices().cancel(first.id, d(2026, 12, 8)).unwrap();
}

#[test]
fn cancelled_final_reopens_offer() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(30)));
    let fin = issued(&t, &final_draft(&t, &o));
    let storno = t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    let snap = storno.snapshot.clone().unwrap();
    assert_eq!(snap.deductions.len(), 1);
    assert_eq!(snap.deductions[0].gross, dec!(-357));
    assert_eq!(snap.amount_due(), dec!(-833));
    assert_eq!(state(&t, &o), OfferState::PartiallyBilled);
    let again = final_draft(&t, &o);
    assert_eq!(again.amount_due, dec!(833));
}

#[test]
fn final_without_paid_installments_has_no_deductions() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = issued(&t, &installment(&t, &o, dec!(30)));
    t.core.invoices().cancel(first.id, d(2026, 12, 6)).unwrap();
    let err = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Ohne Abschläge bitte „Rechnung erstellen“ verwenden"
    );
    let second = paid(&t, &installment(&t, &o, dec!(40)));
    let fin = final_draft(&t, &o);
    assert_eq!(fin.deductions.len(), 1);
    assert_eq!(fin.deductions[0].invoice_id, second.id);
}

#[test]
fn remaining_net_and_invoice_kinds_on_offer() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(30)));
    let o = t.core.offers().get(o.id).unwrap();
    assert_eq!(o.remaining_net, Some(dec!(700)));
    assert_eq!(o.invoices[0].kind, InvoiceKind::Installment);
    assert_eq!(o.invoices[0].status, InvoiceStatus::Paid);
}

#[test]
fn installment_and_final_cannot_be_duplicated() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    for id in [first.id, fin.id] {
        let err = t.core.invoices().duplicate(id, d(2026, 12, 9)).unwrap_err();
        assert_eq!(
            messages(err)[0].1,
            "Abschlags- und Schlussrechnungen werden aus dem Angebot erstellt"
        );
    }
}

#[test]
fn no_installment_after_final() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(30)));
    let fin = final_draft(&t, &o);
    let try_installment = || {
        t.core
            .offers()
            .create_installment(
                o.id,
                InstallmentInput {
                    label: "Abschlag".into(),
                    percent: Some(dec!(10)),
                    net: None,
                    service_time: ServiceTime::Date {
                        date: d(2026, 12, 8),
                    },
                },
                d(2026, 12, 8),
            )
            .unwrap_err()
    };
    assert_eq!(
        messages(try_installment())[0].1,
        "Erst den Entwurf der Schlussrechnung löschen"
    );
    issued(&t, &fin);
    assert_eq!(
        messages(try_installment())[0].1,
        "Zu diesem Angebot gibt es bereits eine Schlussrechnung"
    );
}

#[test]
fn installment_storno_with_final_draft_says_delete() {
    let t = issuable_core();
    let o = thousand(&t);
    let first = paid(&t, &installment(&t, &o, dec!(30)));
    final_draft(&t, &o);
    let err = t
        .core
        .invoices()
        .cancel(first.id, d(2026, 12, 8))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Erst den Entwurf der Schlussrechnung löschen"
    );
}

#[test]
fn settled_final_is_paid_on_issue() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(100)));
    let fin = issued(&t, &final_draft(&t, &o));
    assert_eq!(fin.amount_due, dec!(0));
    assert_eq!(fin.status, InvoiceStatus::Paid);
    assert_eq!(fin.paid_on, Some(fin.invoice_date));
}

#[test]
fn second_final_cannot_be_issued() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(30)));
    let first = final_draft(&t, &o);
    // Zweiter Entwurf, wie ihn ein gleichzeitiger Aufruf erzeugen könnte.
    let conn = rusqlite::Connection::open(t.dir.path().join("billings.sqlite3")).unwrap();
    let second = t.core.invoices().duplicate(first.id, d(2026, 12, 7));
    assert!(second.is_err(), "finals cannot be duplicated");
    conn.execute(
        "INSERT INTO invoices (id, status, kind, customer_id, invoice_date, service_time, payment_days, created_at, updated_at, payment_methods, offer_id)
         SELECT ?2, 'draft', 'final', customer_id, invoice_date, service_time, payment_days, created_at, updated_at, payment_methods, offer_id FROM invoices WHERE id = ?1",
        [first.id.to_string(), uuid::Uuid::now_v7().to_string()],
    )
    .unwrap();
    let copy: String = conn
        .query_row(
            "SELECT id FROM invoices WHERE kind = 'final' AND id != ?1",
            [first.id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    issued(&t, &first);
    let err = t
        .core
        .invoices()
        .issue(copy.parse().unwrap(), d(2026, 12, 7))
        .unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Zu diesem Angebot gibt es bereits eine Schlussrechnung"
    );
}

#[test]
fn final_storno_names_its_kind() {
    let t = issuable_core();
    let o = thousand(&t);
    paid(&t, &installment(&t, &o, dec!(30)));
    let fin = issued(&t, &final_draft(&t, &o));
    let storno = t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    assert!(
        storno.intro_text.starts_with(&format!(
            "Hiermit stornieren wir die Schlussrechnung {}",
            fin.number.unwrap()
        )),
        "{}",
        storno.intro_text
    );
}
