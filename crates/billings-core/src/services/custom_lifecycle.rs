//! Lebenszyklus eigener Felder: archivieren, wiederherstellen, endgültig löschen, Typ ändern,
//! Verwendung anzeigen und Revisionen zurücknehmen.

use super::custom_fields::{
    CustomFieldService, existing_columns, from_stored, is_email, is_url, load_field, load_fields,
    load_revisions, reorder_in, update_field_in, write_revision,
};
use super::settings::load_settings;
use crate::error::{CoreError, Result};
use crate::model::custom::{
    ATTENTION_KEYS, ATTENTION_PREFIX, AppliesTo, ConversionFailure, CustomField, CustomModel,
    CustomValue, FieldOption, FieldPatch, FieldStatus, FieldType, FieldUsage, Revision,
    RevisionKind, TypeChangePreview, parse_decimal_input,
};
use crate::model::settings::Settings;
use crate::model::{now, ts};
use crate::pdf::document::{fmt_date, fmt_decimal, fmt_money};
use chrono::NaiveDate;
use rusqlite::types::Value;
use rusqlite::{Connection, Transaction, params};
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

const NEWER_VERSION: &str =
    "Eine neuere Billings-Version hat das Datenmodell seither geändert; nicht zurücknehmbar";
const NOT_LATEST: &str = "Nur die jüngste Änderung eines Felds lässt sich zurücknehmen";
const NOT_UNDOABLE: &str = "Endgültiges Löschen und Typänderungen lassen sich nicht zurücknehmen; \
     dafür gibt es die Sicherung, die vorher angelegt wurde";
const FIELD_CHANGED_SINCE: &str =
    "Das Feld wurde seitdem verändert; die Änderung lässt sich nicht mehr zurücknehmen";
const ORDER_CHANGED_SINCE: &str =
    "Die Reihenfolge wurde seitdem verändert; die Änderung lässt sich nicht mehr zurücknehmen";
const SPLIT: &str = "Die Aufteilung in Firmen- und Kontaktfeld beim Update lässt sich nicht \
     zurücknehmen; das Kontaktfeld kann archiviert werden";
const NOT_CHANGEABLE: &str =
    "Beschädigte oder mit einer neueren Billings-Version angelegte Felder lassen sich nicht ändern";

/// Feld mit geprüfter Spalte: fehlt sie, ist das Feld beschädigt.
fn field_now(conn: &Connection, id: Uuid) -> Result<CustomField> {
    load_field(conn, id)
}

fn ensure_changeable(f: &CustomField) -> Result<()> {
    match f.status {
        FieldStatus::Active | FieldStatus::Archived => Ok(()),
        FieldStatus::Damaged | FieldStatus::Unsupported => {
            Err(CoreError::invalid("status", NOT_CHANGEABLE))
        }
    }
}

// --- Platzhalter in Vorgabetexten und Entwürfen ------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum DocText {
    Invoice,
    Offer,
    Confirmation,
}

/// Ob Platzhalter eines Modells in Texten dieser Dokumentart vorkommen dürfen.
fn applies(model: CustomModel, doc: DocText) -> bool {
    match model {
        CustomModel::Customer
        | CustomModel::Company
        | CustomModel::Person
        | CustomModel::Project => true,
        CustomModel::Invoice => doc == DocText::Invoice,
        CustomModel::Offer => matches!(doc, DocText::Offer | DocText::Confirmation),
        CustomModel::Article | CustomModel::Activity => false,
    }
}

fn settings_texts(s: &mut Settings) -> [(&'static str, DocText, &mut String); 5] {
    [
        (
            "Rechnung: Einleitungstext",
            DocText::Invoice,
            &mut s.intro_text,
        ),
        (
            "Rechnung: Schlusstext",
            DocText::Invoice,
            &mut s.closing_text,
        ),
        (
            "Angebot: Einleitungstext",
            DocText::Offer,
            &mut s.offer_intro_text,
        ),
        (
            "Angebot: Schlusstext",
            DocText::Offer,
            &mut s.offer_closing_text,
        ),
        (
            "Auftragsbestätigung: Einleitungstext",
            DocText::Confirmation,
            &mut s.confirmation_intro_text,
        ),
    ]
}

/// Ob ein Feld mit diesem Schlüssel unter `prefix` einen Platzhalter hat: Kundenfelder auch als
/// `{ansprechpartner.x}`, außer der Schlüssel ist ein fester Ansprechpartner-Wert (der geht vor).
fn has_placeholder(prefix: &str, key: &str) -> bool {
    prefix != ATTENTION_PREFIX || !ATTENTION_KEYS.contains(&key)
}

/// Alle Platzhalter eines Felds, `kunde`/Modellpräfix zuerst.
fn field_placeholders(model: CustomModel, key: &str) -> Vec<String> {
    model
        .placeholder_prefixes()
        .iter()
        .filter(|p| has_placeholder(p, key))
        .map(|p| format!("{{{p}.{key}}}"))
        .collect()
}

/// Ersetzt `{prefix.alt}` durch `{prefix.neu}` in den Vorgabetexten der Einstellungen und in
/// Einleitungs-/Schlusstexten noch bearbeitbarer Dokumente (Rechnungsentwürfe, Angebote als
/// Entwurf oder offen). Gestellte Rechnungen und angenommene Angebote bleiben unberührt.
/// Je Präfix für sich: ein Präfix, unter dem alter oder neuer Schlüssel einen festen Wert meint,
/// bleibt unberührt (die Umbenennung auf einen festen Schlüssel lehnt `update_field_in` ab).
///
/// Firmen- und Kontaktfelder teilen sich `kunde.` (und `ansprechpartner.` für Kontaktfelder):
/// Solange ein anderes aktives Feld, das unter dem Präfix einen Wert liefert, den alten
/// Schlüssel noch trägt, bleibt der Platzhalter stehen – er wird erst frei, wenn auch dieses
/// Feld umbenannt ist.
pub(super) fn rewrite_placeholders(
    tx: &Transaction,
    field: &CustomField,
    new_key: &str,
) -> Result<()> {
    let old_key = field.key.as_str();
    let twins: Vec<CustomField> = if field.model.is_customer() {
        load_fields(tx, CustomModel::Customer)?
            .into_iter()
            .filter(|f| f.id != field.id && f.status == FieldStatus::Active && f.key == old_key)
            .collect()
    } else {
        Vec::new()
    };
    for prefix in field.model.placeholder_prefixes() {
        let still_used = twins
            .iter()
            .any(|f| *prefix != ATTENTION_PREFIX || f.applies_to != Some(AppliesTo::Company));
        if !still_used && has_placeholder(prefix, old_key) && has_placeholder(prefix, new_key) {
            rewrite_one(
                tx,
                field.model,
                &format!("{{{prefix}.{old_key}}}"),
                &format!("{{{prefix}.{new_key}}}"),
            )?;
        }
    }
    Ok(())
}

fn rewrite_one(tx: &Transaction, model: CustomModel, old: &str, new: &str) -> Result<()> {
    let mut settings = load_settings(tx)?;
    let mut changed = false;
    for (_, doc, text) in settings_texts(&mut settings) {
        if applies(model, doc) && text.contains(old) {
            *text = text.replace(old, new);
            changed = true;
        }
    }
    let t = ts(now());
    if changed {
        // Nur Texte geändert: keine erneute Prüfung der übrigen Einstellungen.
        tx.execute(
            "INSERT INTO settings (id, data, updated_at) VALUES (1, ?1, ?2) \
             ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at",
            params![serde_json::to_string(&settings)?, t],
        )?;
    }
    for (table, doc) in [("invoices", DocText::Invoice), ("offers", DocText::Offer)] {
        if applies(model, doc) {
            let editable = editable_statuses(table);
            tx.execute(
                &format!(
                    "UPDATE {table} SET intro_text = replace(intro_text, ?1, ?2), \
                     closing_text = replace(closing_text, ?1, ?2), updated_at = ?3 \
                     WHERE status IN ({editable}) \
                     AND (instr(intro_text, ?1) > 0 OR instr(closing_text, ?1) > 0)"
                ),
                params![old, new, t],
            )?;
        }
    }
    Ok(())
}

/// SQL-Liste der Status, in denen Einleitungs- und Schlusstext noch bearbeitbar sind:
/// Rechnungen nur als Entwurf, Angebote bis zur Annahme.
fn editable_statuses(table: &str) -> &'static str {
    if table == "offers" {
        "'draft', 'open'"
    } else {
        "'draft'"
    }
}

// --- Optionen ---------------------------------------------------------------------------

/// Lehnt das Entfernen von Optionen ab, die noch ein Datensatz nutzt.
pub(super) fn guard_option_removal(
    conn: &Connection,
    before: &CustomField,
    options: &[FieldOption],
) -> Result<()> {
    if !matches!(
        before.field_type,
        FieldType::Select | FieldType::MultiSelect
    ) || !existing_columns(conn, before.model.ext_table())?.contains(&before.column)
    {
        return Ok(());
    }
    let (table, col) = (before.model.ext_table(), &before.column);
    let sql = if before.field_type == FieldType::Select {
        format!("SELECT COUNT(*) FROM \"{table}\" WHERE \"{col}\" = ?1")
    } else {
        format!(
            "SELECT COUNT(*) FROM \"{table}\" t WHERE json_valid(t.\"{col}\") \
             AND EXISTS (SELECT 1 FROM json_each(t.\"{col}\") WHERE value = ?1)"
        )
    };
    for removed in before
        .options
        .iter()
        .filter(|o| !options.iter().any(|n| n.id == o.id))
    {
        let n: i64 = conn.query_row(&sql, [&removed.id], |r| r.get(0))?;
        if n > 0 {
            return Err(CoreError::invalid(
                "options",
                format!(
                    "Option „{}“ wird von {n} Datensätzen verwendet – blende sie stattdessen aus",
                    removed.label
                ),
            ));
        }
    }
    Ok(())
}

// --- Archivieren ------------------------------------------------------------------------

fn set_archived(tx: &Transaction, id: Uuid, archive: bool) -> Result<CustomField> {
    let before = field_now(tx, id)?;
    ensure_changeable(&before)?;
    match (archive, before.status) {
        (true, FieldStatus::Archived) => {
            return Err(CoreError::invalid(
                "status",
                "Das Feld ist bereits archiviert",
            ));
        }
        (false, FieldStatus::Active) => {
            return Err(CoreError::invalid(
                "status",
                "Nur archivierte Felder lassen sich wiederherstellen",
            ));
        }
        _ => {}
    }
    let t = ts(now());
    tx.execute(
        "UPDATE custom_fields SET archived_at = ?2, updated_at = ?3 WHERE id = ?1",
        params![id.to_string(), archive.then_some(t.clone()), t],
    )?;
    let after = field_now(tx, id)?;
    write_revision(
        tx,
        if archive {
            RevisionKind::FieldArchived
        } else {
            RevisionKind::FieldRestored
        },
        before.model,
        id,
        Some(serde_json::to_value(&before)?),
        Some(serde_json::to_value(&after)?),
        None,
    )?;
    Ok(after)
}

// --- Typänderung ------------------------------------------------------------------------

fn type_label(t: FieldType) -> &'static str {
    match t {
        FieldType::Text => "Text",
        FieldType::LongText => "Langer Text",
        FieldType::Number => "Zahl",
        FieldType::Amount => "Betrag",
        FieldType::Date => "Datum",
        FieldType::Boolean => "Ja/Nein",
        FieldType::Select => "Auswahl",
        FieldType::MultiSelect => "Mehrfachauswahl",
        FieldType::Email => "E-Mail",
        FieldType::Phone => "Telefon",
        FieldType::Url => "Link",
        FieldType::Link => "Verknüpfung",
        FieldType::Unsupported => "Unbekannt",
    }
}

fn is_textual(t: FieldType) -> bool {
    matches!(
        t,
        FieldType::Text
            | FieldType::LongText
            | FieldType::Email
            | FieldType::Phone
            | FieldType::Url
    )
}

fn compatible(from: FieldType, to: FieldType) -> bool {
    use FieldType::*;
    match from {
        f if is_textual(f) => is_textual(to) || matches!(to, Number | Amount | Select | Date),
        Number => matches!(to, Amount | Text),
        Amount => matches!(to, Number | Text),
        Select => matches!(to, Text | MultiSelect),
        Date | Boolean => to == Text,
        _ => false,
    }
}

fn check_type_change(f: &CustomField, to: FieldType) -> Result<()> {
    ensure_changeable(f)?;
    if f.field_type == to {
        return Err(CoreError::invalid(
            "fieldType",
            "Das Feld hat bereits diesen Typ",
        ));
    }
    if !compatible(f.field_type, to) {
        return Err(CoreError::invalid(
            "fieldType",
            format!(
                "„{}“ lässt sich nicht in „{}“ umwandeln",
                type_label(f.field_type),
                type_label(to)
            ),
        ));
    }
    Ok(())
}

struct Conversion {
    options: Vec<FieldOption>,
    /// Datensatz-ID (wie gespeichert) und neuer Wert; `None` = nicht umwandelbar.
    rows: Vec<(String, Option<Value>)>,
    failures: Vec<ConversionFailure>,
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    NaiveDate::parse_from_str(s, "%d.%m.%Y")
        .or_else(|_| NaiveDate::parse_from_str(s, "%Y-%m-%d"))
        .ok()
}

fn convert(
    from: &CustomField,
    value: &CustomValue,
    to: FieldType,
    options: &[FieldOption],
) -> Option<Value> {
    let text = |s: String| Some(Value::Text(s));
    match (value, to) {
        (CustomValue::Text(s), FieldType::Email) => {
            is_email(s.trim()).then(|| s.trim().into()).and_then(text)
        }
        (CustomValue::Text(s), FieldType::Url) => {
            is_url(s.trim()).then(|| s.trim().into()).and_then(text)
        }
        (CustomValue::Text(s), t) if is_textual(t) => text(s.clone()),
        (CustomValue::Text(s), FieldType::Number) => {
            parse_decimal_input(s).and_then(|d| text(d.normalize().to_string()))
        }
        (CustomValue::Text(s), FieldType::Amount) => {
            parse_decimal_input(s).and_then(|d| text(crate::money::round2(d).to_string()))
        }
        (CustomValue::Text(s), FieldType::Select) => options
            .iter()
            .find(|o| o.label == s.trim())
            .and_then(|o| text(o.id.clone())),
        (CustomValue::Text(s), FieldType::Date) => parse_date(s).and_then(|d| text(d.to_string())),
        (CustomValue::Number(d), FieldType::Number) => text(d.normalize().to_string()),
        (CustomValue::Number(d), FieldType::Amount) => text(crate::money::round2(*d).to_string()),
        (CustomValue::Number(d), FieldType::Text) if from.field_type == FieldType::Amount => {
            text(fmt_money(*d))
        }
        (CustomValue::Number(d), FieldType::Text) => text(fmt_decimal(*d)),
        (CustomValue::Option(id), FieldType::Text) => text(
            from.options
                .iter()
                .find(|o| &o.id == id)
                .map_or_else(|| id.clone(), |o| o.label.clone()),
        ),
        (CustomValue::Option(id), FieldType::MultiSelect) => {
            serde_json::to_string(&[id]).ok().and_then(text)
        }
        (CustomValue::Date(d), FieldType::Text) => text(fmt_date(*d)),
        (CustomValue::Bool(b), FieldType::Text) => text(if *b { "Ja" } else { "Nein" }.into()),
        _ => None,
    }
}

fn raw_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Integer(i) => i.to_string(),
        Value::Real(f) => f.to_string(),
        Value::Text(s) => s.clone(),
        Value::Blob(_) => "(Binärdaten)".into(),
    }
}

/// Wandelt alle gesetzten Werte probeweise um, ohne zu schreiben.
fn plan_conversion(conn: &Connection, field: &CustomField, to: FieldType) -> Result<Conversion> {
    let (table, id_col, col) = (
        field.model.ext_table(),
        field.model.id_column(),
        &field.column,
    );
    let mut stmt = conn.prepare(&format!(
        "SELECT \"{id_col}\", \"{col}\" FROM \"{table}\" WHERE \"{col}\" IS NOT NULL \
         ORDER BY \"{id_col}\""
    ))?;
    let stored = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Value>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let values: Vec<(String, Option<CustomValue>, String)> = stored
        .into_iter()
        .map(|(id, v)| {
            let raw = raw_text(&v);
            (id, from_stored(field, v), raw)
        })
        .collect();
    let options = match (field.field_type, to) {
        (_, FieldType::MultiSelect) => field.options.clone(),
        (_, FieldType::Select) => values
            .iter()
            .filter_map(|(_, v, _)| match v {
                Some(CustomValue::Text(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
                _ => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|label| FieldOption {
                id: Uuid::now_v7().simple().to_string(),
                label,
                hidden: false,
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut rows = Vec::with_capacity(values.len());
    let mut failures = Vec::new();
    for (id, value, raw) in values {
        let converted = value.as_ref().and_then(|v| convert(field, v, to, &options));
        if converted.is_none() {
            failures.push(ConversionFailure {
                record_id: Uuid::parse_str(&id).unwrap_or_default(),
                value: match value {
                    Some(CustomValue::Text(s)) => s,
                    _ => raw,
                },
            });
        }
        rows.push((id, converted));
    }
    Ok(Conversion {
        options,
        rows,
        failures,
    })
}

/// Eine Auswahl braucht mindestens eine sichtbare Option (wie beim Anlegen und Ändern).
fn check_options(plan: &Conversion, to: FieldType) -> Result<()> {
    if matches!(to, FieldType::Select | FieldType::MultiSelect)
        && !plan.options.iter().any(|o| !o.hidden)
    {
        return Err(CoreError::invalid(
            "fieldType",
            "Ohne vorhandene Werte entstehen keine Optionen – lege das Feld neu als Auswahl an",
        ));
    }
    Ok(())
}

// --- Zurücknehmen -----------------------------------------------------------------------

fn undoable_kind(kind: RevisionKind) -> bool {
    matches!(
        kind,
        RevisionKind::FieldCreated
            | RevisionKind::FieldRenamed
            | RevisionKind::FieldChanged
            | RevisionKind::FieldReordered
            | RevisionKind::FieldArchived
            | RevisionKind::FieldRestored
            | RevisionKind::OptionsChanged
    )
}

/// Vergleicht die Eigenschaften, die Revisionen ändern (ohne Position und Zeitstempel).
fn same_state(a: &CustomField, b: &CustomField) -> bool {
    a.column == b.column
        && a.key == b.key
        && a.label == b.label
        && a.field_type == b.field_type
        && a.required == b.required
        && a.options == b.options
        && a.link_model == b.link_model
        && a.show_on_documents == b.show_on_documents
        && a.status == b.status
        && a.applies_to == b.applies_to
}

/// Grund, warum eine Revision nicht zurückgenommen werden kann (`None` = möglich), für
/// `revs` in absteigender Reihenfolge. Eine Neuordnung betrifft alle Felder ihres Modells:
/// Sie ist nur zurücknehmbar ohne spätere Revision im Modell, und eine Feldrevision vor
/// einer späteren Neuordnung ist nicht mehr die jüngste ihres Felds.
pub(super) fn undo_blockers(
    conn: &Connection,
    revs: &[Revision],
) -> Result<Vec<Option<&'static str>>> {
    let mut current: HashMap<CustomModel, Vec<CustomField>> = HashMap::new();
    let mut touched_fields: HashSet<Uuid> = HashSet::new();
    let mut models_seen: HashSet<CustomModel> = HashSet::new();
    let mut reordered: HashSet<CustomModel> = HashSet::new();
    let mut out = Vec::with_capacity(revs.len());
    for rev in revs {
        let split = rev
            .before
            .as_ref()
            .is_some_and(|b| b.get("splitFrom").is_some());
        let reason = if !undoable_kind(rev.kind) {
            Some(NOT_UNDOABLE)
        } else if split {
            Some(SPLIT)
        } else if rev.kind == RevisionKind::FieldReordered {
            if models_seen.contains(&rev.model.storage()) {
                Some(NOT_LATEST)
            } else {
                let fields = fields_of(conn, &mut current, rev.model)?;
                let now: Vec<Uuid> = fields.iter().map(|f| f.id).collect();
                let after: Option<Vec<Uuid>> = rev
                    .after
                    .clone()
                    .and_then(|v| serde_json::from_value(v).ok());
                (after.as_ref() != Some(&now)).then_some(ORDER_CHANGED_SINCE)
            }
        } else if touched_fields.contains(&rev.field_id) || reordered.contains(&rev.model.storage())
        {
            Some(NOT_LATEST)
        } else {
            let fields = fields_of(conn, &mut current, rev.model)?;
            let after: Option<CustomField> = rev
                .after
                .clone()
                .and_then(|v| serde_json::from_value(v).ok());
            let same = match (after, fields.iter().find(|f| f.id == rev.field_id)) {
                (Some(a), Some(f)) => same_state(&a, f),
                _ => false,
            };
            (!same).then_some(FIELD_CHANGED_SINCE)
        };
        out.push(reason);
        // Firma, Kontakt und ihre gemeinsame Sicht teilen sich Felder: zusammen betrachtet.
        models_seen.insert(rev.model.storage());
        if rev.kind == RevisionKind::FieldReordered {
            reordered.insert(rev.model.storage());
        } else {
            touched_fields.insert(rev.field_id);
        }
    }
    Ok(out)
}

fn fields_of<'m>(
    conn: &Connection,
    cache: &'m mut HashMap<CustomModel, Vec<CustomField>>,
    model: CustomModel,
) -> Result<&'m Vec<CustomField>> {
    Ok(match cache.entry(model) {
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::hash_map::Entry::Vacant(e) => e.insert(load_fields(conn, model)?),
    })
}

fn revision_json<T: serde::de::DeserializeOwned>(v: &Option<serde_json::Value>) -> Result<T> {
    let v = v
        .clone()
        .ok_or_else(|| CoreError::Db("Revision ohne Vorzustand".into()))?;
    Ok(serde_json::from_value(v)?)
}

impl CustomFieldService<'_> {
    /// Blendet ein Feld aus Formularen, Listen, Filtern und Platzhaltern aus; die Daten bleiben.
    pub fn archive_field(&self, id: Uuid) -> Result<CustomField> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let field = set_archived(&tx, id, true)?;
        tx.commit()?;
        Ok(field)
    }

    pub fn restore_field(&self, id: Uuid) -> Result<CustomField> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let field = set_archived(&tx, id, false)?;
        tx.commit()?;
        Ok(field)
    }

    /// Wo das Feld noch verwendet wird: Werte, Vorgabetexte, Entwürfe und Listenansichten.
    pub fn usage(&self, id: Uuid) -> Result<FieldUsage> {
        let conn = self.core.conn();
        let field = field_now(&conn, id)?;
        let model = field.model;
        let records: u32 = if field.status == FieldStatus::Damaged {
            0
        } else {
            conn.query_row(
                &format!(
                    "SELECT COUNT(*) FROM \"{}\" WHERE \"{}\" IS NOT NULL",
                    model.ext_table(),
                    field.column
                ),
                [],
                |r| r.get(0),
            )?
        };
        let phs = field_placeholders(model, &field.key);
        let ph = phs[0].clone();
        // Zweiter Platzhalter (Ansprechpartner), sonst derselbe noch einmal.
        let ph2 = phs.get(1).cloned().unwrap_or_else(|| ph.clone());
        let mut settings = load_settings(&conn)?;
        let templates = settings_texts(&mut settings)
            .into_iter()
            .filter(|(_, doc, text)| {
                applies(model, *doc) && phs.iter().any(|p| text.contains(p.as_str()))
            })
            .map(|(label, _, _)| label.to_string())
            .collect();
        let mut drafts = Vec::new();
        for (table, doc, number_label, draft_label) in [
            ("invoices", DocText::Invoice, "Rechnung", "Rechnungsentwurf"),
            ("offers", DocText::Offer, "Angebot", "Angebotsentwurf"),
        ] {
            if !applies(model, doc) {
                continue;
            }
            let editable = editable_statuses(table);
            let mut stmt = conn.prepare(&format!(
                "SELECT d.number, COALESCE(NULLIF(c.company_name, ''), c.contact_name, '') \
                 FROM {table} d LEFT JOIN customers c ON c.id = d.customer_id \
                 WHERE d.status IN ({editable}) \
                 AND (instr(d.intro_text, ?1) > 0 OR instr(d.closing_text, ?1) > 0 \
                      OR instr(d.intro_text, ?2) > 0 OR instr(d.closing_text, ?2) > 0) \
                 ORDER BY d.created_at, d.id"
            ))?;
            let names = stmt
                .query_map([&ph, &ph2], |r| {
                    Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drafts.extend(names.into_iter().map(|(number, customer)| {
                match number.filter(|n| !n.is_empty()) {
                    Some(n) => format!("{number_label} {n}"),
                    None => format!("{draft_label} für {customer}"),
                }
            }));
        }
        // Standardansichten und gespeicherte Ansichten (Spalte oder Filter).
        let list_views: u32 = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM list_views
                     WHERE instr(columns, ?1) > 0 OR instr(columns, ?2) > 0)
                  + (SELECT COUNT(*) FROM saved_views
                     WHERE instr(columns, ?1) > 0 OR instr(filters, ?1) > 0)",
            params![field.id.to_string(), field.column],
            |r| r.get(0),
        )?;
        Ok(FieldUsage {
            records,
            templates,
            drafts,
            list_views,
        })
    }

    /// Sichert die Datenbank nach `<data_dir>/backups/vor-feldaenderung-<Zeitstempel>.sqlite3`
    /// und gibt den Dateinamen zurück. Darf nicht unter der Verbindungssperre laufen.
    fn backup_before_change(&self) -> Result<String> {
        let dir = self.core.data_dir().join("backups");
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let mut name = format!("vor-feldaenderung-{stamp}.sqlite3");
        let mut n = 2;
        while dir.join(&name).exists() {
            name = format!("vor-feldaenderung-{stamp}-{n}.sqlite3");
            n += 1;
        }
        self.core.backup_to(&dir.join(&name))?;
        Ok(name)
    }

    /// Löscht ein archiviertes Feld samt Spalte, nach einer Sicherung. Ein beschädigtes Feld
    /// (Spalte fehlt) lässt sich ebenfalls löschen: dann entfällt nur der Metadateneintrag und
    /// die Sicherung. Nicht zurücknehmbar.
    pub fn delete_field(&self, id: Uuid) -> Result<Revision> {
        let deletable = |f: &CustomField| match f.status {
            FieldStatus::Archived | FieldStatus::Damaged => Ok(()),
            _ => Err(CoreError::invalid(
                "status",
                "Nur archivierte oder beschädigte Felder lassen sich endgültig löschen",
            )),
        };
        let first = field_now(&self.core.conn(), id)?;
        deletable(&first)?;
        let backup = if first.status == FieldStatus::Archived {
            Some(self.backup_before_change()?)
        } else {
            None
        };
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let before = field_now(&tx, id)?;
        deletable(&before)?;
        // Spaltenname stammt ausschließlich aus `custom_fields.column`.
        if existing_columns(&tx, before.model.ext_table())?.contains(&before.column) {
            tx.execute_batch(&format!(
                "ALTER TABLE \"{}\" DROP COLUMN \"{}\"",
                before.model.ext_table(),
                before.column
            ))?;
        }
        tx.execute("DELETE FROM custom_fields WHERE id = ?1", [id.to_string()])?;
        let nr = write_revision(
            &tx,
            RevisionKind::FieldDeleted,
            before.model,
            id,
            Some(serde_json::to_value(&before)?),
            None,
            backup.as_deref(),
        )?;
        tx.commit()?;
        find_revision(&conn, nr)
    }

    /// Wie viele Werte es gibt und welche sich nicht in `to` umwandeln lassen.
    pub fn type_change_preview(&self, id: Uuid, to: FieldType) -> Result<TypeChangePreview> {
        let conn = self.core.conn();
        let field = field_now(&conn, id)?;
        check_type_change(&field, to)?;
        let plan = plan_conversion(&conn, &field, to)?;
        check_options(&plan, to)?;
        Ok(TypeChangePreview {
            total: plan.rows.len() as u32,
            failures: plan.failures,
        })
    }

    /// Ändert den Typ nach einer Sicherung: neue Spalte, Werte umwandeln (nicht umwandelbare
    /// werden leer), alte Spalte entfernen. Nicht zurücknehmbar.
    pub fn change_type(&self, id: Uuid, to: FieldType) -> Result<CustomField> {
        {
            let conn = self.core.conn();
            let field = field_now(&conn, id)?;
            check_type_change(&field, to)?;
            check_options(&plan_conversion(&conn, &field, to)?, to)?;
        }
        let backup = self.backup_before_change()?;
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let before = field_now(&tx, id)?;
        check_type_change(&before, to)?;
        let plan = plan_conversion(&tx, &before, to)?;
        check_options(&plan, to)?;
        let (table, id_col) = (before.model.ext_table(), before.model.id_column());
        let column = format!("f_{}", Uuid::now_v7().simple());
        // Spaltennamen und -typ stammen aus fester Erzeugung, nie aus Nutzereingaben.
        tx.execute_batch(&format!(
            "ALTER TABLE \"{table}\" ADD COLUMN \"{column}\" {}",
            to.sql_type()
        ))?;
        {
            let mut update = tx.prepare(&format!(
                "UPDATE \"{table}\" SET \"{column}\" = ?2 WHERE \"{id_col}\" = ?1"
            ))?;
            for (record, value) in &plan.rows {
                if let Some(v) = value {
                    update.execute(params![record, v])?;
                }
            }
        }
        tx.execute_batch(&format!(
            "ALTER TABLE \"{table}\" DROP COLUMN \"{}\"",
            before.column
        ))?;
        tx.execute(
            "UPDATE custom_fields SET column_name = ?2, field_type = ?3, options = ?4, \
             updated_at = ?5 WHERE id = ?1",
            params![
                id.to_string(),
                column,
                to.as_db(),
                serde_json::to_string(&plan.options)?,
                ts(now())
            ],
        )?;
        let after = field_now(&tx, id)?;
        write_revision(
            &tx,
            RevisionKind::FieldTypeChanged,
            before.model,
            id,
            Some(serde_json::to_value(&before)?),
            Some(serde_json::to_value(&after)?),
            Some(&backup),
        )?;
        tx.commit()?;
        Ok(after)
    }

    /// Nimmt die Revision `nr` zurück und schreibt dafür eine neue Revision. Geht nur für die
    /// jüngste Revision eines Felds und nur, wenn das Feld noch im Zustand danach ist.
    pub fn undo(&self, nr: u32) -> Result<Revision> {
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let revs = load_revisions(&tx)?;
        let idx = revs
            .iter()
            .position(|r| r.nr == nr)
            .ok_or(CoreError::NotFound)?;
        if let Some(reason) = undo_blockers(&tx, &revs)?[idx] {
            return Err(CoreError::invalid("nr", reason));
        }
        if !revs[idx].undoable {
            return Err(CoreError::invalid("nr", NEWER_VERSION));
        }
        let rev = &revs[idx];
        match rev.kind {
            RevisionKind::FieldCreated | RevisionKind::FieldRestored => {
                set_archived(&tx, rev.field_id, true)?;
            }
            RevisionKind::FieldArchived => {
                set_archived(&tx, rev.field_id, false)?;
            }
            RevisionKind::FieldRenamed
            | RevisionKind::FieldChanged
            | RevisionKind::OptionsChanged => {
                let before: CustomField = revision_json(&rev.before)?;
                update_field_in(
                    &tx,
                    rev.field_id,
                    FieldPatch {
                        label: before.label,
                        key: before.key,
                        required: before.required,
                        options: before.options,
                        show_on_documents: before.show_on_documents,
                        applies_to: None,
                    },
                )?;
            }
            RevisionKind::FieldReordered => {
                let before: Vec<Uuid> = revision_json(&rev.before)?;
                reorder_in(&tx, rev.model, &before)?;
            }
            RevisionKind::FieldDeleted | RevisionKind::FieldTypeChanged => {
                return Err(CoreError::invalid("nr", NOT_UNDOABLE));
            }
        }
        let new_nr: u32 = tx.query_row("SELECT MAX(nr) FROM custom_schema_revisions", [], |r| {
            r.get(0)
        })?;
        if new_nr == revs[0].nr {
            return Err(CoreError::Db("Zurücknehmen hat nichts geändert".into()));
        }
        tx.commit()?;
        find_revision(&conn, new_nr)
    }
}

fn find_revision(conn: &Connection, nr: u32) -> Result<Revision> {
    load_revisions(conn)?
        .into_iter()
        .find(|r| r.nr == nr)
        .ok_or(CoreError::NotFound)
}
