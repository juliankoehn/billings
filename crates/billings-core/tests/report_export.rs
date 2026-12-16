mod common;

use billings_core::model::invoice::LineInput;
use billings_core::model::report::{ReportBasis, ReportFilter, ReportFormat};
use billings_core::services::report::ReportService;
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

fn issue(t: &TestCore, lines: Vec<LineInput>) -> String {
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let draft = t.core.invoices().create_draft(c, d(2026, 11, 1)).unwrap();
    let draft = t
        .core
        .invoices()
        .update_draft(draft.id, draft_input(&draft, lines))
        .unwrap();
    t.core
        .invoices()
        .issue(draft.id, d(2026, 11, 1))
        .unwrap()
        .number
        .unwrap()
}

#[test]
fn csv_header_and_rows() {
    let t = issuable_core();
    let number = issue(&t, vec![line("Beratung", dec!(1), dec!(1234.5), dec!(19))]);
    let csv = t.core.reports().csv(&nov()).unwrap();
    assert!(
        csv.starts_with("\u{feff}Datum;Rechnungsnr.;Art;Status;Kunde;Kundennr.;Projekt;Projektnr.;Leistung;Bezeichnung;Menge;Einheit;Einzelpreis;Netto;USt-Satz;Steuerkategorie;Buchungsart\r\n"),
        "{csv}"
    );
    let row = csv.lines().nth(1).unwrap();
    assert!(
        row.starts_with(&format!("01.11.2026;{number};Rechnung;gestellt;ACME GmbH;")),
        "{row}"
    );
    assert!(
        row.ends_with(";Ohne Produkt;Beratung;1;HUR;1.234,50;1.234,50;19;S;Position"),
        "{row}"
    );
}

#[test]
fn csv_quotes_and_bom() {
    let t = issuable_core();
    issue(
        &t,
        vec![line(
            "Beratung; \"Phase 1\"\nÄnderungen",
            dec!(1),
            dec!(10),
            dec!(19),
        )],
    );
    let csv = t.core.reports().csv(&nov()).unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(
        csv.contains(";\"Beratung; \"\"Phase 1\"\"\nÄnderungen\";"),
        "{csv}"
    );
}

#[test]
fn csv_header_only_when_empty() {
    let t = issuable_core();
    let csv = t.core.reports().csv(&nov()).unwrap();
    assert_eq!(csv.lines().count(), 1);
}

#[test]
fn json_shape() {
    let t = issuable_core();
    issue(&t, vec![line("Beratung", dec!(1), dec!(1234.5), dec!(19))]);
    let json = t.core.reports().json(&nov()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["period"]["from"], "2026-11-01");
    assert_eq!(v["period"]["to"], "2026-11-30");
    assert_eq!(v["basis"], "invoiceDate");
    assert!(v["filters"]["articleIds"].as_array().unwrap().is_empty());
    assert_eq!(v["totals"]["net"], "1234.5");
    assert_eq!(v["groups"]["byService"][0]["label"], "Ohne Produkt");
    assert_eq!(v["bookings"][0]["date"], "2026-11-01");
    assert_eq!(v["bookings"][0]["net"], "1234.5");
}

#[test]
fn file_names() {
    let mut f = nov();
    f.from = d(2026, 1, 1);
    f.to = d(2026, 12, 31);
    assert_eq!(
        ReportService::suggested_file_name(&f, ReportFormat::Csv),
        "Auswertung 01.01.2026–31.12.2026.csv"
    );
    assert_eq!(
        ReportService::suggested_file_name(&f, ReportFormat::Pdf),
        "Auswertung 01.01.2026–31.12.2026.pdf"
    );
}

#[test]
fn csv_neutralizes_formula_cells() {
    let t = issuable_core();
    issue(
        &t,
        vec![
            line("- Rabatt", dec!(1), dec!(10), dec!(19)),
            line("=SUM(A1)", dec!(1), dec!(10), dec!(19)),
        ],
    );
    let csv = t.core.reports().csv(&nov()).unwrap();
    assert!(csv.contains(";'- Rabatt;"), "{csv}");
    assert!(csv.contains(";'=SUM(A1);"), "{csv}");
    assert!(!csv.contains(";'1;"), "numbers stay untouched: {csv}");
}

#[test]
fn csv_keeps_precise_unit_price() {
    let t = issuable_core();
    issue(&t, vec![line("Kleinteil", dec!(8), dec!(0.125), dec!(19))]);
    let csv = t.core.reports().csv(&nov()).unwrap();
    assert!(csv.contains(";8;HUR;0,125;1,00;"), "{csv}");
}
