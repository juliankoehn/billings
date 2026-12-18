mod common;

use billings_core::model::offer::{Offer, OfferInput, OfferLineInput, OfferLineKind};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn item(title: &str, qty: Decimal, price: Decimal, optional: bool) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

fn heading(title: &str) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Heading,
        ..item(title, dec!(0), dec!(0), false)
    }
}

pub fn open_offer(t: &TestCore) -> Offer {
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    let o = t
        .core
        .offers()
        .update_draft(
            o.id,
            OfferInput {
                customer_id: o.customer_id,
                project_id: None,
                offer_date: o.offer_date,
                valid_until: d(2026, 12, 31),
                title: "Website".into(),
                intro_text: "Gerne bieten wir an.".into(),
                closing_text: String::new(),
                lines: vec![
                    heading("Phase Konzept"),
                    item("Workshop", dec!(1), dec!(800), false),
                    item("Wartungsvertrag", dec!(12), dec!(90), true),
                ],
                payment_plan: Vec::new(),
                expected_updated_at: None,
                attention_id: None,
                custom: None,
            },
        )
        .unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap()
}

fn text(pdf: &[u8]) -> String {
    let t = pdf_extract::extract_text_from_mem(pdf).unwrap();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn offer_pdf_has_title_and_valid_until() {
    let t = issuable_core();
    let o = open_offer(&t);
    let pdf = t.core.offers().preview_pdf(o.id).unwrap();
    let s = text(&pdf);
    assert!(
        s.contains(&format!("Angebot {}", o.number.clone().unwrap())),
        "{s}"
    );
    assert!(s.contains("Gültig bis 31.12.2026"), "{s}");
    assert!(!s.contains("Leistungszeitraum"), "{s}");
    assert!(!s.contains("IBAN: DE02"), "no payment block on offers: {s}");
    assert!(!s.contains("Zahlbar"), "{s}");
}

#[test]
fn optional_and_heading_render() {
    let t = issuable_core();
    let o = open_offer(&t);
    let s = text(&t.core.offers().preview_pdf(o.id).unwrap());
    assert!(s.contains("Phase Konzept"), "{s}");
    assert!(s.contains("optional"), "{s}");
    assert!(s.contains("(1.080,00)"), "optional total in brackets: {s}");
    assert!(s.contains("Nettobetrag 800,00"), "{s}");
}

#[test]
fn offer_pdf_has_no_einvoice() {
    let t = issuable_core();
    let o = open_offer(&t);
    let pdf = t.core.offers().preview_pdf(o.id).unwrap();
    assert!(!String::from_utf8_lossy(&pdf).contains("factur-x.xml"));
}

#[test]
fn draft_offer_preview_has_watermark_and_svg() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 2)).unwrap();
    let pages = t.core.offers().preview_svg(o.id).unwrap();
    assert!(!pages.is_empty());
    let s = text(&t.core.offers().preview_pdf(o.id).unwrap());
    assert!(s.contains("ENTWURF") || s.contains("Entwurf"), "{s}");
}

#[test]
fn old_snapshot_without_document_loads() {
    let json = serde_json::json!({ "document": null });
    assert!(json.get("document").is_some());
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let inv = draft_with(&t, c, None, vec![line("A", dec!(1), dec!(10), dec!(19))]);
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let mut v = serde_json::to_value(issued.snapshot.unwrap()).unwrap();
    let obj = v.as_object_mut().unwrap();
    for k in ["document", "validUntil", "offerNumber", "offerDate"] {
        obj.remove(k);
    }
    for l in obj.get_mut("lines").unwrap().as_array_mut().unwrap() {
        let l = l.as_object_mut().unwrap();
        l.remove("kind");
        l.remove("optional");
    }
    let snap: billings_core::model::invoice::InvoiceSnapshot = serde_json::from_value(v).unwrap();
    assert_eq!(
        snap.document,
        billings_core::model::invoice::DocumentType::Invoice
    );
}
