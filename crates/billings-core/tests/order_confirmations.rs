mod common;

use billings_core::error::CoreError;
use billings_core::model::offer::{
    Offer, OfferInput, OfferLineInput, OfferLineKind, OrderConfirmationInput,
};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn item(title: &str, price: Decimal, optional: bool) -> OfferLineInput {
    OfferLineInput {
        kind: OfferLineKind::Item,
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: dec!(1),
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: dec!(19),
        optional,
    }
}

fn offer(t: &TestCore, accept: bool) -> Offer {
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
                customer_id: c,
                project_id: None,
                offer_date: o.offer_date,
                valid_until: o.valid_until,
                title: String::new(),
                intro_text: String::new(),
                closing_text: String::new(),
                lines: vec![
                    item("Basis", dec!(1000), false),
                    item("Option gewählt", dec!(200), true),
                    item("Option abgelehnt", dec!(300), true),
                ],
                payment_plan: Vec::new(),
                expected_updated_at: None,
                attention_id: None,
                custom: None,
            },
        )
        .unwrap();
    let o = t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    if accept {
        let chosen = o.lines[1].id;
        t.core
            .offers()
            .accept(o.id, vec![chosen], d(2026, 12, 3))
            .unwrap()
    } else {
        o
    }
}

fn input(t: &TestCore) -> OrderConfirmationInput {
    OrderConfirmationInput {
        date: d(2026, 12, 4),
        intro_text: t.core.settings().get().unwrap().confirmation_intro_text,
        closing_text: "Wir freuen uns auf die Zusammenarbeit.".into(),
    }
}

fn text(pdf: &[u8]) -> String {
    let t = pdf_extract::extract_text_from_mem(pdf).unwrap();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn confirm_accepted_offer() {
    let t = issuable_core();
    let o = offer(&t, true);
    let ab = t.core.offers().confirm(o.id, input(&t)).unwrap();
    let year = d(2026, 12, 4).format("%Y").to_string();
    assert_eq!(ab.number, format!("AB-{year}-0001"));
    assert!(ab.pdf_sha256.is_some());
    let path = t.dir.path().join(ab.pdf_file.clone().unwrap());
    assert!(path.exists());
    let number = o.number.clone().unwrap();
    assert!(ab.intro_text.contains(&number), "{}", ab.intro_text);
    assert!(ab.intro_text.contains("02.12.2026"), "{}", ab.intro_text);
    let listed = t.core.offers().get(o.id).unwrap().confirmations;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].number, ab.number);
}

#[test]
fn confirm_requires_accepted() {
    let t = issuable_core();
    let o = offer(&t, false);
    match t.core.offers().confirm(o.id, input(&t)).unwrap_err() {
        CoreError::Validation(i) => assert_eq!(
            (i[0].field.as_str(), i[0].message.as_str()),
            ("status", "Nur angenommene Angebote können bestätigt werden")
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn confirmation_is_frozen() {
    let t = issuable_core();
    let o = offer(&t, true);
    let first = t.core.offers().confirm(o.id, input(&t)).unwrap();
    let path = t.dir.path().join(first.pdf_file.clone().unwrap());
    let bytes = std::fs::read(&path).unwrap();
    let second = t.core.offers().confirm(o.id, input(&t)).unwrap();
    assert_ne!(first.number, second.number);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(t.core.offers().confirmations(o.id).unwrap().len(), 2);
}

#[test]
fn confirmation_contains_only_ordered_lines() {
    let t = issuable_core();
    let o = offer(&t, true);
    let ab = t.core.offers().confirm(o.id, input(&t)).unwrap();
    let s = text(&std::fs::read(t.dir.path().join(ab.pdf_file.unwrap())).unwrap());
    assert!(s.contains("Option gewählt"), "{s}");
    assert!(!s.contains("Option abgelehnt"), "{s}");
    assert!(s.contains("Nettobetrag 1.200,00"), "{s}");
}

#[test]
fn confirmation_pdf_title() {
    let t = issuable_core();
    let o = offer(&t, true);
    let ab = t.core.offers().confirm(o.id, input(&t)).unwrap();
    let s = text(&std::fs::read(t.dir.path().join(ab.pdf_file.unwrap())).unwrap());
    assert!(
        s.contains(&format!("Auftragsbestätigung {}", ab.number)),
        "{s}"
    );
    assert!(s.contains("Zu Angebot"), "{s}");
    assert!(!s.contains("Zahlbar"), "{s}");
}

#[test]
fn reopen_blocked_after_confirmation() {
    let t = issuable_core();
    let o = offer(&t, true);
    t.core.offers().confirm(o.id, input(&t)).unwrap();
    match t.core.offers().reopen(o.id).unwrap_err() {
        CoreError::Validation(i) => assert_eq!(
            i[0].message,
            "Angebot hat bereits eine Auftragsbestätigung oder Rechnung"
        ),
        other => panic!("{other:?}"),
    }
}
