mod common;

use billings_core::error::CoreError;
use billings_core::model::crm::{CrmColor, CrmModel};
use billings_core::model::custom::{
    CustomModel, CustomValue, CustomValues, FieldFilter, FieldInput, FieldType, FilterOp,
    ListFilter, ListSort, ListView, SavedViewInput,
};
use billings_core::model::customer::{CustomerFilter, CustomerInput, CustomerKind};
use common::*;
use uuid::Uuid;

fn status(t: &TestCore, model: CrmModel, label: &str) -> Uuid {
    t.core
        .statuses()
        .list(model)
        .unwrap()
        .into_iter()
        .find(|s| s.label == label)
        .unwrap()
        .id
}

fn company_with_status(t: &TestCore, name: &str, status: Uuid) -> Uuid {
    let mut input = customer_input(name);
    input.status_id = Some(status);
    t.core.customers().create(input).unwrap().id
}

fn sorted(mut v: Vec<Uuid>) -> Vec<Uuid> {
    v.sort();
    v
}

fn view_input(list: &str, name: &str, filters: Vec<ListFilter>) -> SavedViewInput {
    SavedViewInput {
        list: list.into(),
        name: name.into(),
        columns: vec!["status".into()],
        sort: Some(ListSort {
            column: "name".into(),
            descending: false,
        }),
        filters,
    }
}

#[test]
fn save_load_rename_delete_with_status_and_tag_filters() {
    let t = core();
    let kunde = status(&t, CrmModel::Company, "Kunde");
    let vip = t
        .core
        .tags()
        .create("VIP".into(), CrmColor::Purple)
        .unwrap();
    let filters = vec![
        ListFilter::Status(vec![kunde]),
        ListFilter::Tags(vec![vip.id]),
    ];
    let v = t
        .core
        .custom_fields()
        .save_view(None, view_input("customers", "VIP-Kunden", filters.clone()))
        .unwrap();
    assert_eq!(v.list, "customers");
    assert_eq!(v.name, "VIP-Kunden");
    assert_eq!(v.filters, filters);
    assert_eq!(v.position, 1);
    let second = t
        .core
        .custom_fields()
        .save_view(None, view_input("customers", "Leads", vec![]))
        .unwrap();
    assert_eq!(second.position, 2);
    assert!(t.core.custom_fields().views("contacts").unwrap().is_empty());
    assert_eq!(
        t.core.custom_fields().views("customers").unwrap(),
        vec![v.clone(), second.clone()]
    );

    let renamed = t
        .core
        .custom_fields()
        .rename_view(v.id, " Beste Kunden ".into())
        .unwrap();
    assert_eq!(renamed.name, "Beste Kunden");
    assert_eq!(renamed.filters, filters);

    let mut changed = view_input("customers", "Beste Kunden", vec![]);
    changed.columns = vec![];
    let updated = t
        .core
        .custom_fields()
        .save_view(Some(v.id), changed)
        .unwrap();
    assert!(updated.filters.is_empty());
    assert_eq!(updated.position, 1);

    t.core.custom_fields().delete_view(v.id).unwrap();
    assert_eq!(
        t.core.custom_fields().views("customers").unwrap(),
        vec![second]
    );
    assert!(matches!(
        t.core.custom_fields().delete_view(v.id).unwrap_err(),
        CoreError::NotFound
    ));
}

#[test]
fn default_view_stays_in_list_views() {
    let t = core();
    t.core
        .custom_fields()
        .save_list_view(
            "customers",
            ListView {
                columns: vec!["a".into()],
                sort: None,
            },
        )
        .unwrap();
    t.core
        .custom_fields()
        .save_view(None, view_input("customers", "X", vec![]))
        .unwrap();
    assert_eq!(
        t.core
            .custom_fields()
            .list_view("customers")
            .unwrap()
            .unwrap()
            .columns,
        ["a"]
    );
}

#[test]
fn view_validation() {
    let t = core();
    let cf = t.core.custom_fields();
    let invalid = |r: Result<_, CoreError>| {
        assert!(matches!(r, Err(CoreError::Validation(_))), "{r:?}");
    };
    invalid(cf.save_view(None, view_input("nope", "X", vec![])));
    invalid(cf.save_view(None, view_input("customers", "  ", vec![])));
    cf.save_view(None, view_input("customers", "Doppelt", vec![]))
        .unwrap();
    invalid(cf.save_view(None, view_input("customers", "doppelt", vec![])));
    // Gleicher Name in einer anderen Liste ist erlaubt.
    cf.save_view(None, view_input("contacts", "Doppelt", vec![]))
        .unwrap();
    let mut sql = view_input("customers", "SQL", vec![]);
    sql.columns = vec![format!("f_{}", Uuid::now_v7().simple())];
    invalid(cf.save_view(None, sql));
    // Status und Tags nur bei Firmen und Kontakten, Status des passenden Modells.
    let kunde = status(&t, CrmModel::Company, "Kunde");
    invalid(cf.save_view(
        None,
        view_input("articles", "S", vec![ListFilter::Status(vec![kunde])]),
    ));
    invalid(cf.save_view(
        None,
        view_input("contacts", "S", vec![ListFilter::Status(vec![kunde])]),
    ));
    invalid(cf.save_view(
        None,
        view_input("customers", "S", vec![ListFilter::Status(vec![])]),
    ));
    invalid(cf.save_view(
        None,
        view_input(
            "customers",
            "T",
            vec![ListFilter::Tags(vec![Uuid::now_v7()])],
        ),
    ));
    assert!(matches!(
        cf.rename_view(Uuid::now_v7(), "x".into()).unwrap_err(),
        CoreError::NotFound
    ));
}

#[test]
fn filters_ids_by_status_tags_and_fields() {
    let t = core();
    let kunde = status(&t, CrmModel::Company, "Kunde");
    let lead = status(&t, CrmModel::Company, "Lead");
    let vip = t
        .core
        .tags()
        .create("VIP".into(), CrmColor::Purple)
        .unwrap();
    let field = t
        .core
        .custom_fields()
        .create_field(
            CustomModel::Company,
            FieldInput {
                label: "Branche".into(),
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
    let a = company_with_status(&t, "A GmbH", kunde);
    let b = company_with_status(&t, "B GmbH", kunde);
    let c = company_with_status(&t, "C GmbH", lead);
    t.core.tags().set_tags(a, vec![vip.id]).unwrap();
    t.core.tags().set_tags(c, vec![vip.id]).unwrap();
    let mut values = CustomValues::new();
    values.insert(field.id.to_string(), CustomValue::Text("Bau".into()));
    let mut input = customer_input("B GmbH");
    input.status_id = Some(kunde);
    input.custom = Some(values);
    t.core.customers().update(b, input).unwrap();
    // Eine Person mit gleichem Tag gehört nicht in die Firmenliste.
    let p = t
        .core
        .customers()
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "E".into(),
            last_name: "M".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    t.core.tags().set_tags(p, vec![vip.id]).unwrap();

    let cf = t.core.custom_fields();
    let ids = |f: Vec<ListFilter>| sorted(cf.list_filter_ids(CustomModel::Company, f).unwrap());
    assert_eq!(
        ids(vec![ListFilter::Status(vec![kunde])]),
        sorted(vec![a, b])
    );
    assert_eq!(
        ids(vec![ListFilter::Tags(vec![vip.id])]),
        sorted(vec![a, c])
    );
    assert_eq!(
        ids(vec![
            ListFilter::Status(vec![kunde]),
            ListFilter::Tags(vec![vip.id])
        ]),
        vec![a]
    );
    assert_eq!(
        ids(vec![
            ListFilter::Status(vec![kunde, lead]),
            ListFilter::Field(FieldFilter {
                field_id: field.id,
                op: FilterOp::Contains("bau".into()),
            })
        ]),
        vec![b]
    );
    assert_eq!(
        sorted(
            cf.list_filter_ids(CustomModel::Customer, vec![ListFilter::Tags(vec![vip.id])])
                .unwrap()
        ),
        sorted(vec![a, c, p])
    );
    assert!(
        cf.list_filter_ids(CustomModel::Article, vec![ListFilter::Tags(vec![vip.id])])
            .is_err()
    );

    // Die Kundenliste kennt dieselben Filter.
    let listed: Vec<Uuid> = t
        .core
        .customers()
        .list_filtered(CustomerFilter {
            status_ids: vec![kunde],
            tag_ids: vec![vip.id],
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(listed, [a]);
}

#[test]
fn list_filter_json_is_tagged() {
    let id = Uuid::nil();
    let json = serde_json::to_value(vec![
        ListFilter::Status(vec![id]),
        ListFilter::Tags(vec![id]),
        ListFilter::Field(FieldFilter {
            field_id: id,
            op: FilterOp::Is(true),
        }),
    ])
    .unwrap();
    assert_eq!(
        json,
        serde_json::json!([
            {"kind": "status", "value": [id]},
            {"kind": "tags", "value": [id]},
            {"kind": "field", "value": {"fieldId": id, "op": {"op": "is", "value": true}}},
        ])
    );
}

#[test]
fn field_usage_counts_saved_views() {
    let t = core();
    let cf = t.core.custom_fields();
    let field = cf
        .create_field(
            CustomModel::Company,
            FieldInput {
                label: "Branche".into(),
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
    let mut col = view_input("customers", "Spalte", vec![]);
    col.columns = vec![field.id.to_string()];
    cf.save_view(None, col).unwrap();
    cf.save_view(
        None,
        view_input(
            "customers",
            "Filter",
            vec![ListFilter::Field(FieldFilter {
                field_id: field.id,
                op: FilterOp::Empty(false),
            })],
        ),
    )
    .unwrap();
    assert_eq!(cf.usage(field.id).unwrap().list_views, 2);
}

#[test]
fn deleting_a_status_removes_it_from_saved_view_filters() {
    let t = core();
    let kunde = status(&t, CrmModel::Company, "Kunde");
    let gone = t
        .core
        .statuses()
        .create(CrmModel::Company, "Weg".into(), CrmColor::Purple)
        .unwrap()
        .id;
    let vip = t
        .core
        .tags()
        .create("VIP".into(), CrmColor::Purple)
        .unwrap();
    let views = t.core.custom_fields();
    let both = views
        .save_view(
            None,
            view_input(
                "customers",
                "Beide",
                vec![
                    ListFilter::Status(vec![gone, kunde]),
                    ListFilter::Tags(vec![vip.id]),
                ],
            ),
        )
        .unwrap();
    let only = views
        .save_view(
            None,
            view_input(
                "customers",
                "Nur weg",
                vec![
                    ListFilter::Status(vec![gone]),
                    ListFilter::Tags(vec![vip.id]),
                ],
            ),
        )
        .unwrap();

    t.core.statuses().delete(gone).unwrap();

    let after = views.views("customers").unwrap();
    let find = |id: Uuid| after.iter().find(|v| v.id == id).unwrap().clone();
    assert_eq!(
        find(both.id).filters,
        vec![
            ListFilter::Status(vec![kunde]),
            ListFilter::Tags(vec![vip.id])
        ]
    );
    assert_eq!(
        find(only.id).filters,
        vec![ListFilter::Tags(vec![vip.id])],
        "leerer Statusfilter fällt weg"
    );
    // Die Ansicht lässt sich danach wieder speichern.
    let mut input = view_input("customers", "Nur weg", find(only.id).filters);
    input.columns = vec![];
    views.save_view(Some(only.id), input).unwrap();
}
