mod common;

use billings_core::model::invoice::LineInput;
use billings_core::model::project::{ProjectInput, ProjectStatus};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn project(
    t: &TestCore,
    customer_id: Uuid,
    name: &str,
    amount: Option<Decimal>,
    hours: Option<Decimal>,
) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id,
            name: name.into(),
            budget_amount: amount,
            budget_hours: hours,
            ..Default::default()
        })
        .unwrap()
        .id
}

fn hours(n: Decimal, price: Decimal) -> LineInput {
    line("Entwicklung", n, price, dec!(19))
}

fn issued(t: &TestCore, c: Uuid, p: Uuid, lines: Vec<LineInput>) -> Uuid {
    let inv = draft_with(t, c, Some(p), lines);
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap().id
}

const TODAY: (i32, u32, u32) = (2026, 12, 2);

fn today() -> chrono::NaiveDate {
    d(TODAY.0, TODAY.1, TODAY.2)
}

#[test]
fn billed_counts_issued_net() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", Some(dec!(20000)), Some(dec!(120)));
    issued(&t, c.id, p, vec![hours(dec!(10), dec!(100))]);
    issued(
        &t,
        c.id,
        p,
        vec![
            hours(dec!(5), dec!(100)),
            line("Lizenz", dec!(1), dec!(300), dec!(19)),
        ],
    );
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.billed_net, dec!(1800));
    assert_eq!(s.billed_hours, dec!(16));
    assert_eq!(s.amount_ratio, Some(dec!(0.09)));
    assert_eq!(s.open_gross, dec!(2142));
}

#[test]
fn storno_cancels_out() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", Some(dec!(10000)), None);
    let id = issued(&t, c.id, p, vec![hours(dec!(10), dec!(100))]);
    t.core.invoices().cancel(id, d(2026, 12, 2)).unwrap();
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.billed_net, dec!(0));
    assert_eq!(s.billed_hours, dec!(0));
    assert_eq!(s.open_gross, dec!(0));
}

#[test]
fn drafts_are_planned() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", None, None);
    draft_with(&t, c.id, Some(p), vec![hours(dec!(3), dec!(100))]);
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.planned_net, dec!(300));
    assert_eq!(s.billed_net, dec!(0));
}

#[test]
fn open_gross_excludes_paid() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", None, None);
    let a = issued(&t, c.id, p, vec![hours(dec!(1), dec!(100))]);
    issued(&t, c.id, p, vec![hours(dec!(2), dec!(100))]);
    t.core.invoices().mark_paid(a, d(2026, 12, 2)).unwrap();
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.open_gross, dec!(238));
    assert_eq!(s.billed_net, dec!(300));
}

#[test]
fn hours_only_from_hur_lines() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", None, Some(dec!(10)));
    let mut day = line("Workshop", dec!(1), dec!(800), dec!(19));
    day.unit_code = "DAY".into();
    issued(&t, c.id, p, vec![hours(dec!(2.5), dec!(100)), day]);
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.billed_hours, dec!(2.5));
    assert_eq!(s.hours_ratio, Some(dec!(0.25)));
}

#[test]
fn ratios_and_sorting() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let a = project(&t, c.id, "Zeta", Some(dec!(1000)), None);
    let b = project(&t, c.id, "Beta", Some(dec!(2000)), None);
    let none = project(&t, c.id, "Alpha", None, None);
    issued(&t, c.id, a, vec![hours(dec!(9), dec!(100))]);
    issued(&t, c.id, b, vec![hours(dec!(10), dec!(100))]);
    let ov = t.core.projects().overview(None, false, today()).unwrap();
    let order: Vec<Uuid> = ov.iter().map(|o| o.project.id).collect();
    assert_eq!(order, [a, b, none]);
    assert_eq!(ov[0].stats.amount_ratio, Some(dec!(0.9)));
    assert_eq!(ov[1].stats.amount_ratio, Some(dec!(0.5)));
}

#[test]
fn no_budget_no_ratio() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = project(&t, c.id, "A", None, None);
    let s = t.core.projects().stats(p, today()).unwrap();
    assert_eq!(s.amount_ratio, None);
    assert_eq!(s.hours_ratio, None);
    assert_eq!(s.unbilled_value, None);
}

#[test]
fn overdue_when_end_passed() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let make = |status| {
        t.core
            .projects()
            .create(ProjectInput {
                customer_id: c.id,
                name: "Ende".into(),
                end_date: Some(d(2026, 12, 1)),
                status,
                ..Default::default()
            })
            .unwrap()
            .id
    };
    let active = make(ProjectStatus::Active);
    let closed = make(ProjectStatus::Closed);
    assert!(t.core.projects().stats(active, today()).unwrap().overdue);
    assert!(!t.core.projects().stats(closed, today()).unwrap().overdue);
    assert!(
        !t.core
            .projects()
            .stats(active, d(2026, 12, 1))
            .unwrap()
            .overdue
    );
}

#[test]
fn overview_filters_customer() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let o = t.core.customers().create(customer_input("Other")).unwrap();
    project(&t, c.id, "A", None, None);
    project(&t, o.id, "B", None, None);
    let ov = t
        .core
        .projects()
        .overview(Some(c.id), true, today())
        .unwrap();
    assert_eq!(ov.len(), 1);
    assert_eq!(ov[0].project.customer_id, c.id);
}
