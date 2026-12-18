mod common;

use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::project::{ProjectInput, ProjectRateInput, ProjectStatus};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn input(customer_id: Uuid, name: &str) -> ProjectInput {
    ProjectInput {
        customer_id,
        name: name.into(),
        ..Default::default()
    }
}

fn field(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(issues) => issues.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

fn hour_article(t: &TestCore, title: &str, price: rust_decimal::Decimal) -> Uuid {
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

#[test]
fn create_and_get_project() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = t
        .core
        .projects()
        .create(ProjectInput {
            number: "P-7".into(),
            budget_amount: Some(dec!(20000)),
            budget_hours: Some(dec!(120)),
            start_date: Some(d(2026, 11, 1)),
            end_date: Some(d(2027, 2, 28)),
            ..input(c.id, "Website-Relaunch")
        })
        .unwrap();
    let got = t.core.projects().get(p.id).unwrap();
    assert_eq!(got.name, "Website-Relaunch");
    assert_eq!(got.number, "P-7");
    assert_eq!(got.customer_name, "ACME GmbH");
    assert_eq!(got.status, ProjectStatus::Active);
    assert_eq!(got.budget_amount, Some(dec!(20000)));
    assert_eq!(got.budget_hours, Some(dec!(120)));
    assert_eq!(got.billing_increment_minutes, 1);
    assert!(got.billable);
    assert!(got.include_time_report);
    assert!(billings_core::model::project::PROJECT_COLORS.contains(&got.color.as_str()));
}

#[test]
fn validation() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let day = t
        .core
        .articles()
        .create(ArticleInput {
            title: "Tagessatz".into(),
            description: String::new(),
            unit_code: "DAY".into(),
            unit_price: dec!(800),
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap();
    let hour = hour_article(&t, "Entwicklung", dec!(95));
    let bad = ProjectInput {
        name: "  ".into(),
        billing_increment_minutes: 7,
        budget_amount: Some(dec!(0)),
        budget_hours: Some(dec!(-1)),
        start_date: Some(d(2026, 12, 1)),
        end_date: Some(d(2026, 11, 1)),
        color: "#123456".into(),
        rates: vec![
            ProjectRateInput {
                article_id: day.id,
                hourly_rate: None,
            },
            ProjectRateInput {
                article_id: hour,
                hourly_rate: None,
            },
            ProjectRateInput {
                article_id: hour,
                hourly_rate: None,
            },
        ],
        ..input(c.id, "x")
    };
    let issues = field(t.core.projects().create(bad).unwrap_err());
    let has = |f: &str, m: &str| issues.iter().any(|(a, b)| a == f && b == m);
    assert!(has("name", "Name fehlt"), "{issues:?}");
    assert!(has(
        "billingIncrementMinutes",
        "Takt muss 1, 5, 15 oder 30 Minuten sein"
    ));
    assert!(has("budgetAmount", "Budget muss größer als 0 sein"));
    assert!(has("budgetHours", "Budget muss größer als 0 sein"));
    assert!(has("endDate", "Ende liegt vor dem Start"));
    assert!(has("color", "Unbekannte Farbe"));
    // Tages-, Mengen- und Pauschal-Leistungen sind erlaubt; nur doppelte Leistungen nicht.
    assert!(!has("rates", "Leistung nicht gefunden"));
    assert_eq!(
        issues.iter().filter(|(f, _)| f == "rates").count(),
        1,
        "{issues:?}"
    );
    assert!(has("rates", "Leistung ist doppelt"));

    let missing = t.core.projects().create(input(Uuid::now_v7(), "x"));
    assert!(matches!(missing, Err(CoreError::NotFound)));
}

#[test]
fn list_filters_closed_and_customer() {
    let t = core();
    let k1 = t.core.customers().create(customer_input("Eins")).unwrap();
    let k2 = t.core.customers().create(customer_input("Zwei")).unwrap();
    let projects = t.core.projects();
    projects.create(input(k1.id, "B-Projekt")).unwrap();
    projects
        .create(ProjectInput {
            status: ProjectStatus::Closed,
            ..input(k1.id, "A-Projekt")
        })
        .unwrap();
    projects.create(input(k2.id, "C-Projekt")).unwrap();
    assert_eq!(projects.list(None, false).unwrap().len(), 2);
    let all = projects.list(None, true).unwrap();
    assert_eq!(
        all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["A-Projekt", "B-Projekt", "C-Projekt"]
    );
    let only = projects.list(Some(k1.id), true).unwrap();
    assert!(only.iter().all(|p| p.customer_id == k1.id));
    assert_eq!(only.len(), 2);
}

#[test]
fn update_and_change_customer_without_invoices() {
    let t = core();
    let k1 = t.core.customers().create(customer_input("Eins")).unwrap();
    let k2 = t.core.customers().create(customer_input("Zwei")).unwrap();
    let p = t.core.projects().create(input(k1.id, "Alt")).unwrap();
    let u = t
        .core
        .projects()
        .update(
            p.id,
            ProjectInput {
                color: p.color.clone(),
                ..input(k2.id, "Neu")
            },
        )
        .unwrap();
    assert_eq!(u.name, "Neu");
    assert_eq!(u.customer_id, k2.id);
    assert_eq!(u.color, p.color);
}

#[test]
fn delete_empty_project() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let p = t.core.projects().create(input(c.id, "Leer")).unwrap();
    t.core.projects().delete(p.id).unwrap();
    assert!(matches!(
        t.core.projects().get(p.id),
        Err(CoreError::NotFound)
    ));
}

#[test]
fn rates_from_catalog() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let dev = hour_article(&t, "Entwicklung", dec!(95));
    let consult = hour_article(&t, "Beratung", dec!(110));
    let p = t
        .core
        .projects()
        .create(ProjectInput {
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
            ..input(c.id, "Relaunch")
        })
        .unwrap();
    assert_eq!(p.rates.len(), 2);
    assert_eq!(p.rates[0].title, "Entwicklung");
    assert_eq!(p.rates[0].effective_rate, dec!(95));
    assert_eq!(p.rates[0].tax_rate, dec!(19));
    assert_eq!(p.rates[1].effective_rate, dec!(120));
    assert_eq!(p.rates[1].catalog_price, dec!(110));

    let mut changed = t.core.articles().get(dev).unwrap();
    changed.unit_price = dec!(100);
    t.core
        .articles()
        .update(
            dev,
            ArticleInput {
                title: changed.title,
                description: changed.description,
                unit_code: changed.unit_code,
                unit_price: changed.unit_price,
                tax_rate: changed.tax_rate,
                custom: None,
            },
        )
        .unwrap();
    assert_eq!(
        t.core.projects().get(p.id).unwrap().rates[0].effective_rate,
        dec!(100)
    );
}

#[test]
fn catalog_product_used_by_project_cannot_be_deleted() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let dev = hour_article(&t, "Entwicklung", dec!(95));
    t.core
        .projects()
        .create(ProjectInput {
            rates: vec![ProjectRateInput {
                article_id: dev,
                hourly_rate: None,
            }],
            ..input(c.id, "Website-Relaunch")
        })
        .unwrap();
    let issues = field(t.core.articles().delete(dev).unwrap_err());
    assert_eq!(
        issues,
        [(
            "id".to_string(),
            "Produkt wird in Projekten verwendet: Website-Relaunch".to_string()
        )]
    );
}

#[test]
fn customer_with_project_cannot_be_deleted() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    t.core.projects().create(input(c.id, "Relaunch")).unwrap();
    let issues = field(t.core.customers().delete(c.id).unwrap_err());
    assert_eq!(
        issues,
        [(
            "id".to_string(),
            "Hat laufende Projekte – erst abschließen".to_string()
        )]
    );
}
