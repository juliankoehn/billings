//! Inline-Bearbeitung einzelner Felder einer Firma oder eines Kontakts und die
//! Übersicht-Kennzahlen der Detailseite.

use super::activity::customer_members;
use super::crm::{record_changes, record_custom_changes};
use super::custom_fields::{atomic, load_fields, read_values, write_values};
use super::customer::{CustomerService, load_customer, normalized};
use super::invoice::load_invoice;
use super::offer::load_offer;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::crm::ChangeSource;
use crate::model::custom::{CustomModel, CustomValue};
use crate::model::customer::{
    Customer, CustomerInput, CustomerKind, CustomerSummary, EInvoiceFormat, LastInvoice,
};
use crate::model::invoice::{InvoiceKind, InvoiceStatus};
use crate::model::offer::OfferStatus;
use crate::model::{now, ts};
use crate::tax::TaxMode;
use chrono::{Datelike, NaiveDate};
use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::Value as Json;
use uuid::Uuid;

/// Prefix eigener Felder im Schlüssel (`custom.<Feld-ID>`), wie in den Validierungsmeldungen.
const CUSTOM_PREFIX: &str = "custom.";

fn bad(key: &str, message: &str) -> CoreError {
    CoreError::invalid(key, message)
}

/// Text aus JSON: Zeichenkette oder `null` (= leer).
fn text(key: &str, value: &Json) -> Result<String> {
    match value {
        Json::Null => Ok(String::new()),
        Json::String(s) => Ok(s.clone()),
        _ => Err(bad(key, "Text erwartet")),
    }
}

fn typed<T: serde::de::DeserializeOwned>(key: &str, value: Json) -> Result<T> {
    serde_json::from_value(value).map_err(|_| bad(key, "Ungültiger Wert"))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct AddressPatch {
    street: Option<String>,
    postal_code: Option<String>,
    city: Option<String>,
    country: Option<String>,
}

/// Felder, die nur eine Art führt.
fn applies(kind: CustomerKind, key: &str) -> bool {
    match key {
        "companyName" => kind == CustomerKind::Company,
        "firstName" | "lastName" | "position" | "mobile" | "companyId" => {
            kind == CustomerKind::Person
        }
        _ => true,
    }
}

/// Setzt das Feld `key` in `input`; Formfehler werden am Feld gemeldet.
fn apply(input: &mut CustomerInput, key: &str, value: Json) -> Result<()> {
    if !applies(input.kind, key) {
        return Err(bad(key, "Feld gibt es bei dieser Art nicht"));
    }
    match key {
        "companyName" => input.company_name = text(key, &value)?,
        "firstName" => input.first_name = text(key, &value)?,
        "lastName" => input.last_name = text(key, &value)?,
        "position" => input.position = text(key, &value)?,
        "customerNumber" => input.customer_number = text(key, &value)?,
        "email" => input.email = text(key, &value)?,
        "phone" => input.phone = text(key, &value)?,
        "mobile" => input.mobile = text(key, &value)?,
        "vatId" => input.vat_id = text(key, &value)?,
        "leitwegId" => input.leitweg_id = text(key, &value)?,
        "note" => input.note = text(key, &value)?,
        "address" => {
            let a: AddressPatch = typed(key, value)?;
            let set = |slot: &mut String, v: Option<String>| {
                if let Some(v) = v {
                    *slot = v;
                }
            };
            set(&mut input.street, a.street);
            set(&mut input.postal_code, a.postal_code);
            set(&mut input.city, a.city);
            set(&mut input.country, a.country);
        }
        "paymentDays" => {
            input.payment_days = match value {
                Json::Null => None,
                Json::String(s) if s.trim().is_empty() => None,
                Json::String(s) => Some(
                    s.trim()
                        .parse()
                        .map_err(|_| bad(key, "Ganze Zahl angeben"))?,
                ),
                v => Some(typed(key, v)?),
            }
        }
        "taxMode" => input.tax_mode = typed::<TaxMode>(key, value)?,
        "eInvoiceFormat" => input.e_invoice_format = typed::<EInvoiceFormat>(key, value)?,
        "paymentMethodIds" => input.payment_method_ids = typed(key, value)?,
        "companyId" => input.company_id = typed(key, value)?,
        "status" => input.status_id = Some(typed(key, value)?),
        _ => return Err(bad(key, "Unbekanntes Feld")),
    }
    Ok(())
}

/// Spalten in `customers` und deren Werte, die das Feld `key` schreibt.
fn columns(key: &str, i: &CustomerInput) -> Vec<(&'static str, Value)> {
    let t = |s: &str| Value::Text(s.to_string());
    match key {
        "companyName" => vec![("company_name", t(&i.company_name))],
        "firstName" | "lastName" => vec![
            ("first_name", t(&i.first_name)),
            ("last_name", t(&i.last_name)),
            ("contact_name", t(&i.contact_name)),
        ],
        "position" => vec![("position", t(&i.position))],
        "customerNumber" => vec![("customer_number", t(&i.customer_number))],
        "email" => vec![("email", t(&i.email))],
        "phone" => vec![("phone", t(&i.phone))],
        "mobile" => vec![("mobile", t(&i.mobile))],
        "vatId" => vec![("vat_id", t(&i.vat_id))],
        "leitwegId" => vec![("leitweg_id", t(&i.leitweg_id))],
        "note" => vec![("note", t(&i.note))],
        "address" => vec![
            ("street", t(&i.street)),
            ("postal_code", t(&i.postal_code)),
            ("city", t(&i.city)),
            ("country", t(&i.country)),
        ],
        "paymentDays" => vec![(
            "payment_days",
            i.payment_days
                .map_or(Value::Null, |d| Value::Integer(i64::from(d))),
        )],
        "taxMode" => vec![(
            "tax_mode",
            t(match i.tax_mode {
                TaxMode::Domestic => "domestic",
                TaxMode::EuReverseCharge => "euReverseCharge",
                TaxMode::ThirdCountry => "thirdCountry",
            }),
        )],
        "eInvoiceFormat" => vec![("e_invoice_format", t(i.e_invoice_format.as_str()))],
        "paymentMethodIds" => vec![(
            "payment_methods",
            i.payment_method_ids
                .as_ref()
                .and_then(|ids| serde_json::to_string(ids).ok())
                .map_or(Value::Null, Value::Text),
        )],
        _ => Vec::new(),
    }
}

/// Schlüssel der Systemfelder, die `key` berührt (für die Sperre).
fn touched(key: &str) -> Vec<&str> {
    match key {
        "address" => vec!["street", "postalCode", "city", "country"],
        "firstName" | "lastName" => vec!["firstName", "lastName"],
        k => vec![k],
    }
}

/// Meldet Verstöße gegen die Adressbuch-Sperre am bearbeiteten Feld.
fn ensure_unlocked(
    conn: &Connection,
    core: &super::Core,
    current: &Customer,
    input: &CustomerInput,
    key: &str,
) -> Result<()> {
    if !super::contact::is_linked(conn, current.id, core.machine_id())? {
        return Ok(());
    }
    // Nur die Felder dieses Schlüssels vergleichen; alle übrigen bleiben wie gespeichert.
    let mut probe = CustomerInput::from(current);
    for (col, value) in columns(key, input) {
        let Value::Text(v) = value else { continue };
        match col {
            "company_name" => probe.company_name = v,
            "first_name" => probe.first_name = v,
            "last_name" => probe.last_name = v,
            "email" => probe.email = v,
            "phone" => probe.phone = v,
            "street" => probe.street = v,
            "postal_code" => probe.postal_code = v,
            "city" => probe.city = v,
            "country" => probe.country = v,
            _ => {}
        }
    }
    match super::contact::ensure_contact_fields_unchanged(current, &probe) {
        Err(CoreError::Validation(issues)) => {
            let fields = touched(key);
            let locked = issues.iter().any(|i| fields.contains(&i.field.as_str()));
            if locked {
                Err(bad(key, "Wird vom Adressbuch geführt"))
            } else {
                Ok(())
            }
        }
        other => other,
    }
}

impl CustomerService<'_> {
    /// Ändert genau ein Feld einer Firma oder eines Kontakts (Inline-Bearbeitung) und
    /// protokolliert es als manuelle Änderung.
    ///
    /// `key` ist ein Systemfeld wie in `system_fields` (`companyName`, `email`, `paymentDays`,
    /// `taxMode`, `status`, `companyId` …), `address` für die Gruppe Straße/PLZ/Ort/Land
    /// (`{street, postalCode, city, country}`, fehlende Teile bleiben) oder `custom.<Feld-ID>`
    /// für ein eigenes Feld (Wert wie in `CustomValues`, `null` = leeren). Geprüft wird wie bei
    /// `update`; geschrieben werden nur die Spalten dieses Felds, gleichzeitige Änderungen
    /// anderer Felder bleiben erhalten. Vom Adressbuch geführte Felder werden abgelehnt.
    /// Fehler stehen am Schlüssel (`address` für die Adresse).
    pub fn update_field(&self, id: Uuid, key: &str, value: Json) -> Result<Customer> {
        if let Some(field) = key.strip_prefix(CUSTOM_PREFIX) {
            return self.update_custom_field(id, key, field, value);
        }
        let current = self.get(id)?;
        let mut input = CustomerInput::from(&current);
        apply(&mut input, key, value)?;
        match key {
            // Status und Firma haben eigene Regeln (Wählbarkeit, Ansprechpartner,
            // Kundennummer); beide laden frisch unter Sperre und schreiben nur ihre eigenen
            // Spalten bzw. Folgen.
            "status" => {
                let status = input.status_id.ok_or_else(|| bad(key, "Status fehlt"))?;
                return self
                    .set_status(id, status)
                    .map_err(|e| rekey(e, "statusId", key));
            }
            "companyId" => return self.set_company(id, input.company_id),
            _ => {}
        }
        let conn = self.core.conn();
        // Frisch laden: zwischen `get` und hier kann sich der Datensatz geändert haben.
        let current = load_customer(&conn, id)?;
        let mut fresh = CustomerInput::from(&current);
        // `apply` ist für denselben Schlüssel deterministisch.
        for (col, _) in columns(key, &input) {
            copy_column(col, &input, &mut fresh);
        }
        let mut input = normalized(fresh);
        input.validate()?;
        if key == "customerNumber" && (input.customer_number.is_empty() || !input.is_billable()) {
            // Wie `update`: eine vergebene Nummer bleibt.
            input.customer_number = current.customer_number.clone();
        }
        ensure_unlocked(&conn, self.core, &current, &input, key)?;
        let cols = columns(key, &input);
        if cols.is_empty() {
            return Err(bad(key, "Unbekanntes Feld"));
        }
        let sets: Vec<String> = cols
            .iter()
            .enumerate()
            .map(|(i, (c, _))| format!("{c} = ?{}", i + 3))
            .collect();
        let sql = format!(
            "UPDATE customers SET updated_at = ?2, {} WHERE id = ?1",
            sets.join(", ")
        );
        let args = [Value::Text(id.to_string()), Value::Text(ts(now()))]
            .into_iter()
            .chain(cols.into_iter().map(|(_, v)| v));
        atomic(&conn, || {
            conn.execute(&sql, params_from_iter(args))?;
            let after = load_customer(&conn, id)?;
            record_changes(&conn, id, Some(&current), &after, ChangeSource::Manual)
        })?;
        load_customer(&conn, id)
    }

    fn update_custom_field(
        &self,
        id: Uuid,
        key: &str,
        field: &str,
        value: Json,
    ) -> Result<Customer> {
        let conn = self.core.conn();
        load_customer(&conn, id)?;
        let model = CustomModel::Customer;
        let before = read_values(&conn, model, Some(id))?
            .remove(&id)
            .unwrap_or_default();
        let mut values = before.clone();
        if value.is_null() {
            values.remove(field);
            let required = load_fields(&conn, model)?
                .into_iter()
                .find(|f| f.id.to_string() == field)
                .is_some_and(|f| f.required);
            if required {
                return Err(bad(key, "Pflichtfeld fehlt"));
            }
        } else {
            let v: CustomValue = typed(key, value)?;
            values.insert(field.to_string(), v);
        }
        atomic(&conn, || {
            write_values(&conn, model, id, &values, false)?;
            conn.execute(
                "UPDATE customers SET updated_at = ?2 WHERE id = ?1",
                rusqlite::params![id.to_string(), ts(now())],
            )?;
            let after = read_values(&conn, model, Some(id))?
                .remove(&id)
                .unwrap_or_default();
            record_custom_changes(&conn, id, &before, &after, ChangeSource::Manual)
        })?;
        load_customer(&conn, id)
    }

    /// Kennzahlen für die Übersicht: Umsatz im Jahr von `today`, offener Betrag, letzte
    /// Rechnung und offene Angebote. Eine Firma umfasst Dokumente an ihre Kontakte.
    pub fn summary(&self, id: Uuid, today: NaiveDate) -> Result<CustomerSummary> {
        let conn = self.core.conn();
        let customer = load_customer(&conn, id)?;
        let members = match customer.kind {
            // Nur Kontakte mit dieser Hauptfirma, sonst zählten ihre eigenen Rechnungen bei
            // jeder ihrer Firmen.
            CustomerKind::Company => {
                let mut members = customer_members(&conn, id)?;
                let secondary = super::contact_company::secondary_contacts(&conn, id)?;
                members.retain(|m| !secondary.contains(m));
                members
            }
            CustomerKind::Person => vec![id],
        };
        let marks = vec!["?"; members.len()].join(", ");
        let args: Vec<String> = members.iter().map(Uuid::to_string).collect();
        let ids = |sql: String| -> Result<Vec<Uuid>> {
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt
                .query_map(params_from_iter(&args), |r| {
                    crate::model::parse_uuid(&r.get::<_, String>(0)?)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        };
        let mut summary = CustomerSummary {
            revenue_year: Decimal::ZERO,
            open_amount: Decimal::ZERO,
            last_invoice: None,
            open_offers: 0,
            open_offers_amount: Decimal::ZERO,
        };
        let mut last: Option<(NaiveDate, Option<chrono::DateTime<chrono::Utc>>)> = None;
        for inv_id in ids(format!(
            "SELECT id FROM invoices WHERE status <> 'draft' AND customer_id IN ({marks})"
        ))? {
            let inv = load_invoice(&conn, inv_id)?;
            if inv.kind == InvoiceKind::Cancellation || inv.status == InvoiceStatus::Cancelled {
                continue;
            }
            if inv.invoice_date.year() == today.year() {
                // Schlussrechnung nur mit dem Rest nach Abzug der Abschläge.
                summary.revenue_year += inv.effective_net();
            }
            if inv.status == InvoiceStatus::Issued {
                summary.open_amount += inv.amount_due;
            }
            let key = (inv.invoice_date, inv.issued_at);
            if last.is_none_or(|l| key > l) {
                last = Some(key);
                summary.last_invoice = Some(LastInvoice {
                    id: inv.id,
                    number: inv.number.clone(),
                    invoice_date: inv.invoice_date,
                    gross: inv.amount_due,
                });
            }
        }
        for offer_id in ids(format!(
            "SELECT id FROM offers WHERE status = 'open' AND customer_id IN ({marks})"
        ))? {
            let o = load_offer(&conn, offer_id, today)?;
            if o.status == OfferStatus::Open {
                summary.open_offers += 1;
                summary.open_offers_amount += o.totals.gross_total;
            }
        }
        Ok(summary)
    }
}

/// Kopiert den Wert einer Spalte von `from` nach `to`.
fn copy_column(col: &str, from: &CustomerInput, to: &mut CustomerInput) {
    match col {
        "company_name" => to.company_name = from.company_name.clone(),
        "first_name" => to.first_name = from.first_name.clone(),
        "last_name" => to.last_name = from.last_name.clone(),
        "contact_name" => to.contact_name = from.contact_name.clone(),
        "position" => to.position = from.position.clone(),
        "customer_number" => to.customer_number = from.customer_number.clone(),
        "email" => to.email = from.email.clone(),
        "phone" => to.phone = from.phone.clone(),
        "mobile" => to.mobile = from.mobile.clone(),
        "vat_id" => to.vat_id = from.vat_id.clone(),
        "leitweg_id" => to.leitweg_id = from.leitweg_id.clone(),
        "note" => to.note = from.note.clone(),
        "street" => to.street = from.street.clone(),
        "postal_code" => to.postal_code = from.postal_code.clone(),
        "city" => to.city = from.city.clone(),
        "country" => to.country = from.country.clone(),
        "payment_days" => to.payment_days = from.payment_days,
        "tax_mode" => to.tax_mode = from.tax_mode,
        "e_invoice_format" => to.e_invoice_format = from.e_invoice_format,
        "payment_methods" => to.payment_method_ids = from.payment_method_ids.clone(),
        _ => {}
    }
}

/// Meldungen eines Feldes unter anderem Schlüssel (z. B. `statusId` → `status`).
fn rekey(e: CoreError, from: &str, to: &str) -> CoreError {
    match e {
        CoreError::Validation(issues) => CoreError::Validation(
            issues
                .into_iter()
                .map(|i| {
                    if i.field == from {
                        ValidationIssue::new(to, i.message)
                    } else {
                        i
                    }
                })
                .collect(),
        ),
        e => e,
    }
}
