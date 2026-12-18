use super::Core;
use super::project::load_project;
use crate::error::{CoreError, Result};
use crate::model::invoice::{DraftInput, Invoice, InvoiceStatus, LineInput};
use crate::model::project::{Project, ProjectStatus};
use crate::model::time::{BillGrouping, BillHoursInput, RunningTimer, TimeEntry, TimeEntryInput};
use crate::model::{now, parse_ts, parse_uuid, ts};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub struct TimeService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "t.id, t.project_id, t.date, t.minutes, t.note, t.user, t.running_since, t.invoice_id, \
    i.number, t.article_id, a.title, t.billable, t.created_at, t.updated_at, t.quantity";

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
        quantity: r
            .get::<_, Option<String>>(14)?
            .map(|q| Decimal::from_str(&q))
            .transpose()
            .map_err(conv)?,
    })
}

/// Einheit eines Produkts; `None`, wenn es nicht existiert.
pub(crate) fn article_unit(conn: &Connection, article: Uuid) -> Option<String> {
    conn.query_row(
        "SELECT unit_code FROM articles WHERE id = ?1",
        [article.to_string()],
        |r| r.get(0),
    )
    .ok()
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

/// Geprüfte Buchung: Projekt, Leistung, Minuten und Menge (Menge nur bei Leistungen ohne Stundeneinheit).
struct Checked {
    project: Project,
    article: Option<Uuid>,
    minutes: u32,
    quantity: Option<Decimal>,
}

fn validate(conn: &Connection, input: &TimeEntryInput) -> Result<Checked> {
    let p = load_project(conn, input.project_id)?;
    require_active(&p)?;
    let article = resolve_service(&p, input.article_id)?;
    let by_quantity = article
        .and_then(|a| article_unit(conn, a))
        .is_some_and(|u| u != "HUR");
    if by_quantity {
        let q = input.quantity.unwrap_or_default();
        if q <= Decimal::ZERO || q > Decimal::from(100_000) || q.normalize().scale() > 4 {
            return Err(CoreError::invalid(
                "quantity",
                "Menge größer 0, höchstens 4 Nachkommastellen",
            ));
        }
        return Ok(Checked {
            project: p,
            article,
            minutes: 0,
            quantity: Some(q.normalize()),
        });
    }
    if !(1..=1440).contains(&input.minutes) {
        return Err(CoreError::invalid(
            "minutes",
            "Dauer zwischen 1 Minute und 24 Stunden",
        ));
    }
    Ok(Checked {
        project: p,
        article,
        minutes: input.minutes,
        quantity: None,
    })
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

/// Abrechenbare Stunden: jeden Eintrag auf den Takt aufrunden, summieren, auf zwei Stellen runden.
pub fn billed_hours(entry_minutes: &[u32], increment: u32) -> Decimal {
    let step = increment.max(1);
    let total: u32 = entry_minutes.iter().map(|m| m.div_ceil(step) * step).sum();
    (Decimal::from(total) / Decimal::from(60))
        .round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
}

fn describe(e: &TimeEntry) -> String {
    let date = e.date.format("%d.%m.%Y").to_string();
    if e.note.is_empty() {
        date
    } else {
        format!("{date} – {}", e.note)
    }
}

fn group_lines_of(entries: &[TimeEntry], grouping: BillGrouping) -> Vec<(Vec<&TimeEntry>, String)> {
    match grouping {
        BillGrouping::PerEntry => entries.iter().map(|e| (vec![e], describe(e))).collect(),
        BillGrouping::Single => vec![(
            entries.iter().collect(),
            entries.iter().map(describe).collect::<Vec<_>>().join("\n"),
        )],
        BillGrouping::PerDay => {
            let mut days: Vec<(NaiveDate, Vec<&TimeEntry>)> = Vec::new();
            for e in entries {
                match days.iter_mut().find(|(d, _)| *d == e.date) {
                    Some((_, list)) => list.push(e),
                    None => days.push((e.date, vec![e])),
                }
            }
            days.into_iter()
                .map(|(date, list)| {
                    let notes: Vec<&str> = list
                        .iter()
                        .map(|e| e.note.as_str())
                        .filter(|n| !n.is_empty())
                        .collect();
                    let date = date.format("%d.%m.%Y").to_string();
                    let text = if notes.is_empty() {
                        date
                    } else {
                        format!("{date}: {}", notes.join("; "))
                    };
                    (list, text)
                })
                .collect()
        }
    }
}

fn bill_error(field: &str, message: &str) -> CoreError {
    CoreError::invalid(field, message)
}

impl TimeService<'_> {
    /// Rechnet ausgewählte Zeit als Positionen ab: in einen neuen Entwurf oder einen bestehenden
    /// Entwurf des Projekts. Die Bindung der Einträge übernimmt `update_draft`.
    pub fn bill(&self, input: BillHoursInput, today: NaiveDate) -> Result<Invoice> {
        let (project, new_lines) = {
            let conn = self.core.conn();
            let p = load_project(&conn, input.project_id)?;
            if !p.billable {
                return Err(bill_error("projectId", "Projekt ist nicht abrechenbar"));
            }
            if input.entry_ids.is_empty() {
                return Err(bill_error("entryIds", "Keine Zeit ausgewählt"));
            }
            let mut entries = Vec::new();
            for id in &input.entry_ids {
                let e = load_entry(&conn, *id)?;
                if e.project_id != p.id {
                    return Err(bill_error(
                        "entryIds",
                        "Zeit gehört zu einem anderen Projekt",
                    ));
                }
                if !e.billable {
                    return Err(bill_error("entryIds", "Zeit ist nicht abrechenbar"));
                }
                if e.running_since.is_some() {
                    return Err(bill_error("entryIds", "Timer läuft noch – erst stoppen"));
                }
                if e.invoice_id.is_some() {
                    return Err(bill_error("entryIds", "Zeit ist bereits abgerechnet"));
                }
                entries.push(e);
            }
            entries.sort_by(|a, b| a.date.cmp(&b.date).then(a.created_at.cmp(&b.created_at)));

            let fallback_tax = match input.tax_rate {
                Some(t) => t,
                None => super::settings::load_settings(&conn)?
                    .tax_rates
                    .first()
                    .copied()
                    .unwrap_or_default(),
            };
            // Je Leistung (in Reihenfolge des Projekts) eine Gruppe; ohne Leistungen eine Gruppe.
            // Zeit und Mengen derselben Leistung (z. B. nach Änderung der Einheit) bleiben getrennt.
            let hour_default = p
                .rates
                .iter()
                .find(|r| r.unit_code == "HUR")
                .or(p.rates.first())
                .map(|r| r.article_id);
            type Group = ((Option<Uuid>, bool), Vec<TimeEntry>);
            let mut services: Vec<Group> = Vec::new();
            for e in entries {
                let by_quantity = e.quantity.is_some();
                let service = if p.rates.is_empty() {
                    None
                } else if by_quantity {
                    e.article_id.or(p.rates.first().map(|r| r.article_id))
                } else {
                    e.article_id.or(hour_default)
                };
                let key = (service, by_quantity);
                match services.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, list)) => list.push(e),
                    None => services.push((key, vec![e])),
                }
            }
            let position = |k: &Option<Uuid>| {
                p.rates
                    .iter()
                    .position(|r| Some(r.article_id) == *k)
                    .unwrap_or(usize::MAX)
            };
            services.sort_by_key(|((k, _), _)| position(k));

            let mut lines = Vec::new();
            for ((service, by_quantity), list) in &services {
                let rate = service.and_then(|s| p.rates.iter().find(|r| r.article_id == s));
                let (title, price, tax) = match rate {
                    Some(r) => (r.title.clone(), r.effective_rate, r.tax_rate),
                    None => (
                        input
                            .title
                            .clone()
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| "Stunden".into()),
                        input
                            .unit_price
                            .ok_or_else(|| bill_error("unitPrice", "Stundensatz fehlt"))?,
                        fallback_tax,
                    ),
                };
                let unit = match (rate, by_quantity) {
                    (Some(r), true) => r.unit_code.clone(),
                    _ => "HUR".to_string(),
                };
                let over = input.overrides.iter().find(|o| o.article_id == *service);
                let mut group_lines = Vec::new();
                for (group, description) in group_lines_of(list, input.grouping) {
                    let quantity = if *by_quantity {
                        group.iter().filter_map(|e| e.quantity).sum()
                    } else {
                        let minutes: Vec<u32> = group.iter().map(|e| e.minutes).collect();
                        billed_hours(&minutes, p.billing_increment_minutes)
                    };
                    group_lines.push(LineInput {
                        article_id: *service,
                        title: title.clone(),
                        description,
                        quantity,
                        unit_code: unit.clone(),
                        unit_price: price,
                        tax_rate: tax,
                        time_entry_ids: group.iter().map(|e| e.id).collect(),
                        offer_line_id: None,
                        quantity_locked: false,
                    });
                }
                if let Some(o) = over {
                    if o.quantity.is_some() && group_lines.len() != 1 {
                        return Err(bill_error(
                            "overrides",
                            "Eine feste Menge geht nur bei einer Position je Leistung – „Zusammenfassen“ wählen",
                        ));
                    }
                    for l in &mut group_lines {
                        if let Some(u) = o.unit_code.as_ref().filter(|u| !u.trim().is_empty()) {
                            l.unit_code = u.clone();
                        }
                        if let Some(price) = o.unit_price {
                            l.unit_price = price;
                        }
                        if let Some(q) = o.quantity {
                            l.quantity = q;
                            l.quantity_locked = true;
                        }
                    }
                }
                lines.extend(group_lines);
            }
            (p, lines)
        };

        let invoices = self.core.invoices();
        let (draft, created) = match input.draft_id {
            Some(id) => {
                let inv = invoices.get(id)?;
                if inv.status != InvoiceStatus::Draft {
                    return Err(CoreError::NotDraft);
                }
                if inv.project_id != Some(project.id) {
                    return Err(bill_error(
                        "draftId",
                        "Entwurf gehört zu einem anderen Projekt",
                    ));
                }
                (inv, false)
            }
            None => (invoices.create_draft(project.customer_id, today)?, true),
        };
        let mut lines: Vec<LineInput> = draft
            .lines
            .iter()
            .map(|l| LineInput {
                article_id: l.article_id,
                title: l.title.clone(),
                description: l.description.clone(),
                quantity: l.quantity,
                unit_code: l.unit_code.clone(),
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                time_entry_ids: l.time_entry_ids.clone(),
                offer_line_id: l.offer_line_id,
                quantity_locked: l.quantity_locked,
            })
            .collect();
        lines.extend(new_lines);
        let mut update = DraftInput {
            customer_id: draft.customer_id,
            attention_id: draft.attention_id,
            invoice_date: draft.invoice_date,
            service_time: draft.service_time.clone(),
            payment_days: draft.payment_days,
            buyer_reference: draft.buyer_reference.clone(),
            order_reference: draft.order_reference.clone(),
            intro_text: draft.intro_text.clone(),
            closing_text: draft.closing_text.clone(),
            lines,
            payment_method_ids: draft.payment_method_ids.clone(),
            project_id: Some(project.id),
            time_report: draft.time_report || input.time_report,
            expected_updated_at: None,
            custom: None,
        };
        // Ein neuer Entwurf bekommt zuerst das Projekt, auch wenn es schon abgeschlossen ist:
        // Restzeit nach dem Abschließen abzurechnen ist der Normalfall.
        let result = if created {
            // Das Zuordnen setzt die erste Ansprechperson des Projekts; sie bleibt erhalten.
            invoices
                .assign_project(draft.id, Some(project.id), false)
                .and_then(|assigned| {
                    update.attention_id = assigned.attention_id;
                    invoices.update_draft(draft.id, update)
                })
        } else {
            invoices.update_draft(draft.id, update)
        };
        if result.is_err() && created {
            let _ = invoices.delete_draft(draft.id);
        }
        result
    }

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
        let c = validate(&conn, &input)?;
        let (p, article) = (c.project, c.article);
        let id = Uuid::now_v7();
        conn.execute(
            "INSERT INTO time_entries (id, project_id, date, minutes, note, article_id, billable, created_at, updated_at, quantity)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
            params![
                id.to_string(),
                p.id.to_string(),
                input.date.to_string(),
                c.minutes,
                input.note.trim(),
                article.map(|a| a.to_string()),
                input.billable && p.billable,
                ts(now()),
                c.quantity.map(|q| q.to_string())
            ],
        )?;
        load_entry(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: TimeEntryInput) -> Result<TimeEntry> {
        let conn = self.core.conn();
        let current = load_entry(&conn, id)?;
        require_editable(&current)?;
        let c = validate(&conn, &input)?;
        let (p, article) = (c.project, c.article);
        conn.execute(
            "UPDATE time_entries SET project_id = ?2, date = ?3, minutes = ?4, note = ?5, article_id = ?6,
             billable = ?7, updated_at = ?8, quantity = ?9 WHERE id = ?1",
            params![
                id.to_string(),
                p.id.to_string(),
                input.date.to_string(),
                c.minutes,
                input.note.trim(),
                article.map(|a| a.to_string()),
                input.billable && p.billable,
                ts(now()),
                c.quantity.map(|q| q.to_string())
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
                p.rates
                    .iter()
                    .find(|r| r.unit_code == "HUR")
                    .map(|r| r.article_id.to_string()),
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
