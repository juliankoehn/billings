mod common;
use billings_core::error::CoreError;
use rust_decimal_macros::dec;

#[test]
fn settings_defaults() {
    let t = common::core();
    let s = t.core.settings().get().unwrap();
    assert_eq!(s.tax_rates, vec![dec!(19), dec!(7), dec!(0)]);
    assert_eq!(s.number_format, "{YYYY}-{NNNN}");
    assert_eq!(s.units.len(), 5);
    assert_eq!(s.units[0].code, "HUR");
    assert_eq!(s.default_payment_days, 14);
    assert_eq!(s.company.country, "DE");
    assert_eq!(
        s.notes.small_business,
        "Gemäß § 19 UStG wird keine Umsatzsteuer berechnet."
    );
}

#[test]
fn settings_roundtrip() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Julian Köhn".into();
    s.company.tax_number = "12/345/67890".into();
    t.core.settings().save(s).unwrap();
    assert_eq!(
        t.core.settings().get().unwrap().company.tax_number,
        "12/345/67890"
    );
}

#[test]
fn settings_rejects_bad_pattern() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.number_format = "{YYYY}".into();
    match t.core.settings().save(s) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "numberFormat"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn sequence_defaults_and_set_next() {
    let t = common::core();
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 1);
    t.core.settings().set_next_number(43).unwrap();
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 43);
    assert!(t.core.settings().set_next_number(0).is_err());
}

#[test]
fn set_logo_copies_file() {
    let t = common::core();
    let src = t.dir.path().join("my-logo.png");
    std::fs::write(&src, b"\x89PNG fake").unwrap();
    let s = t.core.settings().set_logo(&src).unwrap();
    assert_eq!(s.logo_file.as_deref(), Some("logo.png"));
    assert!(t.dir.path().join("logo.png").exists());
    let bad = t.dir.path().join("logo.gif");
    std::fs::write(&bad, b"x").unwrap();
    assert!(t.core.settings().set_logo(&bad).is_err());
}

#[test]
fn open_sets_wal() {
    let t = common::core();
    assert_eq!(t.core.journal_mode().unwrap(), "wal");
}

#[test]
fn backup_to_writes_consistent_copy() {
    let t = common::core();
    t.core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap();
    let target = t.dir.path().join("backups/copy.sqlite3");
    t.core.backup_to(&target).unwrap();
    let copy = billings_core::Core::open(&t.dir.path().join("restored")).unwrap();
    drop(copy);
    std::fs::copy(&target, t.dir.path().join("restored/billings.sqlite3")).unwrap();
    let restored = billings_core::Core::open(&t.dir.path().join("restored")).unwrap();
    assert_eq!(restored.customers().list(None).unwrap().len(), 1);
}
