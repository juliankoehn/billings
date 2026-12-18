mod common;

use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::project::{ProjectInput, ProjectRateInput};
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use billings_core::services::time::billed_hours;
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

struct Fixture {
    t: TestCore,
    customer: Uuid,
    project: Uuid,
    dev: Uuid,
    consult: Uuid,
}

fn article(t: &TestCore, title: &str, price: Decimal) -> Uuid {
    t.core
        .articles()
        .create(ArticleInput {
            title: title.into(),
            description: String::new(),
            unit_code: "HUR".into(),
            unit_price: price,
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id
}

fn fixture(increment: u32) -> Fixture {
    let t = issuable_core();
    let customer = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let dev = article(&t, "Entwicklung", dec!(95));
    let consult = article(&t, "Beratung", dec!(110));
    let project = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            billing_increment_minutes: increment,
            rates: vec![
                ProjectRateInput {
                    article_id: dev,
                    hourly_rate: None,
                },
                ProjectRateInput {
                    article_id: consult,
                    hourly_rate: Some(dec!(120)),
                },
            ],
            ..Default::default()
        })
        .unwrap()
        .id;
    Fixture {
        t,
        customer,
        project,
        dev,
        consult,
    }
}

impl Fixture {
    fn entry(&self, day: u32, minutes: u32, note: &str, service: Option<Uuid>) -> Uuid {
        self.t
            .core
            .time()
            .create(TimeEntryInput {
                project_id: self.project,
                date: d(2026, 11, day),
                minutes,
                note: note.into(),
                article_id: service,
                billable: true,
                quantity: None,
            })
            .unwrap()
            .id
    }

    fn bill(
        &self,
        ids: Vec<Uuid>,
        grouping: BillGrouping,
        draft: Option<Uuid>,
    ) -> Result<billings_core::model::invoice::Invoice, CoreError> {
        self.t.core.time().bill(
            BillHoursInput {
                project_id: self.project,
                entry_ids: ids,
                grouping,
                draft_id: draft,
                title: None,
                unit_price: None,
                tax_rate: None,
                time_report: false,
                overrides: Vec::new(),
            },
            d(2026, 12, 2),
        )
    }

    fn invoice_of(&self, entry: Uuid) -> Option<Uuid> {
        self.t
            .core
            .time()
            .list(self.project)
            .unwrap()
            .into_iter()
            .find(|e| e.id == entry)
            .unwrap()
            .invoice_id
    }
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

#[test]
fn rounding_per_entry_then_sum() {
    assert_eq!(billed_hours(&[20, 20, 20], 1), dec!(1.00));
    assert_eq!(billed_hours(&[20], 15), dec!(0.50));
    assert_eq!(billed_hours(&[7, 8], 15), dec!(0.50));
    assert_eq!(billed_hours(&[1], 1), dec!(0.02));
    assert_eq!(billed_hours(&[45], 30), dec!(1.00));
}

#[test]
fn bill_creates_draft_per_day() {
    let f = fixture(1);
    let a = f.entry(3, 90, "Startseite", None);
    let b = f.entry(3, 30, "Footer", None);
    let c = f.entry(4, 60, "", None);
    let inv = f.bill(vec![a, b, c], BillGrouping::PerDay, None).unwrap();
    assert_eq!(inv.customer_id, f.customer);
    assert_eq!(inv.project_id, Some(f.project));
    assert_eq!(inv.lines.len(), 2);
    assert_eq!(inv.lines[0].quantity, dec!(2));
    assert_eq!(inv.lines[0].title, "Entwicklung");
    assert_eq!(inv.lines[0].unit_price, dec!(95));
    assert_eq!(inv.lines[0].unit_code, "HUR");
    assert_eq!(inv.lines[0].article_id, Some(f.dev));
    assert_eq!(inv.lines[0].description, "03.11.2026: Startseite; Footer");
    assert_eq!(inv.lines[1].quantity, dec!(1));
    assert_eq!(inv.lines[1].description, "04.11.2026");
    for e in [a, b, c] {
        assert_eq!(f.invoice_of(e), Some(inv.id));
    }
}

#[test]
fn bill_per_entry_and_single() {
    let f = fixture(1);
    let a = f.entry(3, 90, "Startseite", None);
    let b = f.entry(4, 30, "Footer", None);
    let inv = f.bill(vec![a, b], BillGrouping::PerEntry, None).unwrap();
    assert_eq!(inv.lines.len(), 2);
    assert_eq!(inv.lines[0].description, "03.11.2026 – Startseite");
    let f = fixture(1);
    let a = f.entry(3, 90, "Startseite", None);
    let b = f.entry(4, 30, "Footer", None);
    let inv = f.bill(vec![a, b], BillGrouping::Single, None).unwrap();
    assert_eq!(inv.lines.len(), 1);
    assert_eq!(inv.lines[0].quantity, dec!(2));
    assert_eq!(
        inv.lines[0].description,
        "03.11.2026 – Startseite\n04.11.2026 – Footer"
    );
}

#[test]
fn bill_groups_by_service_with_project_rate() {
    let f = fixture(1);
    let a = f.entry(3, 60, "Code", Some(f.dev));
    let b = f.entry(3, 30, "Call", Some(f.consult));
    let inv = f.bill(vec![b, a], BillGrouping::Single, None).unwrap();
    assert_eq!(inv.lines.len(), 2);
    assert_eq!(
        (inv.lines[0].title.as_str(), inv.lines[0].unit_price),
        ("Entwicklung", dec!(95))
    );
    assert_eq!(
        (inv.lines[1].title.as_str(), inv.lines[1].unit_price),
        ("Beratung", dec!(120))
    );
    assert_eq!(inv.lines[1].quantity, dec!(0.5));
}

#[test]
fn bill_appends_to_existing_draft() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let first = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let b = f.entry(4, 30, "", None);
    let again = f
        .bill(vec![b], BillGrouping::Single, Some(first.id))
        .unwrap();
    assert_eq!(again.id, first.id);
    assert_eq!(again.lines.len(), 2);
    assert_eq!(f.invoice_of(a), Some(first.id));
    assert_eq!(f.invoice_of(b), Some(first.id));
}

#[test]
fn removing_hour_line_releases_entries() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let input = draft_input(&inv, vec![line("Sonstiges", dec!(1), dec!(10), dec!(19))]);
    f.t.core.invoices().update_draft(inv.id, input).unwrap();
    assert_eq!(f.invoice_of(a), None);
}

#[test]
fn autosave_keeps_links_and_quantity() {
    let f = fixture(15);
    let a = f.entry(3, 20, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    assert_eq!(inv.lines[0].quantity, dec!(0.5));
    let mut lines: Vec<_> = inv
        .lines
        .iter()
        .map(|l| billings_core::model::invoice::LineInput {
            article_id: l.article_id,
            title: "Umbenannt".into(),
            description: l.description.clone(),
            quantity: dec!(99),
            unit_code: "DAY".into(),
            unit_price: dec!(100),
            tax_rate: l.tax_rate,
            time_entry_ids: l.time_entry_ids.clone(),
            offer_line_id: l.offer_line_id,
            quantity_locked: l.quantity_locked,
        })
        .collect();
    lines.push(line("Extra", dec!(1), dec!(10), dec!(19)));
    let saved =
        f.t.core
            .invoices()
            .update_draft(inv.id, draft_input(&inv, lines))
            .unwrap();
    assert_eq!(saved.lines[0].title, "Umbenannt");
    assert_eq!(saved.lines[0].quantity, dec!(0.5));
    assert_eq!(saved.lines[0].unit_code, "HUR");
    assert_eq!(saved.lines[0].unit_price, dec!(100));
    assert_eq!(saved.lines[0].time_entry_ids, vec![a]);
    assert_eq!(f.invoice_of(a), Some(inv.id));
}

#[test]
fn entry_cannot_be_billed_twice() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let first = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let err = f.bill(vec![a], BillGrouping::Single, None).unwrap_err();
    assert_eq!(messages(err)[0].1, "Zeit ist bereits abgerechnet");
    let other = draft_with(&f.t, f.customer, Some(f.project), vec![]);
    let mut stolen = line("Gestohlen", dec!(1), dec!(95), dec!(19));
    stolen.time_entry_ids = vec![a];
    let err =
        f.t.core
            .invoices()
            .update_draft(other.id, draft_input(&other, vec![stolen]))
            .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "lines".to_string(),
            "Zeit ist bereits abgerechnet".to_string()
        )]
    );
    assert_eq!(f.invoice_of(a), Some(first.id));
}

#[test]
fn delete_draft_releases_entries() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    f.t.core.invoices().delete_draft(inv.id).unwrap();
    assert_eq!(f.invoice_of(a), None);
}

#[test]
fn customer_change_blocked_with_hour_lines() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let other =
        f.t.core
            .customers()
            .create(customer_input("Andere"))
            .unwrap();
    let mut input = draft_input(
        &inv,
        inv.lines
            .iter()
            .map(|l| billings_core::model::invoice::LineInput {
                article_id: l.article_id,
                title: l.title.clone(),
                description: l.description.clone(),
                quantity: l.quantity,
                unit_code: l.unit_code.clone(),
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                time_entry_ids: l.time_entry_ids.clone(),
                offer_line_id: l.offer_line_id,
                quantity_locked: l.quantity_locked,
            })
            .collect(),
    );
    input.customer_id = other.id;
    input.project_id = None;
    let err =
        f.t.core
            .invoices()
            .update_draft(inv.id, input.clone())
            .unwrap_err();
    assert_eq!(
        messages(err)[0],
        (
            "customerId".into(),
            "Erst die Stunden-Positionen entfernen".into()
        )
    );
    input.customer_id = inv.customer_id;
    let err = f.t.core.invoices().update_draft(inv.id, input).unwrap_err();
    assert_eq!(
        messages(err)[0],
        (
            "projectId".into(),
            "Erst die Stunden-Positionen entfernen".into()
        )
    );
}

#[test]
fn duplicate_and_cancel_drop_time_links() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let dup =
        f.t.core
            .invoices()
            .duplicate(inv.id, d(2026, 12, 2))
            .unwrap();
    assert!(dup.lines.iter().all(|l| l.time_entry_ids.is_empty()));
    f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let storno = f.t.core.invoices().cancel(inv.id, d(2026, 12, 3)).unwrap();
    assert!(storno.lines.iter().all(|l| l.time_entry_ids.is_empty()));
    assert_eq!(f.invoice_of(a), Some(inv.id));
}

#[test]
fn issued_entries_stay_locked() {
    let f = fixture(1);
    let a = f.entry(3, 60, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let err = f.t.core.time().delete(a).unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Zeit ist abgerechnet – erst die Position aus der Rechnung entfernen"
    );
    let e = f.t.core.time().list(f.project).unwrap().remove(0);
    assert_eq!(
        e.invoice_number.as_deref().map(|n| !n.is_empty()),
        Some(true)
    );
}

#[test]
fn nonbillable_entries_rejected() {
    let f = fixture(1);
    let a =
        f.t.core
            .time()
            .create(TimeEntryInput {
                project_id: f.project,
                date: d(2026, 11, 3),
                minutes: 30,
                note: String::new(),
                article_id: None,
                billable: false,
                quantity: None,
            })
            .unwrap()
            .id;
    let err = f.bill(vec![a], BillGrouping::Single, None).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "entryIds".to_string(),
            "Zeit ist nicht abrechenbar".to_string()
        )]
    );
}

#[test]
fn bill_without_services_needs_rate() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let p = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: c,
            name: "Ohne".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let e = t
        .core
        .time()
        .create(TimeEntryInput {
            project_id: p,
            date: d(2026, 11, 3),
            minutes: 60,
            note: String::new(),
            article_id: None,
            billable: true,
            quantity: None,
        })
        .unwrap()
        .id;
    let input = BillHoursInput {
        project_id: p,
        entry_ids: vec![e],
        grouping: BillGrouping::Single,
        draft_id: None,
        title: None,
        unit_price: None,
        tax_rate: None,
        time_report: true,
        overrides: Vec::new(),
    };
    let err = t
        .core
        .time()
        .bill(input.clone(), d(2026, 12, 2))
        .unwrap_err();
    assert_eq!(
        messages(err),
        [("unitPrice".to_string(), "Stundensatz fehlt".to_string())]
    );
    let inv = t
        .core
        .time()
        .bill(
            BillHoursInput {
                unit_price: Some(dec!(80)),
                ..input
            },
            d(2026, 12, 2),
        )
        .unwrap();
    assert_eq!(
        (inv.lines[0].title.as_str(), inv.lines[0].unit_price),
        ("Stunden", dec!(80))
    );
    assert!(inv.time_report);
}

#[test]
fn stats_count_billed_hours_after_issue() {
    let f = fixture(15);
    let a = f.entry(3, 50, "", None);
    let inv = f.bill(vec![a], BillGrouping::Single, None).unwrap();
    let s =
        f.t.core
            .projects()
            .stats(f.project, d(2026, 12, 2))
            .unwrap();
    assert_eq!(s.open_minutes, 0);
    assert_eq!(s.planned_net, dec!(95));
    f.t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let s =
        f.t.core
            .projects()
            .stats(f.project, d(2026, 12, 2))
            .unwrap();
    assert_eq!(s.billed_hours, dec!(1));
}
