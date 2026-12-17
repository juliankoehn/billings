mod common;
use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use rust_decimal_macros::dec;

fn input(title: &str) -> ArticleInput {
    ArticleInput {
        title: title.into(),
        description: String::new(),
        unit_code: "HUR".into(),
        unit_price: dec!(95),
        tax_rate: dec!(19),
        custom: None,
    }
}

#[test]
fn article_crud_and_soft_delete() {
    let t = common::core();
    let a = t.core.articles();
    let dev = a.create(input("Entwicklung")).unwrap();
    a.create(input("Beratung")).unwrap();
    let titles: Vec<_> = a.list().unwrap().into_iter().map(|a| a.title).collect();
    assert_eq!(titles, vec!["Beratung", "Entwicklung"]);
    let mut changed = input("Entwicklung");
    changed.unit_price = dec!(105);
    assert_eq!(a.update(dev.id, changed).unwrap().unit_price, dec!(105));
    a.delete(dev.id).unwrap();
    assert_eq!(a.list().unwrap().len(), 1);
    assert_eq!(a.get(dev.id).unwrap().title, "Entwicklung");
}

#[test]
fn article_validation() {
    let t = common::core();
    let mut bad = input("");
    bad.tax_rate = dec!(16);
    bad.unit_price = dec!(1.23456);
    match t.core.articles().create(bad) {
        Err(CoreError::Validation(i)) => {
            let fields: Vec<_> = i.iter().map(|i| i.field.as_str()).collect();
            assert_eq!(fields, vec!["title", "unitPrice", "taxRate"]);
        }
        other => panic!("{other:?}"),
    }
}
