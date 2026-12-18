//! Migration 012, Rust-Teil: trennt eigene Felder „für beide Arten“ in ein Firmen- und ein
//! Kontaktfeld, legt die Vorgabe-Status an und setzt die Startwerte.
//!
//! Läuft in derselben Transaktion wie `012_crm.sql`. Eingefrorene Dokumente bleiben unberührt;
//! Platzhalter lösen wie vorher auf, weil beide Felder denselben Schlüssel tragen.

use crate::error::Result;
use crate::model::crm::{ChangeSource, CrmModel};
use crate::model::custom::{CustomModel, FieldType, RevisionKind};
use crate::model::{now, ts};
use crate::services::crm::{
    default_status, insert_default_statuses, list_statuses, store_settings, write_change,
};
use crate::services::custom_fields::{existing_columns, load_field, write_revision};
use crate::services::settings::load_settings;
use rusqlite::{Transaction, params};
use uuid::Uuid;

pub(crate) fn run(tx: &Transaction) -> Result<()> {
    split_both_fields(tx)?;
    let customer_status = insert_default_statuses(tx)?;
    initial_statuses(tx)?;
    let mut settings = load_settings(tx)?;
    settings.status_after_first_invoice_company = customer_status.get(&CrmModel::Company).copied();
    settings.status_after_first_invoice_person = customer_status.get(&CrmModel::Person).copied();
    store_settings(tx, &settings)?;
    Ok(())
}

struct BothField {
    id: String,
    column: String,
    field_type: String,
}

/// Jedes Feld „für beide“ wird Firmenfeld; Kontakte bekommen ein neues Feld mit gleicher
/// Beschriftung, gleichem Schlüssel, Typ, Optionen, Pflicht, Reihenfolge und Dokumentausgabe in
/// einer neuen Spalte. Die Werte der Personenzeilen ziehen in die neue Spalte um.
fn split_both_fields(tx: &Transaction) -> Result<()> {
    let fields: Vec<BothField> = {
        let mut stmt = tx.prepare(
            "SELECT id, column_name, field_type FROM custom_fields
             WHERE model = 'customer' AND applies_to NOT IN ('company', 'person')
             ORDER BY position, created_at",
        )?;
        stmt.query_map([], |r| {
            Ok(BothField {
                id: r.get(0)?,
                column: r.get(1)?,
                field_type: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    let columns = existing_columns(tx, "customers_x")?;
    let t = ts(now());
    for f in fields {
        // Spaltennamen nur im selbst erzeugten Format in SQL einsetzen.
        let usable = columns.contains(&f.column)
            && f.column
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        let new_id = Uuid::now_v7();
        let new_column = format!("f_{}", new_id.simple());
        tx.execute(
            "UPDATE custom_fields SET applies_to = 'company', updated_at = ?2 WHERE id = ?1",
            params![f.id, t],
        )?;
        tx.execute_batch(&format!(
            "ALTER TABLE customers_x ADD COLUMN \"{new_column}\" {}",
            FieldType::from_db(&f.field_type).sql_type()
        ))?;
        if usable {
            tx.execute_batch(&format!(
                "UPDATE customers_x SET \"{new_column}\" = \"{old}\", \"{old}\" = NULL
                 WHERE customer_id IN (SELECT id FROM customers WHERE kind = 'person')",
                old = f.column
            ))?;
        }
        tx.execute(
            "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, required,
               options, link_model, show_on_documents, position, archived_at, damaged, created_at,
               updated_at, applies_to)
             SELECT ?2, model, ?3, key, label, field_type, required, options, link_model,
               show_on_documents, position, archived_at, 0, ?4, ?4, 'person'
             FROM custom_fields WHERE id = ?1",
            params![f.id, new_id.to_string(), new_column, t],
        )?;
        // Die Kontaktliste zeigt künftig das Kontaktfeld.
        tx.execute(
            "UPDATE list_views SET columns = replace(columns, ?1, ?2),
               sort = replace(sort, ?1, ?2) WHERE list = 'contacts'",
            params![f.id, new_id.to_string()],
        )?;
        let field = load_field(tx, new_id)?;
        write_revision(
            tx,
            RevisionKind::FieldCreated,
            CustomModel::Person,
            new_id,
            Some(serde_json::json!({ "splitFrom": f.id })),
            Some(serde_json::to_value(&field)?),
            None,
        )?;
    }
    Ok(())
}

/// Firmen und Privatkontakte mit mindestens einer gestellten Rechnung werden „Kunde“, alle
/// übrigen (auch Ansprechpartner von Firmen) „Lead“. Je Datensatz eine Protokollzeile.
fn initial_statuses(tx: &Transaction) -> Result<()> {
    let rows: Vec<(String, String, bool)> = {
        let mut stmt = tx.prepare(
            "SELECT c.id, c.kind,
               c.company_id IS NULL AND EXISTS(
                 SELECT 1 FROM invoices i WHERE i.customer_id = c.id AND i.status <> 'draft')
             FROM customers c ORDER BY c.rowid",
        )?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for model in [CrmModel::Company, CrmModel::Person] {
        let statuses = list_statuses(tx, model)?;
        let lead = default_status(tx, model)?;
        let kunde = statuses
            .iter()
            .find(|s| s.label == crate::services::crm::CUSTOMER_STATUS)
            .map(|s| s.id);
        for (id, _, invoiced) in rows.iter().filter(|r| CrmModel::from_db(&r.1) == model) {
            let status = if *invoiced { kunde } else { lead };
            let Some(status) = status else { continue };
            tx.execute(
                "UPDATE customers SET status_id = ?2 WHERE id = ?1",
                params![id, status.to_string()],
            )?;
            let label = statuses
                .iter()
                .find(|s| s.id == status)
                .map(|s| s.label.clone())
                .unwrap_or_default();
            write_change(
                tx,
                crate::model::parse_uuid(id)?,
                "status",
                "",
                &label,
                ChangeSource::Migration,
            )?;
        }
    }
    Ok(())
}
