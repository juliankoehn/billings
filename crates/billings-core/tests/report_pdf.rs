mod common;

use billings_core::model::article::ArticleInput;
use billings_core::model::invoice::LineInput;
use billings_core::model::report::{
    ReportBasis, ReportFilter, ReportFormat, ReportGroupBy, ReportPrintOptions,
};
use common::*;
use rust_decimal_macros::dec;

fn nov() -> ReportFilter {
    ReportFilter {
        from: d(2026, 11, 1),
        to: d(2026, 11, 30),
        basis: ReportBasis::InvoiceDate,
        article_ids: Vec::new(),
        customer_ids: Vec::new(),
        project_ids: Vec::new(),
    }
}

fn opts(with_bookings: bool) -> ReportPrintOptions {
    ReportPrintOptions {
        group_by: ReportGroupBy::Service,
        with_bookings,
    }
}

fn text(pdf: &[u8]) -> String {
    let t = pdf_extract::extract_text_from_mem(pdf).unwrap();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Gestellte Rechnung über 1.234,50 € mit dem Produkt „Beratung“; liefert die Nummer.
fn seed(t: &TestCore) -> String {
    let p = t
        .core
        .articles()
        .create(ArticleInput {
            title: "Beratung".into(),
            description: String::new(),
            unit_code: "HUR".into(),
            unit_price: dec!(100),
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id;
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let draft = t.core.invoices().create_draft(c, d(2026, 11, 2)).unwrap();
    let lines = vec![LineInput {
        article_id: Some(p),
        ..line("Workshop", dec!(1), dec!(1234.5), dec!(19))
    }];
    let draft = t
        .core
        .invoices()
        .update_draft(draft.id, draft_input(&draft, lines))
        .unwrap();
    t.core
        .invoices()
        .issue(draft.id, d(2026, 11, 2))
        .unwrap()
        .number
        .unwrap()
}

#[test]
fn pdf_has_title_totals_and_groups() {
    let t = issuable_core();
    seed(&t);
    let s = text(&t.core.reports().pdf(&nov(), &opts(false)).unwrap());
    assert!(s.contains("Auswertung 01.11.2026 – 30.11.2026"), "{s}");
    assert!(s.contains("nach Rechnungsdatum"), "{s}");
    assert!(s.contains("Netto") && s.contains("1.234,50 €"), "{s}");
    assert!(s.contains("Beratung"), "{s}");
    assert!(s.contains("Seite 1 von 1"), "{s}");
}

#[test]
fn pdf_with_bookings_lists_numbers() {
    let t = issuable_core();
    let number = seed(&t);
    let without = text(&t.core.reports().pdf(&nov(), &opts(false)).unwrap());
    assert!(!without.contains(&number), "{without}");
    let with = text(&t.core.reports().pdf(&nov(), &opts(true)).unwrap());
    assert!(with.contains(&number), "{with}");
    assert!(with.contains("Workshop"), "{with}");
}

#[test]
fn pdf_empty_period() {
    let t = issuable_core();
    let s = text(&t.core.reports().pdf(&nov(), &opts(true)).unwrap());
    assert!(s.contains("Keine Buchungen in diesem Zeitraum"), "{s}");
}

#[test]
fn export_writes_each_format() {
    let t = issuable_core();
    seed(&t);
    for (format, check) in [
        (ReportFormat::Csv, b"\xef\xbb\xbfDatum".as_slice()),
        (ReportFormat::Json, b"{".as_slice()),
        (ReportFormat::Pdf, b"%PDF".as_slice()),
    ] {
        let target = t.dir.path().join("out.bin");
        t.core
            .reports()
            .export(&nov(), format, &opts(false), &target)
            .unwrap();
        let bytes = std::fs::read(&target).unwrap();
        assert!(bytes.starts_with(check), "{format:?}");
    }
}

#[test]
#[ignore]
fn write_report_sample() {
    let t = issuable_core();
    seed(&t);
    let pdf = t.core.reports().pdf(&nov(), &opts(true)).unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/report");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("auswertung.pdf"), pdf).unwrap();
}
