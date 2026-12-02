mod common;

use billings_core::error::CoreError;
use billings_core::model::project::ProjectInput;
use common::*;
use uuid::Uuid;

fn project(t: &TestCore, customer: Uuid, number: &str) -> String {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Projekt".into(),
            number: number.into(),
            ..Default::default()
        })
        .unwrap()
        .number
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

#[test]
fn new_projects_get_the_next_number() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    assert_eq!(project(&t, c, ""), "P-0001");
    assert_eq!(project(&t, c, ""), "P-0002");
    assert_eq!(t.core.settings().get().unwrap().next_project_number, 3);
}

#[test]
fn manual_number_is_kept_and_does_not_advance() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    assert_eq!(project(&t, c, "  KUNDE-7 "), "KUNDE-7");
    assert_eq!(t.core.settings().get().unwrap().next_project_number, 1);
}

#[test]
fn taken_numbers_are_skipped() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    project(&t, c, "P-0001");
    assert_eq!(project(&t, c, ""), "P-0002");
}

#[test]
fn format_is_configurable_and_can_be_switched_off() {
    let t = core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME"))
        .unwrap()
        .id;
    let mut s = t.core.settings().get().unwrap();
    s.project_number_format = "{YYYY}-P{NNN}".into();
    s.next_project_number = 12;
    t.core.settings().save(s).unwrap();
    let year = chrono::Local::now().date_naive().format("%Y").to_string();
    assert_eq!(project(&t, c, ""), format!("{year}-P012"));

    let mut s = t.core.settings().get().unwrap();
    s.project_number_format = String::new();
    t.core.settings().save(s).unwrap();
    assert_eq!(project(&t, c, ""), "");
}

#[test]
fn invalid_project_format_is_rejected() {
    let t = core();
    let mut s = t.core.settings().get().unwrap();
    s.project_number_format = "P-".into();
    assert_eq!(
        messages(t.core.settings().save(s).unwrap_err()),
        [(
            "projectNumberFormat".to_string(),
            "Laufnummer {NNNN} fehlt oder Format ungültig".to_string()
        )]
    );
    let mut s = t.core.settings().get().unwrap();
    s.next_project_number = 0;
    assert_eq!(
        messages(t.core.settings().save(s).unwrap_err()),
        [(
            "nextProjectNumber".to_string(),
            "muss mindestens 1 sein".to_string()
        )]
    );
}

#[test]
fn old_settings_get_project_defaults() {
    let s: billings_core::model::settings::Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(s.project_number_format, "P-{NNNN}");
    assert_eq!(s.next_project_number, 1);
}
