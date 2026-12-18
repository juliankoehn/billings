mod common;

use billings_core::error::CoreError;
use billings_core::model::activity::{
    Activity, ActivityBucket, ActivityEntity, ActivityFilter, ActivityInput, ActivityLink,
    ActivityTypeInput,
};
use billings_core::model::crm::CrmColor;
use billings_core::model::custom::{CustomModel, CustomValue, CustomValues, FieldInput, FieldType};
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::project::ProjectInput;
use chrono::{NaiveDate, NaiveDateTime, TimeZone, Utc};
use common::*;
use uuid::Uuid;

fn company(t: &TestCore, name: &str) -> Uuid {
    t.core.customers().create(customer_input(name)).unwrap().id
}

fn person(t: &TestCore, last: &str, company: Option<Uuid>) -> Uuid {
    t.core
        .customers()
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Erika".into(),
            last_name: last.into(),
            company_id: company,
            ..Default::default()
        })
        .unwrap()
        .id
}

fn project(t: &TestCore, customer: Uuid) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn type_id(t: &TestCore, key: &str) -> Uuid {
    t.core
        .activity_types()
        .list()
        .unwrap()
        .into_iter()
        .find(|ty| ty.system_key.as_deref() == Some(key))
        .unwrap()
        .id
}

fn link(entity: ActivityEntity, id: Uuid) -> ActivityLink {
    ActivityLink {
        entity,
        entity_id: id,
    }
}

fn customer_link(id: Uuid) -> ActivityLink {
    link(ActivityEntity::Customer, id)
}

fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
        .unwrap()
        .and_hms_opt(h, min, 0)
        .unwrap()
}

fn input(t: &TestCore, subject: &str, due: NaiveDate, time: Option<&str>) -> ActivityInput {
    ActivityInput {
        type_id: Some(type_id(t, "call")),
        subject: subject.into(),
        due_date: Some(due),
        due_time: time.map(String::from),
        ..Default::default()
    }
}

fn create(t: &TestCore, subject: &str, due: NaiveDate, time: Option<&str>) -> Activity {
    t.core
        .activities()
        .create(input(t, subject, due, time))
        .unwrap()
}

fn subjects(list: Vec<Activity>) -> Vec<String> {
    list.into_iter().map(|a| a.subject).collect()
}

fn bucket(t: &TestCore, b: ActivityBucket, now: NaiveDateTime) -> Vec<String> {
    subjects(
        t.core
            .activities()
            .list(
                ActivityFilter {
                    bucket: Some(b),
                    ..Default::default()
                },
                now,
            )
            .unwrap(),
    )
}

fn issue_fields(err: CoreError) -> Vec<String> {
    match err {
        CoreError::Validation(v) => v.into_iter().map(|i| i.field).collect(),
        e => panic!("keine Validierung: {e:?}"),
    }
}

// --- Typen ---------------------------------------------------------------------------------

#[test]
fn default_types_exist_and_note_is_archived_without_notes() {
    let t = core();
    let types = t.core.activity_types().list().unwrap();
    let keys: Vec<_> = types
        .iter()
        .map(|ty| {
            (
                ty.system_key.clone().unwrap(),
                ty.name.as_str(),
                ty.icon.as_str(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("call".to_string(), "Anruf", "phone"),
            ("meeting".to_string(), "Termin", "calendar"),
            ("task".to_string(), "Aufgabe", "check-square"),
            ("email".to_string(), "E-Mail", "mail"),
            ("deadline".to_string(), "Frist", "flag"),
            ("note".to_string(), "Notiz", "sticky-note"),
        ]
    );
    let archived: Vec<_> = types
        .iter()
        .filter(|ty| ty.archived)
        .map(|ty| ty.system_key.as_deref().unwrap())
        .collect();
    assert_eq!(archived, ["note"]);
}

#[test]
fn types_can_be_created_updated_reordered_archived_and_deleted_when_unused() {
    let t = core();
    let types = t.core.activity_types();
    let lunch = types
        .create(ActivityTypeInput {
            name: "  Mittagessen ".into(),
            icon: "utensils".into(),
            color: CrmColor::Orange,
        })
        .unwrap();
    assert_eq!(lunch.name, "Mittagessen");
    assert_eq!(lunch.system_key, None);
    assert!(!lunch.archived);
    let err = types
        .create(ActivityTypeInput {
            name: " ".into(),
            icon: "x".into(),
            color: CrmColor::Gray,
        })
        .unwrap_err();
    assert_eq!(issue_fields(err), ["name"]);

    let renamed = types
        .update(
            lunch.id,
            ActivityTypeInput {
                name: "Essen".into(),
                icon: "soup".into(),
                color: CrmColor::Teal,
            },
        )
        .unwrap();
    assert_eq!(
        (renamed.name.as_str(), renamed.icon.as_str(), renamed.color),
        ("Essen", "soup", CrmColor::Teal)
    );

    let mut ids: Vec<Uuid> = types.list().unwrap().into_iter().map(|t| t.id).collect();
    ids.reverse();
    types.reorder(ids.clone()).unwrap();
    let now: Vec<Uuid> = types.list().unwrap().into_iter().map(|t| t.id).collect();
    assert_eq!(now, ids);

    assert!(types.archive(lunch.id).unwrap().archived);
    assert!(!types.restore(lunch.id).unwrap().archived);

    // Benutzt: nicht löschbar, auch wenn die Aktivität gelöscht ist.
    let a = t
        .core
        .activities()
        .create(ActivityInput {
            type_id: Some(lunch.id),
            due_date: Some(d(2026, 12, 18)),
            ..Default::default()
        })
        .unwrap();
    t.core.activities().delete(a.id).unwrap();
    assert!(types.delete(lunch.id).is_err());
    let unused = types
        .create(ActivityTypeInput {
            name: "Besuch".into(),
            icon: "car".into(),
            color: CrmColor::Blue,
        })
        .unwrap();
    types.delete(unused.id).unwrap();
    assert!(types.list().unwrap().iter().all(|ty| ty.id != unused.id));
}

#[test]
fn last_active_type_cannot_be_archived() {
    let t = core();
    let types = t.core.activity_types();
    let active: Vec<Uuid> = types
        .list()
        .unwrap()
        .into_iter()
        .filter(|ty| !ty.archived)
        .map(|ty| ty.id)
        .collect();
    for id in &active[..active.len() - 1] {
        types.archive(*id).unwrap();
    }
    assert!(types.archive(*active.last().unwrap()).is_err());
}

// --- Anlegen, Ändern, Prüfen -----------------------------------------------------------------

#[test]
fn create_with_links_and_subject_defaults_to_type_name() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let p = project(&t, acme);
    let description = "Erster Termin <script>alert(1)</script>";
    let a = t
        .core
        .activities()
        .create(ActivityInput {
            type_id: Some(type_id(&t, "meeting")),
            subject: "   ".into(),
            description: description.into(),
            due_date: Some(d(2026, 12, 20)),
            due_time: Some("14:30".into()),
            duration_minutes: Some(60),
            remind_offset_minutes: Some(15),
            links: vec![
                customer_link(acme),
                link(ActivityEntity::Project, p),
                customer_link(acme),
            ],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(a.subject, "Termin");
    assert_eq!(a.description, description);
    assert_eq!(a.due_time.as_deref(), Some("14:30"));
    assert_eq!(a.duration_minutes, Some(60));
    assert_eq!(a.remind_offset_minutes, Some(15));
    assert_eq!(a.links.len(), 2, "doppelte Verknüpfung entfällt");
    assert!(a.done_at.is_none());
    assert_eq!(t.core.activities().get(a.id).unwrap(), a);
    assert_eq!(a.due_at(), at(2026, 12, 20, 14, 30));
}

#[test]
fn validation_of_type_date_time_and_links() {
    let t = core();
    let acts = t.core.activities();
    let err = acts
        .create(ActivityInput {
            due_date: Some(d(2026, 1, 1)),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(issue_fields(err), ["typeId"]);
    let err = acts
        .create(ActivityInput {
            type_id: Some(type_id(&t, "call")),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(issue_fields(err), ["dueDate"]);
    for bad in ["9:00", "24:00", "12:60", "abc"] {
        let err = acts
            .create(input(&t, "X", d(2026, 1, 1), Some(bad)))
            .unwrap_err();
        assert_eq!(issue_fields(err), ["dueTime"], "{bad}");
    }
    // Leere Uhrzeit = ganztägig.
    let a = acts
        .create(input(&t, "X", d(2026, 1, 1), Some(" ")))
        .unwrap();
    assert_eq!(a.due_time, None);

    let err = acts
        .create(ActivityInput {
            type_id: Some(Uuid::now_v7()),
            due_date: Some(d(2026, 1, 1)),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(issue_fields(err), ["typeId"]);

    let gone = company(&t, "Weg GmbH");
    t.core.customers().delete(gone).unwrap();
    for l in [
        customer_link(gone),
        customer_link(Uuid::now_v7()),
        link(ActivityEntity::Project, Uuid::now_v7()),
    ] {
        let err = acts
            .create(ActivityInput {
                links: vec![l],
                ..input(&t, "X", d(2026, 1, 1), None)
            })
            .unwrap_err();
        assert_eq!(issue_fields(err), ["links"]);
    }
}

#[test]
fn archived_type_is_not_selectable_but_kept_by_existing_activities() {
    let t = core();
    let call = type_id(&t, "call");
    let a = create(&t, "A", d(2026, 1, 1), None);
    t.core.activity_types().archive(call).unwrap();
    let err = t
        .core
        .activities()
        .create(input(&t, "B", d(2026, 1, 1), None))
        .unwrap_err();
    assert_eq!(issue_fields(err), ["typeId"]);
    let u = t
        .core
        .activities()
        .update(
            a.id,
            ActivityInput {
                subject: "A2".into(),
                ..ActivityInput::from(&a)
            },
        )
        .unwrap();
    assert_eq!((u.type_id, u.subject.as_str()), (call, "A2"));
    // Der archivierte Notiz-Typ ist ebenso nicht neu wählbar.
    let err = t
        .core
        .activities()
        .update(
            a.id,
            ActivityInput {
                type_id: Some(type_id(&t, "note")),
                ..ActivityInput::from(&a)
            },
        )
        .unwrap_err();
    assert_eq!(issue_fields(err), ["typeId"]);
}

#[test]
fn existing_link_to_since_deleted_customer_survives_update() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let a = t
        .core
        .activities()
        .create(ActivityInput {
            links: vec![customer_link(acme)],
            ..input(&t, "A", d(2026, 1, 1), None)
        })
        .unwrap();
    t.core.customers().delete(acme).unwrap();
    let u = t
        .core
        .activities()
        .update(
            a.id,
            ActivityInput {
                subject: "B".into(),
                ..ActivityInput::from(&a)
            },
        )
        .unwrap();
    assert_eq!(u.links, vec![customer_link(acme)]);
}

#[test]
fn done_flag_sets_and_keeps_done_at() {
    let t = core();
    let acts = t.core.activities();
    let a = create(&t, "A", d(2026, 1, 1), None);
    let done = acts.set_done(a.id, true).unwrap();
    let when = done.done_at.expect("erledigt");
    // Erneut erledigen und Ändern mit `done` behalten den Zeitpunkt.
    assert_eq!(acts.set_done(a.id, true).unwrap().done_at, Some(when));
    let u = acts
        .update(
            a.id,
            ActivityInput {
                subject: "A2".into(),
                ..ActivityInput::from(&done)
            },
        )
        .unwrap();
    assert_eq!(u.done_at, Some(when));
    assert_eq!(acts.set_done(a.id, false).unwrap().done_at, None);

    // Anlegen als erledigt mit Zeitpunkt in der Vergangenheit.
    let past = Utc.with_ymd_and_hms(2025, 3, 4, 10, 0, 0).unwrap();
    let logged = acts
        .create(ActivityInput {
            done: true,
            done_at: Some(past),
            ..input(&t, "Telefonat", d(2025, 3, 4), Some("10:00"))
        })
        .unwrap();
    assert_eq!(logged.done_at, Some(past));
}

#[test]
fn soft_delete_hides_activity() {
    let t = core();
    let acts = t.core.activities();
    let a = create(&t, "A", d(2026, 1, 1), None);
    acts.delete(a.id).unwrap();
    assert!(
        acts.list(ActivityFilter::default(), at(2026, 1, 1, 0, 0))
            .unwrap()
            .is_empty()
    );
    assert!(matches!(acts.get(a.id).unwrap_err(), CoreError::NotFound));
    assert!(matches!(
        acts.set_done(a.id, true).unwrap_err(),
        CoreError::NotFound
    ));
}

// --- Liste, Filter, Sortierung ------------------------------------------------------------

#[test]
fn buckets_use_injected_now_and_nine_oclock_without_time() {
    let t = core();
    // Jetzt: Freitag, 18.12.2026, 10:00.
    let now = at(2026, 12, 18, 10, 0);
    create(&t, "gestern", d(2026, 12, 17), Some("16:00"));
    create(&t, "heute früh", d(2026, 12, 18), Some("08:00"));
    create(&t, "heute ganztägig", d(2026, 12, 18), None);
    create(&t, "heute später", d(2026, 12, 18), Some("15:00"));
    create(&t, "in sechs Tagen", d(2026, 12, 24), None);
    create(&t, "in sieben Tagen", d(2026, 12, 25), None);
    let done = create(&t, "erledigt", d(2026, 12, 1), None);
    t.core.activities().set_done(done.id, true).unwrap();

    assert_eq!(
        bucket(&t, ActivityBucket::Overdue, now),
        ["gestern", "heute früh", "heute ganztägig"]
    );
    assert_eq!(
        bucket(&t, ActivityBucket::Today, now),
        ["heute früh", "heute ganztägig", "heute später"]
    );
    assert_eq!(
        bucket(&t, ActivityBucket::Week, now),
        [
            "heute früh",
            "heute ganztägig",
            "heute später",
            "in sechs Tagen"
        ]
    );
    assert_eq!(
        bucket(&t, ActivityBucket::Planned, now),
        [
            "gestern",
            "heute früh",
            "heute ganztägig",
            "heute später",
            "in sechs Tagen",
            "in sieben Tagen"
        ]
    );
    assert_eq!(bucket(&t, ActivityBucket::Done, now), ["erledigt"]);
    // Ohne Zeitfilter: offene aufsteigend, dann erledigte.
    let all = subjects(
        t.core
            .activities()
            .list(ActivityFilter::default(), now)
            .unwrap(),
    );
    assert_eq!(all.len(), 7);
    assert_eq!(all.last().unwrap(), "erledigt");

    let counts = t.core.activities().counts(now).unwrap();
    assert_eq!((counts.overdue, counts.today), (3, 3));
    // Um 08:59 ist die ganztägige noch nicht überfällig.
    let early = t.core.activities().counts(at(2026, 12, 18, 8, 59)).unwrap();
    assert_eq!(early.overdue, 2);
}

#[test]
fn done_are_sorted_by_done_at_descending() {
    let t = core();
    let acts = t.core.activities();
    for s in ["eins", "zwei", "drei"] {
        let a = create(&t, s, d(2026, 1, 1), None);
        acts.set_done(a.id, true).unwrap();
    }
    assert_eq!(
        bucket(&t, ActivityBucket::Done, at(2026, 1, 1, 0, 0)),
        ["drei", "zwei", "eins"]
    );
}

#[test]
fn filters_by_type_query_and_entity_with_company_contacts() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let erika = person(&t, "Muster", Some(acme));
    let beta = company(&t, "Beta AG");
    let p = project(&t, acme);
    let acts = t.core.activities();
    let mk = |subject: &str, ty: &str, links: Vec<ActivityLink>| {
        acts.create(ActivityInput {
            type_id: Some(type_id(&t, ty)),
            links,
            ..input(&t, subject, d(2026, 1, 1), None)
        })
        .unwrap()
    };
    mk("Firma", "call", vec![customer_link(acme)]);
    mk("Kontakt", "email", vec![customer_link(erika)]);
    mk(
        "Beide",
        "email",
        vec![customer_link(acme), customer_link(erika)],
    );
    mk("Projekt", "task", vec![link(ActivityEntity::Project, p)]);
    mk("Straßenfest", "call", vec![customer_link(beta)]);
    let now = at(2026, 1, 1, 0, 0);
    let find = |filter: ActivityFilter| {
        let mut s = subjects(acts.list(filter, now).unwrap());
        s.sort();
        s
    };
    assert_eq!(
        find(ActivityFilter {
            entity: Some(customer_link(acme)),
            ..Default::default()
        }),
        ["Beide", "Firma", "Kontakt"]
    );
    assert_eq!(
        find(ActivityFilter {
            entity: Some(customer_link(erika)),
            ..Default::default()
        }),
        ["Beide", "Kontakt"]
    );
    assert_eq!(
        find(ActivityFilter {
            entity: Some(link(ActivityEntity::Project, p)),
            ..Default::default()
        }),
        ["Projekt"]
    );
    assert_eq!(
        find(ActivityFilter {
            type_ids: vec![type_id(&t, "email")],
            ..Default::default()
        }),
        ["Beide", "Kontakt"]
    );
    assert_eq!(
        find(ActivityFilter {
            query: Some("STRASSE".into()),
            ..Default::default()
        }),
        ["Straßenfest"]
    );
}

#[test]
fn focus_lists_open_activities_overdue_first() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let erika = person(&t, "Muster", Some(acme));
    let acts = t.core.activities();
    let mk = |subject: &str, due: NaiveDate, who: Uuid| {
        acts.create(ActivityInput {
            links: vec![customer_link(who)],
            ..input(&t, subject, due, None)
        })
        .unwrap()
    };
    mk("später", d(2026, 12, 30), acme);
    mk("überfällig", d(2026, 12, 1), erika);
    let done = mk("erledigt", d(2026, 12, 2), acme);
    acts.set_done(done.id, true).unwrap();
    let focus = acts
        .focus(customer_link(acme), at(2026, 12, 18, 10, 0))
        .unwrap();
    assert_eq!(subjects(focus), ["überfällig", "später"]);
}

// --- Erinnerungen -------------------------------------------------------------------------

#[test]
fn reminders_are_due_once_and_reset_when_due_or_offset_change() {
    let t = core();
    let acts = t.core.activities();
    let a = acts
        .create(ActivityInput {
            remind_offset_minutes: Some(15),
            ..input(&t, "Rückruf", d(2026, 12, 18), Some("14:00"))
        })
        .unwrap();
    // Ganztägig, Erinnerung zur Fälligkeit (09:00).
    let b = acts
        .create(ActivityInput {
            remind_offset_minutes: Some(0),
            ..input(&t, "Frist", d(2026, 12, 18), None)
        })
        .unwrap();
    create(&t, "ohne Erinnerung", d(2026, 12, 1), None);

    let due = |now| subjects(acts.due_reminders(now).unwrap().reminders);
    assert!(due(at(2026, 12, 18, 8, 59)).is_empty());
    assert_eq!(due(at(2026, 12, 18, 9, 0)), ["Frist"]);
    assert_eq!(due(at(2026, 12, 18, 13, 45)), ["Frist", "Rückruf"]);

    acts.mark_reminded(b.id).unwrap();
    acts.mark_reminded(a.id).unwrap();
    assert!(due(at(2026, 12, 18, 13, 45)).is_empty());

    // Beschreibung ändern: bleibt erinnert.
    let a = acts
        .update(
            a.id,
            ActivityInput {
                description: "neu".into(),
                ..ActivityInput::from(&acts.get(a.id).unwrap())
            },
        )
        .unwrap();
    assert!(a.reminded_at.is_some());
    // Verschieben setzt zurück.
    let a = acts
        .reschedule(a.id, d(2026, 12, 19), Some("10:00".into()))
        .unwrap();
    assert_eq!(a.reminded_at, None);
    assert_eq!(
        (a.due_date, a.due_time.as_deref()),
        (d(2026, 12, 19), Some("10:00"))
    );
    assert_eq!(due(at(2026, 12, 19, 9, 45)), ["Rückruf"]);
    acts.mark_reminded(a.id).unwrap();
    // Offset ändern setzt ebenfalls zurück.
    let a = acts
        .update(
            a.id,
            ActivityInput {
                remind_offset_minutes: Some(60),
                ..ActivityInput::from(&acts.get(a.id).unwrap())
            },
        )
        .unwrap();
    assert_eq!(a.reminded_at, None);
    // Erledigte erinnern nicht.
    acts.set_done(b.id, true).unwrap();
    acts.set_done(a.id, true).unwrap();
    assert!(due(at(2026, 12, 30, 0, 0)).is_empty());
}

#[test]
fn stale_reminders_are_marked_silently_and_counted() {
    let t = core();
    let acts = t.core.activities();
    let mk = |subject: &str, due: NaiveDate, time: &str, offset: u32| {
        acts.create(ActivityInput {
            remind_offset_minutes: Some(offset),
            ..input(&t, subject, due, Some(time))
        })
        .unwrap()
    };
    // Jetzt: 18.12.2026, 10:00. Erinnerungen älter als 24 h sind veraltet.
    let now = at(2026, 12, 18, 10, 0);
    let old = mk("vor Tagen", d(2026, 12, 15), "10:00", 0);
    let edge_stale = mk("knapp zu alt", d(2026, 12, 17), "09:59", 0);
    mk("genau 24 h", d(2026, 12, 17), "10:00", 0);
    mk("gestern", d(2026, 12, 17), "10:30", 0);
    // Fällig morgen, Erinnerung einen Tag vorher: genau jetzt fällig bzw. noch nicht.
    mk("morgen", d(2026, 12, 19), "10:00", 24 * 60);
    mk("zukünftig", d(2026, 12, 19), "10:01", 24 * 60);
    // Fällig erst morgen, aber die Erinnerung (3 Tage vorher) ist veraltet.
    mk("lange Vorlaufzeit", d(2026, 12, 19), "10:00", 3 * 24 * 60);

    let r = acts.due_reminders(now).unwrap();
    assert_eq!(subjects(r.reminders), ["genau 24 h", "gestern", "morgen"]);
    assert_eq!(r.skipped_stale, 3);
    assert!(acts.get(old.id).unwrap().reminded_at.is_some());
    assert!(acts.get(edge_stale.id).unwrap().reminded_at.is_some());

    // Die angezeigten bleiben fällig, bis sie markiert werden; veraltete kommen nicht wieder.
    let again = acts.due_reminders(now).unwrap();
    assert_eq!(again.reminders.len(), 3);
    assert_eq!(again.skipped_stale, 0);
}

#[test]
fn buckets_and_counts_compare_down_to_the_second() {
    let t = core();
    create(&t, "zehn Uhr", d(2026, 12, 18), Some("10:00"));
    let exactly = at(2026, 12, 18, 10, 0);
    let later = exactly + chrono::Duration::milliseconds(1);
    assert!(bucket(&t, ActivityBucket::Overdue, exactly).is_empty());
    assert_eq!(bucket(&t, ActivityBucket::Overdue, later), ["zehn Uhr"]);
    assert_eq!(t.core.activities().counts(exactly).unwrap().overdue, 0);
    assert_eq!(t.core.activities().counts(later).unwrap().overdue, 1);
    // Erinnerung zur Fälligkeit: genau dann fällig.
    let a = create(&t, "mit Erinnerung", d(2026, 12, 18), Some("11:00"));
    t.core
        .activities()
        .update(
            a.id,
            ActivityInput {
                remind_offset_minutes: Some(0),
                ..ActivityInput::from(&a)
            },
        )
        .unwrap();
    let before = at(2026, 12, 18, 11, 0) - chrono::Duration::milliseconds(1);
    assert!(
        t.core
            .activities()
            .due_reminders(before)
            .unwrap()
            .reminders
            .is_empty()
    );
    assert_eq!(
        t.core
            .activities()
            .due_reminders(at(2026, 12, 18, 11, 0))
            .unwrap()
            .reminders
            .len(),
        1
    );
}

#[test]
fn filtered_list_keeps_links_and_custom_values_of_hits() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let other = company(&t, "Andere AG");
    let acts = t.core.activities();
    let hit = acts
        .create(ActivityInput {
            links: vec![customer_link(acme)],
            ..input(&t, "Treffer", d(2026, 12, 18), Some("08:00"))
        })
        .unwrap();
    acts.create(ActivityInput {
        links: vec![customer_link(other)],
        ..input(&t, "anderer", d(2026, 12, 18), Some("08:00"))
    })
    .unwrap();
    let list = acts
        .list(
            ActivityFilter {
                bucket: Some(ActivityBucket::Overdue),
                entity: Some(customer_link(acme)),
                ..Default::default()
            },
            at(2026, 12, 18, 10, 0),
        )
        .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, hit.id);
    assert_eq!(list[0].links, vec![customer_link(acme)]);
}

// --- Eigene Felder und Projekte ---------------------------------------------------------------

#[test]
fn activities_carry_custom_fields_without_placeholders() {
    let t = core();
    let field = t
        .core
        .custom_fields()
        .create_field(
            CustomModel::Activity,
            FieldInput {
                label: "Kanal".into(),
                key: None,
                field_type: FieldType::Text,
                required: false,
                options: vec![],
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    assert_eq!(field.model, CustomModel::Activity);
    assert_eq!(CustomModel::Activity.label(), "Aktivität");
    assert!(CustomModel::Activity.placeholder_prefixes().is_empty());
    let mut custom = CustomValues::new();
    custom.insert(field.id.to_string(), CustomValue::Text("Telefon".into()));
    let a = t
        .core
        .activities()
        .create(ActivityInput {
            custom: Some(custom.clone()),
            ..input(&t, "A", d(2026, 1, 1), None)
        })
        .unwrap();
    assert_eq!(a.custom, custom);
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Activity, a.id)
            .unwrap(),
        custom
    );
}

#[test]
fn deleting_project_drops_its_activity_links() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let p = project(&t, acme);
    let a = t
        .core
        .activities()
        .create(ActivityInput {
            links: vec![link(ActivityEntity::Project, p)],
            ..input(&t, "A", d(2026, 1, 1), None)
        })
        .unwrap();
    t.core.projects().delete(p).unwrap();
    assert!(t.core.activities().get(a.id).unwrap().links.is_empty());
}
