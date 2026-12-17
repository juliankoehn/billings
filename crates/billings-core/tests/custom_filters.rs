mod common;

use billings_core::Core;
use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValue, CustomValues, FieldFilter, FieldInput, FieldOption,
    FieldPatch, FieldStatus, FieldType, FilterOp, ListSort, ListView, RevisionKind,
};
use billings_core::model::customer::CustomerInput;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn field_of(
    core: &Core,
    label: &str,
    field_type: FieldType,
    options: Vec<FieldOption>,
    link_model: Option<CustomModel>,
) -> CustomField {
    core.custom_fields()
        .create_field(
            CustomModel::Customer,
            FieldInput {
                label: label.into(),
                key: None,
                field_type,
                required: false,
                options,
                link_model,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap()
}

fn field(t: &common::TestCore, label: &str, field_type: FieldType) -> CustomField {
    field_of(&t.core, label, field_type, Vec::new(), None)
}

fn opt(id: &str, label: &str) -> FieldOption {
    FieldOption {
        id: id.into(),
        label: label.into(),
        hidden: false,
    }
}

fn customer(t: &common::TestCore, name: &str, values: &[(&CustomField, CustomValue)]) -> Uuid {
    let custom: CustomValues = values
        .iter()
        .map(|(f, v)| (f.id.to_string(), v.clone()))
        .collect();
    t.core
        .customers()
        .create(CustomerInput {
            custom: Some(custom),
            ..common::customer_input(name)
        })
        .unwrap()
        .id
}

fn filter(f: &CustomField, op: FilterOp) -> FieldFilter {
    FieldFilter { field_id: f.id, op }
}

fn ids(t: &common::TestCore, filters: Vec<FieldFilter>) -> Vec<Uuid> {
    let mut v = t
        .core
        .custom_fields()
        .filter_ids(CustomModel::Customer, filters)
        .unwrap();
    v.sort();
    v
}

fn sorted(mut v: Vec<Uuid>) -> Vec<Uuid> {
    v.sort();
    v
}

fn raw_conn(t: &common::TestCore) -> rusqlite::Connection {
    rusqlite::Connection::open(t.core.db_path()).unwrap()
}

fn reopen(t: common::TestCore) -> common::TestCore {
    let common::TestCore { core, dir } = t;
    drop(core);
    let core = Core::open(dir.path()).unwrap();
    common::TestCore { core, dir }
}

fn message(e: CoreError) -> String {
    match e {
        CoreError::Validation(i) => i[0].message.clone(),
        other => panic!("keine Validierung: {other:?}"),
    }
}

fn status_of(t: &common::TestCore, f: &CustomField) -> FieldStatus {
    t.core
        .custom_fields()
        .fields(CustomModel::Customer)
        .unwrap()
        .into_iter()
        .find(|x| x.id == f.id)
        .unwrap()
        .status
}

#[test]
fn missing_column_marks_field_damaged() {
    let t = common::core();
    let keep = field(&t, "Branche", FieldType::Text);
    let gone = field(&t, "Notiz", FieldType::Text);
    let c = customer(
        &t,
        "Beispiel GmbH",
        &[
            (&keep, CustomValue::Text("IT".into())),
            (&gone, CustomValue::Text("x".into())),
        ],
    );
    raw_conn(&t)
        .execute_batch(&format!(
            "ALTER TABLE customers_x DROP COLUMN \"{}\"",
            gone.column
        ))
        .unwrap();
    let t = reopen(t);

    assert_eq!(status_of(&t, &gone), FieldStatus::Damaged);
    assert_eq!(status_of(&t, &keep), FieldStatus::Active);
    let flag: bool = raw_conn(&t)
        .query_row(
            "SELECT damaged FROM custom_fields WHERE id = ?1",
            [gone.id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert!(flag, "Kennzeichen wird beim Öffnen gesetzt");
    let values = t
        .core
        .custom_fields()
        .values(CustomModel::Customer, c)
        .unwrap();
    assert_eq!(values.len(), 1);
    assert!(values.contains_key(&keep.id.to_string()));
    // nichts gelöscht
    assert_eq!(
        t.core
            .custom_fields()
            .fields(CustomModel::Customer)
            .unwrap()
            .len(),
        2
    );
    // Filter auf ein beschädigtes Feld ist ein Fehler
    let e = t
        .core
        .custom_fields()
        .filter_ids(
            CustomModel::Customer,
            vec![filter(&gone, FilterOp::Empty(true))],
        )
        .unwrap_err();
    assert!(matches!(e, CoreError::Validation(ref i) if i[0].field == "filters"));
}

#[test]
fn restored_column_clears_damaged_flag_on_open() {
    let t = common::core();
    let f = field(&t, "Branche", FieldType::Text);
    raw_conn(&t)
        .execute(
            "UPDATE custom_fields SET damaged = 1 WHERE id = ?1",
            [f.id.to_string()],
        )
        .unwrap();
    let t = reopen(t);
    assert_eq!(status_of(&t, &f), FieldStatus::Active);
}

#[test]
fn damaged_status_wins_over_archived() {
    let t = common::core();
    let f = field(&t, "Branche", FieldType::Text);
    t.core.custom_fields().archive_field(f.id).unwrap();
    raw_conn(&t)
        .execute_batch(&format!(
            "ALTER TABLE customers_x DROP COLUMN \"{}\"",
            f.column
        ))
        .unwrap();
    assert_eq!(status_of(&t, &f), FieldStatus::Damaged);
    // ... und auch nach dem Neuöffnen mit gesetztem Kennzeichen
    let t = reopen(t);
    assert_eq!(status_of(&t, &f), FieldStatus::Damaged);
}

#[test]
fn damaged_field_can_be_deleted_without_backup() {
    let t = common::core();
    let f = field(&t, "Notiz", FieldType::Text);
    raw_conn(&t)
        .execute_batch(&format!(
            "ALTER TABLE customers_x DROP COLUMN \"{}\"",
            f.column
        ))
        .unwrap();
    let t = reopen(t);
    let cf2 = t.core.custom_fields();
    // archivieren und wiederherstellen bleiben verwehrt
    assert!(matches!(
        cf2.archive_field(f.id),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        cf2.restore_field(f.id),
        Err(CoreError::Validation(_))
    ));
    let rev = cf2.delete_field(f.id).unwrap();
    assert_eq!(rev.kind, RevisionKind::FieldDeleted);
    assert_eq!(rev.backup, None);
    assert!(!t.dir.path().join("backups").exists());
    assert!(cf2.fields(CustomModel::Customer).unwrap().is_empty());
}

#[test]
fn unknown_type_reads_as_unsupported() {
    let t = common::core();
    let f = field(&t, "Formel", FieldType::Text);
    raw_conn(&t)
        .execute(
            "UPDATE custom_fields SET field_type = 'formula' WHERE id = ?1",
            [f.id.to_string()],
        )
        .unwrap();
    let t = reopen(t);
    assert_eq!(status_of(&t, &f), FieldStatus::Unsupported);

    let cf = t.core.custom_fields();
    let e = cf
        .update_field(
            f.id,
            FieldPatch {
                label: "Neu".into(),
                key: f.key.clone(),
                required: false,
                options: Vec::new(),
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap_err();
    assert!(message(e).starts_with("Mit neuerer Billings-Version angelegt"));

    let custom: CustomValues = [(f.id.to_string(), CustomValue::Text("x".into()))]
        .into_iter()
        .collect();
    let e = t
        .core
        .customers()
        .create(CustomerInput {
            custom: Some(custom),
            ..common::customer_input("Beispiel GmbH")
        })
        .unwrap_err();
    assert!(message(e).starts_with("Mit neuerer Billings-Version angelegt"));
}

#[test]
fn filter_contains_range_anyof_link_empty() {
    let t = common::core();
    let text = field(&t, "Branche", FieldType::Text);
    let num = field(&t, "Menge", FieldType::Number);
    let amount = field(&t, "Umsatz", FieldType::Amount);
    let date = field(&t, "Seit", FieldType::Date);
    let flag = field(&t, "VIP", FieldType::Boolean);
    let sel = field_of(
        &t.core,
        "Stufe",
        FieldType::Select,
        vec![opt("a", "A"), opt("b", "B")],
        None,
    );
    let multi = field_of(
        &t.core,
        "Tags",
        FieldType::MultiSelect,
        vec![opt("x", "X"), opt("y", "Y"), opt("z", "Z")],
        None,
    );
    let link_target = customer(&t, "Ziel AG", &[]);
    let link = field_of(
        &t.core,
        "Partner",
        FieldType::Link,
        Vec::new(),
        Some(CustomModel::Customer),
    );

    let d = |day| CustomValue::Date(common::d(2026, 3, day));
    let c1 = customer(
        &t,
        "Eins",
        &[
            (&text, CustomValue::Text("Maschinenbau".into())),
            (&num, CustomValue::Number(dec!(9))),
            (&amount, CustomValue::Number(dec!(100.50))),
            (&date, d(5)),
            (&flag, CustomValue::Bool(true)),
            (&sel, CustomValue::Option("a".into())),
            (&multi, CustomValue::Options(vec!["x".into(), "y".into()])),
            (&link, CustomValue::Link(link_target)),
        ],
    );
    let c2 = customer(
        &t,
        "Zwei",
        &[
            (&text, CustomValue::Text("IT 100% _ok".into())),
            (&num, CustomValue::Number(dec!(10))),
            (&amount, CustomValue::Number(dec!(2000))),
            (&date, d(15)),
            (&flag, CustomValue::Bool(false)),
            (&sel, CustomValue::Option("b".into())),
            (&multi, CustomValue::Options(vec!["z".into()])),
        ],
    );
    let c3 = customer(
        &t,
        "Drei",
        &[(&num, CustomValue::Number(dec!(20.5))), (&date, d(25))],
    );
    let all = sorted(vec![c1, c2, c3, link_target]);

    // Text: Groß/Klein egal, Jokerzeichen sind wörtlich
    assert_eq!(
        ids(
            &t,
            vec![filter(&text, FilterOp::Contains("MASCHINEN".into()))]
        ),
        vec![c1]
    );
    assert_eq!(
        ids(&t, vec![filter(&text, FilterOp::Contains("100%".into()))]),
        vec![c2]
    );
    assert_eq!(
        ids(&t, vec![filter(&text, FilterOp::Contains("_ok".into()))]),
        vec![c2]
    );
    assert!(ids(&t, vec![filter(&text, FilterOp::Contains("%".into()))]).len() == 1);
    assert!(
        ids(
            &t,
            vec![filter(&text, FilterOp::Contains("it'; --".into()))]
        )
        .is_empty()
    );

    // Zahl: numerisch (9 < 10), deutsche Schreibweise
    let range = |from: Option<&str>, to: Option<&str>| FilterOp::Range {
        from: from.map(Into::into),
        to: to.map(Into::into),
    };
    assert_eq!(
        ids(&t, vec![filter(&num, range(Some("10"), Some("20")))]),
        vec![c2]
    );
    assert_eq!(
        ids(&t, vec![filter(&num, range(Some("10"), None))]),
        sorted(vec![c2, c3])
    );
    assert_eq!(
        ids(&t, vec![filter(&num, range(None, Some("9,5")))]),
        vec![c1]
    );
    assert_eq!(
        ids(&t, vec![filter(&amount, range(Some("1.000,00"), None))]),
        vec![c2]
    );
    // Datum
    assert_eq!(
        ids(
            &t,
            vec![filter(&date, range(Some("2026-03-10"), Some("2026-03-20")))]
        ),
        vec![c2]
    );
    // Boolean
    assert_eq!(ids(&t, vec![filter(&flag, FilterOp::Is(true))]), vec![c1]);
    assert_eq!(ids(&t, vec![filter(&flag, FilterOp::Is(false))]), vec![c2]);
    // Auswahl und Mehrfachauswahl
    assert_eq!(
        ids(
            &t,
            vec![filter(&sel, FilterOp::AnyOf(vec!["b".into(), "q".into()]))]
        ),
        vec![c2]
    );
    assert_eq!(
        ids(
            &t,
            vec![filter(
                &multi,
                FilterOp::AnyOf(vec!["y".into(), "z".into()])
            )]
        ),
        sorted(vec![c1, c2])
    );
    assert_eq!(
        ids(&t, vec![filter(&multi, FilterOp::AnyOf(vec!["x".into()]))]),
        vec![c1]
    );
    // Verknüpfung
    assert_eq!(
        ids(&t, vec![filter(&link, FilterOp::LinkIs(link_target))]),
        vec![c1]
    );
    // Leer / nicht leer (auch Datensätze ohne Begleitzeile)
    assert_eq!(
        ids(&t, vec![filter(&text, FilterOp::Empty(true))]),
        sorted(vec![c3, link_target])
    );
    assert_eq!(
        ids(&t, vec![filter(&text, FilterOp::Empty(false))]),
        sorted(vec![c1, c2])
    );
    assert_eq!(
        ids(&t, vec![filter(&multi, FilterOp::Empty(true))]),
        sorted(vec![c3, link_target])
    );
    // UND-Verknüpfung, kein Filter = alle
    assert_eq!(
        ids(
            &t,
            vec![
                filter(&num, range(Some("10"), None)),
                filter(&text, FilterOp::Empty(false)),
            ]
        ),
        vec![c2]
    );
    assert_eq!(ids(&t, vec![]), all);
}

#[test]
fn filter_rejects_mismatches_and_inactive_fields() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let text = field(&t, "Branche", FieldType::Text);
    let num = field(&t, "Menge", FieldType::Number);
    let sel = field_of(
        &t.core,
        "Stufe",
        FieldType::Select,
        vec![opt("a", "A")],
        None,
    );
    let run = |f: FieldFilter| {
        cf.filter_ids(CustomModel::Customer, vec![f])
            .expect_err("Filter muss scheitern")
    };
    let is_filters_error =
        |e: CoreError| matches!(e, CoreError::Validation(ref i) if i[0].field == "filters");

    assert!(is_filters_error(run(filter(&text, FilterOp::Is(true)))));
    assert!(is_filters_error(run(filter(
        &num,
        FilterOp::Contains("1".into())
    ))));
    assert!(is_filters_error(run(filter(
        &text,
        FilterOp::Range {
            from: Some("1".into()),
            to: None
        }
    ))));
    assert!(is_filters_error(run(filter(
        &num,
        FilterOp::Range {
            from: Some("abc".into()),
            to: None
        }
    ))));
    assert!(is_filters_error(run(filter(&sel, FilterOp::AnyOf(vec![])))));
    assert!(is_filters_error(run(filter(
        &text,
        FilterOp::LinkIs(Uuid::now_v7())
    ))));
    assert!(is_filters_error(run(FieldFilter {
        field_id: Uuid::now_v7(),
        op: FilterOp::Empty(true)
    })));
    cf.archive_field(text.id).unwrap();
    assert!(is_filters_error(run(filter(&text, FilterOp::Empty(true)))));
}

#[test]
fn filter_excludes_soft_deleted() {
    let t = common::core();
    let f = field(&t, "Branche", FieldType::Text);
    let keep = customer(&t, "Bleibt", &[(&f, CustomValue::Text("IT".into()))]);
    let gone = customer(&t, "Weg", &[(&f, CustomValue::Text("IT".into()))]);
    t.core.customers().delete(gone).unwrap();
    assert_eq!(
        ids(&t, vec![filter(&f, FilterOp::Contains("it".into()))]),
        vec![keep]
    );
    assert_eq!(ids(&t, vec![]), vec![keep]);
}

#[test]
fn filter_op_serde_shape() {
    let f = FieldFilter {
        field_id: Uuid::nil(),
        op: FilterOp::Range {
            from: Some("1".into()),
            to: None,
        },
    };
    let json = serde_json::to_value(&f).unwrap();
    assert_eq!(json["op"]["op"], "range");
    let back: FieldFilter = serde_json::from_value(json).unwrap();
    assert_eq!(back, f);
    let c: FilterOp = serde_json::from_str(r#"{"op":"contains","value":"x"}"#).unwrap();
    assert_eq!(c, FilterOp::Contains("x".into()));
}

#[test]
fn list_view_roundtrip_and_unknown_list() {
    let t = common::core();
    let cf = t.core.custom_fields();
    assert_eq!(cf.list_view("customers").unwrap(), None);
    let f = field(&t, "Branche", FieldType::Text);

    let view = ListView {
        columns: vec!["name".into(), f.id.to_string()],
        sort: Some(ListSort {
            column: f.id.to_string(),
            descending: true,
        }),
    };
    cf.save_list_view("customers", view.clone()).unwrap();
    assert_eq!(cf.list_view("customers").unwrap(), Some(view));
    // überschreiben
    let view2 = ListView {
        columns: vec!["name".into()],
        sort: None,
    };
    cf.save_list_view("customers", view2.clone()).unwrap();
    assert_eq!(cf.list_view("customers").unwrap(), Some(view2.clone()));
    assert_eq!(cf.list_view("invoices").unwrap(), None);
    cf.save_list_view("contacts", view2.clone()).unwrap();
    assert_eq!(cf.list_view("contacts").unwrap(), Some(view2));

    for list in ["foo", "", "customers; DROP TABLE list_views"] {
        assert!(matches!(cf.list_view(list), Err(CoreError::Validation(_))));
        assert!(matches!(
            cf.save_list_view(
                list,
                ListView {
                    columns: vec![],
                    sort: None
                }
            ),
            Err(CoreError::Validation(_))
        ));
    }
    // SQL-Spaltennamen sind keine gültigen Listenspalten
    let e = cf
        .save_list_view(
            "customers",
            ListView {
                columns: vec![f.column.clone()],
                sort: None,
            },
        )
        .unwrap_err();
    assert!(matches!(e, CoreError::Validation(ref i) if i[0].field == "columns"));
    // die Verwendung zählt Ansichten über die Feld-ID
    cf.save_list_view(
        "articles",
        ListView {
            columns: vec![f.id.to_string()],
            sort: None,
        },
    )
    .unwrap();
    assert_eq!(cf.usage(f.id).unwrap().list_views, 1);
}

#[test]
fn contains_folds_unicode_case_and_sharp_s() {
    let t = common::core();
    let f = field(&t, "Name", FieldType::Text);
    let a = customer(&t, "A", &[(&f, CustomValue::Text("Müller".into()))]);
    let b = customer(&t, "B", &[(&f, CustomValue::Text("Größe (cm)".into()))]);
    let c = |s: &str| ids(&t, vec![filter(&f, FilterOp::Contains(s.into()))]);
    assert_eq!(c("MÜLLER"), vec![a]);
    assert_eq!(c("müller"), vec![a]);
    assert_eq!(c("GRÖSSE"), vec![b]);
    assert_eq!(c("größe"), vec![b]);
    assert_eq!(c("GROESSE"), Vec::<Uuid>::new());
}

#[test]
fn field_row_with_invalid_column_name_is_rejected() {
    let t = common::core();
    let f = field(&t, "Branche", FieldType::Text);
    raw_conn(&t)
        .execute(
            "UPDATE custom_fields SET column_name = 'x\" OR 1=1 --' WHERE id = ?1",
            [f.id.to_string()],
        )
        .unwrap();
    // Ein ungültiger Spaltenname landet nie in SQL: das Laden schlägt fehl.
    assert!(
        t.core
            .custom_fields()
            .fields(CustomModel::Customer)
            .is_err()
    );
}

#[test]
fn open_succeeds_when_damaged_flag_cannot_be_written() {
    let t = common::core();
    let f = field(&t, "Branche", FieldType::Text);
    let conn = raw_conn(&t);
    conn.execute_batch(&format!(
        "ALTER TABLE customers_x DROP COLUMN \"{}\"",
        f.column
    ))
    .unwrap();
    // Simuliert eine schreibgeschützte bzw. gesperrte Tabelle.
    conn.execute_batch(
        "CREATE TRIGGER no_update BEFORE UPDATE ON custom_fields \
         BEGIN SELECT RAISE(ABORT, 'gesperrt'); END;",
    )
    .unwrap();
    drop(conn);
    let t = reopen(t);
    let flag: bool = raw_conn(&t)
        .query_row(
            "SELECT damaged FROM custom_fields WHERE id = ?1",
            [f.id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!flag);
    // Der Status wird zur Laufzeit aus den vorhandenen Spalten bestimmt.
    assert_eq!(status_of(&t, &f), FieldStatus::Damaged);
}
