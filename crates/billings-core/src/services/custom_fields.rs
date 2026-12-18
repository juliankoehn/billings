use super::Core;
use super::custom_lifecycle::{guard_option_removal, rewrite_placeholders, undo_blockers};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::{
    AppliesTo, CustomField, CustomModel, CustomValue, CustomValues, FieldFilter, FieldInput,
    FieldOption, FieldPatch, FieldStatus, FieldType, FilterOp, ListFilter, ListSort, ListView,
    Revision, RevisionKind, SavedView, SavedViewInput, SnapshotField, derive_key, is_valid_key,
    parse_decimal_input,
};
use crate::model::customer::CustomerKind;
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::pdf::document::{fmt_date, fmt_decimal, fmt_money};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub const MAX_FIELDS_PER_MODEL: usize = 100;

pub struct CustomFieldService<'a> {
    pub(crate) core: &'a Core,
}

const UNSUPPORTED_MSG: &str =
    "Mit neuerer Billings-Version angelegt; in dieser Version nicht änderbar";
const DAMAGED_MSG: &str = "Die Spalte des Felds fehlt; das Feld lässt sich nur noch löschen";

const FIELD_COLUMNS: &str = "id, model, column_name, key, label, field_type, required, options, \
     link_model, show_on_documents, position, archived_at, damaged, created_at, updated_at, applies_to";

pub(super) fn corrupt(msg: impl Into<String>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::<dyn std::error::Error + Send + Sync>::from(msg.into()),
    )
}

fn row_to_field(r: &rusqlite::Row) -> rusqlite::Result<CustomField> {
    let model: String = r.get(1)?;
    let model = CustomModel::from_db(&model).ok_or_else(|| corrupt("unbekanntes Modell"))?;
    // Firmen- und Kontaktfelder stehen als `customer` mit fester Art in der Tabelle.
    let (model, applies_to) = if model.is_customer() {
        match AppliesTo::from_db(&r.get::<_, String>(15)?) {
            Some(AppliesTo::Person) => (CustomModel::Person, Some(AppliesTo::Person)),
            _ => (CustomModel::Company, Some(AppliesTo::Company)),
        }
    } else {
        (model, None)
    };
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
    // Der Spaltenname wird in SQL eingesetzt: nur das selbst erzeugte Format `f_<hex>` zulassen.
    let column: String = r.get(2)?;
    if !is_sql_column(&column) {
        return Err(corrupt("ungültiger Spaltenname"));
    }
    Ok(CustomField {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        model,
        column,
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
        applies_to,
    })
}

/// Art je Kontakt (`customers`); `only` beschränkt auf einen Datensatz.
fn customer_kinds(
    conn: &Connection,
    only: Option<Uuid>,
) -> Result<std::collections::HashMap<Uuid, CustomerKind>> {
    let mut sql = String::from("SELECT id, kind FROM customers");
    if only.is_some() {
        sql.push_str(" WHERE id = ?1");
    }
    let mut stmt = conn.prepare(&sql)?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<(Uuid, CustomerKind)> {
        Ok((
            parse_uuid(&r.get::<_, String>(0)?)?,
            CustomerKind::parse(&r.get::<_, String>(1)?),
        ))
    };
    let rows = match only {
        Some(id) => stmt
            .query_map([id.to_string()], map_row)?
            .collect::<rusqlite::Result<_>>()?,
        None => stmt
            .query_map([], map_row)?
            .collect::<rusqlite::Result<_>>()?,
    };
    Ok(rows)
}

/// Ob das Feld für den Datensatz gilt: Kundenfelder je nach Art (Firma/Person), alle übrigen
/// immer. Ein unbekannter Datensatz gilt als passend.
fn field_applies(field: &CustomField, kind: Option<CustomerKind>) -> bool {
    kind.is_none_or(|k| field.applies_to.is_none_or(|a| a.applies(k)))
}

/// Art des Datensatzes, falls er ein Kontakt ist.
fn record_kind(conn: &Connection, model: CustomModel, id: Uuid) -> Result<Option<CustomerKind>> {
    if !model.is_customer() {
        return Ok(None);
    }
    Ok(customer_kinds(conn, Some(id))?.remove(&id))
}

pub(crate) fn existing_columns(conn: &Connection, table: &str) -> Result<HashSet<String>> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(names)
}

/// Gleicht `custom_fields.damaged` mit den tatsächlichen Spalten der Begleittabellen ab: 1,
/// wenn die Spalte fehlt, sonst 0. Löscht nichts. Beim Öffnen aufgerufen; scheitert das
/// Schreiben, bleibt es beim alten Kennzeichen.
pub(crate) fn verify_schema(conn: &Connection) -> Result<()> {
    let rows = {
        let mut stmt = conn.prepare("SELECT id, model, column_name, damaged FROM custom_fields")?;
        stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut present: std::collections::HashMap<CustomModel, HashSet<String>> = Default::default();
    for (id, model, column, damaged) in rows {
        let Some(model) = CustomModel::from_db(&model) else {
            continue;
        };
        if let std::collections::hash_map::Entry::Vacant(e) = present.entry(model) {
            e.insert(existing_columns(conn, model.ext_table())?);
        }
        let missing = !present[&model].contains(&column);
        if missing != damaged {
            // Schreibgeschützte oder gesperrte Datenbank: das Kennzeichen bleibt veraltet, das
            // Öffnen gelingt trotzdem; `load_fields` bestimmt den Status ohnehin zur Laufzeit.
            let _ = conn.execute(
                "UPDATE custom_fields SET damaged = ?2 WHERE id = ?1",
                params![id, missing],
            );
        }
    }
    Ok(())
}

/// SQL-Bedingung und Werte für die Felder eines Modells in `custom_fields` (Firma und Kontakt
/// über die feste Art); die Platzhalter beginnen bei `?{first}`.
fn model_clause(model: CustomModel, first: usize) -> (String, Vec<String>) {
    let mut sql = format!("model = ?{first}");
    let mut args = vec![model.storage().as_db().to_string()];
    if let Some(a) = model.fixed_applies_to() {
        sql.push_str(&format!(" AND applies_to = ?{}", first + 1));
        args.push(a.as_db().to_string());
    }
    (sql, args)
}

pub(crate) fn load_fields(conn: &Connection, model: CustomModel) -> Result<Vec<CustomField>> {
    let (cond, args) = model_clause(model, 1);
    let mut stmt = conn.prepare(&format!(
        "SELECT {FIELD_COLUMNS} FROM custom_fields WHERE {cond} ORDER BY position, created_at"
    ))?;
    let mut fields = stmt
        .query_map(params_from_iter(args), row_to_field)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let columns = existing_columns(conn, model.ext_table())?;
    for f in &mut fields {
        if !columns.contains(&f.column) {
            f.status = FieldStatus::Damaged;
        }
    }
    Ok(fields)
}

pub(crate) fn load_field(conn: &Connection, id: Uuid) -> Result<CustomField> {
    let f = conn
        .query_row(
            &format!("SELECT {FIELD_COLUMNS} FROM custom_fields WHERE id = ?1"),
            [id.to_string()],
            row_to_field,
        )
        .optional()?
        .ok_or(CoreError::NotFound)?;
    let mut f = f;
    if !existing_columns(conn, f.model.ext_table())?.contains(&f.column) {
        f.status = FieldStatus::Damaged;
    }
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
    let (cond, mut args) = model_clause(model, 3);
    args.splice(
        0..0,
        [
            key.to_string(),
            except.map(|i| i.to_string()).unwrap_or_default(),
        ],
    );
    let n: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM custom_fields WHERE key = ?1 AND id <> ?2 AND {cond}"),
        params_from_iter(args),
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
/// wie die Änderung selbst. Gibt die Nummer der Revision zurück.
pub(crate) fn write_revision(
    tx: &Transaction,
    kind: RevisionKind,
    model: CustomModel,
    field_id: Uuid,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
    backup: Option<&str>,
) -> Result<u32> {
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
    let nr = u32::try_from(tx.last_insert_rowid()).map_err(|e| CoreError::Db(e.to_string()))?;
    tx.execute(
        "UPDATE custom_schema SET version = version + 1 WHERE id = 1",
        [],
    )?;
    Ok(nr)
}

/// Wie `update_field`, innerhalb einer offenen Transaktion. Schreibt bei unverändertem
/// Zustand keine Revision.
pub(super) fn update_field_in(
    tx: &Transaction,
    id: Uuid,
    patch: FieldPatch,
) -> Result<CustomField> {
    let label = patch.label.trim().to_string();
    if label.is_empty() {
        return Err(CoreError::invalid("label", "Beschriftung fehlt"));
    }
    let key = patch.key.trim().to_string();
    validate_key(&key)?;

    let before = load_field(tx, id)?;
    match before.status {
        FieldStatus::Unsupported => return Err(CoreError::invalid("status", UNSUPPORTED_MSG)),
        FieldStatus::Damaged => return Err(CoreError::invalid("status", DAMAGED_MSG)),
        FieldStatus::Active | FieldStatus::Archived => {}
    }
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
    if key != before.key && key_taken(tx, before.model, &key, Some(id))? {
        return Err(CoreError::invalid("key", "Schlüssel ist bereits vergeben"));
    }
    // `{ansprechpartner.<fest>}` meint immer den festen Wert; vorhandene
    // `{ansprechpartner.<alt>}`-Platzhalter hätten nach der Umbenennung kein Ziel mehr.
    let fixed = |k: &str| crate::model::custom::ATTENTION_KEYS.contains(&k);
    if key != before.key
        && before
            .model
            .placeholder_prefixes()
            .contains(&crate::model::custom::ATTENTION_PREFIX)
        && fixed(&key)
        && !fixed(&before.key)
    {
        return Err(CoreError::invalid(
            "key",
            format!(
                "„{key}“ ist ein fester Ansprechpartner-Wert ({{ansprechpartner.{key}}}) – \
                 bitte einen anderen Schlüssel wählen"
            ),
        ));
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
    guard_option_removal(tx, &before, &options)?;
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
    if key != before.key {
        rewrite_placeholders(tx, &before, &key)?;
    }
    let after = load_field(tx, id)?;
    write_revision(
        tx,
        kind,
        before.model,
        id,
        Some(serde_json::to_value(&before)?),
        Some(serde_json::to_value(&after)?),
        None,
    )?;
    Ok(after)
}

/// Wie `reorder`, innerhalb einer offenen Transaktion. Schreibt bei unveränderter
/// Reihenfolge keine Revision.
pub(super) fn reorder_in(tx: &Transaction, model: CustomModel, ids: &[Uuid]) -> Result<()> {
    let current = load_fields(tx, model)?;
    let given: HashSet<Uuid> = ids.iter().copied().collect();
    let known: HashSet<Uuid> = current.iter().map(|f| f.id).collect();
    if given.len() != ids.len() || given != known {
        return Err(CoreError::invalid(
            "ids",
            "Die Reihenfolge muss alle Felder des Modells genau einmal enthalten",
        ));
    }
    let before: Vec<Uuid> = current.iter().map(|f| f.id).collect();
    if before == ids {
        return Ok(());
    }
    for (i, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE custom_fields SET position = ?2 WHERE id = ?1",
            params![id.to_string(), (i + 1) as i64],
        )?;
    }
    write_revision(
        tx,
        RevisionKind::FieldReordered,
        model,
        Uuid::nil(),
        Some(serde_json::to_value(before)?),
        Some(serde_json::to_value(ids)?),
        None,
    )?;
    Ok(())
}

/// Alle Revisionen, neueste zuerst, mit berechnetem `undoable`. Zeilen mit unbekannter Art
/// oder unbekanntem Modell (aus einer neueren Version) werden übersprungen; ältere Revisionen
/// sind dann nicht mehr zurücknehmbar, weil die unbekannte Änderung sie überlagern kann.
pub(super) fn load_revisions(conn: &Connection) -> Result<Vec<Revision>> {
    let mut stmt = conn.prepare(
        "SELECT nr, at, kind, model, field_id, before, after, backup \
         FROM custom_schema_revisions ORDER BY nr DESC",
    )?;
    let parsed = stmt
        .query_map([], |r| {
            let nr: u32 = r.get(0)?;
            let kind = RevisionKind::from_db(&r.get::<_, String>(2)?);
            let model = CustomModel::from_db(&r.get::<_, String>(3)?);
            let (Some(kind), Some(model)) = (kind, model) else {
                return Ok(Err(nr));
            };
            let json = |i: usize| -> rusqlite::Result<Option<serde_json::Value>> {
                r.get::<_, Option<String>>(i)?
                    .map(|s| serde_json::from_str(&s).map_err(|e| corrupt(e.to_string())))
                    .transpose()
            };
            Ok(Ok(Revision {
                nr,
                at: parse_ts(&r.get::<_, String>(1)?)?,
                kind,
                model,
                field_id: parse_uuid(&r.get::<_, String>(4)?)?,
                before: json(5)?,
                after: json(6)?,
                backup: r.get(7)?,
                undoable: false,
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let newest_unknown = parsed
        .iter()
        .filter_map(|p| p.as_ref().err())
        .max()
        .copied();
    let mut rows: Vec<Revision> = parsed.into_iter().filter_map(|p| p.ok()).collect();
    let blocked = undo_blockers(conn, &rows)?;
    for (rev, reason) in rows.iter_mut().zip(blocked) {
        rev.undoable = reason.is_none() && newest_unknown.is_none_or(|u| rev.nr > u);
    }
    Ok(rows)
}

impl CustomFieldService<'_> {
    /// Alle Felder eines Modells (auch archivierte), nach `position`.
    pub fn fields(&self, model: CustomModel) -> Result<Vec<CustomField>> {
        load_fields(&self.core.conn(), model)
    }

    /// Legt ein Feld an. Die gemeinsame Sicht `Customer` legt je nach `input.applies_to` ein
    /// Kontakt- oder (ohne Angabe) ein Firmenfeld an.
    pub fn create_field(&self, model: CustomModel, input: FieldInput) -> Result<CustomField> {
        let model = match model {
            CustomModel::Customer if input.applies_to == Some(AppliesTo::Person) => {
                CustomModel::Person
            }
            CustomModel::Customer => CustomModel::Company,
            m => m,
        };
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
        // Spalte `applies_to` ist NOT NULL; außerhalb von Firma/Kontakt ohne Bedeutung.
        let applies_to = model.fixed_applies_to().map_or("both", AppliesTo::as_db);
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
        let (cond, args) = model_clause(model, 1);
        let count: i64 = tx.query_row(
            &format!("SELECT COUNT(*) FROM custom_fields WHERE {cond}"),
            params_from_iter(&args),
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
            &format!("SELECT COALESCE(MAX(position), 0) + 1 FROM custom_fields WHERE {cond}"),
            params_from_iter(&args),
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
             options, link_model, show_on_documents, position, created_at, updated_at, applies_to) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, ?13)",
            params![
                id.to_string(),
                model.storage().as_db(),
                column,
                key,
                label,
                input.field_type.as_db(),
                input.required,
                serde_json::to_string(&options)?,
                link_model.map(|m| m.as_db()),
                input.show_on_documents,
                position,
                t,
                applies_to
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
    /// Ein neuer Schlüssel wird in Vorgabetexten und Entwürfen nachgezogen; benutzte Optionen
    /// lassen sich nur ausblenden, nicht entfernen.
    pub fn update_field(&self, id: Uuid, patch: FieldPatch) -> Result<CustomField> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let field = update_field_in(&tx, id, patch)?;
        tx.commit()?;
        Ok(field)
    }

    /// Setzt die Reihenfolge; `ids` muss genau die Felder des Modells enthalten.
    pub fn reorder(&self, model: CustomModel, ids: Vec<Uuid>) -> Result<()> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        reorder_in(&tx, model, &ids)?;
        tx.commit()?;
        Ok(())
    }

    /// Alle Revisionen, neueste zuerst.
    pub fn revisions(&self) -> Result<Vec<Revision>> {
        load_revisions(&self.core.conn())
    }

    /// Eigene Werte eines Datensatzes (nur aktive Felder; nicht gesetzte fehlen).
    pub fn values(&self, model: CustomModel, record_id: Uuid) -> Result<CustomValues> {
        let conn = self.core.conn();
        Ok(read_values(&conn, model, Some(record_id))?
            .remove(&record_id)
            .unwrap_or_default())
    }

    /// Eigene Werte aller Datensätze eines Modells; Datensätze ohne Werte fehlen.
    pub fn all_values(&self, model: CustomModel) -> Result<BTreeMap<Uuid, CustomValues>> {
        read_values(&self.core.conn(), model, None)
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

fn field_issue(field: &CustomField, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue::new(format!("custom.{}", field.id), message)
}

/// Führt `f` atomar aus (auch innerhalb einer äußeren Transaktion): bei einem Fehler bleibt
/// alles, was `f` geschrieben hat, ungeschehen.
pub(crate) fn atomic<T>(conn: &Connection, f: impl FnOnce() -> Result<T>) -> Result<T> {
    conn.execute_batch("SAVEPOINT custom_values")?;
    match f() {
        Ok(v) => {
            conn.execute_batch("RELEASE custom_values")?;
            Ok(v)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO custom_values; RELEASE custom_values");
            Err(e)
        }
    }
}

pub(super) fn is_email(s: &str) -> bool {
    match s.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.is_empty()
                && !domain.contains('@')
                && !s.chars().any(char::is_whitespace)
        }
        None => false,
    }
}

pub(super) fn is_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    ["http://", "https://"]
        .iter()
        .any(|p| lower.starts_with(p) && lower.len() > p.len())
}

fn link_target_exists(conn: &Connection, model: CustomModel, id: Uuid) -> Result<bool> {
    let live = match model {
        CustomModel::Company => " AND deleted_at IS NULL AND kind = 'company'",
        CustomModel::Person => " AND deleted_at IS NULL AND kind = 'person'",
        CustomModel::Customer | CustomModel::Article | CustomModel::Activity => {
            " AND deleted_at IS NULL"
        }
        _ => "",
    };
    let n: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM {} WHERE id = ?1{live}", model.table()),
        [id.to_string()],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Prüft einen Wert gegen das Feld und gibt die Speicherform zurück; `None` = leer.
///
/// `unchanged`: der Wert entspricht dem bereits gespeicherten; ein unverändertes Link-Ziel
/// wird nicht erneut auf Existenz geprüft (es darf inzwischen gelöscht sein).
fn to_stored(
    conn: &Connection,
    field: &CustomField,
    value: &CustomValue,
    unchanged: bool,
) -> Result<Option<Value>> {
    let bad = |m: &str| Err(CoreError::Validation(vec![field_issue(field, m)]));
    let known = |id: &str| field.options.iter().any(|o| o.id == id);
    Ok(match (field.field_type, value) {
        (FieldType::Text | FieldType::LongText | FieldType::Phone, CustomValue::Text(s)) => {
            Some(s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| Value::Text(s.into()))
        }
        (FieldType::Email, CustomValue::Text(s)) => match s.trim() {
            "" => None,
            s if is_email(s) => Some(Value::Text(s.into())),
            _ => return bad("Ungültige E-Mail-Adresse"),
        },
        (FieldType::Url, CustomValue::Text(s)) => match s.trim() {
            "" => None,
            s if is_url(s) => Some(Value::Text(s.into())),
            _ => return bad("Adresse muss mit http:// oder https:// beginnen"),
        },
        (FieldType::Number, CustomValue::Number(d)) => Some(Value::Text(d.normalize().to_string())),
        (FieldType::Amount, CustomValue::Number(d)) => {
            Some(Value::Text(crate::money::round2(*d).to_string()))
        }
        (FieldType::Number | FieldType::Amount, CustomValue::Text(s)) if s.trim().is_empty() => {
            None
        }
        (FieldType::Number | FieldType::Amount, CustomValue::Text(_)) => {
            return bad("Keine gültige Zahl");
        }
        (FieldType::Date, CustomValue::Date(d)) => Some(Value::Text(d.to_string())),
        (FieldType::Boolean, CustomValue::Bool(b)) => Some(Value::Integer(i64::from(*b))),
        (FieldType::Select, CustomValue::Option(o)) => {
            if !known(o) {
                return bad("Unbekannte Option");
            }
            Some(Value::Text(o.clone()))
        }
        (FieldType::MultiSelect, CustomValue::Options(os)) => {
            let mut seen: Vec<String> = Vec::new();
            for o in os {
                if !known(o) {
                    return bad("Unbekannte Option");
                }
                if !seen.contains(o) {
                    seen.push(o.clone());
                }
            }
            if seen.is_empty() {
                None
            } else {
                Some(Value::Text(serde_json::to_string(&seen)?))
            }
        }
        (FieldType::Link, CustomValue::Link(id)) => {
            let target = field.link_model.ok_or_else(|| {
                CoreError::Validation(vec![field_issue(field, "Verknüpfungsziel fehlt")])
            })?;
            if !unchanged && !link_target_exists(conn, target, *id)? {
                return bad("Verknüpfter Datensatz existiert nicht");
            }
            Some(Value::Text(id.to_string()))
        }
        _ => return bad("Wert passt nicht zum Feldtyp"),
    })
}

/// Schreibt die eigenen Werte eines Datensatzes als vollständigen Ersatz: aktive Felder ohne
/// Wert werden geleert. Archivierte, beschädigte und nicht unterstützte Felder bleiben
/// unberührt; Werte für sie sind ein Fehler. Gehört in dieselbe Transaktion wie der
/// Datensatz selbst.
pub(crate) fn write_values(
    conn: &Connection,
    model: CustomModel,
    record_id: Uuid,
    values: &CustomValues,
    enforce_required: bool,
) -> Result<()> {
    ensure_writable(conn, model, record_id)?;
    // Felder, die nicht zur Art des Kontakts passen, werden weder geprüft noch geschrieben;
    // Werte für sie werden ignoriert und gespeicherte bleiben erhalten.
    let kind = record_kind(conn, model, record_id)?;
    let fields: Vec<CustomField> = load_fields(conn, model)?
        .into_iter()
        .filter(|f| field_applies(f, kind))
        .collect();
    let all_ids: HashSet<String> = load_fields(conn, model)?
        .iter()
        .map(|f| f.id.to_string())
        .collect();
    let mut issues = Vec::new();
    for key in values.keys() {
        let field = Uuid::parse_str(key)
            .ok()
            .and_then(|id| fields.iter().find(|f| f.id == id));
        match field {
            None if all_ids.contains(key) => {}
            Some(f) if f.status == FieldStatus::Active => {}
            Some(f) if f.status == FieldStatus::Unsupported => {
                issues.push(field_issue(f, UNSUPPORTED_MSG));
            }
            Some(f) => issues.push(field_issue(
                f,
                format!("Feld „{}“ ist nicht beschreibbar", f.label),
            )),
            None => issues.push(ValidationIssue::new(
                format!("custom.{key}"),
                "Unbekanntes Feld",
            )),
        }
    }
    let current = read_values(conn, model, Some(record_id))?
        .remove(&record_id)
        .unwrap_or_default();
    let mut columns = Vec::new();
    let mut stored = Vec::new();
    for f in fields.iter().filter(|f| f.status == FieldStatus::Active) {
        let value = match values.get(&f.id.to_string()) {
            Some(v) => match to_stored(conn, f, v, current.get(&f.id.to_string()) == Some(v)) {
                Ok(v) => v,
                Err(CoreError::Validation(i)) => {
                    issues.extend(i);
                    continue;
                }
                Err(e) => return Err(e),
            },
            None => None,
        };
        if enforce_required && f.required && value.is_none() {
            issues.push(field_issue(f, format!("Pflichtfeld „{}“ fehlt", f.label)));
        }
        columns.push(f.column.clone());
        stored.push(value.unwrap_or(Value::Null));
    }
    if !issues.is_empty() {
        return Err(CoreError::Validation(issues));
    }
    let (table, id_col) = (model.ext_table(), model.id_column());
    // Spaltennamen stammen ausschließlich aus `custom_fields.column`.
    let sql = if columns.is_empty() {
        format!("INSERT OR IGNORE INTO \"{table}\" (\"{id_col}\") VALUES (?1)")
    } else {
        let names: String = columns.iter().map(|c| format!(", \"{c}\"")).collect();
        let marks: String = (0..columns.len())
            .map(|i| format!(", ?{}", i + 2))
            .collect();
        let sets = columns
            .iter()
            .map(|c| format!("\"{c}\" = excluded.\"{c}\""))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "INSERT INTO \"{table}\" (\"{id_col}\"{names}) VALUES (?1{marks}) \
             ON CONFLICT(\"{id_col}\") DO UPDATE SET {sets}"
        )
    };
    let args = std::iter::once(Value::Text(record_id.to_string())).chain(stored);
    conn.execute(&sql, params_from_iter(args))?;
    Ok(())
}

/// Gestellte Rechnungen und angenommene oder abgelehnte Angebote sind eingefroren (GoBD):
/// ihre eigenen Werte ändern sich nie mehr. Schreibbar sind Rechnungsentwürfe sowie
/// Angebote im Entwurf oder offen, wie bei `OfferService::update_draft`.
fn ensure_writable(conn: &Connection, model: CustomModel, record_id: Uuid) -> Result<()> {
    let (table, writable): (_, &[&str]) = match model {
        CustomModel::Invoice => ("invoices", &["draft"]),
        CustomModel::Offer => ("offers", &["draft", "open"]),
        _ => return Ok(()),
    };
    let status: Option<String> = conn
        .query_row(
            &format!("SELECT status FROM {table} WHERE id = ?1"),
            [record_id.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    match status {
        Some(s) if !writable.contains(&s.as_str()) => Err(CoreError::NotDraft),
        _ => Ok(()),
    }
}

/// Fehlende Pflichtfelder eines Datensatzes (`custom.<id>`, „Pflichtfeld „X“ fehlt“).
pub(crate) fn required_issues(
    conn: &Connection,
    model: CustomModel,
    record_id: Uuid,
) -> Result<Vec<ValidationIssue>> {
    let values = read_values(conn, model, Some(record_id))?
        .remove(&record_id)
        .unwrap_or_default();
    let kind = record_kind(conn, model, record_id)?;
    Ok(load_fields(conn, model)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active && f.required && field_applies(f, kind))
        .filter(|f| !values.contains_key(&f.id.to_string()))
        .map(|f| {
            ValidationIssue::new(
                format!("custom.{}", f.id),
                format!("Pflichtfeld „{}“ fehlt", f.label),
            )
        })
        .collect())
}

/// Kopiert die Werte aktiver Felder von einem Datensatz auf einen anderen, ohne sie erneut
/// zu prüfen (ein Verknüpfungsziel darf inzwischen gelöscht sein).
pub(crate) fn copy_values(
    conn: &Connection,
    model: CustomModel,
    from: Uuid,
    to: Uuid,
) -> Result<()> {
    ensure_writable(conn, model, to)?;
    let columns: Vec<String> = load_fields(conn, model)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active)
        .map(|f| format!("\"{}\"", f.column))
        .collect();
    if columns.is_empty() {
        return Ok(());
    }
    let (table, id_col) = (model.ext_table(), model.id_column());
    let names = columns.join(", ");
    // Spaltennamen stammen ausschließlich aus `custom_fields.column`.
    conn.execute(
        &format!(
            "INSERT INTO \"{table}\" (\"{id_col}\", {names}) \
             SELECT ?2, {names} FROM \"{table}\" WHERE \"{id_col}\" = ?1"
        ),
        params![from.to_string(), to.to_string()],
    )?;
    Ok(())
}

/// Nicht leere Werte aktiver Felder, formatiert wie gedruckt, je Modell in der Reihenfolge
/// der Felder. Modelle ohne Datensatz (`None`) entfallen.
pub(crate) fn snapshot_fields(
    conn: &Connection,
    records: &[(CustomModel, Option<Uuid>)],
    currency: &str,
) -> Result<Vec<SnapshotField>> {
    let mut out = Vec::new();
    for (model, record) in records {
        let Some(id) = record else { continue };
        let values = read_values(conn, *model, Some(*id))?
            .remove(id)
            .unwrap_or_default();
        if values.is_empty() {
            continue;
        }
        for f in load_fields(conn, *model)?
            .into_iter()
            .filter(|f| f.status == FieldStatus::Active)
        {
            let Some(v) = values.get(&f.id.to_string()) else {
                continue;
            };
            let value = format_value(conn, &f, v, currency);
            if value.trim().is_empty() {
                continue;
            }
            out.push(SnapshotField {
                model: *model,
                key: f.key,
                label: f.label,
                field_type: f.field_type,
                value,
                show_on_documents: f.show_on_documents,
            });
        }
    }
    Ok(out)
}

pub(super) fn from_stored(field: &CustomField, v: Value) -> Option<CustomValue> {
    match (field.field_type, v) {
        (_, Value::Null) => None,
        (FieldType::Boolean, Value::Integer(i)) => Some(CustomValue::Bool(i != 0)),
        (
            FieldType::Text
            | FieldType::LongText
            | FieldType::Phone
            | FieldType::Email
            | FieldType::Url,
            Value::Text(s),
        ) => Some(CustomValue::Text(s)),
        (FieldType::Number | FieldType::Amount, Value::Text(s)) => {
            s.parse::<Decimal>().ok().map(CustomValue::Number)
        }
        (FieldType::Date, Value::Text(s)) => s.parse().ok().map(CustomValue::Date),
        (FieldType::Select, Value::Text(s)) => Some(CustomValue::Option(s)),
        (FieldType::MultiSelect, Value::Text(s)) => {
            serde_json::from_str(&s).ok().map(CustomValue::Options)
        }
        (FieldType::Link, Value::Text(s)) => Uuid::parse_str(&s).ok().map(CustomValue::Link),
        _ => None,
    }
}

/// Liest die Werte aktiver Felder; `only` beschränkt auf einen Datensatz.
pub(crate) fn read_values(
    conn: &Connection,
    model: CustomModel,
    only: Option<Uuid>,
) -> Result<BTreeMap<Uuid, CustomValues>> {
    match only {
        Some(id) => read_values_scoped(conn, model, Some(&[id])),
        None => read_values_scoped(conn, model, None),
    }
}

/// Werte nur der Datensätze `ids` (z. B. Treffer einer gefilterten Liste).
pub(crate) fn read_values_in(
    conn: &Connection,
    model: CustomModel,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, CustomValues>> {
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    read_values_scoped(conn, model, Some(ids))
}

/// Höchstzahl gebundener IDs je Abfrage.
pub(crate) const ID_CHUNK: usize = 500;

fn read_values_scoped(
    conn: &Connection,
    model: CustomModel,
    ids: Option<&[Uuid]>,
) -> Result<BTreeMap<Uuid, CustomValues>> {
    let fields: Vec<CustomField> = load_fields(conn, model)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active)
        .collect();
    let mut out = BTreeMap::new();
    if fields.is_empty() {
        return Ok(out);
    }
    let names: String = fields
        .iter()
        .map(|f| format!(", \"{}\"", f.column))
        .collect();
    let (table, id_col) = (model.ext_table(), model.id_column());
    let base = format!("SELECT \"{id_col}\"{names} FROM \"{table}\"");
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<(Uuid, CustomValues)> {
        let id = parse_uuid(&r.get::<_, String>(0)?)?;
        let mut vals = CustomValues::new();
        for (i, f) in fields.iter().enumerate() {
            if let Some(v) = from_stored(f, r.get::<_, Value>(i + 1)?) {
                vals.insert(f.id.to_string(), v);
            }
        }
        Ok((id, vals))
    };
    let mut rows = Vec::new();
    match ids {
        None => {
            let mut stmt = conn.prepare(&base)?;
            rows.extend(
                stmt.query_map([], map_row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?,
            );
        }
        Some(ids) => {
            for chunk in ids.chunks(ID_CHUNK) {
                let sql = format!(
                    "{base} WHERE \"{id_col}\" IN ({})",
                    vec!["?"; chunk.len()].join(", ")
                );
                let mut stmt = conn.prepare(&sql)?;
                rows.extend(
                    stmt.query_map(
                        rusqlite::params_from_iter(chunk.iter().map(Uuid::to_string)),
                        map_row,
                    )?
                    .collect::<rusqlite::Result<Vec<_>>>()?,
                );
            }
        }
    }
    // Kontakte: nur Werte der Felder, die zur Art (Firma/Person) passen.
    let kinds = if model.is_customer() && fields.iter().any(|f| f.applies_to.is_some()) {
        let only = match ids {
            Some([id]) => Some(*id),
            _ => None,
        };
        Some(customer_kinds(conn, only)?)
    } else {
        None
    };
    for (id, mut vals) in rows {
        if let Some(kinds) = &kinds {
            let kind = kinds.get(&id).copied();
            vals.retain(|fid, _| {
                fields
                    .iter()
                    .find(|f| f.id.to_string() == *fid)
                    .is_none_or(|f| field_applies(f, kind))
            });
        }
        if !vals.is_empty() {
            out.insert(id, vals);
        }
    }
    Ok(out)
}

fn link_display(conn: &Connection, model: CustomModel, id: Uuid) -> Option<String> {
    let sql = match model {
        CustomModel::Customer | CustomModel::Company | CustomModel::Person => {
            "SELECT COALESCE(NULLIF(company_name, ''), contact_name) FROM customers \
             WHERE id = ?1 AND deleted_at IS NULL"
        }
        CustomModel::Article => "SELECT title FROM articles WHERE id = ?1 AND deleted_at IS NULL",
        CustomModel::Project => "SELECT name FROM projects WHERE id = ?1",
        CustomModel::Offer => {
            "SELECT COALESCE(NULLIF(number, ''), title) FROM offers WHERE id = ?1"
        }
        CustomModel::Invoice => "SELECT COALESCE(number, '') FROM invoices WHERE id = ?1",
        CustomModel::Activity => {
            "SELECT subject FROM activities WHERE id = ?1 AND deleted_at IS NULL"
        }
    };
    conn.query_row(sql, [id.to_string()], |r| r.get::<_, String>(0))
        .optional()
        .ok()
        .flatten()
}

/// Anzeigetext eines Werts für Dokumente und Listen.
pub fn format_value(
    conn: &Connection,
    field: &CustomField,
    value: &CustomValue,
    currency: &str,
) -> String {
    let label = |id: &String| {
        field
            .options
            .iter()
            .find(|o| &o.id == id)
            .map_or_else(|| id.clone(), |o| o.label.clone())
    };
    match value {
        CustomValue::Text(s) => s.clone(),
        CustomValue::Number(d) if field.field_type == FieldType::Amount => {
            format!("{} {currency}", fmt_money(*d))
        }
        CustomValue::Number(d) => fmt_decimal(*d),
        CustomValue::Date(d) => fmt_date(*d),
        CustomValue::Bool(true) => "Ja".into(),
        CustomValue::Bool(false) => "Nein".into(),
        CustomValue::Option(o) => label(o),
        CustomValue::Options(os) => os.iter().map(label).collect::<Vec<_>>().join(", "),
        CustomValue::Link(id) => field
            .link_model
            .and_then(|m| link_display(conn, m, *id))
            .unwrap_or_else(|| "(gelöscht)".into()),
    }
}

// --- Filter und Listenansichten ----------------------------------------------------------

const LISTS: [&str; 7] = [
    "customers",
    "contacts",
    "articles",
    "projects",
    "offers",
    "invoices",
    "activities",
];

fn filter_error(msg: impl Into<String>) -> CoreError {
    CoreError::invalid("filters", msg)
}

/// Bedingung und gebundene Werte eines Filters; `col` ist der aus `custom_fields` stammende,
/// bereits quotierte Spaltenbezug.
fn filter_clause(field: &CustomField, op: &FilterOp, col: &str) -> Result<(String, Vec<Value>)> {
    use FieldType as T;
    let mismatch = || {
        filter_error(format!(
            "Filter passt nicht zum Feldtyp von „{}“",
            field.label
        ))
    };
    let ft = field.field_type;
    Ok(match op {
        FilterOp::Empty(true) => (format!("({col} IS NULL OR {col} = '')"), vec![]),
        FilterOp::Empty(false) => (format!("({col} IS NOT NULL AND {col} <> '')"), vec![]),
        FilterOp::Contains(text) => {
            if !matches!(ft, T::Text | T::LongText | T::Email | T::Phone | T::Url) {
                return Err(mismatch());
            }
            let escaped = crate::db::fold_case(text)
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            (
                format!("fold_case({col}) LIKE ? ESCAPE '\\'"),
                vec![Value::Text(format!("%{escaped}%"))],
            )
        }
        FilterOp::Range { from, to } => {
            let bounds = [(from, ">="), (to, "<=")];
            let mut parts = Vec::new();
            let mut args = Vec::new();
            for (bound, cmp) in bounds {
                let Some(b) = bound.as_deref().map(str::trim).filter(|b| !b.is_empty()) else {
                    continue;
                };
                match ft {
                    T::Number | T::Amount => {
                        let n = parse_decimal_input(b)
                            .and_then(|d| d.to_f64())
                            .ok_or_else(|| filter_error(format!("Keine gültige Zahl: {b}")))?;
                        parts.push(format!("CAST({col} AS REAL) {cmp} ?"));
                        args.push(Value::Real(n));
                    }
                    T::Date => {
                        let d: chrono::NaiveDate = b
                            .parse()
                            .map_err(|_| filter_error(format!("Kein gültiges Datum: {b}")))?;
                        parts.push(format!("{col} {cmp} ?"));
                        args.push(Value::Text(d.to_string()));
                    }
                    _ => return Err(mismatch()),
                }
            }
            if !matches!(ft, T::Number | T::Amount | T::Date) {
                return Err(mismatch());
            }
            if parts.is_empty() {
                ("1".into(), vec![])
            } else {
                (format!("({})", parts.join(" AND ")), args)
            }
        }
        FilterOp::Is(b) => {
            if ft != T::Boolean {
                return Err(mismatch());
            }
            (format!("{col} = ?"), vec![Value::Integer(i64::from(*b))])
        }
        FilterOp::AnyOf(ids) => {
            if !matches!(ft, T::Select | T::MultiSelect) {
                return Err(mismatch());
            }
            if ids.is_empty() {
                return Err(filter_error("Mindestens eine Option ist nötig"));
            }
            let marks = vec!["?"; ids.len()].join(", ");
            let args = ids.iter().map(|i| Value::Text(i.clone())).collect();
            if ft == T::Select {
                (format!("{col} IN ({marks})"), args)
            } else {
                (
                    format!("EXISTS (SELECT 1 FROM json_each({col}) WHERE value IN ({marks}))"),
                    args,
                )
            }
        }
        FilterOp::LinkIs(id) => {
            if ft != T::Link {
                return Err(mismatch());
            }
            (format!("{col} = ?"), vec![Value::Text(id.to_string())])
        }
    })
}

/// Ob ein Listenspaltenschlüssel ein SQL-Spaltenname eigener Felder (`f_<32 Hex>`) ist.
fn is_sql_column(s: &str) -> bool {
    s.strip_prefix("f_")
        .is_some_and(|h| h.len() == 32 && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Bedingungen (mit Alias `m` für die Haupttabelle, `x` für die Begleittabelle) und gebundene
/// Werte für Listenfilter. Prüft Feld, Operation und Modell; ob Status- und Tag-IDs existieren,
/// prüft erst das Speichern einer Ansicht (unbekannte treffen schlicht nichts).
fn compile_filters(
    conn: &Connection,
    model: CustomModel,
    filters: &[ListFilter],
) -> Result<(Vec<String>, Vec<Value>)> {
    let fields = load_fields(conn, model)?;
    let mut clauses = Vec::new();
    let mut args: Vec<Value> = Vec::new();
    for f in filters {
        match f {
            ListFilter::Field(f) => {
                let field = fields
                    .iter()
                    .find(|x| x.id == f.field_id)
                    .ok_or_else(|| filter_error("Unbekanntes Feld"))?;
                if field.status != FieldStatus::Active {
                    return Err(filter_error(format!(
                        "Nach Feld „{}“ lässt sich nicht filtern",
                        field.label
                    )));
                }
                // Spaltenname stammt ausschließlich aus `custom_fields.column`; Werte sind gebunden.
                let col = format!("x.\"{}\"", field.column);
                let (sql, a) = filter_clause(field, &f.op, &col)?;
                clauses.push(sql);
                args.extend(a);
                // Felder nur für Firmen oder Personen treffen nur Kontakte dieser Art.
                if let Some(a) = field.applies_to {
                    clauses.push("m.kind = ?".into());
                    args.push(Value::Text(a.as_db().into()));
                }
            }
            ListFilter::Status(ids) | ListFilter::Tags(ids) => {
                let status = matches!(f, ListFilter::Status(_));
                if !model.is_customer() {
                    return Err(filter_error(
                        "Status und Tags gibt es nur bei Firmen und Kontakten",
                    ));
                }
                if ids.is_empty() {
                    return Err(filter_error(if status {
                        "Mindestens ein Status ist nötig"
                    } else {
                        "Mindestens ein Tag ist nötig"
                    }));
                }
                let marks = vec!["?"; ids.len()].join(", ");
                clauses.push(if status {
                    format!("m.status_id IN ({marks})")
                } else {
                    format!(
                        "EXISTS (SELECT 1 FROM customer_tags ct WHERE ct.customer_id = m.id \
                         AND ct.tag_id IN ({marks}))"
                    )
                });
                args.extend(ids.iter().map(|i| Value::Text(i.to_string())));
            }
        }
    }
    // Firma und Kontakt: nur Datensätze dieser Art.
    if let Some(a) = model.fixed_applies_to() {
        clauses.push("m.kind = ?".into());
        args.push(Value::Text(a.as_db().into()));
    }
    Ok((clauses, args))
}

impl CustomFieldService<'_> {
    /// IDs der nicht gelöschten Datensätze, die alle Filter erfüllen (UND). Ein Filter auf ein
    /// nicht aktives oder unbekanntes Feld oder mit unpassender Operation ist ein Fehler.
    pub fn filter_ids(&self, model: CustomModel, filters: Vec<FieldFilter>) -> Result<Vec<Uuid>> {
        self.list_filter_ids(model, filters.into_iter().map(ListFilter::from).collect())
    }

    /// Wie `filter_ids`, zusätzlich mit Status- und Tag-Filtern (nur Firmen und Kontakte).
    pub fn list_filter_ids(
        &self,
        model: CustomModel,
        filters: Vec<ListFilter>,
    ) -> Result<Vec<Uuid>> {
        let conn = self.core.conn();
        let (clauses, args) = compile_filters(&conn, model, &filters)?;
        let live = match model {
            CustomModel::Article | CustomModel::Activity => "m.deleted_at IS NULL",
            m if m.is_customer() => "m.deleted_at IS NULL",
            _ => "1",
        };
        let mut sql = format!(
            "SELECT m.id FROM {} m LEFT JOIN \"{}\" x ON x.\"{}\" = m.id WHERE {live}",
            model.table(),
            model.ext_table(),
            model.id_column()
        );
        for c in &clauses {
            sql.push_str(&format!(" AND {c}"));
        }
        sql.push_str(" ORDER BY m.id");
        let mut stmt = conn.prepare(&sql)?;
        let ids = stmt
            .query_map(params_from_iter(args), |r| {
                parse_uuid(&r.get::<_, String>(0)?)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ids)
    }

    /// Gespeicherte Spalten und Sortierung einer Liste; `None`, wenn nichts gespeichert ist.
    pub fn list_view(&self, list: &str) -> Result<Option<ListView>> {
        check_list(list)?;
        let row = self
            .core
            .conn()
            .query_row(
                "SELECT columns, sort FROM list_views WHERE list = ?1",
                [list],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        row.map(|(columns, sort)| {
            Ok(ListView {
                columns: serde_json::from_str(&columns)?,
                sort: sort.map(|s| serde_json::from_str(&s)).transpose()?,
            })
        })
        .transpose()
    }

    /// Speichert Spalten und Sortierung einer Liste. Einträge sind Feld-IDs oder feste
    /// Systemspalten-Schlüssel, nie SQL-Spaltennamen.
    pub fn save_list_view(&self, list: &str, view: ListView) -> Result<()> {
        check_list(list)?;
        check_columns(&view.columns, view.sort.as_ref())?;
        self.core.conn().execute(
            "INSERT INTO list_views (list, columns, sort) VALUES (?1, ?2, ?3) \
             ON CONFLICT(list) DO UPDATE SET columns = excluded.columns, sort = excluded.sort",
            params![
                list,
                serde_json::to_string(&view.columns)?,
                view.sort.map(|s| serde_json::to_string(&s)).transpose()?
            ],
        )?;
        Ok(())
    }
}

/// Spalten und Sortierung sind Feld-IDs oder Systemspalten, nie SQL-Spaltennamen.
fn check_columns(columns: &[String], sort: Option<&ListSort>) -> Result<()> {
    for k in columns.iter().chain(sort.map(|s| &s.column)) {
        if k.trim().is_empty() || is_sql_column(k) {
            return Err(CoreError::invalid(
                "columns",
                "Spalten sind Feld-IDs oder Systemspalten, keine Datenbankspalten",
            ));
        }
    }
    Ok(())
}

/// Modell, dessen Datensätze eine Liste zeigt.
fn list_model(list: &str) -> Result<CustomModel> {
    Ok(match list {
        "customers" => CustomModel::Company,
        "contacts" => CustomModel::Person,
        "articles" => CustomModel::Article,
        "projects" => CustomModel::Project,
        "offers" => CustomModel::Offer,
        "invoices" => CustomModel::Invoice,
        "activities" => CustomModel::Activity,
        _ => return Err(CoreError::invalid("list", "Unbekannte Liste")),
    })
}

/// Prüft die Filter einer Ansicht für das Modell der Liste: Felder und Operationen wie beim
/// Filtern, dazu müssen Status (des passenden Modells) und Tags existieren.
fn check_view_filters(conn: &Connection, model: CustomModel, filters: &[ListFilter]) -> Result<()> {
    compile_filters(conn, model, filters)?;
    for f in filters {
        match f {
            ListFilter::Status(ids) => {
                let crm = match model {
                    CustomModel::Company => Some("company"),
                    CustomModel::Person => Some("person"),
                    _ => None,
                };
                for id in ids {
                    let found: Option<String> = conn
                        .query_row(
                            "SELECT model FROM crm_statuses WHERE id = ?1",
                            [id.to_string()],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if found.is_none() || crm.is_some_and(|m| found.as_deref() != Some(m)) {
                        return Err(filter_error("Status gehört nicht zu dieser Liste"));
                    }
                }
            }
            ListFilter::Tags(ids) => {
                for id in ids {
                    let found: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM tags WHERE id = ?1)",
                        [id.to_string()],
                        |r| r.get(0),
                    )?;
                    if !found {
                        return Err(filter_error("Tag nicht gefunden"));
                    }
                }
            }
            ListFilter::Field(_) => {}
        }
    }
    Ok(())
}

/// Entfernt einen (gelöschten) Status aus den Filtern aller gespeicherten Ansichten; ein
/// dadurch leerer Statusfilter fällt weg.
pub(crate) fn drop_status_from_views(conn: &Connection, status: Uuid) -> Result<()> {
    let rows = {
        let mut stmt = conn.prepare("SELECT id, filters FROM saved_views")?;
        stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (id, json) in rows {
        let filters: Vec<ListFilter> = json_col(&json)?;
        let mut changed = false;
        let kept: Vec<ListFilter> = filters
            .into_iter()
            .filter_map(|f| match f {
                ListFilter::Status(ids) if ids.contains(&status) => {
                    changed = true;
                    let rest: Vec<Uuid> = ids.into_iter().filter(|i| *i != status).collect();
                    (!rest.is_empty()).then_some(ListFilter::Status(rest))
                }
                other => Some(other),
            })
            .collect();
        if changed {
            conn.execute(
                "UPDATE saved_views SET filters = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, serde_json::to_string(&kept)?, ts(now())],
            )?;
        }
    }
    Ok(())
}

const VIEW_COLUMNS: &str = "id, list, name, columns, sort, filters, position";

fn json_col<T: serde::de::DeserializeOwned>(s: &str) -> rusqlite::Result<T> {
    serde_json::from_str(s).map_err(|e| corrupt(e.to_string()))
}

fn view_from_row(r: &rusqlite::Row) -> rusqlite::Result<SavedView> {
    Ok(SavedView {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        list: r.get(1)?,
        name: r.get(2)?,
        columns: json_col(&r.get::<_, String>(3)?)?,
        sort: r
            .get::<_, Option<String>>(4)?
            .map(|s| json_col(&s))
            .transpose()?,
        filters: json_col(&r.get::<_, String>(5)?)?,
        position: r.get(6)?,
    })
}

fn load_view(conn: &Connection, id: Uuid) -> Result<SavedView> {
    conn.query_row(
        &format!("SELECT {VIEW_COLUMNS} FROM saved_views WHERE id = ?1"),
        [id.to_string()],
        view_from_row,
    )
    .optional()?
    .ok_or(CoreError::NotFound)
}

fn clean_view_name(
    conn: &Connection,
    list: &str,
    name: &str,
    except: Option<Uuid>,
) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::invalid("name", "Name fehlt"));
    }
    let wanted = crate::db::fold_case(name);
    let mut stmt = conn.prepare("SELECT id, name FROM saved_views WHERE list = ?1")?;
    let taken = stmt
        .query_map([list], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .any(|(id, n)| {
            except.is_none_or(|e| e.to_string() != id) && crate::db::fold_case(&n) == wanted
        });
    if taken {
        return Err(CoreError::invalid("name", "Ansicht gibt es bereits"));
    }
    Ok(name.to_string())
}

impl CustomFieldService<'_> {
    /// Gespeicherte Ansichten einer Liste nach Position (ohne die Standardansicht).
    pub fn views(&self, list: &str) -> Result<Vec<SavedView>> {
        check_list(list)?;
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {VIEW_COLUMNS} FROM saved_views WHERE list = ?1 ORDER BY position, created_at"
        ))?;
        let views = stmt
            .query_map([list], view_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(views)
    }

    /// Legt eine Ansicht an (`id` = `None`, am Ende der Liste) oder ersetzt Name, Spalten,
    /// Sortierung und Filter einer bestehenden.
    pub fn save_view(&self, id: Option<Uuid>, input: SavedViewInput) -> Result<SavedView> {
        check_list(&input.list)?;
        let model = list_model(&input.list)?;
        check_columns(&input.columns, input.sort.as_ref())?;
        let conn = self.core.conn();
        if let Some(id) = id
            && load_view(&conn, id)?.list != input.list
        {
            return Err(CoreError::invalid(
                "list",
                "Ansicht gehört zu einer anderen Liste",
            ));
        }
        let name = clean_view_name(&conn, &input.list, &input.name, id)?;
        check_view_filters(&conn, model, &input.filters)?;
        let columns = serde_json::to_string(&input.columns)?;
        let sort = input.sort.as_ref().map(serde_json::to_string).transpose()?;
        let filters = serde_json::to_string(&input.filters)?;
        let t = ts(now());
        let id = match id {
            Some(id) => {
                conn.execute(
                    "UPDATE saved_views SET name = ?2, columns = ?3, sort = ?4, filters = ?5, \
                     updated_at = ?6 WHERE id = ?1",
                    params![id.to_string(), name, columns, sort, filters, t],
                )?;
                id
            }
            None => {
                let id = Uuid::now_v7();
                conn.execute(
                    "INSERT INTO saved_views (id, list, name, columns, sort, filters, position, \
                     created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, \
                     (SELECT COALESCE(MAX(position), 0) + 1 FROM saved_views WHERE list = ?2), ?7, ?7)",
                    params![id.to_string(), input.list, name, columns, sort, filters, t],
                )?;
                id
            }
        };
        load_view(&conn, id)
    }

    pub fn rename_view(&self, id: Uuid, name: String) -> Result<SavedView> {
        let conn = self.core.conn();
        let view = load_view(&conn, id)?;
        let name = clean_view_name(&conn, &view.list, &name, Some(id))?;
        conn.execute(
            "UPDATE saved_views SET name = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), name, ts(now())],
        )?;
        load_view(&conn, id)
    }

    pub fn delete_view(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_view(&conn, id)?;
        conn.execute("DELETE FROM saved_views WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }
}

fn check_list(list: &str) -> Result<()> {
    if LISTS.contains(&list) {
        Ok(())
    } else {
        Err(CoreError::invalid("list", "Unbekannte Liste"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::customer::CustomerInput;

    #[test]
    fn write_values_refuses_issued_invoice() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path()).unwrap();
        let customer = core
            .customers()
            .create(CustomerInput {
                company_name: "ACME GmbH".into(),
                street: "Hauptstraße 1".into(),
                postal_code: "10115".into(),
                city: "Berlin".into(),
                country: "DE".into(),
                ..Default::default()
            })
            .unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let inv = core.invoices().create_draft(customer.id, date).unwrap();
        let conn = core.conn();
        write_values(
            &conn,
            CustomModel::Invoice,
            inv.id,
            &CustomValues::new(),
            false,
        )
        .unwrap();
        conn.execute(
            "UPDATE invoices SET status = 'issued' WHERE id = ?1",
            [inv.id.to_string()],
        )
        .unwrap();
        let err = write_values(
            &conn,
            CustomModel::Invoice,
            inv.id,
            &CustomValues::new(),
            false,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::NotDraft), "{err:?}");
        let err = copy_values(&conn, CustomModel::Invoice, inv.id, inv.id).unwrap_err();
        assert!(matches!(err, CoreError::NotDraft), "{err:?}");
    }
}
