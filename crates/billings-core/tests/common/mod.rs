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
        time_entry_ids: Vec::new(),
        offer_line_id: None,
        quantity_locked: false,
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
        project_id: inv.project_id,
        time_report: inv.time_report,
        expected_updated_at: None,
        attention_id: inv.attention_id,
        custom: None,
    }
}

/// Core mit vollständigen Firmendaten und Bankverbindung, sodass Rechnungen gestellt werden können.
pub fn issuable_core() -> TestCore {
    let t = core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Julian Köhn Software".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.payment_methods = vec![billings_core::model::settings::PaymentMethod {
        id: uuid::Uuid::now_v7(),
        kind: billings_core::model::settings::PaymentKind::Bank,
        label: "Hauptkonto".into(),
        account_holder: "Julian Köhn".into(),
        iban: "DE02120300000000202051".into(),
        bic: String::new(),
        bank_name: "Testbank".into(),
        paypal_me: String::new(),
        show_qr: true,
        default_on: true,
    }];
    t.core.settings().save(s).unwrap();
    t
}

/// Entwurf mit den gegebenen Positionen für einen Kunden, optional mit Projekt.
pub fn draft_with(
    t: &TestCore,
    customer_id: uuid::Uuid,
    project_id: Option<uuid::Uuid>,
    lines: Vec<LineInput>,
) -> Invoice {
    let inv = t
        .core
        .invoices()
        .create_draft(customer_id, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv, lines);
    input.project_id = project_id;
    t.core.invoices().update_draft(inv.id, input).unwrap()
}

pub mod offer_setup;

use billings_core::contact::{Contact, ContactRef, LabeledEmail, PostalAddress};

pub fn contact_sample(id: &str, org: &str, city: &str) -> Contact {
    Contact {
        reference: ContactRef {
            source: "memory".into(),
            external_id: id.into(),
        },
        given_name: "Erika".into(),
        family_name: "Beispiel".into(),
        organization: org.into(),
        addresses: vec![PostalAddress {
            label: "work".into(),
            street: "Werkstraße 2".into(),
            postal_code: "24103".into(),
            city: city.into(),
            country: "DE".into(),
        }],
        emails: vec![LabeledEmail {
            label: "work".into(),
            address: "büro@example.org".into(),
        }],
        phones: vec![],
        // Mit Organisation eine Firmenkarte (wie Apples „Als Firma anzeigen“), sonst eine Person.
        is_company: !org.is_empty(),
    }
}
