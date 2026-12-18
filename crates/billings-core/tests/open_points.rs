mod common;

use billings_core::error::CoreError;
use billings_core::model::project::ProjectInput;
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn setup(increment: u32) -> (TestCore, Uuid, Uuid) {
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
            name: "Wartung".into(),
            billing_increment_minutes: increment,
            ..Default::default()
        })
        .unwrap()
        .id;
    (t, c, p)
}

fn billed(t: &TestCore, p: Uuid, minutes: u32) -> billings_core::model::invoice::Invoice {
    let e = t
        .core
        .time()
        .create(TimeEntryInput {
            project_id: p,
            date: d(2026, 11, 3),
            minutes,
            note: String::new(),
            article_id: None,
            billable: true,
            quantity: None,
        })
        .unwrap()
        .id;
    t.core
        .time()
        .bill(
            BillHoursInput {
                project_id: p,
                entry_ids: vec![e],
                grouping: BillGrouping::Single,
                draft_id: None,
                title: None,
                unit_price: Some(dec!(90)),
                tax_rate: None,
                time_report: true,
                overrides: Vec::new(),
            },
            d(2026, 12, 2),
        )
        .unwrap()
}

#[test]
fn time_report_increment_matches_billed_lines() {
    let (t, _, p) = setup(15);
    let inv = billed(&t, p, 20);
    assert_eq!(inv.lines[0].quantity, dec!(0.5));
    let mut changed = t.core.projects().get(p).unwrap();
    changed.billing_increment_minutes = 30;
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: changed.customer_id,
                name: changed.name,
                number: changed.number,
                billing_increment_minutes: 30,
                ..Default::default()
            },
        )
        .unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    let snap = issued.snapshot.unwrap();
    assert_eq!(snap.lines[0].quantity, dec!(0.5));
    assert_eq!(snap.billing_increment, Some(15));
}

#[test]
fn stale_draft_save_is_rejected() {
    let (t, c, p) = setup(1);
    let first = draft_with(
        &t,
        c,
        Some(p),
        vec![line("Alt", dec!(1), dec!(10), dec!(19))],
    );
    // Ein anderes Fenster/Abrechnen ändert den Entwurf …
    let mut fresh = draft_input(&first, vec![line("Neu", dec!(1), dec!(10), dec!(19))]);
    fresh.expected_updated_at = Some(first.updated_at);
    let second = t.core.invoices().update_draft(first.id, fresh).unwrap();
    // … und der veraltete Stand darf ihn nicht überschreiben.
    let mut stale = draft_input(&first, vec![line("Veraltet", dec!(1), dec!(10), dec!(19))]);
    stale.expected_updated_at = Some(first.updated_at);
    let err = t.core.invoices().update_draft(first.id, stale).unwrap_err();
    match err {
        CoreError::Validation(i) => assert_eq!(
            (i[0].field.as_str(), i[0].message.as_str()),
            (
                "updatedAt",
                "Der Entwurf wurde inzwischen geändert – bitte neu laden"
            )
        ),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        t.core.invoices().get(first.id).unwrap().lines[0].title,
        "Neu"
    );
    // Mit dem aktuellen Stand klappt es.
    let mut ok = draft_input(&second, vec![line("Weiter", dec!(1), dec!(10), dec!(19))]);
    ok.expected_updated_at = Some(second.updated_at);
    t.core.invoices().update_draft(first.id, ok).unwrap();
}
