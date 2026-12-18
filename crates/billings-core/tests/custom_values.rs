mod common;

use billings_core::contact::LinkChoice;
use billings_core::contact::memory::MemoryContacts;
use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValue, CustomValues, FieldInput, FieldOption, FieldType,
};
use billings_core::model::project::ProjectInput;
use billings_core::services::contact::CustomerExtras;
use billings_core::services::custom_fields::format_value;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn field(t: &common::TestCore, model: CustomModel, label: &str, ft: FieldType) -> CustomField {
    field_with(t, model, label, ft, false, Vec::new(), None)
}

fn field_with(
    t: &common::TestCore,
    model: CustomModel,
    label: &str,
    field_type: FieldType,
    required: bool,
    options: Vec<FieldOption>,
    link_model: Option<CustomModel>,
) -> CustomField {
    t.core
        .custom_fields()
        .create_field(
            model,
            FieldInput {
                label: label.into(),
                key: None,
                field_type,
                required,
                options,
                link_model,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap()
}

fn opt(id: &str, label: &str) -> FieldOption {
    FieldOption {
        id: id.into(),
        label: label.into(),
        hidden: false,
    }
}

fn vals(items: Vec<(&CustomField, CustomValue)>) -> CustomValues {
    items
        .into_iter()
        .map(|(f, v)| (f.id.to_string(), v))
        .collect()
}

fn with_custom(
    name: &str,
    custom: Option<CustomValues>,
) -> billings_core::model::customer::CustomerInput {
    billings_core::model::customer::CustomerInput {
        custom,
        ..common::customer_input(name)
    }
}

fn set_archived(t: &common::TestCore, f: &CustomField, archived: bool) {
    raw_conn(t)
        .execute(
            "UPDATE custom_fields SET archived_at = ?2 WHERE id = ?1",
            rusqlite::params![f.id.to_string(), archived.then_some("2026-01-01T00:00:00Z")],
        )
        .unwrap();
}

fn issue_field(e: CoreError) -> String {
    match e {
        CoreError::Validation(i) => i[0].field.clone(),
        other => panic!("keine Validierung: {other:?}"),
    }
}

fn raw_conn(t: &common::TestCore) -> rusqlite::Connection {
    rusqlite::Connection::open(t.core.db_path()).unwrap()
}

#[test]
fn create_customer_with_custom_values_roundtrips() {
    let t = common::core();
    let target = t
        .core
        .customers()
        .create(common::customer_input("Ziel"))
        .unwrap();
    let text = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let num = field(&t, CustomModel::Customer, "Menge", FieldType::Number);
    let date = field(&t, CustomModel::Customer, "Seit", FieldType::Date);
    let flag = field(&t, CustomModel::Customer, "Stammkunde", FieldType::Boolean);
    let sel = field_with(
        &t,
        CustomModel::Customer,
        "Stufe",
        FieldType::Select,
        false,
        vec![opt("a", "Alpha"), opt("b", "Beta")],
        None,
    );
    let multi = field_with(
        &t,
        CustomModel::Customer,
        "Tags",
        FieldType::MultiSelect,
        false,
        vec![opt("a", "Alpha"), opt("b", "Beta")],
        None,
    );
    let link = field_with(
        &t,
        CustomModel::Customer,
        "Partner",
        FieldType::Link,
        false,
        Vec::new(),
        Some(CustomModel::Customer),
    );
    let v = vals(vec![
        (&text, CustomValue::Text("hallo".into())),
        (&num, CustomValue::Number(dec!(2.50))),
        (&date, CustomValue::Date(common::d(2026, 3, 12))),
        (&flag, CustomValue::Bool(false)),
        (&sel, CustomValue::Option("b".into())),
        (&multi, CustomValue::Options(vec!["a".into(), "b".into()])),
        (&link, CustomValue::Link(target.id)),
    ]);
    let c = t
        .core
        .customers()
        .create(with_custom("Kunde", Some(v)))
        .unwrap();
    let got = t
        .core
        .custom_fields()
        .values(CustomModel::Customer, c.id)
        .unwrap();
    assert_eq!(got.len(), 7);
    assert_eq!(got[&num.id.to_string()], CustomValue::Number(dec!(2.5)));
    assert_eq!(got[&flag.id.to_string()], CustomValue::Bool(false));
    assert_eq!(got[&text.id.to_string()], CustomValue::Text("hallo".into()));
    assert_eq!(
        got[&date.id.to_string()],
        CustomValue::Date(common::d(2026, 3, 12))
    );
    assert_eq!(got[&sel.id.to_string()], CustomValue::Option("b".into()));
    assert_eq!(
        got[&multi.id.to_string()],
        CustomValue::Options(vec!["a".into(), "b".into()])
    );
    assert_eq!(got[&link.id.to_string()], CustomValue::Link(target.id));
}

#[test]
fn none_keeps_existing_values() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let v = vals(vec![(&f, CustomValue::Text("x".into()))]);
    let c = t
        .core
        .customers()
        .create(with_custom("Kunde", Some(v.clone())))
        .unwrap();
    t.core
        .customers()
        .update(c.id, with_custom("Kunde 2", None))
        .unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap(),
        v
    );
}

#[test]
fn some_replaces_and_clears() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let c = t
        .core
        .customers()
        .create(with_custom(
            "Kunde",
            Some(vals(vec![(&f, CustomValue::Text("x".into()))])),
        ))
        .unwrap();
    t.core
        .customers()
        .update(c.id, with_custom("Kunde", Some(CustomValues::new())))
        .unwrap();
    assert!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn contact_resolve_keeps_custom_values() {
    use billings_core::contact::ContactField;
    use billings_core::services::contact::FieldDecision;
    let t = common::core();
    let s = MemoryContacts::new(
        "memory",
        vec![common::contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(&s, "c-1", LinkChoice::default(), CustomerExtras::default())
        .unwrap();
    let f = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let v = vals(vec![(&f, CustomValue::Text("wichtig".into()))]);
    // Eigene Werte lassen sich auch bei verknüpften Kontakten setzen (Adressfelder bleiben gleich).
    t.core
        .customers()
        .update(
            c.id,
            billings_core::model::customer::CustomerInput {
                custom: Some(v.clone()),
                ..(&c).into()
            },
        )
        .unwrap();
    s.set(common::contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    let u = t
        .core
        .contacts()
        .resolve(
            c.id,
            &s,
            vec![FieldDecision {
                field: ContactField::City,
                take: true,
            }],
        )
        .unwrap();
    assert_eq!(u.city, "Hamburg");
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap(),
        v
    );
}

#[test]
fn german_number_input_is_accepted() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Größe", FieldType::Number);
    let key = f.id.to_string();
    let parse = |value: serde_json::Value| -> CustomValues {
        serde_json::from_value(
            serde_json::json!({ key.clone(): { "type": "number", "value": value } }),
        )
        .unwrap()
    };
    for (input, expected) in [
        (serde_json::json!("1,5"), dec!(1.5)),
        (serde_json::json!("1.234,50"), dec!(1234.50)),
        (serde_json::json!(2.25), dec!(2.25)),
        (serde_json::json!("3"), dec!(3)),
    ] {
        let c = t
            .core
            .customers()
            .create(with_custom("K", Some(parse(input))))
            .unwrap();
        let got = t
            .core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap();
        assert_eq!(got[&key], CustomValue::Number(expected));
    }
    let err = t
        .core
        .customers()
        .create(with_custom("K", Some(parse(serde_json::json!("abc")))))
        .unwrap_err();
    assert_eq!(issue_field(err), format!("custom.{key}"));
}

#[test]
fn amount_is_rounded_to_cents() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Budget", FieldType::Amount);
    let c = t
        .core
        .customers()
        .create(with_custom(
            "K",
            Some(vals(vec![(&f, CustomValue::Number(dec!(10.456)))])),
        ))
        .unwrap();
    let got = t
        .core
        .custom_fields()
        .values(CustomModel::Customer, c.id)
        .unwrap();
    assert_eq!(got[&f.id.to_string()], CustomValue::Number(dec!(10.46)));
}

#[test]
fn validation_per_type() {
    let t = common::core();
    let mail = field(&t, CustomModel::Customer, "Mail", FieldType::Email);
    let url = field(&t, CustomModel::Customer, "Web", FieldType::Url);
    let sel = field_with(
        &t,
        CustomModel::Customer,
        "Stufe",
        FieldType::Select,
        false,
        vec![opt("a", "Alpha")],
        None,
    );
    let link = field_with(
        &t,
        CustomModel::Customer,
        "Partner",
        FieldType::Link,
        false,
        Vec::new(),
        Some(CustomModel::Customer),
    );
    let old = field(&t, CustomModel::Customer, "Alt", FieldType::Text);
    let try_value = |f: &CustomField, v: CustomValue| {
        t.core
            .customers()
            .create(with_custom("K", Some(vals(vec![(f, v)]))))
    };
    let expect_err = |f: &CustomField, v: CustomValue| {
        let e = try_value(f, v).unwrap_err();
        assert_eq!(issue_field(e), format!("custom.{}", f.id));
    };
    expect_err(&mail, CustomValue::Text("ohne-at".into()));
    expect_err(&url, CustomValue::Text("ftp://x".into()));
    expect_err(&sel, CustomValue::Option("zzz".into()));
    expect_err(&link, CustomValue::Link(Uuid::now_v7()));
    expect_err(&mail, CustomValue::Bool(true));
    try_value(&mail, CustomValue::Text("a@b.de".into())).unwrap();
    try_value(&url, CustomValue::Text("https://x.de".into())).unwrap();
    // Wert für ein archiviertes Feld
    set_archived(&t, &old, true);
    expect_err(&old, CustomValue::Text("x".into()));
    // Nach dem Fehler wurde kein Kunde angelegt
    let n = t.core.customers().list(None).unwrap().len();
    assert_eq!(n, 2);
}

#[test]
fn required_only_on_save() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("Alt"))
        .unwrap();
    let f = field_with(
        &t,
        CustomModel::Customer,
        "Branche",
        FieldType::Text,
        true,
        Vec::new(),
        None,
    );
    t.core.customers().get(c.id).unwrap();
    assert_eq!(t.core.customers().list(None).unwrap().len(), 1);
    let err = t
        .core
        .customers()
        .update(c.id, with_custom("Alt", Some(CustomValues::new())))
        .unwrap_err();
    match err {
        CoreError::Validation(i) => {
            assert_eq!(i[0].field, format!("custom.{}", f.id));
            assert_eq!(i[0].message, "Pflichtfeld „Branche“ fehlt");
        }
        other => panic!("{other:?}"),
    }
    t.core
        .customers()
        .update(
            c.id,
            with_custom(
                "Alt",
                Some(vals(vec![(&f, CustomValue::Text("IT".into()))])),
            ),
        )
        .unwrap();
}

#[test]
fn failed_custom_write_leaves_record_unchanged() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("Alt"))
        .unwrap();
    let f = field_with(
        &t,
        CustomModel::Customer,
        "Branche",
        FieldType::Text,
        true,
        Vec::new(),
        None,
    );
    t.core
        .customers()
        .update(c.id, with_custom("Neu", Some(CustomValues::new())))
        .unwrap_err();
    assert_eq!(t.core.customers().get(c.id).unwrap().company_name, "Alt");
    let _ = f;
}

#[test]
fn new_field_is_empty_for_existing_records() {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("Alt"))
        .unwrap();
    field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    assert!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn all_values_for_list() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let a = t
        .core
        .customers()
        .create(with_custom(
            "A",
            Some(vals(vec![(&f, CustomValue::Text("1".into()))])),
        ))
        .unwrap();
    let b = t
        .core
        .customers()
        .create(with_custom(
            "B",
            Some(vals(vec![(&f, CustomValue::Text("2".into()))])),
        ))
        .unwrap();
    let c = t
        .core
        .customers()
        .create(common::customer_input("C"))
        .unwrap();
    let all = t
        .core
        .custom_fields()
        .all_values(CustomModel::Customer)
        .unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.contains_key(&a.id) && all.contains_key(&b.id) && !all.contains_key(&c.id));
}

#[test]
fn format_value_examples() {
    let t = common::core();
    let date = field(&t, CustomModel::Customer, "Seit", FieldType::Date);
    let amount = field(&t, CustomModel::Customer, "Budget", FieldType::Amount);
    let flag = field(&t, CustomModel::Customer, "Aktiv", FieldType::Boolean);
    let sel = field_with(
        &t,
        CustomModel::Customer,
        "Stufe",
        FieldType::Select,
        false,
        vec![opt("a", "Alpha"), opt("b", "Beta")],
        None,
    );
    let multi = field_with(
        &t,
        CustomModel::Customer,
        "Tags",
        FieldType::MultiSelect,
        false,
        vec![opt("a", "Alpha"), opt("b", "Beta")],
        None,
    );
    let link = field_with(
        &t,
        CustomModel::Customer,
        "Partner",
        FieldType::Link,
        false,
        Vec::new(),
        Some(CustomModel::Customer),
    );
    let target = t
        .core
        .customers()
        .create(common::customer_input("Ziel GmbH"))
        .unwrap();
    let conn = raw_conn(&t);
    let f = |fld: &CustomField, v: CustomValue| format_value(&conn, fld, &v, "EUR");
    assert_eq!(
        f(&date, CustomValue::Date(common::d(2026, 3, 12))),
        "12.03.2026"
    );
    assert_eq!(
        f(&amount, CustomValue::Number(dec!(1234.5))),
        "1.234,50 EUR"
    );
    assert_eq!(f(&flag, CustomValue::Bool(true)), "Ja");
    assert_eq!(f(&flag, CustomValue::Bool(false)), "Nein");
    assert_eq!(f(&sel, CustomValue::Option("b".into())), "Beta");
    assert_eq!(
        f(&multi, CustomValue::Options(vec!["a".into(), "b".into()])),
        "Alpha, Beta"
    );
    assert_eq!(f(&link, CustomValue::Link(target.id)), "Ziel GmbH");
    t.core.customers().delete(target.id).unwrap();
    assert_eq!(f(&link, CustomValue::Link(target.id)), "(gelöscht)");
    assert_eq!(f(&link, CustomValue::Link(Uuid::now_v7())), "(gelöscht)");
}

#[test]
fn article_and_project_accept_custom_values() {
    let t = common::core();
    let af = field(&t, CustomModel::Article, "Lieferant", FieldType::Text);
    let pf = field(&t, CustomModel::Project, "Aktenzeichen", FieldType::Text);
    let article_input = |custom| ArticleInput {
        title: "Beratung".into(),
        description: String::new(),
        unit_code: "HUR".into(),
        unit_price: dec!(95),
        tax_rate: dec!(19),
        custom,
    };
    let a = t
        .core
        .articles()
        .create(article_input(Some(vals(vec![(
            &af,
            CustomValue::Text("X".into()),
        )]))))
        .unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Article, a.id)
            .unwrap()[&af.id.to_string()],
        CustomValue::Text("X".into())
    );
    t.core
        .articles()
        .update(
            a.id,
            article_input(Some(vals(vec![(&af, CustomValue::Text("Y".into()))]))),
        )
        .unwrap();
    t.core.articles().update(a.id, article_input(None)).unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Article, a.id)
            .unwrap()[&af.id.to_string()],
        CustomValue::Text("Y".into())
    );

    let cust = t
        .core
        .customers()
        .create(common::customer_input("K"))
        .unwrap();
    let project_input = |custom| ProjectInput {
        customer_id: cust.id,
        name: "Projekt".into(),
        custom,
        ..Default::default()
    };
    let p = t
        .core
        .projects()
        .create(project_input(Some(vals(vec![(
            &pf,
            CustomValue::Text("AZ-1".into()),
        )]))))
        .unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Project, p.id)
            .unwrap()[&pf.id.to_string()],
        CustomValue::Text("AZ-1".into())
    );
    t.core
        .projects()
        .update(
            p.id,
            project_input(Some(vals(vec![(&pf, CustomValue::Text("AZ-2".into()))]))),
        )
        .unwrap();
    t.core.projects().update(p.id, project_input(None)).unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Project, p.id)
            .unwrap()[&pf.id.to_string()],
        CustomValue::Text("AZ-2".into())
    );
    // Pflichtfeld verhindert auch das Anlegen, ohne Projekt zu hinterlassen
    field_with(
        &t,
        CustomModel::Project,
        "Pflicht",
        FieldType::Text,
        true,
        Vec::new(),
        None,
    );
    t.core
        .projects()
        .create(project_input(Some(CustomValues::new())))
        .unwrap_err();
    assert_eq!(t.core.projects().list(None, true).unwrap().len(), 1);
}

#[test]
fn archived_values_are_hidden_but_kept() {
    let t = common::core();
    let f = field(&t, CustomModel::Customer, "Notiz", FieldType::Text);
    let c = t
        .core
        .customers()
        .create(with_custom(
            "K",
            Some(vals(vec![(&f, CustomValue::Text("x".into()))])),
        ))
        .unwrap();
    set_archived(&t, &f, true);
    assert!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap()
            .is_empty()
    );
    // Vollständiger Ersatz lässt den Wert des archivierten Felds unberührt.
    t.core
        .customers()
        .update(c.id, with_custom("K", Some(CustomValues::new())))
        .unwrap();
    set_archived(&t, &f, false);
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, c.id)
            .unwrap()[&f.id.to_string()],
        CustomValue::Text("x".into())
    );
}

#[test]
fn unchanged_link_to_deleted_target_still_saves() {
    let t = common::core();
    let f = field_with(
        &t,
        CustomModel::Customer,
        "Partner",
        FieldType::Link,
        true,
        Vec::new(),
        Some(CustomModel::Customer),
    );
    let b = t
        .core
        .customers()
        .create(common::customer_input("B"))
        .unwrap();
    let full = vals(vec![(&f, CustomValue::Link(b.id))]);
    let a = t
        .core
        .customers()
        .create(with_custom("A", Some(full.clone())))
        .unwrap();
    t.core.customers().delete(b.id).unwrap();
    t.core
        .customers()
        .update(a.id, with_custom("A neu", Some(full.clone())))
        .unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Customer, a.id)
            .unwrap(),
        full
    );
    let changed = vals(vec![(&f, CustomValue::Link(Uuid::now_v7()))]);
    let e = t
        .core
        .customers()
        .update(a.id, with_custom("A neu", Some(changed)))
        .unwrap_err();
    assert_eq!(issue_field(e), format!("custom.{}", f.id));
}
