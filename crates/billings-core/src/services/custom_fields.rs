use super::Core;
use crate::error::{CoreError, Result};
use crate::model::custom::{
    CustomField, CustomModel, FieldInput, FieldOption, FieldPatch, FieldStatus, FieldType,
    Revision, RevisionKind, derive_key, is_valid_key,
};
use crate::model::{now, parse_ts, parse_uuid, ts};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::HashSet;
use uuid::Uuid;

pub const MAX_FIELDS_PER_MODEL: usize = 100;

pub struct CustomFieldService<'a> {
    pub(crate) core: &'a Core,
}

const FIELD_COLUMNS: &str = "id, model, column_name, key, label, field_type, required, options, \
     link_model, show_on_documents, position, archived_at, damaged, created_at, updated_at";

fn corrupt(msg: impl Into<String>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::<dyn std::error::Error + Send + Sync>::from(msg.into()),
    )
}

fn row_to_field(r: &rusqlite::Row) -> rusqlite::Result<CustomField> {
    let model: String = r.get(1)?;
    let model = CustomModel::from_db(&model).ok_or_else(|| corrupt("unbekanntes Modell"))?;
    let field_type = FieldType::from_db(&r.get::<_, String>(5)?);
    let options: String = r.get(7)?;
    let options: Vec<FieldOption> =
        serde_json::from_str(&options).map_err(|e| corrupt(e.to_string()))?;
    let link_model = r
        .get::<_, Option<String>>(8)?
        .map(|s| CustomModel::from_db(&s).ok_or_else(|| corrupt("unbekanntes Zielmodell")))
        .transpose()?;
    let archived: Option<String> = r.get(11)?;
    let damaged: bool = r.get(12)?;
    let status = if damaged {
        FieldStatus::Damaged
    } else if field_type == FieldType::Unsupported {
        FieldStatus::Unsupported
    } else if archived.is_some() {
        FieldStatus::Archived
    } else {
        FieldStatus::Active
    };
    Ok(CustomField {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        model,
        column: r.get(2)?,
        key: r.get(3)?,
        label: r.get(4)?,
        field_type,
        required: r.get(6)?,
        options,
        link_model,
        show_on_documents: r.get(9)?,
        position: r.get(10)?,
        status,
        created_at: parse_ts(&r.get::<_, String>(13)?)?,
        updated_at: parse_ts(&r.get::<_, String>(14)?)?,
    })
}

fn existing_columns(conn: &Connection, table: &str) -> Result<HashSet<String>> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(names)
}

pub(crate) fn load_fields(conn: &Connection, model: CustomModel) -> Result<Vec<CustomField>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {FIELD_COLUMNS} FROM custom_fields WHERE model = ?1 ORDER BY position, created_at"
    ))?;
    let mut fields = stmt
        .query_map([model.as_db()], row_to_field)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let columns = existing_columns(conn, model.ext_table())?;
    for f in &mut fields {
        if !columns.contains(&f.column) {
            f.status = FieldStatus::Damaged;
        }
    }
    Ok(fields)
}

fn load_field(conn: &Connection, id: Uuid) -> Result<CustomField> {
    let f = conn
        .query_row(
            &format!("SELECT {FIELD_COLUMNS} FROM custom_fields WHERE id = ?1"),
            [id.to_string()],
            row_to_field,
        )
        .optional()?
        .ok_or(CoreError::NotFound)?;
    Ok(f)
}

fn normalize_options(options: &[FieldOption]) -> Result<Vec<FieldOption>> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(options.len());
    for o in options {
        let label = o.label.trim();
        if label.is_empty() {
            return Err(CoreError::invalid(
                "options",
                "Beschriftung der Option fehlt",
            ));
        }
        let id = if o.id.trim().is_empty() {
            Uuid::now_v7().simple().to_string()
        } else {
            o.id.trim().to_string()
        };
        if !seen.insert(id.clone()) {
            return Err(CoreError::invalid("options", "Option mehrfach vorhanden"));
        }
        out.push(FieldOption {
            id,
            label: label.to_string(),
            hidden: o.hidden,
        });
    }
    Ok(out)
}

fn validate_key(key: &str) -> Result<()> {
    if is_valid_key(key) {
        Ok(())
    } else {
        Err(CoreError::invalid(
            "key",
            "Schlüssel: Kleinbuchstaben, Ziffern und _, beginnt mit einem Buchstaben, höchstens 40 Zeichen",
        ))
    }
}

fn key_taken(
    conn: &Connection,
    model: CustomModel,
    key: &str,
    except: Option<Uuid>,
) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM custom_fields WHERE model = ?1 AND key = ?2 AND id <> ?3",
        params![
            model.as_db(),
            key,
            except.map(|i| i.to_string()).unwrap_or_default()
        ],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn validate_select_options(field_type: FieldType, options: &[FieldOption]) -> Result<()> {
    if matches!(field_type, FieldType::Select | FieldType::MultiSelect)
        && !options.iter().any(|o| !o.hidden)
    {
        return Err(CoreError::invalid(
            "options",
            "Mindestens eine Option ist nötig",
        ));
    }
    Ok(())
}

/// Schreibt eine Revision und erhöht die Schemaversion; gehört in dieselbe Transaktion
/// wie die Änderung selbst.
pub(crate) fn write_revision(
    tx: &Transaction,
    kind: RevisionKind,
    model: CustomModel,
    field_id: Uuid,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
    backup: Option<&str>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO custom_schema_revisions (at, kind, model, field_id, before, after, backup) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            ts(now()),
            kind.as_db(),
            model.as_db(),
            field_id.to_string(),
            before.map(|v| v.to_string()),
            after.map(|v| v.to_string()),
            backup
        ],
    )?;
    tx.execute(
        "UPDATE custom_schema SET version = version + 1 WHERE id = 1",
        [],
    )?;
    Ok(())
}

impl CustomFieldService<'_> {
    /// Alle Felder eines Modells (auch archivierte), nach `position`.
    pub fn fields(&self, model: CustomModel) -> Result<Vec<CustomField>> {
        load_fields(&self.core.conn(), model)
    }

    pub fn create_field(&self, model: CustomModel, input: FieldInput) -> Result<CustomField> {
        let label = input.label.trim().to_string();
        if label.is_empty() {
            return Err(CoreError::invalid("label", "Beschriftung fehlt"));
        }
        if input.field_type == FieldType::Unsupported {
            return Err(CoreError::invalid(
                "fieldType",
                "Feldtyp wird nicht unterstützt",
            ));
        }
        let key = match input
            .key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            Some(k) => k.to_string(),
            None => derive_key(&label),
        };
        validate_key(&key)?;
        let options = if matches!(input.field_type, FieldType::Select | FieldType::MultiSelect) {
            normalize_options(&input.options)?
        } else {
            Vec::new()
        };
        validate_select_options(input.field_type, &options)?;
        let link_model = if input.field_type == FieldType::Link {
            Some(
                input
                    .link_model
                    .ok_or_else(|| CoreError::invalid("linkModel", "Verknüpfungsziel fehlt"))?,
            )
        } else {
            None
        };

        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM custom_fields WHERE model = ?1",
            [model.as_db()],
            |r| r.get(0),
        )?;
        if count as usize >= MAX_FIELDS_PER_MODEL {
            return Err(CoreError::invalid(
                "label",
                format!("Höchstens {MAX_FIELDS_PER_MODEL} eigene Felder je Modell"),
            ));
        }
        if key_taken(&tx, model, &key, None)? {
            return Err(CoreError::invalid("key", "Schlüssel ist bereits vergeben"));
        }
        let id = Uuid::now_v7();
        let column = format!("f_{}", id.simple());
        let position: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM custom_fields WHERE model = ?1",
            [model.as_db()],
            |r| r.get(0),
        )?;
        // Spaltenname und -typ stammen aus fester Erzeugung, nie aus Nutzereingaben.
        tx.execute_batch(&format!(
            "ALTER TABLE \"{}\" ADD COLUMN \"{}\" {}",
            model.ext_table(),
            column,
            input.field_type.sql_type()
        ))?;
        let t = ts(now());
        tx.execute(
            "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, required, \
             options, link_model, show_on_documents, position, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
            params![
                id.to_string(),
                model.as_db(),
                column,
                key,
                label,
                input.field_type.as_db(),
                input.required,
                serde_json::to_string(&options)?,
                link_model.map(|m| m.as_db()),
                input.show_on_documents,
                position,
                t
            ],
        )?;
        let field = load_field(&tx, id)?;
        write_revision(
            &tx,
            RevisionKind::FieldCreated,
            model,
            id,
            None,
            Some(serde_json::to_value(&field)?),
            None,
        )?;
        tx.commit()?;
        Ok(field)
    }

    /// Ändert Beschriftung, Schlüssel, Pflicht, Optionen und Dokumentausgabe; Spalte und Typ bleiben.
    pub fn update_field(&self, id: Uuid, patch: FieldPatch) -> Result<CustomField> {
        let label = patch.label.trim().to_string();
        if label.is_empty() {
            return Err(CoreError::invalid("label", "Beschriftung fehlt"));
        }
        let key = patch.key.trim().to_string();
        validate_key(&key)?;

        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let before = load_field(&tx, id)?;
        let options = if matches!(
            before.field_type,
            FieldType::Select | FieldType::MultiSelect
        ) {
            let options = normalize_options(&patch.options)?;
            validate_select_options(before.field_type, &options)?;
            options
        } else {
            Vec::new()
        };
        if key != before.key && key_taken(&tx, before.model, &key, Some(id))? {
            return Err(CoreError::invalid("key", "Schlüssel ist bereits vergeben"));
        }
        let kind = if label != before.label || key != before.key {
            Some(RevisionKind::FieldRenamed)
        } else if options != before.options {
            Some(RevisionKind::OptionsChanged)
        } else if patch.required != before.required
            || patch.show_on_documents != before.show_on_documents
        {
            Some(RevisionKind::FieldChanged)
        } else {
            None
        };
        let Some(kind) = kind else {
            return Ok(before);
        };
        tx.execute(
            "UPDATE custom_fields SET label = ?2, key = ?3, required = ?4, options = ?5, \
             show_on_documents = ?6, updated_at = ?7 WHERE id = ?1",
            params![
                id.to_string(),
                label,
                key,
                patch.required,
                serde_json::to_string(&options)?,
                patch.show_on_documents,
                ts(now())
            ],
        )?;
        let after = load_field(&tx, id)?;
        write_revision(
            &tx,
            kind,
            before.model,
            id,
            Some(serde_json::to_value(&before)?),
            Some(serde_json::to_value(&after)?),
            None,
        )?;
        tx.commit()?;
        Ok(after)
    }

    /// Setzt die Reihenfolge; `ids` muss genau die Felder des Modells enthalten.
    pub fn reorder(&self, model: CustomModel, ids: Vec<Uuid>) -> Result<()> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let current = load_fields(&tx, model)?;
        let given: HashSet<Uuid> = ids.iter().copied().collect();
        let known: HashSet<Uuid> = current.iter().map(|f| f.id).collect();
        if given.len() != ids.len() || given != known {
            return Err(CoreError::invalid(
                "ids",
                "Die Reihenfolge muss alle Felder des Modells genau einmal enthalten",
            ));
        }
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE custom_fields SET position = ?2 WHERE id = ?1",
                params![id.to_string(), (i + 1) as i64],
            )?;
        }
        let before: Vec<Uuid> = current.iter().map(|f| f.id).collect();
        write_revision(
            &tx,
            RevisionKind::FieldReordered,
            model,
            Uuid::nil(),
            Some(serde_json::to_value(before)?),
            Some(serde_json::to_value(&ids)?),
            None,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Alle Revisionen, neueste zuerst.
    pub fn revisions(&self) -> Result<Vec<Revision>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(
            "SELECT nr, at, kind, model, field_id, before, after, backup \
             FROM custom_schema_revisions ORDER BY nr DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let kind = RevisionKind::from_db(&r.get::<_, String>(2)?)
                    .ok_or_else(|| corrupt("unbekannte Revisionsart"))?;
                let model = CustomModel::from_db(&r.get::<_, String>(3)?)
                    .ok_or_else(|| corrupt("unbekanntes Modell"))?;
                let json = |i: usize| -> rusqlite::Result<Option<serde_json::Value>> {
                    r.get::<_, Option<String>>(i)?
                        .map(|s| serde_json::from_str(&s).map_err(|e| corrupt(e.to_string())))
                        .transpose()
                };
                Ok(Revision {
                    nr: r.get(0)?,
                    at: parse_ts(&r.get::<_, String>(1)?)?,
                    kind,
                    model,
                    field_id: parse_uuid(&r.get::<_, String>(4)?)?,
                    before: json(5)?,
                    after: json(6)?,
                    backup: r.get(7)?,
                    undoable: false,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Zähler, der mit jeder Modelländerung steigt; Oberflächen laden daran Felder neu.
    pub fn schema_version(&self) -> Result<u32> {
        Ok(self.core.conn().query_row(
            "SELECT version FROM custom_schema WHERE id = 1",
            [],
            |r| r.get(0),
        )?)
    }
}
