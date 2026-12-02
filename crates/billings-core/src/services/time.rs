use super::Core;
use super::project::load_project;
use crate::error::{CoreError, Result};
use crate::model::project::{Project, ProjectStatus};
use crate::model::time::{RunningTimer, TimeEntry, TimeEntryInput};
use crate::model::{now, parse_ts, parse_uuid, ts};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::str::FromStr;
use uuid::Uuid;

pub struct TimeService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "t.id, t.project_id, t.date, t.minutes, t.note, t.user, t.running_since, t.invoice_id, \
    i.number, t.article_id, a.title, t.billable, t.created_at, t.updated_at";

const FROM: &str = "FROM time_entries t LEFT JOIN invoices i ON i.id = t.invoice_id \
    LEFT JOIN articles a ON a.id = t.article_id";

fn conv<E: std::error::Error + Send + Sync + 'static>(e: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn opt_uuid(r: &Row, i: usize) -> rusqlite::Result<Option<Uuid>> {
    r.get::<_, Option<String>>(i)?
        .map(|s| parse_uuid(&s))
        .transpose()
}

fn from_row(r: &Row) -> rusqlite::Result<TimeEntry> {
    Ok(TimeEntry {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        project_id: parse_uuid(&r.get::<_, String>(1)?)?,
        date: NaiveDate::from_str(&r.get::<_, String>(2)?).map_err(conv)?,
        minutes: r.get(3)?,
        note: r.get(4)?,
        user: r.get(5)?,
        running_since: r
            .get::<_, Option<String>>(6)?
            .map(|s| parse_ts(&s))
            .transpose()?,
        invoice_id: opt_uuid(r, 7)?,
        invoice_number: r.get(8)?,
        article_id: opt_uuid(r, 9)?,
        service_title: r.get(10)?,
        billable: r.get(11)?,
        created_at: parse_ts(&r.get::<_, String>(12)?)?,
        updated_at: parse_ts(&r.get::<_, String>(13)?)?,
    })
}

pub(crate) fn load_entry(conn: &Connection, id: Uuid) -> Result<TimeEntry> {
    Ok(conn.query_row(
        &format!("SELECT {COLUMNS} {FROM} WHERE t.id = ?1"),
        [id.to_string()],
        from_row,
    )?)
}

fn require_active(p: &Project) -> Result<()> {
    if p.status == ProjectStatus::Closed {
        Err(CoreError::invalid("projectId", "Projekt ist abgeschlossen"))
    } else {
        Ok(())
    }
}

/// Leistung des Eintrags: muss zum Projekt gehören; ohne Angabe die Standard-Leistung.
fn resolve_service(p: &Project, article_id: Option<Uuid>) -> Result<Option<Uuid>> {
    match article_id {
        None => Ok(p.rates.first().map(|r| r.article_id)),
        Some(a) if p.rates.iter().any(|r| r.article_id == a) => Ok(Some(a)),
        Some(_) => Err(CoreError::invalid(
            "articleId",
            "Leistung gehört nicht zum Projekt",
        )),
    }
}

fn validate(conn: &Connection, input: &TimeEntryInput) -> Result<(Project, Option<Uuid>)> {
    let p = load_project(conn, input.project_id)?;
    require_active(&p)?;
    if !(1..=1440).contains(&input.minutes) {
        return Err(CoreError::invalid(
            "minutes",
            "Dauer zwischen 1 Minute und 24 Stunden",
        ));
    }
    let article = resolve_service(&p, input.article_id)?;
    Ok((p, article))
}

fn require_editable(e: &TimeEntry) -> Result<()> {
    if e.invoice_id.is_some() {
        return Err(CoreError::invalid(
            "id",
            "Zeit ist abgerechnet – erst die Position aus der Rechnung entfernen",
        ));
    }
    if e.running_since.is_some() {
        return Err(CoreError::invalid("id", "Timer läuft noch – erst stoppen"));
    }
    Ok(())
}

fn running_id(conn: &Connection) -> Result<Option<Uuid>> {
    conn.query_row(
        "SELECT id FROM time_entries WHERE running_since IS NOT NULL LIMIT 1",
        [],
        |r| r.get::<_, String>(0),
    )
    .optional()?
    .map(|s| parse_uuid(&s).map_err(CoreError::from))
    .transpose()
}

fn stop_running(conn: &Connection, at: DateTime<Utc>) -> Result<Option<Uuid>> {
    let Some(id) = running_id(conn)? else {
        return Ok(None);
    };
    let e = load_entry(conn, id)?;
    let since = e.running_since.unwrap_or(at);
    let seconds = (at - since).num_seconds().max(0);
    let minutes = ((seconds + 30) / 60).clamp(1, 1440) as u32;
    conn.execute(
        "UPDATE time_entries SET minutes = ?2, running_since = NULL, updated_at = ?3 WHERE id = ?1",
        params![id.to_string(), minutes, ts(now())],
    )?;
    Ok(Some(id))
}

impl TimeService<'_> {
    pub fn list(&self, project_id: Uuid) -> Result<Vec<TimeEntry>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} {FROM} WHERE t.project_id = ?1 ORDER BY t.date DESC, t.created_at DESC"
        ))?;
        let entries = stmt
            .query_map([project_id.to_string()], from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(entries)
    }

    pub fn create(&self, input: TimeEntryInput) -> Result<TimeEntry> {
        let conn = self.core.conn();
        let (p, article) = validate(&conn, &input)?;
        let id = Uuid::now_v7();
        conn.execute(
            "INSERT INTO time_entries (id, project_id, date, minutes, note, article_id, billable, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                id.to_string(),
                p.id.to_string(),
                input.date.to_string(),
                input.minutes,
                input.note.trim(),
                article.map(|a| a.to_string()),
                input.billable && p.billable,
                ts(now())
            ],
        )?;
        load_entry(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: TimeEntryInput) -> Result<TimeEntry> {
        let conn = self.core.conn();
        let current = load_entry(&conn, id)?;
        require_editable(&current)?;
        let (p, article) = validate(&conn, &input)?;
        conn.execute(
            "UPDATE time_entries SET project_id = ?2, date = ?3, minutes = ?4, note = ?5, article_id = ?6,
             billable = ?7, updated_at = ?8 WHERE id = ?1",
            params![
                id.to_string(),
                p.id.to_string(),
                input.date.to_string(),
                input.minutes,
                input.note.trim(),
                article.map(|a| a.to_string()),
                input.billable && p.billable,
                ts(now())
            ],
        )?;
        load_entry(&conn, id)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        require_editable(&load_entry(&conn, id)?)?;
        conn.execute("DELETE FROM time_entries WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }

    /// Startet einen Timer; ein laufender Timer (auch in einem anderen Projekt) wird vorher gestoppt.
    pub fn start(&self, project_id: Uuid, at: DateTime<Utc>) -> Result<TimeEntry> {
        let mut conn = self.core.conn();
        let p = load_project(&conn, project_id)?;
        require_active(&p)?;
        let tx = conn.transaction()?;
        stop_running(&tx, at)?;
        let id = Uuid::now_v7();
        tx.execute(
            "INSERT INTO time_entries (id, project_id, date, minutes, running_since, article_id, billable, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7, ?7)",
            params![
                id.to_string(),
                p.id.to_string(),
                at.with_timezone(&chrono::Local).date_naive().to_string(),
                ts(at),
                p.rates.first().map(|r| r.article_id.to_string()),
                p.billable,
                ts(now())
            ],
        )?;
        tx.commit()?;
        load_entry(&conn, id)
    }

    pub fn stop(&self, at: DateTime<Utc>) -> Result<Option<TimeEntry>> {
        let conn = self.core.conn();
        match stop_running(&conn, at)? {
            Some(id) => Ok(Some(load_entry(&conn, id)?)),
            None => Ok(None),
        }
    }

    pub fn running(&self) -> Result<Option<RunningTimer>> {
        let conn = self.core.conn();
        let Some(id) = running_id(&conn)? else {
            return Ok(None);
        };
        let entry = load_entry(&conn, id)?;
        let p = load_project(&conn, entry.project_id)?;
        Ok(Some(RunningTimer {
            entry,
            project_name: p.name,
            project_color: p.color,
        }))
    }
}
