mod common;

use billings_core::custom_text::{PlaceholderValues, placeholders, resolve};
use billings_core::model::custom::{CustomModel, CustomValue, FieldInput, FieldType};

fn pv(items: &[(&str, Option<&str>)]) -> PlaceholderValues {
    PlaceholderValues(
        items
            .iter()
            .map(|(k, v)| (k.to_string(), v.map(str::to_string)))
            .collect(),
    )
}

#[test]
fn replaces_known_placeholders() {
    let v = pv(&[("rechnung.kostenstelle", Some("4711"))]);
    assert_eq!(
        resolve("Kostenstelle: {rechnung.kostenstelle}", &v).unwrap(),
        "Kostenstelle: 4711"
    );
}

#[test]
fn empty_value_drops_whole_line() {
    let v = pv(&[("rechnung.kostenstelle", None)]);
    assert_eq!(
        resolve("Hallo\nKostenstelle: {rechnung.kostenstelle}\nGruß", &v).unwrap(),
        "Hallo\nGruß"
    );
}

#[test]
fn unknown_placeholder_is_reported() {
    let v = pv(&[]);
    assert_eq!(
        resolve("{kunde.tippfehler} und {kunde.tippfehler} {projekt.x}", &v).unwrap_err(),
        vec!["kunde.tippfehler".to_string(), "projekt.x".to_string()]
    );
}

#[test]
fn unknown_placeholder_in_empty_line_is_still_reported() {
    let v = pv(&[("kunde.a", None)]);
    assert_eq!(
        resolve("{kunde.a} {kunde.b}", &v).unwrap_err(),
        vec!["kunde.b".to_string()]
    );
}

#[test]
fn legacy_placeholders_untouched() {
    let v = pv(&[]);
    assert_eq!(
        resolve("{Nummer} vom {Datum}", &v).unwrap(),
        "{Nummer} vom {Datum}"
    );
}

#[test]
fn only_lowercase_dotted_tokens_are_placeholders() {
    let v = pv(&[]);
    assert_eq!(
        resolve("{a} {Kunde.X} {kunde.X} {kunde.1a}", &v).unwrap(),
        "{a} {Kunde.X} {kunde.X} {kunde.1a}"
    );
    assert!(placeholders("{a} {Kunde.X}").is_empty());
    let long = format!("{{kunde.a{}}}", "b".repeat(40));
    assert!(placeholders(&long).is_empty());
    let max = format!("{{kunde.a{}}}", "b".repeat(39));
    assert_eq!(placeholders(&max).len(), 1);
}

#[test]
fn no_project_means_empty_project_fields() {
    let t = common::core();
    t.core
        .custom_fields()
        .create_field(
            CustomModel::Project,
            FieldInput {
                label: "Budget".into(),
                key: None,
                field_type: FieldType::Text,
                required: false,
                options: Vec::new(),
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let v = billings_core::custom_text::placeholder_values(
        &conn,
        &[(CustomModel::Project, None)],
        "EUR",
    )
    .unwrap();
    assert_eq!(v.0.len(), 1);
    assert_eq!(v.0["projekt.budget"], None);
}

#[test]
fn values_are_formatted_and_archived_fields_unknown() {
    let t = common::core();
    let f = t
        .core
        .custom_fields()
        .create_field(
            CustomModel::Customer,
            FieldInput {
                label: "Kostenstelle".into(),
                key: None,
                field_type: FieldType::Text,
                required: false,
                options: Vec::new(),
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    let c = t
        .core
        .customers()
        .create(billings_core::model::customer::CustomerInput {
            custom: Some([(f.id.to_string(), CustomValue::Text("4711".into()))].into()),
            ..common::customer_input("Acme")
        })
        .unwrap();
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let v = billings_core::custom_text::placeholder_values(
        &conn,
        &[(CustomModel::Customer, Some(c.id))],
        "EUR",
    )
    .unwrap();
    assert_eq!(v.0["kunde.kostenstelle"], Some("4711".to_string()));
    conn.execute(
        "UPDATE custom_fields SET archived_at = '2026-01-01T00:00:00Z' WHERE id = ?1",
        [f.id.to_string()],
    )
    .unwrap();
    let v = billings_core::custom_text::placeholder_values(
        &conn,
        &[(CustomModel::Customer, Some(c.id))],
        "EUR",
    )
    .unwrap();
    assert!(v.0.is_empty());
}
