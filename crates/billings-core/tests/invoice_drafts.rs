mod common;
use billings_core::error::CoreError;
use billings_core::model::invoice::{InvoiceStatus, ServiceTime};
use billings_core::tax::TaxMode;
use common::{d, line};
use rust_decimal_macros::dec;

#[test]
fn create_draft_defaults() {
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
    assert_eq!(inv.status, InvoiceStatus::Draft);
    assert_eq!(inv.number, None);
    assert_eq!(
        inv.service_time,
        ServiceTime::Period {
            from: d(2026, 11, 1),
            to: d(2026, 11, 30)
        }
    );
    assert_eq!(inv.invoice_date, d(2026, 12, 1));
    assert_eq!(inv.payment_days, 14);
    assert_eq!(inv.due_date, d(2026, 12, 15));
    assert_eq!(inv.customer_name, "ACME GmbH");
    assert!(inv.lines.is_empty());
}

#[test]
fn create_draft_uses_customer_payment_days() {
    let t = common::core();
    let mut input = common::customer_input("ACME GmbH");
    input.payment_days = Some(30);
    let c = t.core.customers().create(input).unwrap();
    assert_eq!(
        t.core
            .invoices()
            .create_draft(c.id, d(2026, 12, 1))
            .unwrap()
            .payment_days,
        30
    );
}

#[test]
fn update_draft_computes_totals() {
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
    let inv = t
        .core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(
                &inv,
                vec![line("Entwicklung", dec!(1), dec!(1000.00), dec!(19))],
            ),
        )
        .unwrap();
    assert_eq!(inv.totals.gross_total, dec!(1190.00));
    assert_eq!(inv.lines.len(), 1);
    assert_eq!(inv.lines[0].net, dec!(1000.00));
    assert_eq!(inv.lines[0].position, 1);
    let listed = t.core.invoices().list(None).unwrap();
    assert_eq!(listed[0].gross_total, dec!(1190.00));
    assert_eq!(listed[0].customer_id, c.id);
}

#[test]
fn update_draft_rejects_too_many_decimals() {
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
    let r = t.core.invoices().update_draft(
        inv.id,
        common::draft_input(&inv, vec![line("X", dec!(1.2345), dec!(1), dec!(19))]),
    );
    match r {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "lines.0.quantity"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn update_draft_rejects_unknown_tax_rate() {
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
    let r = t.core.invoices().update_draft(
        inv.id,
        common::draft_input(&inv, vec![line("X", dec!(1), dec!(1), dec!(16))]),
    );
    assert!(matches!(r, Err(CoreError::Validation(_))));
}

#[test]
fn duplicate_shifts_month() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("Wladimir"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("Retainer", dec!(1), dec!(2500), dec!(19))]),
        )
        .unwrap();
    let dup = t.core.invoices().duplicate(inv.id, d(2027, 1, 2)).unwrap();
    assert_ne!(dup.id, inv.id);
    assert_eq!(dup.status, InvoiceStatus::Draft);
    assert_eq!(dup.invoice_date, d(2027, 1, 2));
    assert_eq!(
        dup.service_time,
        ServiceTime::Period {
            from: d(2026, 12, 1),
            to: d(2026, 12, 31)
        }
    );
    assert_eq!(dup.lines.len(), 1);
    assert_eq!(dup.lines[0].title, "Retainer");
    assert_ne!(dup.lines[0].id, inv.lines[0].id);
    assert_eq!(dup.totals.gross_total, dec!(2975.00));
}

#[test]
fn duplicate_shifts_single_date() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let mut input = common::draft_input(&inv, vec![]);
    input.service_time = ServiceTime::Date {
        date: d(2027, 1, 31),
    };
    t.core.invoices().update_draft(inv.id, input).unwrap();
    let dup = t.core.invoices().duplicate(inv.id, d(2027, 2, 1)).unwrap();
    assert_eq!(
        dup.service_time,
        ServiceTime::Date {
            date: d(2027, 2, 28)
        }
    );
}

#[test]
fn customer_tax_mode_changes_draft_totals() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("EU Ltd"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("X", dec!(1), dec!(100), dec!(19))]),
        )
        .unwrap();
    let mut input = common::customer_input("EU Ltd");
    input.tax_mode = TaxMode::EuReverseCharge;
    input.vat_id = "ATU12345678".into();
    t.core.customers().update(c.id, input).unwrap();
    let inv = t.core.invoices().get(inv.id).unwrap();
    assert_eq!(inv.totals.tax_total, dec!(0));
    assert_eq!(inv.totals.gross_total, dec!(100.00));
}

#[test]
fn delete_draft_removes_it() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core.invoices().delete_draft(inv.id).unwrap();
    assert!(matches!(
        t.core.invoices().get(inv.id),
        Err(CoreError::NotFound)
    ));
}

#[test]
fn period_must_not_end_before_it_starts() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let mut input = common::draft_input(&inv, vec![]);
    input.service_time = ServiceTime::Period {
        from: d(2026, 11, 30),
        to: d(2026, 11, 1),
    };
    match t.core.invoices().update_draft(inv.id, input) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "serviceTime"),
        other => panic!("{other:?}"),
    }
}
