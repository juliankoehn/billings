//! Migration 014, Rust-Teil: Notizen werden erledigte Aktivitäten vom Typ „Notiz“.
//!
//! Läuft in derselben Transaktion wie `014_activities.sql`. Jede Notiz behält ihre ID; Betreff
//! ist der Titel (leer → erste Textzeile, höchstens 80 Zeichen, sonst „Notiz“), Fälligkeit und
//! Erledigt-Zeitpunkt kommen aus `noted_at` (Fälligkeit in lokaler Zeit). Eigene Felder,
//! Revisionen, Listen- und gespeicherte Ansichten wechseln von `note`/`notes` auf
//! `activity`/`activities`; das Änderungsprotokoll bleibt unberührt.

use crate::error::Result;
use crate::model::{now, parse_ts, ts};
use chrono::Local;
use rusqlite::{Transaction, params};
use uuid::Uuid;

/// Vorgabetypen: Schlüssel, Name, Symbol, Farbe.
pub(crate) const DEFAULT_TYPES: [(&str, &str, &str, &str); 6] = [
    ("call", "Anruf", "phone", "blue"),
    ("meeting", "Termin", "calendar", "purple"),
    ("task", "Aufgabe", "check-square", "green"),
    ("email", "E-Mail", "mail", "teal"),
    ("deadline", "Frist", "flag", "red"),
    ("note", "Notiz", "sticky-note", "yellow"),
];

const SUBJECT_MAX: usize = 80;

pub(crate) fn run(tx: &Transaction) -> Result<()> {
    let notes: i64 = tx.query_row(
        "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL",
        [],
        |r| r.get(0),
    )?;
    let t = ts(now());
    let mut note_type = String::new();
    for (i, (key, name, icon, color)) in DEFAULT_TYPES.iter().enumerate() {
        let id = Uuid::now_v7().to_string();
        let archived = (*key == "note" && notes == 0).then_some(t.as_str());
        tx.execute(
            "INSERT INTO activity_types (id, name, icon, color, position, archived_at, system_key,
               created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![id, name, icon, color, i as i64 + 1, archived, key, t],
        )?;
        if *key == "note" {
            note_type = id;
        }
    }
    copy_notes(tx, &note_type)?;
    tx.execute_batch(
        "INSERT INTO activity_links (activity_id, entity, entity_id)
           SELECT note_id, entity, entity_id FROM note_links;",
    )?;
    move_custom_values(tx)?;
    tx.execute_batch(
        r#"
        UPDATE custom_fields SET model = 'activity' WHERE model = 'note';
        UPDATE custom_fields SET link_model = 'activity' WHERE link_model = 'note';
        UPDATE custom_schema_revisions SET model = 'activity' WHERE model = 'note';
        UPDATE custom_schema_revisions SET
          before = replace(replace(before, '"model":"note"', '"model":"activity"'),
                           '"linkModel":"note"', '"linkModel":"activity"'),
          after = replace(replace(after, '"model":"note"', '"model":"activity"'),
                          '"linkModel":"note"', '"linkModel":"activity"');
        UPDATE list_views SET list = 'activities' WHERE list = 'notes';
        UPDATE saved_views SET list = 'activities' WHERE list = 'notes';
        DROP TABLE notes_x;
        DROP TABLE note_links;
        DROP TABLE notes;
        "#,
    )?;
    Ok(())
}

/// Betreff einer Notiz: Titel, sonst erste nicht leere Textzeile (gekürzt), sonst „Notiz“.
fn subject(title: &str, body: &str) -> String {
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let line = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let short: String = line.chars().take(SUBJECT_MAX).collect();
    let short = short.trim_end();
    if short.is_empty() {
        "Notiz".into()
    } else {
        short.to_string()
    }
}

fn copy_notes(tx: &Transaction, note_type: &str) -> Result<()> {
    type Row = (
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
    );
    let rows: Vec<Row> = {
        let mut stmt = tx.prepare(
            "SELECT id, title, body, noted_at, created_at, updated_at, deleted_at
             FROM notes ORDER BY rowid",
        )?;
        stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    for (id, title, body, noted_at, created_at, updated_at, deleted_at) in rows {
        let local = parse_ts(&noted_at)?.with_timezone(&Local).naive_local();
        tx.execute(
            "INSERT INTO activities (id, type_id, subject, description, due_date, due_time,
               done_at, created_at, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                note_type,
                subject(&title, &body),
                body,
                local.date().to_string(),
                local.format("%H:%M").to_string(),
                noted_at,
                created_at,
                updated_at,
                deleted_at
            ],
        )?;
    }
    Ok(())
}

/// `notes_x` → `activities_x`: gleiche Spalten (Name und Typ), gleiche Werte. Die Tabelle wird
/// neu angelegt statt umbenannt, damit ihr Fremdschlüssel auf `activities` zeigt.
fn move_custom_values(tx: &Transaction) -> Result<()> {
    let columns: Vec<(String, String)> = {
        let mut stmt = tx.prepare("PRAGMA table_info(\"notes_x\")")?;
        stmt.query_map([], |r| Ok((r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut names = Vec::new();
    for (name, ty) in columns.into_iter().filter(|(n, _)| n != "note_id") {
        // Spaltennamen nur im selbst erzeugten Format in SQL einsetzen.
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || !ty.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
        {
            continue;
        }
        tx.execute_batch(&format!(
            "ALTER TABLE activities_x ADD COLUMN \"{name}\" {ty}"
        ))?;
        names.push(format!("\"{name}\""));
    }
    let list: String = names.iter().map(|n| format!(", {n}")).collect();
    tx.execute_batch(&format!(
        "INSERT INTO activities_x (activity_id{list}) SELECT note_id{list} FROM notes_x"
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::subject;

    #[test]
    fn subject_rule() {
        assert_eq!(subject(" Titel ", "Text"), "Titel");
        assert_eq!(subject("", "\n  erste  \nzweite"), "erste");
        assert_eq!(subject("", " \n "), "Notiz");
        assert_eq!(subject("", &"x".repeat(81)), "x".repeat(80));
    }
}
