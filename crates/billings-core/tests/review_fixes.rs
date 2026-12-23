mod common;

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::invoice::InvoiceStatus;
use billings_core::model::project::{ProjectInput, ProjectRateInput, ProjectStatus};
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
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

fn project(t: &TestCore, customer: Uuid, name: &str, rates: Vec<Uuid>) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: name.into(),
            rates: rates
                .into_iter()
                .map(|a| ProjectRateInput {
                    article_id: a,
                    hourly_rate: None,
                })
                .collect(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn entry(t: &TestCore, project_id: Uuid, article_id: Option<Uuid>) -> Uuid {
    t.core
        .time()
        .create(TimeEntryInput {
            project_id,
            date: d(2026, 11, 3),
            minutes: 60,
            note: "Arbeit".into(),
            article_id,
            billable: true,
            quantity: None,
        })
        .unwrap()
        .id
}

fn bill(
    t: &TestCore,
    project_id: Uuid,
    ids: Vec<Uuid>,
) -> Result<billings_core::model::invoice::Invoice, CoreError> {
    t.core.time().bill(
        BillHoursInput {
            project_id,
            entry_ids: ids,
            grouping: BillGrouping::Single,
            draft_id: None,
            title: None,
            unit_price: None,
            tax_rate: None,
            time_report: false,
            overrides: Vec::new(),
        },
        d(2026, 12, 2),
    )
}

fn input_of(t: &TestCore, id: Uuid) -> ProjectInput {
    let p = t.core.projects().get(id).unwrap();
    ProjectInput {
        customer_id: p.customer_id,
        name: p.name,
        number: p.number,
        status: p.status,
        notes: p.notes,
        budget_amount: p.budget_amount,
        budget_hours: p.budget_hours,
        billing_increment_minutes: p.billing_increment_minutes,
        billable: p.billable,
        start_date: p.start_date,
        end_date: p.end_date,
        color: p.color,
        include_time_report: p.include_time_report,
        rates: p
            .rates
            .iter()
            .map(|r| ProjectRateInput {
                article_id: r.article_id,
                hourly_rate: r.hourly_rate,
            })
            .collect(),
        custom: None,
        contacts: None,
        move_offers: false,
    }
}

#[test]
fn invoice_with_time_cannot_leave_its_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let dev = article(&t, "Entwicklung");
    let a = project(&t, c, "A", vec![dev]);
    let b = project(&t, c, "B", vec![dev]);
    let e = entry(&t, a, None);
    let inv = bill(&t, a, vec![e]).unwrap();
    let expected = (
        "projectId".to_string(),
        "Rechnung enthält erfasste Zeit des Projekts – erst die Stunden-Positionen entfernen"
            .to_string(),
    );
    assert_eq!(
        messages(t.core.invoices().set_project(inv.id, None).unwrap_err())[0],
        expected
    );
    t.core.invoices().issue(inv.id, d(2026, 12, 2)).unwrap();
    assert_eq!(
        messages(t.core.invoices().set_project(inv.id, Some(b)).unwrap_err())[0],
        expected
    );
    assert_eq!(t.core.invoices().get(inv.id).unwrap().project_id, Some(a));
}

#[test]
fn closed_project_can_bill_remaining_hours() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let dev = article(&t, "Entwicklung");
    let p = project(&t, c, "Fertig", vec![dev]);
    let e = entry(&t, p, None);
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                status: ProjectStatus::Closed,
                ..input_of(&t, p)
            },
        )
        .unwrap();
    let inv = bill(&t, p, vec![e]).unwrap();
    assert_eq!(inv.project_id, Some(p));
    assert_eq!(inv.lines.len(), 1);
}

#[test]
fn failed_bill_leaves_no_orphan_draft() {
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
            name: "Ohne Satz".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let e = entry(&t, p, None);
    // Ohne Leistung und ohne Satz scheitert die Abrechnung.
    assert!(bill(&t, p, vec![e]).is_err());
    let drafts = t.core.invoices().list(Some(InvoiceStatus::Draft)).unwrap();
    assert!(drafts.is_empty(), "{drafts:?}");
}

#[test]
fn removing_service_with_open_time_is_blocked() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let dev = article(&t, "Entwicklung");
    let consult = article(&t, "Beratung");
    let p = project(&t, c, "Relaunch", vec![dev, consult]);
    entry(&t, p, Some(consult));
    let mut input = input_of(&t, p);
    input.rates.retain(|r| r.article_id != consult);
    let err = t.core.projects().update(p, input.clone()).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "rates".to_string(),
            "Beratung wird von 1 offenen Zeiteintrag genutzt".to_string()
        )]
    );
    // Ohne offene Zeit darf die Leistung weg.
    let q = project(&t, c, "Leer", vec![dev, consult]);
    let mut input = input_of(&t, q);
    input.rates.retain(|r| r.article_id != consult);
    assert_eq!(t.core.projects().update(q, input).unwrap().rates.len(), 1);
}

#[test]
fn customer_with_only_closed_projects_can_be_deleted() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let p = project(&t, c, "Alt", vec![]);
    let err = t.core.customers().delete(c).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "id".to_string(),
            "Hat laufende Projekte – erst abschließen".to_string()
        )]
    );
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                status: ProjectStatus::Closed,
                ..input_of(&t, p)
            },
        )
        .unwrap();
    t.core.customers().delete(c).unwrap();
}

#[test]
fn switching_to_fixed_price_makes_open_time_nonbillable() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let p = project(&t, c, "Festpreis", vec![]);
    entry(&t, p, None);
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                billable: false,
                ..input_of(&t, p)
            },
        )
        .unwrap();
    let s = t.core.projects().stats(p, d(2026, 12, 2)).unwrap();
    assert_eq!(s.open_minutes, 0);
    assert_eq!(s.nonbillable_minutes, 60);
}

#[test]
fn migration_keeps_existing_invoices() {
    let dir = tempfile::tempdir().unwrap();
    {
        let conn = rusqlite::Connection::open(dir.path().join("billings.sqlite3")).unwrap();
        for sql in [
            include_str!("../src/db/sql/001_init.sql"),
            include_str!("../src/db/sql/002_payment_methods.sql"),
            include_str!("../src/db/sql/003_einvoice.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 3).unwrap();
    }
    {
        // Eine Rechnung im alten Schema anlegen: über einen Core auf Version 3 geht das nicht,
        // daher direkt per SQL mit den Pflichtspalten.
        let conn = rusqlite::Connection::open(dir.path().join("billings.sqlite3")).unwrap();
        conn.execute_batch(
            "INSERT INTO customers (id, customer_number, company_name, contact_name, street, postal_code, city,
               country, email, vat_id, leitweg_id, note, tax_mode, created_at, updated_at)
             VALUES ('00000000-0000-7000-8000-000000000001', '', 'Alt GmbH', '', 'Weg 1', '10115', 'Berlin',
               'DE', '', '', '', '', 'domestic', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
             INSERT INTO invoices (id, status, kind, customer_id, invoice_date, service_time, payment_days,
               created_at, updated_at, payment_methods)
             VALUES ('00000000-0000-7000-8000-000000000002', 'draft', 'invoice',
               '00000000-0000-7000-8000-000000000001', '2026-11-01',
               '{\"type\":\"date\",\"date\":\"2026-11-01\"}', 14,
               '2026-11-01T00:00:00Z', '2026-11-01T00:00:00Z', '[]');
             INSERT INTO invoice_lines (id, invoice_id, position, title, quantity, unit_code, unit_price, tax_rate)
             VALUES ('00000000-0000-7000-8000-000000000003', '00000000-0000-7000-8000-000000000002', 1,
               'Alt', '1', 'HUR', '100', '19');",
        )
        .unwrap();
    }
    let core = Core::open(dir.path()).unwrap();
    let inv = core
        .invoices()
        .get(Uuid::parse_str("00000000-0000-7000-8000-000000000002").unwrap())
        .unwrap();
    assert_eq!(inv.project_id, None);
    assert!(!inv.time_report);
    assert!(inv.lines[0].time_entry_ids.is_empty());
    assert_eq!(inv.totals.net_total, dec!(100));
}
