//! Migration 011, Rust-Teil: überführt Kunden in Firmen und Personen.
//!
//! Läuft in derselben Transaktion wie `011_companies_contacts.sql`, das nur Spalten und Indizes
//! anlegt. Eingefrorene Dokumente (gestellte Rechnungen, angenommene Angebote, ABs) bleiben
//! unberührt; was live rendert, behält über den neuen Ansprechpartner dieselbe Zeile.

use crate::error::Result;
use crate::model::customer::{full_name, split_name};
use crate::model::{now, ts};
use rusqlite::{OptionalExtension, Transaction, params};
use uuid::Uuid;

struct Row {
    id: String,
    company_name: String,
    contact_name: String,
    email: String,
    deleted_at: Option<String>,
}

pub(crate) fn run(tx: &Transaction) -> Result<()> {
    let rows: Vec<Row> = {
        let mut stmt = tx.prepare(
            "SELECT id, company_name, contact_name, email, deleted_at FROM customers ORDER BY rowid",
        )?;
        stmt.query_map([], |r| {
            Ok(Row {
                id: r.get(0)?,
                company_name: r.get(1)?,
                contact_name: r.get(2)?,
                email: r.get(3)?,
                deleted_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let t = ts(now());
    for row in rows {
        let (first, last) = split_name(&row.contact_name);
        if row.company_name.trim().is_empty() {
            // Ohne Firmenname: Privatkunde, bleibt Empfänger seiner Dokumente.
            tx.execute(
                "UPDATE customers SET kind = 'person', first_name = ?2, last_name = ?3, contact_name = ?4
                 WHERE id = ?1",
                params![row.id, first, last, full_name(&first, &last)],
            )?;
            continue;
        }
        tx.execute(
            "UPDATE customers SET kind = 'company', contact_name = '' WHERE id = ?1",
            [&row.id],
        )?;
        if first.is_empty() && last.is_empty() {
            continue;
        }
        // Ansprechpartner wird eigene Person der Firma, ohne Kundennummer und ohne Adresse.
        // Bei gelöschten Firmen ist auch die Person gelöscht, damit sie nirgends auftaucht.
        let person = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO customers (id, customer_number, company_name, contact_name, street, postal_code,
               city, country, email, vat_id, leitweg_id, note, tax_mode, payment_days, created_at,
               updated_at, deleted_at, kind, company_id, first_name, last_name)
             VALUES (?1, '', '', ?2, '', '', '', '', ?3, '', '', '', 'domestic', NULL, ?4, ?4, ?5,
               'person', ?6, ?7, ?8)",
            params![
                person,
                full_name(&first, &last),
                row.email,
                t,
                row.deleted_at,
                row.id,
                first,
                last
            ],
        )?;
        // Alles ohne Snapshot rendert live (Entwürfe, offene und abgelehnte Angebote) und bekommt
        // den Ansprechpartner; eingefrorene Dokumente nicht.
        tx.execute(
            "UPDATE invoices SET attention_id = ?2
             WHERE customer_id = ?1 AND status = 'draft' AND snapshot IS NULL",
            params![row.id, person],
        )?;
        tx.execute(
            "UPDATE offers SET attention_id = ?2
             WHERE customer_id = ?1 AND snapshot IS NULL",
            params![row.id, person],
        )?;
        move_contact_links(tx, &row.id, &person)?;
    }
    classify_custom_fields(tx)?;
    Ok(())
}

/// Eine verknüpfte Karte mit Ansprechpartner war eine Person mit ORG: die Verknüpfung zieht
/// auf die neue Person um. Ohne Ansprechpartner im Basisstand war es eine Firmenkarte.
fn move_contact_links(tx: &Transaction, company: &str, person: &str) -> Result<()> {
    let links: Vec<(i64, String)> = {
        let mut stmt =
            tx.prepare("SELECT rowid, base FROM contact_links WHERE customer_id = ?1")?;
        stmt.query_map([company], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (rowid, base) in links {
        // Ein unlesbarer Basisstand bleibt an der Firma; der Abgleich meldet ihn wie bisher.
        let has_person = serde_json::from_str::<serde_json::Value>(&base)
            .ok()
            .and_then(|v| v.get("contactName")?.as_str().map(|s| !s.trim().is_empty()))
            .unwrap_or(false);
        if has_person {
            tx.execute(
                "UPDATE contact_links SET customer_id = ?2 WHERE rowid = ?1",
                params![rowid, person],
            )?;
        }
    }
    Ok(())
}

/// Eigene Felder des Kundenmodells gelten für Firmen; hat ein bisheriger Privatkunde einen Wert,
/// für beide Arten, damit kein Wert verloren geht.
fn classify_custom_fields(tx: &Transaction) -> Result<()> {
    let fields: Vec<(String, String)> = {
        let mut stmt =
            tx.prepare("SELECT id, column_name FROM custom_fields WHERE model = 'customer'")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let columns: Vec<String> = {
        let mut stmt = tx.prepare("SELECT name FROM pragma_table_info('customers_x')")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (id, column) in fields {
        let usable = columns.contains(&column)
            && column
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        let used_by_person = usable
            && tx
                .query_row(
                    &format!(
                        "SELECT 1 FROM customers_x x JOIN customers c ON c.id = x.customer_id
                         WHERE c.kind = 'person' AND c.company_id IS NULL
                           AND x.\"{column}\" IS NOT NULL
                           AND CAST(x.\"{column}\" AS TEXT) NOT IN ('', '[]')
                         LIMIT 1"
                    ),
                    [],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
        tx.execute(
            "UPDATE custom_fields SET applies_to = ?2 WHERE id = ?1",
            params![id, if used_by_person { "both" } else { "company" }],
        )?;
    }
    Ok(())
}
