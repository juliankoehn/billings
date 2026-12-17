use super::Core;
use super::custom_fields::{atomic, write_values};
use super::settings::{load_settings, save_settings};
use crate::error::Result;
use crate::model::custom::CustomModel;
use crate::model::customer::{Customer, CustomerInput};
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::numbering::format_number;
use crate::tax::TaxMode;
use rusqlite::{Connection, Row, params};
use uuid::Uuid;

pub struct CustomerService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "id, customer_number, company_name, contact_name, street, postal_code, city, country, \
    email, vat_id, leitweg_id, note, tax_mode, payment_days, created_at, updated_at, payment_methods, e_invoice_format";

fn tax_mode_str(m: TaxMode) -> &'static str {
    match m {
        TaxMode::Domestic => "domestic",
        TaxMode::EuReverseCharge => "euReverseCharge",
        TaxMode::ThirdCountry => "thirdCountry",
    }
}

fn parse_tax_mode(s: &str) -> TaxMode {
    match s {
        "euReverseCharge" => TaxMode::EuReverseCharge,
        "thirdCountry" => TaxMode::ThirdCountry,
        _ => TaxMode::Domestic,
    }
}

fn from_row(r: &Row) -> rusqlite::Result<Customer> {
    Ok(Customer {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        customer_number: r.get(1)?,
        company_name: r.get(2)?,
        contact_name: r.get(3)?,
        street: r.get(4)?,
        postal_code: r.get(5)?,
        city: r.get(6)?,
        country: r.get(7)?,
        email: r.get(8)?,
        vat_id: r.get(9)?,
        leitweg_id: r.get(10)?,
        note: r.get(11)?,
        tax_mode: parse_tax_mode(&r.get::<_, String>(12)?),
        payment_days: r.get(13)?,
        created_at: parse_ts(&r.get::<_, String>(14)?)?,
        updated_at: parse_ts(&r.get::<_, String>(15)?)?,
        e_invoice_format: crate::model::customer::EInvoiceFormat::parse(&r.get::<_, String>(17)?),
        payment_method_ids: r
            .get::<_, Option<String>>(16)?
            .map(|j| serde_json::from_str(&j))
            .transpose()
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    16,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
    })
}

pub(crate) fn load_customer(conn: &Connection, id: Uuid) -> Result<Customer> {
    Ok(conn.query_row(
        &format!("SELECT {COLUMNS} FROM customers WHERE id = ?1"),
        [id.to_string()],
        from_row,
    )?)
}

fn normalized(mut input: CustomerInput) -> CustomerInput {
    for s in [
        &mut input.customer_number,
        &mut input.company_name,
        &mut input.contact_name,
        &mut input.street,
        &mut input.postal_code,
        &mut input.city,
        &mut input.email,
        &mut input.vat_id,
        &mut input.leitweg_id,
    ] {
        *s = s.trim().to_string();
    }
    input.country = input.country.trim().to_ascii_uppercase();
    input.vat_id = input.vat_id.replace(' ', "");
    input
}

/// Setzt die Kontaktfelder direkt (Adressbuch-Abgleich); umgeht die Sperre bewusst.
pub(crate) fn apply_contact_fields(
    conn: &Connection,
    id: Uuid,
    f: &crate::contact::ContactFields,
) -> Result<()> {
    conn.execute(
        "UPDATE customers SET company_name=?2, contact_name=?3, street=?4, postal_code=?5, city=?6,
         country=?7, email=?8, updated_at=?9 WHERE id=?1",
        params![
            id.to_string(),
            f.company_name,
            f.contact_name,
            f.street,
            f.postal_code,
            f.city,
            f.country.trim().to_ascii_uppercase(),
            f.email,
            ts(now())
        ],
    )?;
    Ok(())
}

impl CustomerService<'_> {
    pub fn list(&self, query: Option<String>) -> Result<Vec<Customer>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} FROM customers WHERE deleted_at IS NULL"
        ))?;
        let mut all: Vec<Customer> = stmt
            .query_map([], from_row)?
            .collect::<rusqlite::Result<_>>()?;
        if let Some(q) = query
            .map(|q| q.trim().to_lowercase())
            .filter(|q| !q.is_empty())
        {
            all.retain(|c| {
                [
                    &c.company_name,
                    &c.contact_name,
                    &c.customer_number,
                    &c.city,
                ]
                .iter()
                .any(|f| f.to_lowercase().contains(&q))
            });
        }
        all.sort_by_key(|c| c.display_name().to_lowercase());
        Ok(all)
    }

    pub fn get(&self, id: Uuid) -> Result<Customer> {
        load_customer(&self.core.conn(), id)
    }

    pub fn create(&self, input: CustomerInput) -> Result<Customer> {
        let conn = self.core.conn();
        self.create_on(&conn, input)
    }

    /// Wie `create`, aber auf einer bereits gehaltenen Verbindung (für atomare Abläufe).
    pub(crate) fn create_on(&self, conn: &Connection, input: CustomerInput) -> Result<Customer> {
        let mut input = normalized(input);
        input.validate()?;
        let id = Uuid::now_v7();
        let t = ts(now());
        if input.customer_number.is_empty() {
            let mut settings = load_settings(conn)?;
            let today = chrono::Local::now().date_naive();
            let mut n = settings.next_customer_number.max(1);
            loop {
                let candidate = format_number(&settings.customer_number_format, n, today)?;
                let taken: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM customers WHERE customer_number = ?1)",
                    [&candidate],
                    |r| r.get(0),
                )?;
                n += 1;
                if !taken {
                    input.customer_number = candidate;
                    break;
                }
            }
            settings.next_customer_number = n;
            save_settings(conn, settings)?;
        }
        atomic(conn, || {
            conn.execute(
            &format!("INSERT INTO customers ({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15,?16,?17)"),
            params![
                id.to_string(),
                input.customer_number,
                input.company_name,
                input.contact_name,
                input.street,
                input.postal_code,
                input.city,
                input.country,
                input.email,
                input.vat_id,
                input.leitweg_id,
                input.note,
                tax_mode_str(input.tax_mode),
                input.payment_days,
                t,
                input.payment_method_ids.as_ref().map(serde_json::to_string).transpose()?,
                input.e_invoice_format.as_str()
            ],
            )?;
            if let Some(values) = &input.custom {
                write_values(conn, CustomModel::Customer, id, values, true)?;
            }
            Ok(())
        })?;
        load_customer(conn, id)
    }

    pub fn update(&self, id: Uuid, input: CustomerInput) -> Result<Customer> {
        let input = normalized(input);
        input.validate()?;
        let conn = self.core.conn();
        let current = load_customer(&conn, id)?;
        if super::contact::is_linked(&conn, id, self.core.machine_id())? {
            super::contact::ensure_contact_fields_unchanged(&current, &input)?;
        }
        atomic(&conn, || {
            conn.execute(
            "UPDATE customers SET customer_number=?2, company_name=?3, contact_name=?4, street=?5, postal_code=?6,
             city=?7, country=?8, email=?9, vat_id=?10, leitweg_id=?11, note=?12, tax_mode=?13, payment_days=?14,
             updated_at=?15, payment_methods=?16, e_invoice_format=?17 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_number,
                input.company_name,
                input.contact_name,
                input.street,
                input.postal_code,
                input.city,
                input.country,
                input.email,
                input.vat_id,
                input.leitweg_id,
                input.note,
                tax_mode_str(input.tax_mode),
                input.payment_days,
                ts(now()),
                input.payment_method_ids.as_ref().map(serde_json::to_string).transpose()?,
                input.e_invoice_format.as_str()
            ],
            )?;
            if let Some(values) = &input.custom {
                write_values(&conn, CustomModel::Customer, id, values, true)?;
            }
            Ok(())
        })?;
        load_customer(&conn, id)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_customer(&conn, id)?;
        if super::project::customer_has_projects(&conn, id)? {
            return Err(crate::error::CoreError::invalid(
                "id",
                "Kunde hat laufende Projekte – erst abschließen",
            ));
        }
        conn.execute(
            "UPDATE customers SET deleted_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        Ok(())
    }
}
