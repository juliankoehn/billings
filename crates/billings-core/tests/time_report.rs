mod common;

use billings_core::model::article::ArticleInput;
use billings_core::model::invoice::{Invoice, LineInput};
use billings_core::model::project::{ProjectInput, ProjectRateInput};
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

struct Fixture {
    t: TestCore,
    customer: Uuid,
    project: Uuid,
    dev: Uuid,
}

fn article(t: &TestCore, title: &str) -> Uuid {
    t.core
        .articles()
        .create(ArticleInput {
            title: title.into(),
            description: String::new(),
            unit_code: "HUR".into(),
            unit_price: dec!(95),
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id
}

fn billed() -> (Fixture, Invoice) {
    let t = issuable_core();
    let customer = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let dev = article(&t, "Entwicklung");
    let consult = article(&t, "Beratung");
    let project = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            billing_increment_minutes: 15,
            rates: vec![
                ProjectRateInput {
                    article_id: dev,
                    hourly_rate: None,
                },
                ProjectRateInput {
                    article_id: consult,
                    hourly_rate: None,
                },
            ],
            ..Default::default()
        })
        .unwrap()
        .id;
    let entry = |day, minutes, note: &str, service| {
        t.core
            .time()
            .create(TimeEntryInput {
                project_id: project,
                date: d(2026, 11, day),
                minutes,
                note: note.into(),
                article_id: service,
                billable: true,
                quantity: None,
            })
            .unwrap()
            .id
    };
    let a = entry(3, 240, "Konzept", None);
    let b = entry(4, 195, "Umsetzung", Some(consult));
    let inv = t
        .core
        .time()
        .bill(
            BillHoursInput {
                project_id: project,
                entry_ids: vec![a, b],
                grouping: BillGrouping::PerDay,
                draft_id: None,
                title: None,
                unit_price: None,
                tax_rate: None,
                time_report: true,
                overrides: Vec::new(),
            },
            d(2026, 12, 2),
        )
        .unwrap();
    (
        Fixture {
            t,
            customer,
            project,
            dev,
        },
        inv,
    )
}

fn same_lines(inv: &Invoice) -> Vec<LineInput> {
    inv.lines
        .iter()
        .map(|l| LineInput {
            article_id: l.article_id,
            title: l.title.clone(),
            description: l.description.clone(),
            quantity: l.quantity,
            unit_code: l.unit_code.clone(),
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
            time_entry_ids: l.time_entry_ids.clone(),
            offer_line_id: l.offer_line_id,
            quantity_locked: false,
        })
        .collect()
}

#[test]
fn time_report_frozen_on_issue() {
    let (f, inv) = billed();
    assert!(inv.time_report);
    let issued = f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let snap = issued.snapshot.unwrap();
    let report = snap.time_report.clone().unwrap();
    assert_eq!(report.len(), 2);
    assert_eq!(
        (
            report[0].service.as_str(),
            report[0].note.as_str(),
            report[0].minutes
        ),
        ("Entwicklung", "Konzept", 240)
    );
    assert_eq!(report[1].service, "Beratung");
    assert_eq!(snap.billing_increment, Some(15));
    f.t.core
        .articles()
        .update(
            f.dev,
            ArticleInput {
                title: "Umbenannt".into(),
                description: String::new(),
                unit_code: "HUR".into(),
                unit_price: dec!(95),
                tax_rate: dec!(19),
                custom: None,
            },
        )
        .unwrap();
    let again = f.t.core.invoices().get(inv.id).unwrap().snapshot.unwrap();
    assert_eq!(again.time_report.unwrap()[0].service, "Entwicklung");
}

#[test]
fn time_report_off_by_default_for_manual_invoices() {
    let (f, _) = billed();
    let inv = draft_with(
        &f.t,
        f.customer,
        Some(f.project),
        vec![line("Pauschale", dec!(1), dec!(500), dec!(19))],
    );
    assert!(!inv.time_report);
    let issued = f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    assert!(issued.snapshot.unwrap().time_report.is_none());
}

#[test]
fn storno_has_no_time_report() {
    let (f, inv) = billed();
    f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let storno = f.t.core.invoices().cancel(inv.id, d(2026, 12, 3)).unwrap();
    assert!(storno.snapshot.unwrap().time_report.is_none());
}

#[test]
fn duplicate_has_no_time_report() {
    let (f, inv) = billed();
    let dup =
        f.t.core
            .invoices()
            .duplicate(inv.id, d(2026, 12, 2))
            .unwrap();
    assert!(!dup.time_report);
}

#[test]
fn pdf_has_time_report_page() {
    let (f, inv) = billed();
    let text = |id| {
        let pdf = f.t.core.invoices().preview_pdf(id).unwrap();
        let t = pdf_extract::extract_text_from_mem(&pdf).unwrap();
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let with = text(inv.id);
    assert!(with.contains("Stundennachweis"), "{with}");
    assert!(with.contains("7:15"), "{with}");
    assert!(
        with.contains("Abgerechnet im Takt von 15 Minuten je Eintrag."),
        "{with}"
    );
    let mut input = draft_input(&inv, same_lines(&inv));
    input.time_report = false;
    f.t.core.invoices().update_draft(inv.id, input).unwrap();
    assert!(!text(inv.id).contains("Stundennachweis"));
}
