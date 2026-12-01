mod common;
use billings_core::error::CoreError;
use billings_core::tax::TaxMode;

#[test]
fn customer_crud_and_search() {
    let t = common::core();
    let c = t.core.customers();
    let acme = c.create(common::customer_input("ACME GmbH")).unwrap();
    let mut w = common::customer_input("");
    w.contact_name = "Wladimir Petrov".into();
    let wlad = c.create(w).unwrap();

    let names: Vec<_> = c
        .list(None)
        .unwrap()
        .into_iter()
        .map(|c| c.display_name())
        .collect();
    assert_eq!(names, vec!["ACME GmbH", "Wladimir Petrov"]);

    let found = c.list(Some("wlad".into())).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, wlad.id);

    let mut input = common::customer_input("ACME GmbH");
    input.city = "Hamburg".into();
    let updated = c.update(acme.id, input).unwrap();
    assert_eq!(updated.city, "Hamburg");
    assert!(updated.updated_at >= acme.updated_at);

    c.delete(wlad.id).unwrap();
    assert_eq!(c.list(None).unwrap().len(), 1);
    assert_eq!(c.get(wlad.id).unwrap().contact_name, "Wladimir Petrov");
}

#[test]
fn customer_requires_name_and_address() {
    let t = common::core();
    let mut input = common::customer_input("");
    input.city = "".into();
    match t.core.customers().create(input) {
        Err(CoreError::Validation(i)) => {
            let fields: Vec<_> = i.iter().map(|i| i.field.as_str()).collect();
            assert!(fields.contains(&"companyName"));
            assert!(fields.contains(&"city"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn customer_reverse_charge_requires_vat_id() {
    let t = common::core();
    let mut input = common::customer_input("EU Ltd");
    input.tax_mode = TaxMode::EuReverseCharge;
    match t.core.customers().create(input) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "vatId"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn get_unknown_is_not_found() {
    let t = common::core();
    assert!(matches!(
        t.core.customers().get(uuid::Uuid::now_v7()),
        Err(CoreError::NotFound)
    ));
}

#[test]
fn customer_numbers_are_assigned_automatically() {
    let t = common::core();
    let c = t.core.customers();
    assert_eq!(
        c.create(common::customer_input("A GmbH"))
            .unwrap()
            .customer_number,
        "K-0001"
    );
    let mut own = common::customer_input("B GmbH");
    own.customer_number = "K-0002".into();
    assert_eq!(c.create(own).unwrap().customer_number, "K-0002");
    assert_eq!(
        c.create(common::customer_input("C GmbH"))
            .unwrap()
            .customer_number,
        "K-0003"
    );

    let mut s = t.core.settings().get().unwrap();
    s.customer_number_format = "KD{NNN}".into();
    s.next_customer_number = 10;
    t.core.settings().save(s).unwrap();
    assert_eq!(
        c.create(common::customer_input("D GmbH"))
            .unwrap()
            .customer_number,
        "KD010"
    );
    assert_eq!(t.core.settings().get().unwrap().next_customer_number, 11);
}

#[test]
fn customer_number_format_is_validated() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.customer_number_format = "K-".into();
    match t.core.settings().save(s) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "customerNumberFormat"),
        other => panic!("{other:?}"),
    }
}
