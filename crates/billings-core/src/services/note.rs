//! Notizen an Firmen, Kontakten und Projekten.

use super::Core;
use super::custom_fields::{read_values, write_values};
use super::system_fields::missing;
use crate::db::fold_case;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::CustomModel;
use crate::model::note::{Note, NoteEntity, NoteFilter, NoteInput, NoteLink};
use crate::model::{now, parse_ts, parse_uuid, ts};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use uuid::Uuid;

pub struct NoteService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "id, title, body, noted_at, created_at, updated_at";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        title: r.get(1)?,
        body: r.get(2)?,
        noted_at: parse_ts(&r.get::<_, String>(3)?)?,
        links: Vec::new(),
        custom: Default::default(),
        created_at: parse_ts(&r.get::<_, String>(4)?)?,
        updated_at: parse_ts(&r.get::<_, String>(5)?)?,
    })
}

/// Verknüpfungen je Notiz in fester Reihenfolge (Art, dann ID); `only` beschränkt auf eine.
pub(crate) fn note_links(
    conn: &Connection,
    only: Option<Uuid>,
) -> Result<HashMap<Uuid, Vec<NoteLink>>> {
    let mut sql = String::from("SELECT note_id, entity, entity_id FROM note_links");
    if only.is_some() {
        sql.push_str(" WHERE note_id = ?1");
    }
    sql.push_str(" ORDER BY note_id, entity, entity_id");
    let mut stmt = conn.prepare(&sql)?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<(Uuid, NoteLink)> {
        Ok((
            parse_uuid(&r.get::<_, String>(0)?)?,
            NoteLink {
                entity: NoteEntity::from_db(&r.get::<_, String>(1)?),
                entity_id: parse_uuid(&r.get::<_, String>(2)?)?,
            },
        ))
    };
    let rows: Vec<(Uuid, NoteLink)> = match only {
        Some(id) => stmt
            .query_map([id.to_string()], map_row)?
            .collect::<rusqlite::Result<_>>()?,
        None => stmt
            .query_map([], map_row)?
            .collect::<rusqlite::Result<_>>()?,
    };
    let mut out: HashMap<Uuid, Vec<NoteLink>> = HashMap::new();
    for (id, link) in rows {
        out.entry(id).or_default().push(link);
    }
    Ok(out)
}

/// Nicht gelöschte Notiz samt Verknüpfungen und eigenen Werten.
pub(crate) fn load_note(conn: &Connection, id: Uuid) -> Result<Note> {
    let mut note = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM notes WHERE id = ?1 AND deleted_at IS NULL"),
            [id.to_string()],
            from_row,
        )
        .optional()?
        .ok_or(CoreError::NotFound)?;
    note.links = note_links(conn, Some(id))?.remove(&id).unwrap_or_default();
    note.custom = read_values(conn, CustomModel::Note, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    Ok(note)
}

fn target_live(conn: &Connection, link: &NoteLink) -> Result<bool> {
    let sql = match link.entity {
        NoteEntity::Customer => {
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?1 AND deleted_at IS NULL)"
        }
        NoteEntity::Project => "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
    };
    Ok(conn.query_row(sql, [link.entity_id.to_string()], |r| r.get(0))?)
}

/// Prüft Eingabe und Verknüpfungen und gibt die bereinigten Verknüpfungen zurück. Neue Ziele
/// müssen existieren und dürfen nicht gelöscht sein; bereits gespeicherte bleiben erlaubt, auch
/// wenn das Ziel inzwischen gelöscht ist.
fn validate(conn: &Connection, input: &NoteInput, current: &[NoteLink]) -> Result<Vec<NoteLink>> {
    let mut issues = missing(CustomModel::Note, |k| input.is_blank(k));
    if input.title.trim().is_empty() && input.body.trim().is_empty() {
        issues.push(ValidationIssue::new("title", "Titel oder Text fehlt"));
    }
    let mut links: Vec<NoteLink> = Vec::new();
    for link in &input.links {
        if links.contains(link) {
            continue;
        }
        if !current.contains(link) && !target_live(conn, link)? {
            issues.push(ValidationIssue::new(
                "links",
                match link.entity {
                    NoteEntity::Customer => "Firma oder Kontakt nicht gefunden",
                    NoteEntity::Project => "Projekt nicht gefunden",
                },
            ));
            continue;
        }
        links.push(*link);
    }
    if issues.is_empty() {
        Ok(links)
    } else {
        Err(CoreError::Validation(issues))
    }
}

fn write_links(conn: &Connection, id: Uuid, links: &[NoteLink]) -> Result<()> {
    conn.execute(
        "DELETE FROM note_links WHERE note_id = ?1",
        [id.to_string()],
    )?;
    for l in links {
        conn.execute(
            "INSERT INTO note_links (note_id, entity, entity_id) VALUES (?1, ?2, ?3)",
            params![id.to_string(), l.entity.as_db(), l.entity_id.to_string()],
        )?;
    }
    Ok(())
}

impl NoteService<'_> {
    /// Nicht gelöschte Notizen, neueste zuerst (nach `noted_at`).
    pub fn list(&self, filter: NoteFilter) -> Result<Vec<Note>> {
        let conn = self.core.conn();
        let mut sql = format!("SELECT {COLUMNS} FROM notes n WHERE deleted_at IS NULL");
        let mut args: Vec<String> = Vec::new();
        if let Some(link) = filter.entity {
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM note_links l WHERE l.note_id = n.id \
                 AND l.entity = ? AND l.entity_id = ?)",
            );
            args.push(link.entity.as_db().into());
            args.push(link.entity_id.to_string());
        }
        if let Some(q) = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
        {
            let escaped = fold_case(q)
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            sql.push_str(
                " AND (fold_case(title) LIKE ? ESCAPE '\\' OR fold_case(body) LIKE ? ESCAPE '\\')",
            );
            let pattern = format!("%{escaped}%");
            args.push(pattern.clone());
            args.push(pattern);
        }
        sql.push_str(" ORDER BY noted_at DESC, id DESC");
        let mut stmt = conn.prepare(&sql)?;
        let mut notes: Vec<Note> = stmt
            .query_map(rusqlite::params_from_iter(args), from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut links = note_links(&conn, None)?;
        let mut values = read_values(&conn, CustomModel::Note, None)?;
        for n in &mut notes {
            n.links = links.remove(&n.id).unwrap_or_default();
            n.custom = values.remove(&n.id).unwrap_or_default();
        }
        Ok(notes)
    }

    pub fn get(&self, id: Uuid) -> Result<Note> {
        load_note(&self.core.conn(), id)
    }

    pub fn create(&self, input: NoteInput) -> Result<Note> {
        let conn = self.core.conn();
        let links = validate(&conn, &input, &[])?;
        let id = Uuid::now_v7();
        let t = now();
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            &format!("INSERT INTO notes ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?5)"),
            params![
                id.to_string(),
                input.title.trim(),
                input.body,
                ts(input.noted_at.unwrap_or(t)),
                ts(t)
            ],
        )?;
        write_links(&tx, id, &links)?;
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Note, id, values, true)?;
        }
        tx.commit()?;
        load_note(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: NoteInput) -> Result<Note> {
        let conn = self.core.conn();
        let current = load_note(&conn, id)?;
        let links = validate(&conn, &input, &current.links)?;
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE notes SET title = ?2, body = ?3, noted_at = ?4, updated_at = ?5 WHERE id = ?1",
            params![
                id.to_string(),
                input.title.trim(),
                input.body,
                ts(input.noted_at.unwrap_or(current.noted_at)),
                ts(now())
            ],
        )?;
        write_links(&tx, id, &links)?;
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Note, id, values, true)?;
        }
        tx.commit()?;
        load_note(&conn, id)
    }

    /// Löscht weich; Verknüpfungen und Werte bleiben gespeichert, die Notiz erscheint nirgends.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_note(&conn, id)?;
        let t = ts(now());
        conn.execute(
            "UPDATE notes SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), t],
        )?;
        Ok(())
    }
}
