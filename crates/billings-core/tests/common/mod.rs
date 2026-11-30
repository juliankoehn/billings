#![allow(dead_code)]
use billings_core::Core;
use billings_core::model::customer::CustomerInput;
use billings_core::tax::TaxMode;
use chrono::NaiveDate;
use tempfile::TempDir;

pub struct TestCore {
    pub core: Core,
    pub dir: TempDir,
}

pub fn core() -> TestCore {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path()).unwrap();
    TestCore { core, dir }
}

pub fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

pub fn customer_input(name: &str) -> CustomerInput {
    CustomerInput {
        company_name: name.into(),
        street: "Hauptstraße 1".into(),
        postal_code: "10115".into(),
        city: "Berlin".into(),
        country: "DE".into(),
        tax_mode: TaxMode::Domestic,
        ..Default::default()
    }
}
