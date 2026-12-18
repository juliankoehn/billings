mod common;

use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomModel, FieldInput, FieldOption, FieldPatch, FieldType, RevisionKind, derive_key,
};
use uuid::Uuid;

fn input(label: &str, field_type: FieldType) -> FieldInput {
    FieldInput {
        label: label.into(),
        key: None,
        field_type,
        required: false,
        options: Vec::new(),
        link_model: None,
        show_on_documents: false,
        applies_to: None,
    }
}

fn issue_field(e: CoreError) -> String {
    match e {
        CoreError::Validation(i) => i[0].field.clone(),
        other => panic!("keine Validierung: {other:?}"),
    }
}

fn ext_columns(t: &common::TestCore, table: &str) -> Vec<String> {
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info(\"{table}\")"))
        .unwrap();
    stmt.query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

#[test]
fn derive_key_handles_umlauts_and_symbols() {
    assert_eq!(derive_key("Größe (cm)"), "groesse_cm");
    assert_eq!(derive_key("a; DROP TABLE x"), "a_drop_table_x");
    assert_eq!(derive_key("\"Zitat\""), "zitat");
    assert_eq!(derive_key("1. Kontakt"), "f_1_kontakt");
    assert_eq!(derive_key("???"), "feld");
    assert_eq!(derive_key(&"a".repeat(60)).len(), 40);
}

#[test]
fn create_field_adds_column_and_revision() {
    let t = common::core();
    let cf = t.core.custom_fields();
    assert_eq!(cf.schema_version().unwrap(), 0);
    let f = cf
        .create_field(CustomModel::Customer, input("Branche", FieldType::Text))
        .unwrap();
    assert_eq!(f.key, "branche");
    assert!(f.column.starts_with("f_") && f.column.len() == 34);
    assert_eq!(cf.fields(CustomModel::Customer).unwrap(), vec![f.clone()]);
    assert!(ext_columns(&t, "customers_x").contains(&f.column));
    let revs = cf.revisions().unwrap();
    assert_eq!(revs[0].kind, RevisionKind::FieldCreated);
    assert_eq!(revs[0].field_id, f.id);
    assert_eq!(cf.schema_version().unwrap(), 1);
}

#[test]
fn special_characters_in_labels_do_not_break_sql() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = cf
        .create_field(
            CustomModel::Article,
            input("a; DROP TABLE articles; --", FieldType::Boolean),
        )
        .unwrap();
    assert_eq!(f.key, "a_drop_table_articles");
    assert_eq!(f.label, "a; DROP TABLE articles; --");
    assert!(ext_columns(&t, "articles_x").contains(&f.column));
}

#[test]
fn duplicate_key_is_rejected() {
    let t = common::core();
    let cf = t.core.custom_fields();
    cf.create_field(CustomModel::Customer, input("Branche", FieldType::Text))
        .unwrap();
    let e = cf
        .create_field(CustomModel::Customer, input("Branche", FieldType::Text))
        .unwrap_err();
    assert_eq!(issue_field(e), "key");
    // in einem anderen Modell ist derselbe Schlüssel erlaubt
    cf.create_field(CustomModel::Project, input("Branche", FieldType::Text))
        .unwrap();
}

#[test]
fn invalid_key_is_rejected() {
    let t = common::core();
    let cf = t.core.custom_fields();
    for bad in ["Groß", "_x", "1abc", &"a".repeat(41)] {
        let mut i = input("Feld", FieldType::Text);
        i.key = Some(bad.to_string());
        let e = cf.create_field(CustomModel::Customer, i).unwrap_err();
        assert_eq!(issue_field(e), "key", "{bad}");
    }
}

#[test]
fn select_needs_options_and_link_needs_model() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let e = cf
        .create_field(CustomModel::Customer, input("Stufe", FieldType::Select))
        .unwrap_err();
    assert_eq!(issue_field(e), "options");
    let e = cf
        .create_field(CustomModel::Customer, input("Partner", FieldType::Link))
        .unwrap_err();
    assert_eq!(issue_field(e), "linkModel");

    let mut i = input("Stufe", FieldType::Select);
    i.options = vec![FieldOption {
        id: String::new(),
        label: "Gold".into(),
        hidden: false,
    }];
    let f = cf.create_field(CustomModel::Customer, i).unwrap();
    assert_eq!(f.options.len(), 1);
    assert!(!f.options[0].id.is_empty());
}

#[test]
fn rename_changes_only_metadata() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = cf
        .create_field(CustomModel::Customer, input("Branche", FieldType::Text))
        .unwrap();
    let v = cf.schema_version().unwrap();
    let g = cf
        .update_field(
            f.id,
            FieldPatch {
                label: "Wirtschaftszweig".into(),
                key: "zweig".into(),
                required: false,
                options: Vec::new(),
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    assert_eq!(g.column, f.column);
    assert_eq!(g.label, "Wirtschaftszweig");
    assert_eq!(g.key, "zweig");
    assert_eq!(cf.revisions().unwrap()[0].kind, RevisionKind::FieldRenamed);
    assert_eq!(cf.schema_version().unwrap(), v + 1);
    assert_eq!(ext_columns(&t, "customers_x").len(), 2);
}

#[test]
fn unchanged_update_writes_no_revision() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = cf
        .create_field(CustomModel::Customer, input("Branche", FieldType::Text))
        .unwrap();
    cf.update_field(
        f.id,
        FieldPatch {
            label: f.label.clone(),
            key: f.key.clone(),
            required: f.required,
            options: f.options.clone(),
            show_on_documents: f.show_on_documents,
            applies_to: None,
        },
    )
    .unwrap();
    assert_eq!(cf.revisions().unwrap().len(), 1);
}

#[test]
fn limit_of_100_fields_per_model() {
    let t = common::core();
    let cf = t.core.custom_fields();
    for n in 0..100 {
        cf.create_field(
            CustomModel::Offer,
            input(&format!("Feld {n}"), FieldType::Text),
        )
        .unwrap();
    }
    let e = cf
        .create_field(CustomModel::Offer, input("Feld 100", FieldType::Text))
        .unwrap_err();
    match e {
        CoreError::Validation(i) => assert!(i[0].message.contains("Höchstens 100 eigene Felder")),
        other => panic!("{other:?}"),
    }
    // anderes Modell ist nicht betroffen
    cf.create_field(CustomModel::Invoice, input("Feld", FieldType::Text))
        .unwrap();
}

#[test]
fn reorder_sets_positions() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let a = cf
        .create_field(CustomModel::Customer, input("A", FieldType::Text))
        .unwrap();
    let b = cf
        .create_field(CustomModel::Customer, input("B", FieldType::Text))
        .unwrap();
    let c = cf
        .create_field(CustomModel::Customer, input("C", FieldType::Text))
        .unwrap();
    cf.reorder(CustomModel::Customer, vec![c.id, a.id, b.id])
        .unwrap();
    let ids: Vec<Uuid> = cf
        .fields(CustomModel::Customer)
        .unwrap()
        .iter()
        .map(|f| f.id)
        .collect();
    assert_eq!(ids, vec![c.id, a.id, b.id]);
    assert_eq!(
        cf.revisions().unwrap()[0].kind,
        RevisionKind::FieldReordered
    );
    // unvollständige Liste wird abgelehnt
    assert!(cf.reorder(CustomModel::Customer, vec![a.id]).is_err());
}

#[test]
fn failed_create_leaves_nothing() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let before = ext_columns(&t, "customers_x");
    let mut i = input("Branche", FieldType::Text);
    i.key = Some("Ungültig!".into());
    assert!(cf.create_field(CustomModel::Customer, i).is_err());
    assert_eq!(ext_columns(&t, "customers_x"), before);
    assert!(cf.revisions().unwrap().is_empty());
    assert_eq!(cf.schema_version().unwrap(), 0);
    assert!(cf.fields(CustomModel::Customer).unwrap().is_empty());
}

#[test]
fn system_fields_list_fixed_fields_per_model() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let company = cf.system_fields(CustomModel::Company);
    let labels: Vec<&str> = company.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "Name",
            "Kundennummer",
            "Straße",
            "PLZ",
            "Ort",
            "Land",
            "E-Mail",
            "Telefon",
            "USt-IdNr.",
            "Leitweg-ID",
            "Steuermodus",
            "Zahlungsziel",
            "E-Rechnungsformat",
            "Status",
        ]
    );
    let status = company.iter().find(|f| f.key == "status").unwrap();
    assert_eq!(status.field_type, Some(FieldType::Select));
    assert_eq!(company[0].key, "companyName");
    assert!(company[0].required);

    let person = cf.system_fields(CustomModel::Person);
    assert!(person.iter().any(|f| f.label == "Vorname"));
    assert_eq!(person.last().unwrap().key, "status");

    let article = cf.system_fields(CustomModel::Article);
    assert!(article.iter().any(|f| f.label == "Bezeichnung"));
    assert!(article.iter().all(|f| f.key != "status"));
    for m in [
        CustomModel::Activity,
        CustomModel::Project,
        CustomModel::Offer,
        CustomModel::Invoice,
    ] {
        assert!(!cf.system_fields(m).is_empty(), "{m:?}");
    }
    let keys: Vec<&str> = company.iter().map(|f| f.key.as_str()).collect();
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), keys.len());
}
