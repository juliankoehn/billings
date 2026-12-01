mod common;
use billings_core::error::CoreError;
use billings_core::model::settings::{PaymentKind, PaymentMethod};
use billings_core::payment::{epc_payload, paypal_link, validate_iban};
use common::{d, line};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn bank(label: &str, iban: &str, default_on: bool) -> PaymentMethod {
    PaymentMethod {
        id: Uuid::now_v7(),
        kind: PaymentKind::Bank,
        label: label.into(),
        account_holder: "Julian Köhn".into(),
        iban: iban.into(),
        bic: "BYLADEM1001".into(),
        bank_name: "Testbank".into(),
        paypal_me: String::new(),
        show_qr: true,
        default_on,
    }
}

fn paypal(default_on: bool) -> PaymentMethod {
    PaymentMethod {
        id: Uuid::now_v7(),
        kind: PaymentKind::Paypal,
        label: "PayPal".into(),
        account_holder: String::new(),
        iban: String::new(),
        bic: String::new(),
        bank_name: String::new(),
        paypal_me: "juliankoehn".into(),
        show_qr: true,
        default_on,
    }
}

#[test]
fn epc_payload_follows_girocode_v2() {
    let m = bank("Hauptkonto", "DE02 1203 0000 0000 2020 51", true);
    assert_eq!(
        epc_payload(&m, dec!(1190.00), "Rechnung 2026-0043").unwrap(),
        "BCD\n002\n1\nSCT\nBYLADEM1001\nJulian Köhn\nDE02120300000000202051\nEUR1190.00\n\n\nRechnung 2026-0043"
    );
    assert!(epc_payload(&m, dec!(-10), "x").is_none());
}

#[test]
fn paypal_link_contains_amount() {
    assert_eq!(
        paypal_link(&paypal(true), dec!(1190.5)),
        "https://paypal.me/juliankoehn/1190.50EUR"
    );
}

#[test]
fn iban_checksum_is_validated() {
    assert!(validate_iban("DE02 1203 0000 0000 2020 51"));
    assert!(!validate_iban("DE03 1203 0000 0000 2020 51"));
}

#[test]
fn settings_reject_invalid_payment_methods() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.payment_methods = vec![bank("Konto", "DE00 1234", true)];
    match t.core.settings().save(s) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "paymentMethods.0.iban"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn legacy_bank_becomes_a_payment_method() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.bank.iban = "DE02120300000000202051".into();
    s.bank.bank_name = "Altbank".into();
    s.payment_methods.clear();
    t.core.settings().save(s).unwrap();
    let s = t.core.settings().get().unwrap();
    assert_eq!(s.payment_methods.len(), 1);
    assert_eq!(s.payment_methods[0].iban, "DE02120300000000202051");
    assert!(s.payment_methods[0].default_on);
    let again = t.core.settings().get().unwrap();
    assert_eq!(again.payment_methods[0].id, s.payment_methods[0].id);
}

fn setup_with_methods() -> (
    common::TestCore,
    PaymentMethod,
    PaymentMethod,
    PaymentMethod,
) {
    let t = common::core();
    let main = bank("Hauptkonto", "DE02120300000000202051", true);
    let second = bank("Geschäftskonto", "DE89370400440532013000", false);
    let pp = paypal(true);
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Julian Köhn Software".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.payment_methods = vec![main.clone(), second.clone(), pp.clone()];
    t.core.settings().save(s).unwrap();
    (t, main, second, pp)
}

#[test]
fn drafts_take_defaults_or_customer_override() {
    let (t, main, second, pp) = setup_with_methods();
    let a = t
        .core
        .customers()
        .create(common::customer_input("A"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(a.id, d(2026, 12, 1))
        .unwrap();
    assert_eq!(inv.payment_method_ids, vec![main.id, pp.id]);

    let mut input = common::customer_input("B");
    input.payment_method_ids = Some(vec![second.id]);
    let b = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(b.id, d(2026, 12, 1))
        .unwrap();
    assert_eq!(inv.payment_method_ids, vec![second.id]);

    let mut di = common::draft_input(&inv, vec![line("X", dec!(1), dec!(10), dec!(19))]);
    di.payment_method_ids = vec![pp.id];
    let inv = t.core.invoices().update_draft(inv.id, di).unwrap();
    assert_eq!(inv.payment_method_ids, vec![pp.id]);
    let dup = t.core.invoices().duplicate(inv.id, d(2027, 1, 2)).unwrap();
    assert_eq!(dup.payment_method_ids, vec![pp.id]);
}

#[test]
fn issued_invoice_carries_payment_methods_and_qr_codes() {
    let (t, main, _, pp) = setup_with_methods();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("Beratung", dec!(1), dec!(1000), dec!(19))]),
        )
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let snap = issued.snapshot.unwrap();
    assert_eq!(snap.payments.len(), 2);
    assert_eq!(snap.payments[0].iban, main.iban);
    assert!(
        snap.payments[0]
            .qr_payload
            .as_ref()
            .unwrap()
            .contains("EUR1190.00")
    );
    assert_eq!(
        snap.payments[1].qr_payload.as_deref(),
        Some("https://paypal.me/juliankoehn/1190.00EUR")
    );
    let _ = pp;
    let pdf = std::fs::read(t.dir.path().join(issued.pdf_file.unwrap())).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains("DE02 1203 0000 0000 2020 51"), "{text}");
    assert!(text.contains("paypal.me/juliankoehn"), "{text}");
}

#[test]
fn issuing_requires_a_payment_method() {
    let (t, ..) = setup_with_methods();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let mut di = common::draft_input(&inv, vec![line("X", dec!(1), dec!(10), dec!(19))]);
    di.payment_method_ids = vec![];
    t.core.invoices().update_draft(inv.id, di).unwrap();
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    assert!(
        check.issues.iter().any(|i| i.field == "paymentMethods"),
        "{:?}",
        check.issues
    );
}

#[test]
#[ignore]
fn write_payment_sample() {
    let (t, ..) = setup_with_methods();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Beispiel Software GmbH".into();
    s.company.managing_directors = "Erika Mustermann".into();
    s.company.register_court = "Amtsgericht Köln".into();
    s.company.register_number = "HRB 123456".into();
    s.company.vat_id = "DE123456789".into();
    s.company.email = "rechnung@example.com".into();
    for m in &mut s.payment_methods {
        m.account_holder = "Beispiel Software GmbH".into();
        if m.paypal_me == "juliankoehn" {
            m.paypal_me = "beispiel".into();
        }
    }
    t.core.settings().save(s).unwrap();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(
                &inv,
                vec![line(
                    "Beratung / Softwareentwicklung",
                    dec!(16.5),
                    dec!(180),
                    dec!(19),
                )],
            ),
        )
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    std::fs::copy(
        t.dir.path().join(issued.pdf_file.unwrap()),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/sample-payment.pdf"
        ),
    )
    .unwrap();
}
