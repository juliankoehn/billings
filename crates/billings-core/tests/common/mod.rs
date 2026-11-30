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

use billings_core::model::invoice::{DraftInput, Invoice, LineInput};
use rust_decimal::Decimal;

pub fn line(title: &str, qty: Decimal, price: Decimal, rate: Decimal) -> LineInput {
    LineInput {
        article_id: None,
        title: title.into(),
        description: String::new(),
        quantity: qty,
        unit_code: "HUR".into(),
        unit_price: price,
        tax_rate: rate,
    }
}

pub fn draft_input(inv: &Invoice, lines: Vec<LineInput>) -> DraftInput {
    DraftInput {
        customer_id: inv.customer_id,
        invoice_date: inv.invoice_date,
        service_time: inv.service_time.clone(),
        payment_days: inv.payment_days,
        buyer_reference: inv.buyer_reference.clone(),
        order_reference: inv.order_reference.clone(),
        intro_text: inv.intro_text.clone(),
        closing_text: inv.closing_text.clone(),
        lines,
        payment_method_ids: inv.payment_method_ids.clone(),
    }
}
