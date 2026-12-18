mod common;

use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::invoice::{Invoice, LineInput};
use billings_core::model::project::{ProjectInput, ProjectRateInput};
use billings_core::model::time::{BillGrouping, BillHoursInput, BillOverride, TimeEntryInput};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

struct F {
    t: TestCore,
    project: Uuid,
    hour: Uuid,
    day: Uuid,
    flat: Uuid,
    piece: Uuid,
}

fn article(t: &TestCore, title: &str, unit: &str, price: Decimal) -> Uuid {
    t.core
        .articles()
        .create(ArticleInput {
            title: title.into(),
            description: String::new(),
            unit_code: unit.into(),
            unit_price: price,
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id
}

fn fixture() -> F {
    let t = issuable_core();
    let customer = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let hour = article(&t, "Beratung", "HUR", dec!(100));
    let day = article(&t, "Workshop", "DAY", dec!(800));
    let flat = article(&t, "Konzept", "LS", dec!(2500));
    let piece = article(&t, "Lizenz", "H87", dec!(49));
    let rate = |a| ProjectRateInput {
        article_id: a,
        hourly_rate: None,
    };
    let project = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            billing_increment_minutes: 15,
            rates: vec![rate(hour), rate(day), rate(flat), rate(piece)],
            ..Default::default()
        })
        .unwrap()
        .id;
    F {
        t,
        project,
        hour,
        day,
        flat,
        piece,
    }
}

impl F {
    fn input(
        &self,
        service: Uuid,
        minutes: u32,
        quantity: Option<Decimal>,
        d: u32,
    ) -> TimeEntryInput {
        TimeEntryInput {
            project_id: self.project,
            date: common::d(2026, 11, d),
            minutes,
            note: String::new(),
            article_id: Some(service),
            billable: true,
            quantity,
        }
    }

    fn add(&self, service: Uuid, minutes: u32, quantity: Option<Decimal>, d: u32) -> Uuid {
        self.t
            .core
            .time()
            .create(self.input(service, minutes, quantity, d))
            .unwrap()
            .id
    }

    fn bill(
        &self,
        ids: Vec<Uuid>,
        grouping: BillGrouping,
        overrides: Vec<BillOverride>,
    ) -> Result<Invoice, CoreError> {
        self.t.core.time().bill(
            BillHoursInput {
                project_id: self.project,
                entry_ids: ids,
                grouping,
                draft_id: None,
                title: None,
                unit_price: None,
                tax_rate: None,
                time_report: false,
                overrides,
            },
            common::d(2026, 12, 2),
        )
    }
}

fn fields(err: CoreError) -> Vec<String> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| i.field).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

#[test]
fn day_booking_stores_quantity_and_no_minutes() {
    let f = fixture();
    let e =
        f.t.core
            .time()
            .create(f.input(f.day, 0, Some(dec!(2.5)), 3))
            .unwrap();
    assert_eq!((e.quantity, e.minutes), (Some(dec!(2.5)), 0));
}

#[test]
fn non_time_booking_without_quantity_is_refused() {
    let f = fixture();
    let err =
        f.t.core
            .time()
            .create(f.input(f.day, 0, None, 3))
            .unwrap_err();
    assert_eq!(fields(err), vec!["quantity"]);
    let err =
        f.t.core
            .time()
            .create(f.input(f.piece, 0, Some(dec!(0)), 3))
            .unwrap_err();
    assert_eq!(fields(err), vec!["quantity"]);
}

#[test]
fn hour_booking_ignores_a_quantity() {
    let f = fixture();
    let e =
        f.t.core
            .time()
            .create(f.input(f.hour, 90, Some(dec!(3)), 3))
            .unwrap();
    assert_eq!((e.quantity, e.minutes), (None, 90));
}

#[test]
fn day_bookings_bill_as_days_with_the_service_price() {
    let f = fixture();
    let a = f.add(f.day, 0, Some(dec!(1)), 3);
    let b = f.add(f.day, 0, Some(dec!(0.5)), 4);
    let inv = f.bill(vec![a, b], BillGrouping::Single, vec![]).unwrap();
    assert_eq!(inv.lines.len(), 1);
    let l = &inv.lines[0];
    assert_eq!(
        (l.quantity, l.unit_code.as_str(), l.unit_price),
        (dec!(1.5), "DAY", dec!(800))
    );
    assert_eq!(l.net, dec!(1200));
}

#[test]
fn flat_and_quantity_bookings_keep_the_unit_of_their_service() {
    let f = fixture();
    let p = f.add(f.flat, 0, Some(dec!(1)), 3);
    let q = f.add(f.piece, 0, Some(dec!(3)), 3);
    let inv = f.bill(vec![p, q], BillGrouping::PerDay, vec![]).unwrap();
    let by = |title: &str| inv.lines.iter().find(|l| l.title == title).unwrap();
    assert_eq!(
        (by("Konzept").unit_code.as_str(), by("Konzept").quantity),
        ("LS", dec!(1))
    );
    assert_eq!(
        (by("Lizenz").unit_code.as_str(), by("Lizenz").quantity),
        ("H87", dec!(3))
    );
}

#[test]
fn hours_and_days_of_different_services_become_separate_lines() {
    let f = fixture();
    let h = f.add(f.hour, 60, None, 3);
    let d = f.add(f.day, 0, Some(dec!(1)), 3);
    let inv = f.bill(vec![h, d], BillGrouping::Single, vec![]).unwrap();
    let units: Vec<_> = inv.lines.iter().map(|l| l.unit_code.as_str()).collect();
    assert_eq!(units, vec!["HUR", "DAY"]);
}

#[test]
fn day_line_survives_autosave_with_its_quantity_and_unit() {
    let f = fixture();
    let d = f.add(f.day, 0, Some(dec!(2)), 3);
    let inv = f.bill(vec![d], BillGrouping::Single, vec![]).unwrap();
    let lines: Vec<LineInput> = inv
        .lines
        .iter()
        .map(|l| LineInput {
            article_id: l.article_id,
            title: l.title.clone(),
            description: l.description.clone(),
            quantity: dec!(99),
            unit_code: "H87".into(),
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
            time_entry_ids: l.time_entry_ids.clone(),
            offer_line_id: l.offer_line_id,
            quantity_locked: false,
        })
        .collect();
    let saved =
        f.t.core
            .invoices()
            .update_draft(inv.id, draft_input(&inv, lines))
            .unwrap();
    assert_eq!(
        (saved.lines[0].quantity, saved.lines[0].unit_code.as_str()),
        (dec!(2), "DAY")
    );
}

#[test]
fn override_turns_hours_into_a_flat_fee() {
    let f = fixture();
    let a = f.add(f.hour, 60, None, 3);
    let b = f.add(f.hour, 120, None, 4);
    let over = BillOverride {
        article_id: Some(f.hour),
        unit_code: Some("LS".into()),
        quantity: Some(dec!(1)),
        unit_price: Some(dec!(450)),
    };
    let inv = f
        .bill(vec![a, b], BillGrouping::Single, vec![over])
        .unwrap();
    let l = &inv.lines[0];
    assert_eq!(
        (l.quantity, l.unit_code.as_str(), l.unit_price),
        (dec!(1), "LS", dec!(450))
    );
    assert_eq!(l.net, dec!(450));
    // Automatisches Speichern darf die übersteuerte Menge nicht auf Stunden zurückrechnen.
    let lines: Vec<LineInput> = inv
        .lines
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
            quantity_locked: l.quantity_locked,
        })
        .collect();
    let saved =
        f.t.core
            .invoices()
            .update_draft(inv.id, draft_input(&inv, lines))
            .unwrap();
    assert_eq!(
        (saved.lines[0].quantity, saved.lines[0].unit_code.as_str()),
        (dec!(1), "LS")
    );
    assert_eq!(saved.lines[0].time_entry_ids.len(), 2);
}

#[test]
fn override_price_only_keeps_the_computed_quantity() {
    let f = fixture();
    let a = f.add(f.hour, 90, None, 3);
    let over = BillOverride {
        article_id: Some(f.hour),
        unit_code: None,
        quantity: None,
        unit_price: Some(dec!(130)),
    };
    let inv = f.bill(vec![a], BillGrouping::Single, vec![over]).unwrap();
    assert_eq!(
        (
            inv.lines[0].quantity,
            inv.lines[0].unit_price,
            inv.lines[0].quantity_locked
        ),
        (dec!(1.5), dec!(130), false)
    );
}

#[test]
fn quantity_override_needs_a_single_line_per_service() {
    let f = fixture();
    let a = f.add(f.hour, 60, None, 3);
    let b = f.add(f.hour, 60, None, 4);
    let over = BillOverride {
        article_id: Some(f.hour),
        unit_code: None,
        quantity: Some(dec!(1)),
        unit_price: None,
    };
    let err = f
        .bill(vec![a, b], BillGrouping::PerEntry, vec![over])
        .unwrap_err();
    assert_eq!(fields(err), vec!["overrides"]);
}

#[test]
fn unbilled_value_counts_quantity_bookings() {
    let f = fixture();
    f.add(f.day, 0, Some(dec!(2)), 3);
    f.add(f.hour, 60, None, 3);
    let stats =
        f.t.core
            .projects()
            .stats(f.project, common::d(2026, 12, 2))
            .unwrap();
    assert_eq!(stats.unbilled_value, Some(dec!(1700.00)));
}
