mod common;

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::project::{ProjectInput, ProjectRateInput, ProjectStatus};
use billings_core::model::time::TimeEntryInput;
use chrono::{DateTime, TimeZone, Utc};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 2, h, m, s).unwrap()
}

fn project(t: &TestCore, extra: impl FnOnce(ProjectInput) -> ProjectInput) -> Uuid {
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    t.core
        .projects()
        .create(extra(ProjectInput {
            customer_id: c.id,
            name: "Relaunch".into(),
            ..Default::default()
        }))
        .unwrap()
        .id
}

fn entry(project_id: Uuid, minutes: u32) -> TimeEntryInput {
    TimeEntryInput {
        project_id,
        date: d(2026, 12, 1),
        minutes,
        note: "Startseite".into(),
        article_id: None,
        billable: true,
        quantity: None,
    }
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

fn hour_article(t: &TestCore, title: &str) -> Uuid {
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

#[test]
fn create_list_update_delete() {
    let t = core();
    let p = project(&t, |i| i);
    let time = t.core.time();
    let a = time.create(entry(p, 90)).unwrap();
    let b = time
        .create(TimeEntryInput {
            date: d(2026, 12, 2),
            ..entry(p, 30)
        })
        .unwrap();
    let list = time.list(p).unwrap();
    assert_eq!(list.iter().map(|e| e.id).collect::<Vec<_>>(), [b.id, a.id]);
    let u = time
        .update(
            a.id,
            TimeEntryInput {
                note: "Footer".into(),
                ..entry(p, 45)
            },
        )
        .unwrap();
    assert_eq!((u.minutes, u.note.as_str()), (45, "Footer"));
    time.delete(b.id).unwrap();
    assert_eq!(time.list(p).unwrap().len(), 1);
}

#[test]
fn minutes_range_validated() {
    let t = core();
    let p = project(&t, |i| i);
    for m in [0, 1441] {
        let err = t.core.time().create(entry(p, m)).unwrap_err();
        assert_eq!(
            messages(err),
            [(
                "minutes".to_string(),
                "Dauer zwischen 1 Minute und 24 Stunden".to_string()
            )]
        );
    }
}

#[test]
fn closed_project_rejects_time() {
    let t = core();
    let p = project(&t, |i| ProjectInput {
        status: ProjectStatus::Closed,
        ..i
    });
    let err = t.core.time().create(entry(p, 30)).unwrap_err();
    assert_eq!(messages(err)[0].1, "Projekt ist abgeschlossen");
    let err = t.core.time().start(p, at(9, 0, 0)).unwrap_err();
    assert_eq!(messages(err)[0].1, "Projekt ist abgeschlossen");
}

#[test]
fn start_stops_previous_timer() {
    let t = core();
    let p = project(&t, |i| i);
    let c = t.core.customers().create(customer_input("Other")).unwrap();
    let q = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: c.id,
            name: "Zweites".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let first = t.core.time().start(p, at(9, 0, 0)).unwrap();
    t.core.time().start(q, at(9, 30, 0)).unwrap();
    let stopped = t
        .core
        .time()
        .list(p)
        .unwrap()
        .into_iter()
        .find(|e| e.id == first.id)
        .unwrap();
    assert_eq!(stopped.minutes, 30);
    assert!(stopped.running_since.is_none());
    let running = t.core.time().running().unwrap().unwrap();
    assert_eq!(running.entry.project_id, q);
    assert_eq!(running.project_name, "Zweites");
}

#[test]
fn stop_rounds_to_minutes() {
    let t = core();
    let p = project(&t, |i| i);
    t.core.time().start(p, at(10, 0, 0)).unwrap();
    let e = t.core.time().stop(at(10, 44, 31)).unwrap().unwrap();
    assert_eq!(e.minutes, 45);
    assert!(t.core.time().running().unwrap().is_none());
    assert!(t.core.time().stop(at(11, 0, 0)).unwrap().is_none());
    t.core.time().start(p, at(12, 0, 0)).unwrap();
    assert_eq!(
        t.core.time().stop(at(12, 0, 10)).unwrap().unwrap().minutes,
        1
    );
}

#[test]
fn timer_survives_reopen() {
    let t = core();
    let p = project(&t, |i| i);
    t.core.time().start(p, at(8, 0, 0)).unwrap();
    let dir = t.dir;
    drop(t.core);
    let core = Core::open(dir.path()).unwrap();
    let running = core.time().running().unwrap().unwrap();
    assert_eq!(running.entry.project_id, p);
    assert_eq!(
        core.time().stop(at(10, 0, 0)).unwrap().unwrap().minutes,
        120
    );
}

#[test]
fn running_entry_not_counted() {
    let t = core();
    let p = project(&t, |i| ProjectInput {
        budget_hours: Some(dec!(10)),
        ..i
    });
    t.core.time().create(entry(p, 60)).unwrap();
    t.core.time().start(p, at(9, 0, 0)).unwrap();
    let s = t.core.projects().stats(p, d(2026, 12, 2)).unwrap();
    assert_eq!(s.open_minutes, 60);
    let running = t.core.time().running().unwrap().unwrap().entry;
    let err = t.core.time().update(running.id, entry(p, 10)).unwrap_err();
    assert_eq!(messages(err)[0].1, "Timer läuft noch – erst stoppen");
}

#[test]
fn service_defaults_to_first_and_must_belong() {
    let t = core();
    let dev = hour_article(&t, "Entwicklung");
    let consult = hour_article(&t, "Beratung");
    let other = hour_article(&t, "Fremd");
    let p = project(&t, |i| ProjectInput {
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
        ..i
    });
    let e = t.core.time().create(entry(p, 30)).unwrap();
    assert_eq!(e.article_id, Some(dev));
    assert_eq!(e.service_title.as_deref(), Some("Entwicklung"));
    let e = t
        .core
        .time()
        .create(TimeEntryInput {
            article_id: Some(consult),
            ..entry(p, 30)
        })
        .unwrap();
    assert_eq!(e.article_id, Some(consult));
    let err = t
        .core
        .time()
        .create(TimeEntryInput {
            article_id: Some(other),
            ..entry(p, 30)
        })
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "articleId".to_string(),
            "Leistung gehört nicht zum Projekt".to_string()
        )]
    );
    let started = t.core.time().start(p, at(9, 0, 0)).unwrap();
    assert_eq!(started.article_id, Some(dev));
}

#[test]
fn nonbillable_project_forces_nonbillable() {
    let t = core();
    let p = project(&t, |i| ProjectInput {
        billable: false,
        ..i
    });
    let e = t.core.time().create(entry(p, 30)).unwrap();
    assert!(!e.billable);
}

#[test]
fn nonbillable_counts_as_effort_not_open() {
    let t = core();
    let p = project(&t, |i| ProjectInput {
        budget_hours: Some(dec!(10)),
        ..i
    });
    t.core.time().create(entry(p, 60)).unwrap();
    t.core
        .time()
        .create(TimeEntryInput {
            billable: false,
            ..entry(p, 120)
        })
        .unwrap();
    let s = t.core.projects().stats(p, d(2026, 12, 2)).unwrap();
    assert_eq!(s.open_minutes, 60);
    assert_eq!(s.nonbillable_minutes, 120);
    assert_eq!(s.hours_ratio, Some(dec!(0.3)));
}

#[test]
fn weekly_has_12_weeks() {
    let t = core();
    let p = project(&t, |i| i);
    t.core
        .time()
        .create(TimeEntryInput {
            date: d(2026, 12, 1),
            ..entry(p, 60)
        })
        .unwrap();
    t.core
        .time()
        .create(TimeEntryInput {
            date: d(2026, 12, 2),
            ..entry(p, 30)
        })
        .unwrap();
    t.core
        .time()
        .create(TimeEntryInput {
            date: d(2026, 11, 23),
            ..entry(p, 15)
        })
        .unwrap();
    t.core
        .time()
        .create(TimeEntryInput {
            date: d(2026, 1, 5),
            ..entry(p, 999)
        })
        .unwrap();
    let s = t.core.projects().stats(p, d(2026, 12, 2)).unwrap();
    assert_eq!(s.weekly.len(), 12);
    let last = s.weekly.last().unwrap();
    assert_eq!((last.week_start, last.minutes), (d(2026, 11, 30), 90));
    let prev = &s.weekly[10];
    assert_eq!((prev.week_start, prev.minutes), (d(2026, 11, 23), 15));
    assert_eq!(s.weekly[0].week_start, d(2026, 9, 14));
    assert_eq!(s.weekly.iter().map(|w| w.minutes).sum::<u32>(), 105);
}

#[test]
fn project_with_time_cannot_be_deleted() {
    let t = core();
    let p = project(&t, |i| i);
    t.core.time().create(entry(p, 30)).unwrap();
    let err = t.core.projects().delete(p).unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Projekt hat erfasste Zeit – stattdessen abschließen"
    );
}
