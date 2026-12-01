mod common;
use billings_core::model::invoice::InvoiceSnapshot;
use billings_core::model::settings::Settings;
use billings_core::pdf::{build_snapshot, render_pdf};
use billings_core::tax::TaxMode;
use common::{d, line};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn settings() -> Settings {
    let mut s = Settings::default();
    s.company.name = "Julian Köhn Software".into();
    s.company.owner_name = "Julian Köhn".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.company.vat_id = "DE123456789".into();
    s.company.email = "rechnung@example.com".into();
    s.bank.iban = "DE02120300000000202051".into();
    s.bank.bic = "BYLADEM1001".into();
    s.bank.bank_name = "Testbank".into();
    s
}

fn snapshot(
    name: &str,
    mode: TaxMode,
    vat_id: &str,
    lines: Vec<billings_core::model::invoice::LineInput>,
) -> InvoiceSnapshot {
    let t = common::core();
    let mut input = common::customer_input(name);
    input.tax_mode = mode;
    input.vat_id = vat_id.into();
    input.country = if mode == TaxMode::EuReverseCharge {
        "AT".into()
    } else {
        "DE".into()
    };
    let c = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .update_draft(inv.id, common::draft_input(&inv, lines))
        .unwrap();
    build_snapshot(&inv, &c, &settings(), "2026-0043", None)
}

fn text(pdf: &[u8]) -> String {
    pdf_extract::extract_text_from_mem(pdf).unwrap()
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn renders_pdfa3_with_core_fields() {
    let snap = snapshot(
        "ACME GmbH",
        TaxMode::Domestic,
        "",
        vec![line("Entwicklung", dec!(1), dec!(1000), dec!(19))],
    );
    let pdf = render_pdf(&snap, None, false).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let raw = String::from_utf8_lossy(&pdf);
    assert!(
        raw.contains("pdfaid:part>3") || raw.contains("pdfaid:part=\"3\""),
        "no PDF/A-3 XMP marker"
    );
    let t = squash(&text(&pdf));
    for needle in [
        "2026-0043",
        "ACME GmbH",
        "1.190,00",
        "USt 19 % auf 1.000,00",
        "215/5555/1234",
        "DE02 1203 0000 0000 2020 51",
        "01.11.2026 – 30.11.2026",
    ] {
        assert!(t.contains(needle), "missing {needle:?} in {t}");
    }
}

#[test]
fn reverse_charge_note_and_vat_ids() {
    let snap = snapshot(
        "EU Ltd",
        TaxMode::EuReverseCharge,
        "ATU12345678",
        vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
    );
    assert_eq!(
        snap.tax_note.as_deref(),
        Some("Steuerschuldnerschaft des Leistungsempfängers (Reverse Charge).")
    );
    let t = squash(&text(&render_pdf(&snap, None, false).unwrap()));
    assert!(
        t.contains("Steuerschuldnerschaft des Leistungsempfängers"),
        "{t}"
    );
    assert!(t.contains("ATU12345678"));
    assert!(t.contains("DE123456789"));
}

#[test]
fn renders_multipage_with_umlauts() {
    let lines = (1..=60)
        .map(|i| {
            line(
                &format!("Position {i}"),
                dec!(1),
                Decimal::from(i),
                dec!(19),
            )
        })
        .collect();
    let snap = snapshot("Müller & Söhne – Größe €", TaxMode::Domestic, "", lines);
    let t = squash(&text(&render_pdf(&snap, None, false).unwrap()));
    assert!(t.contains("Müller & Söhne – Größe €"), "{t}");
    assert!(t.contains("Seite 2 von"));
    assert!(t.contains("Position 60"));
}

#[test]
fn draft_has_watermark() {
    let snap = snapshot(
        "ACME GmbH",
        TaxMode::Domestic,
        "",
        vec![line("X", dec!(1), dec!(1), dec!(19))],
    );
    let t = text(&render_pdf(&snap, None, true).unwrap());
    assert!(t.contains("ENTWURF"));
}

#[test]
fn renders_logo() {
    let snap = snapshot(
        "ACME GmbH",
        TaxMode::Domestic,
        "",
        vec![line("X", dec!(1), dec!(1), dec!(19))],
    );
    let png = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src-tauri/icons/32x32.png"
    ))
    .unwrap();
    assert!(render_pdf(&snap, Some((&png, "png")), false).is_ok());
}

#[test]
#[ignore]
fn write_sample() {
    let lines = vec![
        line("Softwareentwicklung", dec!(32.5), dec!(95), dec!(19)),
        line("Hosting", dec!(1), dec!(29), dec!(19)),
        line("Fachbuch", dec!(1), dec!(49.90), dec!(7)),
    ];
    let snap = snapshot("ACME GmbH", TaxMode::Domestic, "", lines);
    let out = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/sample-invoice.pdf"
    );
    std::fs::write(out, render_pdf(&snap, None, false).unwrap()).unwrap();
}

#[test]
fn preview_pdf_of_draft_has_watermark() {
    let t = common::core();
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
    let pdf = t.core.invoices().preview_pdf(inv.id).unwrap();
    assert!(text(&pdf).contains("ENTWURF"));
}

#[test]
fn preview_svg_renders_pages() {
    let t = common::core();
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
    let pages = t.core.invoices().preview_svg(inv.id).unwrap();
    assert_eq!(pages.len(), 1);
    assert!(pages[0].starts_with("<svg"));
}

#[test]
fn reverse_charge_hides_german_rates() {
    let snap = snapshot(
        "EU Ltd",
        TaxMode::EuReverseCharge,
        "ATU12345678",
        vec![
            line("A", dec!(1), dec!(100), dec!(19)),
            line("B", dec!(1), dec!(50), dec!(7)),
        ],
    );
    let t = squash(&text(&render_pdf(&snap, None, false).unwrap()));
    assert!(!t.contains("19 %"), "{t}");
    assert!(!t.contains("7 %"), "{t}");
}
