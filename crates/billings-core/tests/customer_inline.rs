//! Inline-Bearbeitung einzelner Felder und Übersicht-Kennzahlen von Firmen und Kontakten.

mod common;

use billings_core::contact::LinkChoice;
use billings_core::contact::memory::MemoryContacts;
use billings_core::error::CoreError;
use billings_core::model::crm::{ChangeSource, CrmModel};
use billings_core::model::custom::{CustomModel, CustomValue, FieldInput, FieldType};
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::services::contact::CustomerExtras;
use billings_core::tax::TaxMode;
use common::offer_setup::{item, offer_input, plan};
use common::*;
use rust_decimal_macros::dec;
use serde_json::{Value, json};
use uuid::Uuid;

fn issues(err: CoreError) -> Vec<String> {
    match err {
        CoreError::Validation(v) => v.into_iter().map(|i| i.field).collect(),
        e => panic!("keine Validierung: {e:?}"),
    }
}

fn text_field(t: &TestCore, label: &str, required: bool) -> Uuid {
    t.core
        .custom_fields()
        .create_field(
            CustomModel::Company,
            FieldInput {
                label: label.into(),
                key: None,
                field_type: FieldType::Text,
                required,
                options: vec![],
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap()
        .id
}

#[test]
fn update_field_writes_only_that_field_and_keeps_concurrent_changes() {
    let t = core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    // Ein anderes Fenster ändert inzwischen die E-Mail (der Stand `acme` ist veraltet).
    customers
        .update(
            acme.id,
            CustomerInput {
                email: "info@acme.example".into(),
                ..CustomerInput::from(&acme)
            },
        )
        .unwrap();
    let after = customers
        .update_field(acme.id, "phone", json!(" 0221 123 "))
        .unwrap();
    assert_eq!(after.phone, "0221 123");
    assert_eq!(after.email, "info@acme.example", "fremde Änderung bleibt");
    assert_eq!(after.company_name, "ACME GmbH");
    let changes = customers.changes(acme.id).unwrap();
    assert_eq!(changes[0].field, "phone");
    assert_eq!(changes[0].source, ChangeSource::Manual);
    assert_eq!(changes[0].new_value, "0221 123");
    assert_eq!(
        changes.iter().filter(|c| c.field == "email").count(),
        1,
        "keine zweite E-Mail-Zeile"
    );
}

#[test]
fn update_field_sets_address_as_group() {
    let t = core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    let after = customers
        .update_field(
            acme.id,
            "address",
            json!({"street": "Domplatz 1", "postalCode": "50667", "city": "Köln", "country": "de"}),
        )
        .unwrap();
    assert_eq!(
        (
            after.street.as_str(),
            after.postal_code.as_str(),
            after.city.as_str(),
            after.country.as_str()
        ),
        ("Domplatz 1", "50667", "Köln", "DE")
    );
    let changed: Vec<String> = customers
        .changes(acme.id)
        .unwrap()
        .into_iter()
        .map(|c| c.field)
        .filter(|f| f != "created")
        .collect();
    let mut changed = changed;
    changed.sort();
    assert_eq!(changed, ["city", "postalCode", "street"]);
}

#[test]
fn update_field_handles_typed_system_fields() {
    let t = core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    let c = customers
        .update_field(acme.id, "paymentDays", json!(30))
        .unwrap();
    assert_eq!(c.payment_days, Some(30));
    let c = customers
        .update_field(acme.id, "paymentDays", Value::Null)
        .unwrap();
    assert_eq!(c.payment_days, None);
    let c = customers
        .update_field(acme.id, "vatId", json!("DE 123 456 789"))
        .unwrap();
    assert_eq!(c.vat_id, "DE123456789");
    let c = customers
        .update_field(acme.id, "taxMode", json!("euReverseCharge"))
        .unwrap();
    assert_eq!(c.tax_mode, TaxMode::EuReverseCharge);
    let kunde = t
        .core
        .statuses()
        .list(CrmModel::Company)
        .unwrap()
        .into_iter()
        .find(|s| s.label == "Kunde")
        .unwrap();
    let c = customers
        .update_field(acme.id, "status", json!(kunde.id))
        .unwrap();
    assert_eq!(c.status_id, Some(kunde.id));

    let erika = customers
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Erika".into(),
            last_name: "Muster".into(),
            ..Default::default()
        })
        .unwrap();
    let e = customers
        .update_field(erika.id, "lastName", json!("Mustermann"))
        .unwrap();
    assert_eq!(e.display_name(), "Erika Mustermann");
    let e = customers
        .update_field(erika.id, "companyId", json!(acme.id))
        .unwrap();
    assert_eq!(e.company_id, Some(acme.id));
}

#[test]
fn invalid_value_gives_field_keyed_issue_and_changes_nothing() {
    let t = core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "companyName", json!("  "))
                .unwrap_err()
        ),
        ["companyName"]
    );
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "paymentDays", json!("dreißig"))
                .unwrap_err()
        ),
        ["paymentDays"]
    );
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "taxMode", json!("mond"))
                .unwrap_err()
        ),
        ["taxMode"]
    );
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "firstName", json!("Max"))
                .unwrap_err()
        ),
        ["firstName"],
        "Firmen haben keinen Vornamen"
    );
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "gibtsnicht", json!("x"))
                .unwrap_err()
        ),
        ["gibtsnicht"]
    );
    // Reverse Charge ohne USt-IdNr.: Meldung am betroffenen Feld.
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, "taxMode", json!("euReverseCharge"))
                .unwrap_err()
        ),
        ["vatId"]
    );
    assert_eq!(customers.get(acme.id).unwrap(), acme);
}

#[test]
fn addressbook_locked_fields_are_refused() {
    let t = core();
    let source = MemoryContacts::new(
        "memory",
        vec![contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(
            &source,
            "c-1",
            LinkChoice::default(),
            CustomerExtras::default(),
        )
        .unwrap();
    let customers = t.core.customers();
    assert_eq!(
        issues(
            customers
                .update_field(c.id, "email", json!("neu@example.org"))
                .unwrap_err()
        ),
        ["email"]
    );
    assert_eq!(
        issues(
            customers
                .update_field(
                    c.id,
                    "address",
                    json!({"street": "X", "postalCode": "1", "city": "Y", "country": "DE"})
                )
                .unwrap_err()
        ),
        ["address"]
    );
    // Nicht geführte Felder bleiben bearbeitbar.
    let after = customers
        .update_field(c.id, "vatId", json!("DE123456789"))
        .unwrap();
    assert_eq!(after.vat_id, "DE123456789");
}

#[test]
fn update_field_sets_one_custom_field_and_keeps_others() {
    let t = core();
    let customers = t.core.customers();
    let region = text_field(&t, "Region", false);
    let branche = text_field(&t, "Branche", true);
    let mut custom = billings_core::model::custom::CustomValues::new();
    custom.insert(region.to_string(), CustomValue::Text("Nord".into()));
    custom.insert(branche.to_string(), CustomValue::Text("IT".into()));
    let acme = customers
        .create(CustomerInput {
            custom: Some(custom),
            ..customer_input("ACME GmbH")
        })
        .unwrap();
    customers
        .update_field(
            acme.id,
            &format!("custom.{region}"),
            json!({"type": "text", "value": "Süd"}),
        )
        .unwrap();
    let values = t
        .core
        .custom_fields()
        .values(CustomModel::Company, acme.id)
        .unwrap();
    assert_eq!(
        values.get(&region.to_string()),
        Some(&CustomValue::Text("Süd".into()))
    );
    assert_eq!(
        values.get(&branche.to_string()),
        Some(&CustomValue::Text("IT".into()))
    );
    assert!(
        customers
            .changes(acme.id)
            .unwrap()
            .iter()
            .any(|c| c.field == format!("custom:{region}") && c.new_value == "Süd")
    );
    // Pflichtfeld leeren: Meldung am Feld.
    assert_eq!(
        issues(
            customers
                .update_field(acme.id, &format!("custom.{branche}"), Value::Null)
                .unwrap_err()
        ),
        [format!("custom.{branche}")]
    );
    // Unbekanntes eigenes Feld.
    assert_eq!(
        issues(
            customers
                .update_field(
                    acme.id,
                    &format!("custom.{}", Uuid::now_v7()),
                    json!({"type": "text", "value": "x"})
                )
                .unwrap_err()
        )
        .len(),
        1
    );
}

#[test]
fn summary_counts_company_and_contact_documents() {
    let t = issuable_core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    let erika = customers
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Erika".into(),
            last_name: "Muster".into(),
            ..customer_input("")
        })
        .unwrap();
    let issue = |customer: Uuid, date, price| {
        let inv = t.core.invoices().create_draft(customer, date).unwrap();
        t.core
            .invoices()
            .update_draft(
                inv.id,
                draft_input(&inv, vec![line("Beratung", dec!(1), price, dec!(19))]),
            )
            .unwrap();
        t.core.invoices().issue(inv.id, date).unwrap().id
    };
    let old = issue(acme.id, d(2025, 6, 1), dec!(1000));
    t.core.invoices().mark_paid(old, d(2025, 6, 10)).unwrap();
    let paid = issue(acme.id, d(2026, 3, 1), dec!(100));
    t.core.invoices().mark_paid(paid, d(2026, 3, 10)).unwrap();
    issue(acme.id, d(2026, 11, 1), dec!(200));
    let last = issue(erika.id, d(2026, 12, 1), dec!(50));
    // Danach wird Erika Ansprechpartnerin der Firma.
    customers
        .update(
            erika.id,
            CustomerInput {
                company_id: Some(acme.id),
                ..CustomerInput::from(&erika)
            },
        )
        .unwrap();
    let offer = t
        .core
        .offers()
        .create_draft(acme.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .offers()
        .update_draft(
            offer.id,
            offer_input(
                &offer,
                vec![item("Beratung", dec!(2), dec!(100), dec!(19))],
                plan(&[]),
            ),
        )
        .unwrap();
    t.core.offers().finalize(offer.id, d(2026, 12, 1)).unwrap();

    let s = customers.summary(acme.id, d(2026, 12, 18)).unwrap();
    assert_eq!(s.revenue_year, dec!(350), "netto 2026: 100 + 200 + 50");
    assert_eq!(s.open_amount, dec!(297.5), "brutto offen: 238 + 59,50");
    assert_eq!(s.last_invoice.as_ref().map(|l| l.id), Some(last));
    assert_eq!(s.open_offers, 1);
    assert_eq!(s.open_offers_amount, dec!(238));

    let own = customers.summary(erika.id, d(2026, 12, 18)).unwrap();
    assert_eq!(own.revenue_year, dec!(50));
    assert_eq!(own.open_offers, 0);
}

#[test]
fn update_field_company_writes_only_company_and_its_consequences() {
    let t = core();
    let customers = t.core.customers();
    let acme = customers.create(customer_input("ACME GmbH")).unwrap();
    let erika = customers
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Erika".into(),
            last_name: "Muster".into(),
            company_id: Some(acme.id),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(erika.customer_number, "", "Kontakt einer Firma ohne Nummer");
    // Gespeicherte Werte, die `update` beim Normalisieren umschreiben würde (z. B. von einem
    // anderen Fenster oder einer älteren Version): sie bleiben unberührt.
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    conn.execute(
        "UPDATE customers SET email = ' erika@example.org ', city = ' Köln ' WHERE id = ?1",
        [erika.id.to_string()],
    )
    .unwrap();
    drop(conn);
    let e = customers
        .update_field(erika.id, "companyId", Value::Null)
        .unwrap();
    assert_eq!(e.company_id, None);
    assert!(!e.customer_number.is_empty(), "abgelöst: eigene Nummer");
    assert_eq!(e.email, " erika@example.org ", "fremde Spalte bleibt");
    assert_eq!(e.city, " Köln ");
    let changed: Vec<String> = customers
        .changes(erika.id)
        .unwrap()
        .into_iter()
        .map(|c| c.field)
        .filter(|f| f != "created")
        .collect();
    assert!(changed.contains(&"companyId".to_string()), "{changed:?}");
    assert!(
        !changed.iter().any(|f| f == "email" || f == "city"),
        "{changed:?}"
    );
    // Wieder an die Firma: Nummer bleibt, Firma gesetzt.
    let e2 = customers
        .update_field(erika.id, "companyId", json!(acme.id))
        .unwrap();
    assert_eq!(e2.company_id, Some(acme.id));
    assert_eq!(e2.customer_number, e.customer_number);
    assert_eq!(e2.email, " erika@example.org ");
    // Unbekannte Firma: Meldung am Feld.
    assert_eq!(
        issues(
            customers
                .update_field(erika.id, "companyId", json!(Uuid::now_v7()))
                .unwrap_err()
        ),
        ["companyId"]
    );
}

#[test]
fn summary_revenue_counts_installments_and_final_once_and_skips_cancelled() {
    let t = issuable_core();
    let o = common::offer_setup::accepted_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(1000), dec!(19))],
        Vec::new(),
    );
    let abschlag = t
        .core
        .offers()
        .create_installment(
            o.id,
            billings_core::model::offer::InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(dec!(30)),
                net: None,
                service_time: billings_core::model::invoice::ServiceTime::Date {
                    date: d(2026, 12, 5),
                },
            },
            d(2026, 12, 5),
        )
        .unwrap();
    t.core
        .invoices()
        .issue(abschlag.id, d(2026, 12, 5))
        .unwrap();
    t.core
        .invoices()
        .mark_paid(abschlag.id, d(2026, 12, 6))
        .unwrap();
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 7))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 7)).unwrap();
    assert_eq!(fin.totals.net_total, dec!(10000));

    let s = t
        .core
        .customers()
        .summary(o.customer_id, d(2026, 12, 18))
        .unwrap();
    assert_eq!(s.revenue_year, dec!(10000), "3.000 Abschlag + 7.000 Rest");

    // Stornierte Schlussrechnung ist kein Umsatz (Storno selbst auch nicht).
    t.core.invoices().cancel(fin.id, d(2026, 12, 8)).unwrap();
    let s = t
        .core
        .customers()
        .summary(o.customer_id, d(2026, 12, 18))
        .unwrap();
    assert_eq!(s.revenue_year, dec!(3000));
}
