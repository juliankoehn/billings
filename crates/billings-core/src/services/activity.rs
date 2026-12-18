//! Aktivitäten an Firmen, Kontakten und Projekten sowie ihre Typen.
//!
//! „Jetzt“ übergibt der Aufrufer als lokale Wanduhrzeit (`NaiveDateTime`); Fälligkeiten ohne
//! Uhrzeit gelten ab 09:00 als fällig.

use super::Core;
use super::custom_fields::{read_values, write_values};
use super::system_fields::missing;
use crate::db::fold_case;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::activity::{
    Activity, ActivityBucket, ActivityCounts, ActivityEntity, ActivityFilter, ActivityInput,
    ActivityLink, ActivityType, ActivityTypeInput, parse_time,
};
use crate::model::crm::CrmColor;
use crate::model::custom::CustomModel;
use crate::model::{now, parse_ts, parse_uuid, ts};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

pub struct ActivityService<'a> {
    pub(crate) core: &'a Core,
}

pub struct ActivityTypeService<'a> {
    pub(crate) core: &'a Core,
}

// --- Typen ---------------------------------------------------------------------------------

const TYPE_COLUMNS: &str = "id, name, icon, color, position, archived_at, system_key";

fn type_from_row(r: &rusqlite::Row) -> rusqlite::Result<ActivityType> {
    Ok(ActivityType {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        name: r.get(1)?,
        icon: r.get(2)?,
        color: CrmColor::from_db(&r.get::<_, String>(3)?),
        position: r.get(4)?,
        archived: r.get::<_, Option<String>>(5)?.is_some(),
        system_key: r.get(6)?,
    })
}

fn list_types(conn: &Connection) -> Result<Vec<ActivityType>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TYPE_COLUMNS} FROM activity_types ORDER BY position, created_at"
    ))?;
    let rows = stmt
        .query_map([], type_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn find_type(conn: &Connection, id: Uuid) -> Result<Option<ActivityType>> {
    Ok(conn
        .query_row(
            &format!("SELECT {TYPE_COLUMNS} FROM activity_types WHERE id = ?1"),
            [id.to_string()],
            type_from_row,
        )
        .optional()?)
}

fn load_type(conn: &Connection, id: Uuid) -> Result<ActivityType> {
    find_type(conn, id)?.ok_or(CoreError::NotFound)
}

/// Bereinigte Eingabe eines Typs: Name und Symbol nicht leer, Name eindeutig (ohne Groß-/
/// Kleinschreibung).
fn clean_type(
    conn: &Connection,
    input: ActivityTypeInput,
    except: Option<Uuid>,
) -> Result<ActivityTypeInput> {
    let name = input.name.trim().to_string();
    let icon = input.icon.trim().to_string();
    let mut issues = Vec::new();
    if name.is_empty() {
        issues.push(ValidationIssue::new("name", "Name fehlt"));
    } else if list_types(conn)?
        .iter()
        .any(|t| Some(t.id) != except && fold_case(&t.name) == fold_case(&name))
    {
        issues.push(ValidationIssue::new("name", "Diesen Typ gibt es schon"));
    }
    if icon.is_empty() {
        issues.push(ValidationIssue::new("icon", "Symbol fehlt"));
    }
    if issues.is_empty() {
        Ok(ActivityTypeInput {
            name,
            icon,
            color: input.color,
        })
    } else {
        Err(CoreError::Validation(issues))
    }
}

impl ActivityTypeService<'_> {
    /// Alle Typen (auch archivierte) in ihrer Reihenfolge.
    pub fn list(&self) -> Result<Vec<ActivityType>> {
        list_types(&self.core.conn())
    }

    pub fn create(&self, input: ActivityTypeInput) -> Result<ActivityType> {
        let conn = self.core.conn();
        let input = clean_type(&conn, input, None)?;
        let id = Uuid::now_v7();
        let position: u32 = conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM activity_types",
            [],
            |r| r.get(0),
        )?;
        conn.execute(
            "INSERT INTO activity_types (id, name, icon, color, position, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                id.to_string(),
                input.name,
                input.icon,
                input.color.as_db(),
                position,
                ts(now())
            ],
        )?;
        load_type(&conn, id)
    }

    /// Ändert Name, Symbol und Farbe.
    pub fn update(&self, id: Uuid, input: ActivityTypeInput) -> Result<ActivityType> {
        let conn = self.core.conn();
        load_type(&conn, id)?;
        let input = clean_type(&conn, input, Some(id))?;
        conn.execute(
            "UPDATE activity_types SET name = ?2, icon = ?3, color = ?4, updated_at = ?5
             WHERE id = ?1",
            params![
                id.to_string(),
                input.name,
                input.icon,
                input.color.as_db(),
                ts(now())
            ],
        )?;
        load_type(&conn, id)
    }

    /// Setzt die Reihenfolge; `ids` muss genau alle Typen enthalten.
    pub fn reorder(&self, ids: Vec<Uuid>) -> Result<()> {
        let conn = self.core.conn();
        let current: BTreeSet<Uuid> = list_types(&conn)?.into_iter().map(|t| t.id).collect();
        let given: BTreeSet<Uuid> = ids.iter().copied().collect();
        if given.len() != ids.len() || given != current {
            return Err(CoreError::invalid(
                "ids",
                "Die Reihenfolge muss alle Typen genau einmal enthalten",
            ));
        }
        let tx = conn.unchecked_transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE activity_types SET position = ?2 WHERE id = ?1",
                params![id.to_string(), (i + 1) as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Archiviert: an bestehenden Aktivitäten weiter sichtbar, aber nicht mehr wählbar.
    /// Mindestens ein Typ bleibt wählbar.
    pub fn archive(&self, id: Uuid) -> Result<ActivityType> {
        let conn = self.core.conn();
        let ty = load_type(&conn, id)?;
        if ty.archived {
            return Ok(ty);
        }
        let others = list_types(&conn)?.iter().any(|t| t.id != id && !t.archived);
        if !others {
            return Err(CoreError::invalid(
                "id",
                "Mindestens ein Typ muss wählbar bleiben",
            ));
        }
        conn.execute(
            "UPDATE activity_types SET archived_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        load_type(&conn, id)
    }

    pub fn restore(&self, id: Uuid) -> Result<ActivityType> {
        let conn = self.core.conn();
        load_type(&conn, id)?;
        conn.execute(
            "UPDATE activity_types SET archived_at = NULL, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        load_type(&conn, id)
    }

    /// Löscht einen Typ, den keine Aktivität (auch keine gelöschte) verwendet.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        let ty = load_type(&conn, id)?;
        let used: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM activities WHERE type_id = ?1)",
            [id.to_string()],
            |r| r.get(0),
        )?;
        if used {
            return Err(CoreError::invalid(
                "id",
                "Typ wird verwendet – archivieren statt löschen",
            ));
        }
        if !ty.archived && !list_types(&conn)?.iter().any(|t| t.id != id && !t.archived) {
            return Err(CoreError::invalid(
                "id",
                "Mindestens ein Typ muss wählbar bleiben",
            ));
        }
        conn.execute("DELETE FROM activity_types WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }
}

// --- Aktivitäten ------------------------------------------------------------------------------

const COLUMNS: &str = "id, type_id, subject, description, due_date, due_time, duration_minutes, \
    done_at, remind_offset_minutes, reminded_at, created_at, updated_at";

fn conv(e: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn opt_ts(s: Option<String>) -> rusqlite::Result<Option<chrono::DateTime<chrono::Utc>>> {
    s.map(|s| parse_ts(&s)).transpose()
}

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Activity> {
    Ok(Activity {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        type_id: parse_uuid(&r.get::<_, String>(1)?)?,
        subject: r.get(2)?,
        description: r.get(3)?,
        due_date: NaiveDate::parse_from_str(&r.get::<_, String>(4)?, "%Y-%m-%d").map_err(conv)?,
        due_time: r.get(5)?,
        duration_minutes: r.get(6)?,
        done_at: opt_ts(r.get(7)?)?,
        remind_offset_minutes: r.get(8)?,
        reminded_at: opt_ts(r.get(9)?)?,
        links: Vec::new(),
        custom: Default::default(),
        created_at: parse_ts(&r.get::<_, String>(10)?)?,
        updated_at: parse_ts(&r.get::<_, String>(11)?)?,
    })
}

/// Verknüpfungen je Aktivität in fester Reihenfolge (Art, dann ID); `only` beschränkt auf eine.
fn activity_links(
    conn: &Connection,
    only: Option<Uuid>,
) -> Result<HashMap<Uuid, Vec<ActivityLink>>> {
    let mut sql = String::from("SELECT activity_id, entity, entity_id FROM activity_links");
    if only.is_some() {
        sql.push_str(" WHERE activity_id = ?1");
    }
    sql.push_str(" ORDER BY activity_id, entity, entity_id");
    let mut stmt = conn.prepare(&sql)?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<(Uuid, ActivityLink)> {
        Ok((
            parse_uuid(&r.get::<_, String>(0)?)?,
            ActivityLink {
                entity: ActivityEntity::from_db(&r.get::<_, String>(1)?),
                entity_id: parse_uuid(&r.get::<_, String>(2)?)?,
            },
        ))
    };
    let rows: Vec<(Uuid, ActivityLink)> = match only {
        Some(id) => stmt
            .query_map([id.to_string()], map_row)?
            .collect::<rusqlite::Result<_>>()?,
        None => stmt
            .query_map([], map_row)?
            .collect::<rusqlite::Result<_>>()?,
    };
    let mut out: HashMap<Uuid, Vec<ActivityLink>> = HashMap::new();
    for (id, link) in rows {
        out.entry(id).or_default().push(link);
    }
    Ok(out)
}

/// Nicht gelöschte Aktivität samt Verknüpfungen und eigenen Werten.
pub(crate) fn load_activity(conn: &Connection, id: Uuid) -> Result<Activity> {
    let mut a = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM activities WHERE id = ?1 AND deleted_at IS NULL"),
            [id.to_string()],
            from_row,
        )
        .optional()?
        .ok_or(CoreError::NotFound)?;
    a.links = activity_links(conn, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    a.custom = read_values(conn, CustomModel::Activity, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    Ok(a)
}

/// Kunden-IDs, die eine Verknüpfung mit `id` umfasst: der Datensatz selbst und – bei einer
/// Firma – ihre nicht gelöschten Kontakte.
pub(crate) fn customer_members(conn: &Connection, id: Uuid) -> Result<Vec<Uuid>> {
    let mut stmt = conn.prepare(
        "SELECT id FROM customers WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY id",
    )?;
    let mut out = vec![id];
    out.extend(
        stmt.query_map([id.to_string()], |r| parse_uuid(&r.get::<_, String>(0)?))?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    );
    Ok(out)
}

fn target_live(conn: &Connection, link: &ActivityLink) -> Result<bool> {
    let sql = match link.entity {
        ActivityEntity::Customer => {
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?1 AND deleted_at IS NULL)"
        }
        ActivityEntity::Project => "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
    };
    Ok(conn.query_row(sql, [link.entity_id.to_string()], |r| r.get(0))?)
}

/// Geprüfte, bereinigte Eingabe.
struct Checked {
    type_id: Uuid,
    subject: String,
    due_date: NaiveDate,
    due_time: Option<String>,
    links: Vec<ActivityLink>,
}

/// Uhrzeit `HH:MM`; leer = ganztägig.
fn clean_time(time: Option<&str>) -> std::result::Result<Option<String>, ValidationIssue> {
    match time.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => parse_time(t)
            .map(|p| Some(p.format("%H:%M").to_string()))
            .ok_or_else(|| ValidationIssue::new("dueTime", "Uhrzeit im Format HH:MM angeben")),
    }
}

/// Prüft die Eingabe. Ein neu gewählter Typ muss existieren und wählbar sein; der bisherige
/// bleibt erlaubt, auch archiviert. Neue Verknüpfungsziele müssen existieren und dürfen nicht
/// gelöscht sein; bereits gespeicherte bleiben erlaubt.
fn validate(
    conn: &Connection,
    input: &ActivityInput,
    current: Option<&Activity>,
) -> Result<Checked> {
    let mut issues = missing(CustomModel::Activity, |k| input.is_blank(k));
    let mut type_name = String::new();
    if let Some(id) = input.type_id {
        match find_type(conn, id)? {
            None => issues.push(ValidationIssue::new("typeId", "Typ nicht gefunden")),
            Some(t) if t.archived && current.is_none_or(|c| c.type_id != id) => {
                issues.push(ValidationIssue::new("typeId", "Typ ist archiviert"))
            }
            Some(t) => type_name = t.name,
        }
    }
    let due_time = match clean_time(input.due_time.as_deref()) {
        Ok(t) => t,
        Err(issue) => {
            issues.push(issue);
            None
        }
    };
    let current_links = current.map(|c| c.links.as_slice()).unwrap_or_default();
    let mut links: Vec<ActivityLink> = Vec::new();
    for link in &input.links {
        if links.contains(link) {
            continue;
        }
        if !current_links.contains(link) && !target_live(conn, link)? {
            issues.push(ValidationIssue::new(
                "links",
                match link.entity {
                    ActivityEntity::Customer => "Firma oder Kontakt nicht gefunden",
                    ActivityEntity::Project => "Projekt nicht gefunden",
                },
            ));
            continue;
        }
        links.push(*link);
    }
    match (input.type_id, input.due_date) {
        (Some(type_id), Some(due_date)) if issues.is_empty() => {
            let subject = input.subject.trim();
            Ok(Checked {
                type_id,
                subject: if subject.is_empty() {
                    type_name
                } else {
                    subject.to_string()
                },
                due_date,
                due_time,
                links,
            })
        }
        _ => Err(CoreError::Validation(issues)),
    }
}

fn write_links(conn: &Connection, id: Uuid, links: &[ActivityLink]) -> Result<()> {
    conn.execute(
        "DELETE FROM activity_links WHERE activity_id = ?1",
        [id.to_string()],
    )?;
    for l in links {
        conn.execute(
            "INSERT INTO activity_links (activity_id, entity, entity_id) VALUES (?1, ?2, ?3)",
            params![id.to_string(), l.entity.as_db(), l.entity_id.to_string()],
        )?;
    }
    Ok(())
}

fn in_bucket(a: &Activity, bucket: ActivityBucket, now: NaiveDateTime) -> bool {
    let today = now.date();
    match bucket {
        ActivityBucket::Overdue => a.is_overdue(now),
        ActivityBucket::Today => !a.is_done() && a.due_date == today,
        ActivityBucket::Week => {
            !a.is_done() && a.due_date >= today && a.due_date <= today + Duration::days(6)
        }
        ActivityBucket::Planned => !a.is_done(),
        ActivityBucket::Done => a.is_done(),
    }
}

/// Offene zuerst, aufsteigend nach Fälligkeit; danach erledigte, zuletzt erledigte zuerst.
fn sort(list: &mut [Activity]) {
    list.sort_by(|a, b| match (a.done_at, b.done_at) {
        (None, None) => a
            .due_at()
            .cmp(&b.due_at())
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.id.cmp(&b.id)),
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(x), Some(y)) => y.cmp(&x).then_with(|| b.id.cmp(&a.id)),
    });
}

/// Nicht gelöschte Aktivitäten nach Typ, Verknüpfung und Freitext (ohne Zeitfilter, unsortiert).
fn query(conn: &Connection, filter: &ActivityFilter) -> Result<Vec<Activity>> {
    let mut sql = format!("SELECT {COLUMNS} FROM activities a WHERE deleted_at IS NULL");
    let mut args: Vec<String> = Vec::new();
    if !filter.type_ids.is_empty() {
        sql.push_str(&format!(
            " AND type_id IN ({})",
            vec!["?"; filter.type_ids.len()].join(", ")
        ));
        args.extend(filter.type_ids.iter().map(Uuid::to_string));
    }
    if let Some(link) = filter.entity {
        let ids = match link.entity {
            ActivityEntity::Customer => customer_members(conn, link.entity_id)?,
            ActivityEntity::Project => vec![link.entity_id],
        };
        sql.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM activity_links l WHERE l.activity_id = a.id \
             AND l.entity = ? AND l.entity_id IN ({}))",
            vec!["?"; ids.len()].join(", ")
        ));
        args.push(link.entity.as_db().into());
        args.extend(ids.iter().map(Uuid::to_string));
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
            " AND (fold_case(subject) LIKE ? ESCAPE '\\' \
             OR fold_case(description) LIKE ? ESCAPE '\\')",
        );
        let pattern = format!("%{escaped}%");
        args.push(pattern.clone());
        args.push(pattern);
    }
    let mut stmt = conn.prepare(&sql)?;
    let mut list: Vec<Activity> = stmt
        .query_map(params_from_iter(args), from_row)?
        .collect::<rusqlite::Result<_>>()?;
    let mut links = activity_links(conn, None)?;
    let mut values = read_values(conn, CustomModel::Activity, None)?;
    for a in &mut list {
        a.links = links.remove(&a.id).unwrap_or_default();
        a.custom = values.remove(&a.id).unwrap_or_default();
    }
    Ok(list)
}

impl ActivityService<'_> {
    /// Gefilterte Aktivitäten: offene aufsteigend nach Fälligkeit, erledigte absteigend nach
    /// Erledigt-Zeitpunkt (ohne Zeitfilter erst die offenen).
    pub fn list(&self, filter: ActivityFilter, now: NaiveDateTime) -> Result<Vec<Activity>> {
        let conn = self.core.conn();
        let mut list = query(&conn, &filter)?;
        if let Some(b) = filter.bucket {
            list.retain(|a| in_bucket(a, b, now));
        }
        sort(&mut list);
        Ok(list)
    }

    /// Offene Aktivitäten einer Firma (inkl. ihrer Kontakte), eines Kontakts oder Projekts:
    /// überfällige zuerst, dann nach Fälligkeit.
    pub fn focus(&self, entity: ActivityLink, now: NaiveDateTime) -> Result<Vec<Activity>> {
        self.list(
            ActivityFilter {
                bucket: Some(ActivityBucket::Planned),
                entity: Some(entity),
                ..Default::default()
            },
            now,
        )
    }

    pub fn get(&self, id: Uuid) -> Result<Activity> {
        load_activity(&self.core.conn(), id)
    }

    pub fn create(&self, input: ActivityInput) -> Result<Activity> {
        let conn = self.core.conn();
        let c = validate(&conn, &input, None)?;
        let id = Uuid::now_v7();
        let t = now();
        let done_at = input.done.then(|| input.done_at.unwrap_or(t));
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            &format!(
                "INSERT INTO activities ({COLUMNS})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?10)"
            ),
            params![
                id.to_string(),
                c.type_id.to_string(),
                c.subject,
                input.description,
                c.due_date.to_string(),
                c.due_time,
                input.duration_minutes,
                done_at.map(ts),
                input.remind_offset_minutes,
                ts(t)
            ],
        )?;
        write_links(&tx, id, &c.links)?;
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Activity, id, values, true)?;
        }
        tx.commit()?;
        load_activity(&conn, id)
    }

    /// Ändert alle Angaben. Ändern sich Fälligkeit oder Erinnerung, wird erneut erinnert.
    pub fn update(&self, id: Uuid, input: ActivityInput) -> Result<Activity> {
        let conn = self.core.conn();
        let current = load_activity(&conn, id)?;
        let c = validate(&conn, &input, Some(&current))?;
        let t = now();
        let done_at = input
            .done
            .then(|| input.done_at.or(current.done_at).unwrap_or(t));
        let reminded_at = if c.due_date == current.due_date
            && c.due_time == current.due_time
            && input.remind_offset_minutes == current.remind_offset_minutes
        {
            current.reminded_at
        } else {
            None
        };
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE activities SET type_id = ?2, subject = ?3, description = ?4, due_date = ?5,
               due_time = ?6, duration_minutes = ?7, done_at = ?8, remind_offset_minutes = ?9,
               reminded_at = ?10, updated_at = ?11
             WHERE id = ?1",
            params![
                id.to_string(),
                c.type_id.to_string(),
                c.subject,
                input.description,
                c.due_date.to_string(),
                c.due_time,
                input.duration_minutes,
                done_at.map(ts),
                input.remind_offset_minutes,
                reminded_at.map(ts),
                ts(t)
            ],
        )?;
        write_links(&tx, id, &c.links)?;
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Activity, id, values, true)?;
        }
        tx.commit()?;
        load_activity(&conn, id)
    }

    /// Hakt ab (Zeitpunkt jetzt; ein bestehender bleibt) oder öffnet wieder.
    pub fn set_done(&self, id: Uuid, done: bool) -> Result<Activity> {
        let conn = self.core.conn();
        let current = load_activity(&conn, id)?;
        if current.is_done() == done {
            return Ok(current);
        }
        let t = now();
        conn.execute(
            "UPDATE activities SET done_at = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), done.then(|| ts(t)), ts(t)],
        )?;
        load_activity(&conn, id)
    }

    /// Verschiebt die Fälligkeit; bei einer Änderung wird erneut erinnert.
    pub fn reschedule(
        &self,
        id: Uuid,
        due_date: NaiveDate,
        due_time: Option<String>,
    ) -> Result<Activity> {
        let conn = self.core.conn();
        let current = load_activity(&conn, id)?;
        let due_time =
            clean_time(due_time.as_deref()).map_err(|i| CoreError::Validation(vec![i]))?;
        if current.due_date == due_date && current.due_time == due_time {
            return Ok(current);
        }
        conn.execute(
            "UPDATE activities SET due_date = ?2, due_time = ?3, reminded_at = NULL,
               updated_at = ?4 WHERE id = ?1",
            params![id.to_string(), due_date.to_string(), due_time, ts(now())],
        )?;
        load_activity(&conn, id)
    }

    /// Löscht weich; Verknüpfungen und Werte bleiben gespeichert, die Aktivität erscheint
    /// nirgends.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_activity(&conn, id)?;
        let t = ts(now());
        conn.execute(
            "UPDATE activities SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), t],
        )?;
        Ok(())
    }

    /// Überfällige und heute fällige offene Aktivitäten.
    pub fn counts(&self, now: NaiveDateTime) -> Result<ActivityCounts> {
        let conn = self.core.conn();
        let open: Vec<Activity> = query(&conn, &ActivityFilter::default())?
            .into_iter()
            .filter(|a| !a.is_done())
            .collect();
        let count = |b| open.iter().filter(|a| in_bucket(a, b, now)).count() as u32;
        Ok(ActivityCounts {
            overdue: count(ActivityBucket::Overdue),
            today: count(ActivityBucket::Today),
        })
    }

    /// Offene Aktivitäten, deren Erinnerungszeitpunkt (Fälligkeit minus Vorlauf) erreicht ist
    /// und an die noch nicht erinnert wurde; nach Fälligkeit sortiert.
    pub fn due_reminders(&self, now: NaiveDateTime) -> Result<Vec<Activity>> {
        let conn = self.core.conn();
        let mut list: Vec<Activity> = query(&conn, &ActivityFilter::default())?
            .into_iter()
            .filter(|a| {
                !a.is_done()
                    && a.reminded_at.is_none()
                    && a.remind_offset_minutes
                        .is_some_and(|m| a.due_at() - Duration::minutes(i64::from(m)) <= now)
            })
            .collect();
        sort(&mut list);
        Ok(list)
    }

    /// Vermerkt, dass an die Aktivität erinnert wurde.
    pub fn mark_reminded(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_activity(&conn, id)?;
        conn.execute(
            "UPDATE activities SET reminded_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        Ok(())
    }
}
