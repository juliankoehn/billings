mod common;
use billings_core::model::invoice::{InvoiceStatus, ServiceTime};
use billings_core::model::recurring::{PeriodMode, RecurringInput};
use common::{d, line};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn setup() -> (common::TestCore, Uuid) {
    let t = common::issuable_core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap()
        .id;
    (t, c)
}

fn input(customer_id: Uuid) -> RecurringInput {
    RecurringInput {
        name: "Wartung".into(),
        customer_id,
        attention_id: None,
        project_id: None,
        lines: vec![line("Wartung {Monat}", dec!(2), dec!(100), dec!(19))],
        intro_text: "Für {Monat}".into(),
        closing_text: String::new(),
        payment_days: 14,
        payment_method_ids: Vec::new(),
        buyer_reference: "L-1".into(),
        order_reference: String::new(),
        interval_months: 1,
        day: Some(1),
        next_date: d(2027, 1, 1),
        end_date: None,
        active: true,
        period_mode: PeriodMode::Previous,
    }
}

fn drafts(t: &common::TestCore) -> Vec<billings_core::model::invoice::Invoice> {
    let mut all: Vec<_> = t
        .core
        .invoices()
        .list(None)
        .unwrap()
        .iter()
        .map(|s| t.core.invoices().get(s.id).unwrap())
        .collect();
    all.sort_by_key(|i| match i.service_time {
        ServiceTime::Period { from, .. } => from,
        ServiceTime::Date { date } => date,
    });
    all
}

fn period(from: chrono::NaiveDate, to: chrono::NaiveDate) -> ServiceTime {
    ServiceTime::Period { from, to }
}

#[test]
fn creates_nothing_before_the_date_and_one_draft_when_due() {
    let (t, c) = setup();
    let r = t.core.recurring().create(input(c)).unwrap();
    assert_eq!(r.customer_name, "ACME GmbH");
    assert_eq!(r.net_total, dec!(200));
    assert_eq!(t.core.recurring().generate(d(2026, 12, 31)).unwrap(), 0);
    assert_eq!(t.core.recurring().generate(d(2027, 1, 1)).unwrap(), 1);
    assert_eq!(t.core.recurring().generate(d(2027, 1, 1)).unwrap(), 0);
    let inv = &drafts(&t)[0];
    assert_eq!(inv.status, InvoiceStatus::Draft);
    assert_eq!(inv.invoice_date, d(2027, 1, 1));
    assert_eq!(inv.service_time, period(d(2026, 12, 1), d(2026, 12, 31)));
    assert_eq!(inv.payment_days, 14);
    assert_eq!(inv.buyer_reference, "L-1");
    assert_eq!(inv.lines[0].title, "Wartung {Monat}");
    assert!(t.core.invoices().list(None).unwrap()[0].due_recurring);
    assert_eq!(
        t.core.recurring().get(r.id).unwrap().data.next_date,
        d(2027, 2, 1)
    );
}

#[test]
fn catches_up_missed_dates_with_their_own_periods() {
    let (t, c) = setup();
    t.core.recurring().create(input(c)).unwrap();
    assert_eq!(t.core.recurring().generate(d(2027, 3, 10)).unwrap(), 3);
    let all = drafts(&t);
    assert!(all.iter().all(|i| i.invoice_date == d(2027, 3, 10)));
    assert_eq!(all[2].service_time, period(d(2027, 2, 1), d(2027, 2, 28)));
}

#[test]
fn period_modes_and_longer_intervals() {
    for (mode, months, from, to) in [
        (PeriodMode::Current, 1, d(2027, 1, 1), d(2027, 1, 31)),
        (PeriodMode::Next, 1, d(2027, 2, 1), d(2027, 2, 28)),
        (PeriodMode::Previous, 3, d(2026, 10, 1), d(2026, 12, 31)),
        (PeriodMode::Current, 12, d(2027, 1, 1), d(2027, 12, 31)),
    ] {
        let (t, c) = setup();
        let mut i = input(c);
        i.period_mode = mode;
        i.interval_months = months;
        t.core.recurring().create(i).unwrap();
        t.core.recurring().generate(d(2027, 1, 1)).unwrap();
        assert_eq!(
            drafts(&t)[0].service_time,
            period(from, to),
            "{mode:?} {months}"
        );
    }
}

#[test]
fn day_31_is_clamped_and_restored_and_last_day_stays_last() {
    for day in [Some(31), None] {
        let (t, c) = setup();
        let mut i = input(c);
        i.day = day;
        i.next_date = d(2027, 1, 10);
        let r = t.core.recurring().create(i).unwrap();
        assert_eq!(r.data.next_date, d(2027, 1, 31));
        let next = |today| {
            t.core.recurring().generate(today).unwrap();
            t.core.recurring().get(r.id).unwrap().data.next_date
        };
        assert_eq!(next(d(2027, 1, 31)), d(2027, 2, 28));
        assert_eq!(next(d(2027, 2, 28)), d(2027, 3, 31));
    }
}

#[test]
fn respects_pause_and_end_date() {
    let (t, c) = setup();
    let mut paused = input(c);
    paused.active = false;
    t.core.recurring().create(paused).unwrap();
    let mut ending = input(c);
    ending.end_date = Some(d(2027, 2, 1));
    t.core.recurring().create(ending).unwrap();
    assert_eq!(t.core.recurring().generate(d(2027, 6, 1)).unwrap(), 2);
}

#[test]
fn deleted_recipient_creates_nothing_and_says_why() {
    let (t, c) = setup();
    let r = t.core.recurring().create(input(c)).unwrap();
    assert_eq!(r.problem, None);
    t.core.customers().delete(c).unwrap();
    assert_eq!(t.core.recurring().generate(d(2027, 1, 1)).unwrap(), 0);
    let r = t.core.recurring().get(r.id).unwrap();
    assert_eq!(r.data.next_date, d(2027, 1, 1));
    assert_eq!(r.problem.as_deref(), Some("Empfänger wurde gelöscht"));
}

#[test]
fn closed_project_is_left_out_of_the_draft() {
    let (t, c) = setup();
    let mut p: billings_core::model::project::ProjectInput = serde_json::from_value(
        serde_json::json!({"customerId": c, "name": "Relaunch", "number": "", "status": "active",
            "notes": "", "billingIncrementMinutes": 1, "billable": true, "includeTimeReport": false,
            "color": "", "rates": []}),
    )
    .unwrap();
    let project = t.core.projects().create(p.clone()).unwrap().id;
    let mut i = input(c);
    i.project_id = Some(project);
    t.core.recurring().create(i).unwrap();
    p.status = billings_core::model::project::ProjectStatus::Closed;
    t.core.projects().update(project, p).unwrap();
    assert_eq!(t.core.recurring().generate(d(2027, 1, 1)).unwrap(), 1);
    assert_eq!(drafts(&t)[0].project_id, None);
}

#[test]
fn deleting_keeps_invoices_and_validation_names_the_fields() {
    let (t, c) = setup();
    let r = t.core.recurring().create(input(c)).unwrap();
    t.core.recurring().generate(d(2027, 1, 1)).unwrap();
    t.core.recurring().delete(r.id).unwrap();
    assert!(t.core.recurring().list().unwrap().is_empty());
    assert_eq!(drafts(&t).len(), 1);
    let mut bad = input(c);
    bad.name = " ".into();
    bad.lines.clear();
    bad.interval_months = 0;
    bad.day = Some(32);
    let billings_core::error::CoreError::Validation(issues) =
        t.core.recurring().create(bad).unwrap_err()
    else {
        panic!("Validierungsfehler erwartet")
    };
    let fields: Vec<_> = issues.iter().map(|i| i.field.as_str()).collect();
    assert_eq!(fields, ["name", "lines", "intervalMonths", "day"]);
}

#[test]
fn prefill_from_an_issued_invoice_keeps_variables() {
    let (t, c) = setup();
    let inv = t.core.invoices().create_draft(c, d(2026, 12, 1)).unwrap();
    let mut di = common::draft_input(
        &inv,
        vec![line("Wartung {Monat}", dec!(1), dec!(50), dec!(19))],
    );
    di.intro_text = "Für {Monat}".into();
    t.core.invoices().update_draft(inv.id, di).unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let p = t
        .core
        .recurring()
        .from_invoice(inv.id, d(2026, 12, 15))
        .unwrap();
    assert_eq!(p.name, "ACME GmbH");
    assert_eq!(p.lines[0].title, "Wartung {Monat}");
    assert_eq!(p.intro_text, "Für {Monat}");
    assert_eq!((p.interval_months, p.next_date), (1, d(2027, 1, 15)));
    assert!(t.core.recurring().list().unwrap().is_empty());
}
