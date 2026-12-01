mod common;
use billings_core::einvoice::{Profile, cii_xml};
use billings_core::model::invoice::InvoiceSnapshot;
use billings_core::model::settings::{PaymentKind, PaymentMethod};
use billings_core::tax::TaxMode;
use common::{d, line};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn issue(
    mode: TaxMode,
    small_business: bool,
    lines: Vec<billings_core::model::invoice::LineInput>,
) -> (common::TestCore, InvoiceSnapshot) {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Beispiel Software GmbH".into();
    s.company.owner_name = "Erika Mustermann".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.phone = "+49 221 123456".into();
    s.company.email = "rechnung@example.com".into();
    s.company.tax_number = "215/5555/1234".into();
    s.company.vat_id = "DE123456789".into();
    s.small_business = small_business;
    s.notes.zero_rate = "Steuerfrei".into();
    s.payment_methods = vec![PaymentMethod {
        id: Uuid::now_v7(),
        kind: PaymentKind::Bank,
        label: "Hauptkonto".into(),
        account_holder: "Beispiel Software GmbH".into(),
        iban: "DE02120300000000202051".into(),
        bic: "BYLADEM1001".into(),
        bank_name: "Testbank".into(),
        paypal_me: String::new(),
        show_qr: true,
        default_on: true,
    }];
    t.core.settings().save(s).unwrap();
    let mut input = common::customer_input("ACME GmbH & Co. KG");
    input.tax_mode = mode;
    input.email = "einkauf@acme.example".into();
    input.leitweg_id = "04011000-12345-34".into();
    if mode == TaxMode::EuReverseCharge {
        input.vat_id = "ATU12345678".into();
        input.country = "AT".into();
    }
    if mode == TaxMode::ThirdCountry {
        input.country = "CH".into();
    }
    let c = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(inv.id, common::draft_input(&inv, lines))
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let snap = issued.snapshot.unwrap();
    (t, snap)
}

fn standard() -> (common::TestCore, InvoiceSnapshot) {
    issue(
        TaxMode::Domestic,
        false,
        vec![
            line(
                "Beratung <Softwareentwicklung>",
                dec!(16.5),
                dec!(180),
                dec!(19),
            ),
            line("Fachbuch", dec!(1), dec!(49.90), dec!(7)),
        ],
    )
}

#[test]
fn domestic_invoice_has_core_fields() {
    let (_t, snap) = standard();
    let xml = cii_xml(&snap, Profile::En16931);
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    for needle in [
        "<ram:ID>urn:cen.eu:en16931:2017</ram:ID>",
        "<ram:ID>2026-0001</ram:ID>",
        "<ram:TypeCode>380</ram:TypeCode>",
        "<udt:DateTimeString format=\"102\">20261201</udt:DateTimeString>",
        "Beratung &lt;Softwareentwicklung&gt;",
        "<ram:BilledQuantity unitCode=\"HUR\">16.5</ram:BilledQuantity>",
        "<ram:CategoryCode>S</ram:CategoryCode>",
        "<ram:RateApplicablePercent>19</ram:RateApplicablePercent>",
        "<ram:RateApplicablePercent>7</ram:RateApplicablePercent>",
        "<ram:ID schemeID=\"VA\">DE123456789</ram:ID>",
        "<ram:ID schemeID=\"FC\">215/5555/1234</ram:ID>",
        "<ram:IBANID>DE02120300000000202051</ram:IBANID>",
        "<ram:TypeCode>58</ram:TypeCode>",
        "<ram:TaxTotalAmount currencyID=\"EUR\">567.79</ram:TaxTotalAmount>",
        "<ram:GrandTotalAmount>3587.69</ram:GrandTotalAmount>",
        "<ram:DuePayableAmount>3587.69</ram:DuePayableAmount>",
        "<ram:StartDateTime><udt:DateTimeString format=\"102\">20261101</udt:DateTimeString></ram:StartDateTime>",
        "<ram:CountryID>DE</ram:CountryID>",
    ] {
        assert!(xml.contains(needle), "missing {needle}\n{xml}");
    }
}

#[test]
fn xrechnung_profile_adds_german_requirements() {
    let (_t, snap) = standard();
    let xml = cii_xml(&snap, Profile::XRechnung);
    for needle in [
        "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0",
        "<ram:BuyerReference>04011000-12345-34</ram:BuyerReference>",
        "<ram:PersonName>Erika Mustermann</ram:PersonName>",
        "<ram:CompleteNumber>+49 221 123456</ram:CompleteNumber>",
        "<ram:URIID schemeID=\"EM\">rechnung@example.com</ram:URIID>",
        "<ram:URIID schemeID=\"EM\">einkauf@acme.example</ram:URIID>",
    ] {
        assert!(xml.contains(needle), "missing {needle}\n{xml}");
    }
}

#[test]
fn reverse_charge_uses_category_ae_with_reason() {
    let (_t, snap) = issue(
        TaxMode::EuReverseCharge,
        false,
        vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
    );
    let xml = cii_xml(&snap, Profile::En16931);
    assert!(xml.contains("<ram:CategoryCode>AE</ram:CategoryCode>"));
    assert!(xml.contains("<ram:ExemptionReasonCode>VATEX-EU-AE</ram:ExemptionReasonCode>"));
    assert!(xml.contains("<ram:ID schemeID=\"VA\">ATU12345678</ram:ID>"));
    assert!(xml.contains("<ram:TaxTotalAmount currencyID=\"EUR\">0.00</ram:TaxTotalAmount>"));
}

#[test]
fn third_country_omits_vat_ids() {
    let (_t, snap) = issue(
        TaxMode::ThirdCountry,
        false,
        vec![line("Beratung", dec!(1), dec!(100), dec!(19))],
    );
    let xml = cii_xml(&snap, Profile::En16931);
    assert!(xml.contains("<ram:CategoryCode>O</ram:CategoryCode>"));
    assert!(!xml.contains("schemeID=\"VA\""), "{xml}");
    assert!(xml.contains("<ram:ID schemeID=\"FC\">215/5555/1234</ram:ID>"));
    assert!(
        xml.contains("<ram:SellerTradeParty><ram:ID>215/5555/1234</ram:ID>"),
        "BR-CO-26 needs a seller id"
    );
    assert!(xml.contains("<ram:CategoryCode>O</ram:CategoryCode><ram:ExemptionReasonCode>VATEX-EU-O</ram:ExemptionReasonCode><ram:RateApplicablePercent>0</ram:RateApplicablePercent>"), "BR-DE-14");
}

#[test]
fn small_business_uses_category_e() {
    let (_t, snap) = issue(
        TaxMode::Domestic,
        true,
        vec![line("Beratung", dec!(1), dec!(100), dec!(19))],
    );
    let xml = cii_xml(&snap, Profile::En16931);
    assert!(xml.contains("<ram:CategoryCode>E</ram:CategoryCode>"));
    assert!(xml.contains("<ram:RateApplicablePercent>0</ram:RateApplicablePercent>"));
    assert!(xml.contains("<ram:ExemptionReason>Gemäß § 19 UStG wird keine Umsatzsteuer berechnet.</ram:ExemptionReason>"));
}

#[test]
fn cancellation_is_a_credit_note_referencing_the_original() {
    let (t, snap) = standard();
    let orig = t.core.invoices().list(None).unwrap()[0].id;
    let storno = t.core.invoices().cancel(orig, d(2026, 12, 2)).unwrap();
    let xml = cii_xml(storno.snapshot.as_ref().unwrap(), Profile::En16931);
    assert!(xml.contains("<ram:TypeCode>381</ram:TypeCode>"), "{xml}");
    assert!(xml.contains(
        "<ram:InvoiceReferencedDocument><ram:IssuerAssignedID>2026-0001</ram:IssuerAssignedID>"
    ));
    assert!(
        xml.contains("<ram:GrandTotalAmount>3587.69</ram:GrandTotalAmount>"),
        "credit note amounts are positive\n{xml}"
    );
    assert!(xml.contains("<ram:BilledQuantity unitCode=\"HUR\">16.5</ram:BilledQuantity>"));
    let _ = snap;
}

#[test]
#[ignore]
fn write_einvoice_samples() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/einvoice");
    std::fs::create_dir_all(dir).unwrap();
    let (t, snap) = standard();
    std::fs::write(
        format!("{dir}/domestic-en16931.xml"),
        cii_xml(&snap, Profile::En16931),
    )
    .unwrap();
    std::fs::write(
        format!("{dir}/domestic-xrechnung.xml"),
        cii_xml(&snap, Profile::XRechnung),
    )
    .unwrap();
    let orig = t.core.invoices().list(None).unwrap()[0].id;
    let storno = t.core.invoices().cancel(orig, d(2026, 12, 2)).unwrap();
    std::fs::write(
        format!("{dir}/storno-xrechnung.xml"),
        cii_xml(storno.snapshot.as_ref().unwrap(), Profile::XRechnung),
    )
    .unwrap();
    for (name, mode, sb) in [
        ("reverse-charge", TaxMode::EuReverseCharge, false),
        ("third-country", TaxMode::ThirdCountry, false),
        ("small-business", TaxMode::Domestic, true),
    ] {
        let (_t, s) = issue(
            mode,
            sb,
            vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
        );
        std::fs::write(
            format!("{dir}/{name}-xrechnung.xml"),
            cii_xml(&s, Profile::XRechnung),
        )
        .unwrap();
    }
}
