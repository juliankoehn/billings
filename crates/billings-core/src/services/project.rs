use super::Core;
use super::customer::load_customer;
use super::system_fields::missing;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::CustomModel;
use crate::model::customer::CustomerKind;
use crate::model::project::{
    BILLING_INCREMENTS, PROJECT_COLORS, Project, ProjectContact, ProjectContactInput, ProjectInput,
    ProjectOverview, ProjectRate, ProjectStats, ProjectStatus, WeekMinutes,
};
use crate::model::{now, parse_ts, parse_uuid, ts};
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub struct ProjectService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "id, customer_id, name, number, status, notes, budget_amount, budget_hours, \
    billing_increment_minutes, billable, start_date, end_date, color, include_time_report, created_at, updated_at";

fn conv<E: std::error::Error + Send + Sync + 'static>(e: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn opt_dec(r: &Row, i: usize) -> rusqlite::Result<Option<Decimal>> {
    r.get::<_, Option<String>>(i)?
        .map(|s| Decimal::from_str(&s).map_err(conv))
        .transpose()
}

fn opt_date(r: &Row, i: usize) -> rusqlite::Result<Option<NaiveDate>> {
    r.get::<_, Option<String>>(i)?
        .map(|s| NaiveDate::from_str(&s).map_err(conv))
        .transpose()
}

fn from_row(r: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        customer_id: parse_uuid(&r.get::<_, String>(1)?)?,
        customer_name: String::new(),
        name: r.get(2)?,
        number: r.get(3)?,
        status: ProjectStatus::parse(&r.get::<_, String>(4)?),
        notes: r.get(5)?,
        budget_amount: opt_dec(r, 6)?,
        budget_hours: opt_dec(r, 7)?,
        billing_increment_minutes: r.get(8)?,
        billable: r.get(9)?,
        start_date: opt_date(r, 10)?,
        end_date: opt_date(r, 11)?,
        color: r.get(12)?,
        include_time_report: r.get(13)?,
        rates: Vec::new(),
        contacts: Vec::new(),
        created_at: parse_ts(&r.get::<_, String>(14)?)?,
        updated_at: parse_ts(&r.get::<_, String>(15)?)?,
    })
}

fn load_rates(conn: &Connection, project_id: Uuid) -> Result<Vec<ProjectRate>> {
    let mut stmt = conn.prepare(
        "SELECT s.article_id, a.title, a.unit_price, s.hourly_rate, a.tax_rate, a.unit_code
         FROM project_services s JOIN articles a ON a.id = s.article_id
         WHERE s.project_id = ?1 ORDER BY s.position",
    )?;
    let rates = stmt
        .query_map([project_id.to_string()], |r| {
            let catalog_price = Decimal::from_str(&r.get::<_, String>(2)?).map_err(conv)?;
            let hourly_rate = opt_dec(r, 3)?;
            Ok(ProjectRate {
                article_id: parse_uuid(&r.get::<_, String>(0)?)?,
                title: r.get(1)?,
                catalog_price,
                hourly_rate,
                effective_rate: hourly_rate.unwrap_or(catalog_price),
                tax_rate: Decimal::from_str(&r.get::<_, String>(4)?).map_err(conv)?,
                unit_code: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rates)
}

fn complete(conn: &Connection, mut p: Project) -> Result<Project> {
    p.customer_name = load_customer(conn, p.customer_id)?.display_name();
    p.rates = load_rates(conn, p.id)?;
    p.contacts = load_contacts(conn, p.id)?;
    Ok(p)
}

fn load_contacts(conn: &Connection, project_id: Uuid) -> Result<Vec<ProjectContact>> {
    let mut stmt = conn.prepare(
        "SELECT pc.person_id, pc.role, pc.position FROM project_contacts pc
         JOIN customers c ON c.id = pc.person_id
         WHERE pc.project_id = ?1 AND c.deleted_at IS NULL ORDER BY pc.position",
    )?;
    let rows = stmt
        .query_map([project_id.to_string()], |r| {
            Ok(ProjectContact {
                person_id: parse_uuid(&r.get::<_, String>(0)?)?,
                role: r.get(1)?,
                position: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Prüft Ansprechpersonen: nur nicht gelöschte Personen der Empfänger-Firma, keine doppelt;
/// ist der Empfänger eine Person, bleibt die Liste leer.
fn check_contacts(
    conn: &Connection,
    customer_id: Uuid,
    contacts: &[ProjectContactInput],
) -> Result<()> {
    if contacts.is_empty() {
        return Ok(());
    }
    if load_customer(conn, customer_id)?.kind != CustomerKind::Company {
        return Err(CoreError::invalid(
            "contacts",
            "Ansprechpersonen gibt es nur bei Firmen als Empfänger",
        ));
    }
    let mut issues = Vec::new();
    let mut seen = Vec::new();
    for c in contacts {
        let belongs: bool = conn
            .query_row(
                "SELECT kind = 'person' AND deleted_at IS NULL AND company_id IS ?2
                 FROM customers WHERE id = ?1",
                params![c.person_id.to_string(), customer_id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if !belongs {
            issues.push(ValidationIssue::new(
                "contacts",
                "Ansprechperson gehört nicht zur Firma des Projekts",
            ));
        }
        if seen.contains(&c.person_id) {
            issues.push(ValidationIssue::new(
                "contacts",
                "Ansprechperson ist doppelt",
            ));
        }
        seen.push(c.person_id);
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

fn write_contacts(conn: &Connection, id: Uuid, contacts: &[ProjectContactInput]) -> Result<()> {
    conn.execute(
        "DELETE FROM project_contacts WHERE project_id = ?1",
        [id.to_string()],
    )?;
    for (i, c) in contacts.iter().enumerate() {
        conn.execute(
            "INSERT INTO project_contacts (project_id, person_id, role, position)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                id.to_string(),
                c.person_id.to_string(),
                c.role.trim(),
                i as u32
            ],
        )?;
    }
    Ok(())
}

/// Erste Ansprechperson des Projekts, sofern `recipient` eine Firma ist und die Person
/// (noch) zu ihr gehört: Ansprechpartner neuer Rechnungen aus dem Projekt.
pub(crate) fn first_contact(
    conn: &Connection,
    project_id: Uuid,
    recipient: Uuid,
) -> Result<Option<Uuid>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT pc.person_id FROM project_contacts pc
             JOIN customers p ON p.id = pc.person_id
             JOIN customers c ON c.id = ?2
             WHERE pc.project_id = ?1 AND c.kind = 'company' AND p.kind = 'person'
               AND p.deleted_at IS NULL AND p.company_id = ?2
             ORDER BY pc.position LIMIT 1",
            params![project_id.to_string(), recipient.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(id.map(|s| parse_uuid(&s)).transpose()?)
}

/// Entfernt eine Person aus den Projekten einer Firma (Firmenwechsel, Lösen, Löschen);
/// `company` = `None`: aus allen Projekten.
pub(crate) fn remove_contact(conn: &Connection, person: Uuid, company: Option<Uuid>) -> Result<()> {
    match company {
        Some(c) => conn.execute(
            "DELETE FROM project_contacts WHERE person_id = ?1
             AND project_id IN (SELECT id FROM projects WHERE customer_id = ?2)",
            params![person.to_string(), c.to_string()],
        )?,
        None => conn.execute(
            "DELETE FROM project_contacts WHERE person_id = ?1",
            [person.to_string()],
        )?,
    };
    Ok(())
}

pub(crate) fn load_project(conn: &Connection, id: Uuid) -> Result<Project> {
    let p = conn.query_row(
        &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
        [id.to_string()],
        from_row,
    )?;
    complete(conn, p)
}

fn pick_color(id: Uuid) -> String {
    PROJECT_COLORS[(id.as_u128() % PROJECT_COLORS.len() as u128) as usize].to_string()
}

/// `current`: bisheriger Kunde; ein unveränderter Kunde wird nicht erneut als Empfänger geprüft.
fn validate(conn: &Connection, input: &ProjectInput, current: Option<Uuid>) -> Result<()> {
    let mut issues = missing(CustomModel::Project, |k| input.is_blank(k));
    if input.customer_id.is_nil() {
        // Ohne Empfänger gibt es nichts nachzuschlagen; die übrigen Meldungen kommen trotzdem.
    } else if current == Some(input.customer_id) {
        load_customer(conn, input.customer_id)?;
    } else {
        super::customer::check_recipient(conn, input.customer_id, None)?;
    }
    if !BILLING_INCREMENTS.contains(&input.billing_increment_minutes) {
        issues.push(ValidationIssue::new(
            "billingIncrementMinutes",
            "Takt muss 1, 5, 15 oder 30 Minuten sein",
        ));
    }
    for (field, value) in [
        ("budgetAmount", input.budget_amount),
        ("budgetHours", input.budget_hours),
    ] {
        if value.is_some_and(|v| v <= Decimal::ZERO) {
            issues.push(ValidationIssue::new(field, "Budget muss größer als 0 sein"));
        }
    }
    if let (Some(start), Some(end)) = (input.start_date, input.end_date)
        && end < start
    {
        issues.push(ValidationIssue::new("endDate", "Ende liegt vor dem Start"));
    }
    if !input.color.is_empty() && !PROJECT_COLORS.contains(&input.color.as_str()) {
        issues.push(ValidationIssue::new("color", "Unbekannte Farbe"));
    }
    let mut seen = Vec::new();
    for rate in &input.rates {
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM articles WHERE id = ?1 AND deleted_at IS NULL",
                [rate.article_id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            issues.push(ValidationIssue::new("rates", "Leistung nicht gefunden"));
        }
        if seen.contains(&rate.article_id) {
            issues.push(ValidationIssue::new("rates", "Leistung ist doppelt"));
        }
        seen.push(rate.article_id);
        if rate.hourly_rate.is_some_and(|v| v < Decimal::ZERO) {
            issues.push(ValidationIssue::new(
                "rates",
                "Preis darf nicht negativ sein",
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

fn dec_text(v: Option<Decimal>) -> Option<String> {
    v.map(|d| d.normalize().to_string())
}

fn write_rates(conn: &Connection, id: Uuid, input: &ProjectInput) -> Result<()> {
    conn.execute(
        "DELETE FROM project_services WHERE project_id = ?1",
        [id.to_string()],
    )?;
    for (i, rate) in input.rates.iter().enumerate() {
        conn.execute(
            "INSERT INTO project_services (project_id, article_id, hourly_rate, position) VALUES (?1, ?2, ?3, ?4)",
            params![
                id.to_string(),
                rate.article_id.to_string(),
                dec_text(rate.hourly_rate),
                i as u32
            ],
        )?;
    }
    Ok(())
}

/// Nächste freie Projektnummer aus dem Nummernkreis; leeres Format = keine Nummer.
fn next_number(conn: &Connection) -> Result<String> {
    let mut settings = super::settings::load_settings(conn)?;
    if settings.project_number_format.trim().is_empty() {
        return Ok(String::new());
    }
    let today = chrono::Local::now().date_naive();
    let mut n = settings.next_project_number.max(1);
    let number = loop {
        let candidate = crate::numbering::format_number(&settings.project_number_format, n, today)?;
        let taken: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE number = ?1)",
            [&candidate],
            |r| r.get(0),
        )?;
        n += 1;
        if !taken {
            break candidate;
        }
    };
    settings.next_project_number = n;
    super::settings::save_settings(conn, settings)?;
    Ok(number)
}

fn count(conn: &Connection, sql: &str, id: Uuid) -> Result<i64> {
    Ok(conn.query_row(sql, [id.to_string()], |r| r.get(0))?)
}

impl ProjectService<'_> {
    pub fn get(&self, id: Uuid) -> Result<Project> {
        load_project(&self.core.conn(), id)
    }

    pub fn list(&self, customer_id: Option<Uuid>, include_closed: bool) -> Result<Vec<Project>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM projects"))?;
        let rows: Vec<Project> = stmt
            .query_map([], from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for p in rows {
            if customer_id.is_some_and(|c| c != p.customer_id)
                || (!include_closed && p.status == ProjectStatus::Closed)
            {
                continue;
            }
            out.push(complete(&conn, p)?);
        }
        out.sort_by_key(|p| p.name.to_lowercase());
        Ok(out)
    }

    pub fn create(&self, input: ProjectInput) -> Result<Project> {
        let mut conn = self.core.conn();
        validate(&conn, &input, None)?;
        let contacts = input.contacts.clone().unwrap_or_default();
        check_contacts(&conn, input.customer_id, &contacts)?;
        let id = Uuid::now_v7();
        let color = if input.color.is_empty() {
            pick_color(id)
        } else {
            input.color.clone()
        };
        let mut input = input;
        let tx = conn.transaction()?;
        if input.number.trim().is_empty() {
            input.number = next_number(&tx)?;
        }
        tx.execute(
            &format!(
                "INSERT INTO projects ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)"
            ),
            params![
                id.to_string(),
                input.customer_id.to_string(),
                input.name.trim(),
                input.number.trim(),
                input.status.as_str(),
                input.notes,
                dec_text(input.budget_amount),
                dec_text(input.budget_hours),
                input.billing_increment_minutes,
                input.billable,
                input.start_date.map(|d| d.to_string()),
                input.end_date.map(|d| d.to_string()),
                color,
                input.include_time_report,
                ts(now())
            ],
        )?;
        write_rates(&tx, id, &input)?;
        write_contacts(&tx, id, &contacts)?;
        if let Some(values) = &input.custom {
            super::custom_fields::write_values(
                &tx,
                crate::model::custom::CustomModel::Project,
                id,
                values,
                true,
            )?;
        }
        tx.commit()?;
        load_project(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: ProjectInput) -> Result<Project> {
        let mut conn = self.core.conn();
        let current = load_project(&conn, id)?;
        validate(&conn, &input, Some(current.customer_id))?;
        // Ohne Angabe bleiben die Ansprechpersonen; mit neuem Empfänger gehören sie nicht mehr
        // dazu und entfallen.
        let contacts = match &input.contacts {
            Some(c) => Some(c.clone()),
            None if current.customer_id != input.customer_id => Some(Vec::new()),
            None => None,
        };
        if let Some(c) = &contacts {
            check_contacts(&conn, input.customer_id, c)?;
        }
        if current.customer_id != input.customer_id {
            if count(
                &conn,
                "SELECT COUNT(*) FROM invoices WHERE project_id = ?1",
                id,
            )? > 0
            {
                return Err(CoreError::invalid(
                    "customerId",
                    "Projekt hat Rechnungen – Kunde kann nicht mehr geändert werden",
                ));
            }
            // Angenommene Angebote sind festgeschrieben, Vorlagen wiederkehrender Rechnungen
            // tragen den Empfänger selbst: beide bleiben, also bleibt auch das Projekt.
            for (sql, reason) in [
                (
                    "SELECT COUNT(*) FROM offers WHERE project_id = ?1 AND status = 'accepted'",
                    "Projekt hat angenommene Angebote – Kunde kann nicht mehr geändert werden",
                ),
                (
                    "SELECT COUNT(*) FROM recurring_invoices WHERE project_id = ?1",
                    "Projekt hat wiederkehrende Rechnungen – Kunde kann nicht mehr geändert werden",
                ),
            ] {
                if count(&conn, sql, id)? > 0 {
                    return Err(CoreError::invalid("customerId", reason));
                }
            }
            if !input.move_offers
                && count(
                    &conn,
                    "SELECT COUNT(*) FROM offers WHERE project_id = ?1",
                    id,
                )? > 0
            {
                return Err(CoreError::invalid(
                    "customerId",
                    "Projekt hat Angebote – Kunde kann nicht mehr geändert werden",
                ));
            }
        }
        for removed in current
            .rates
            .iter()
            .filter(|r| !input.rates.iter().any(|i| i.article_id == r.article_id))
        {
            let open: i64 = conn.query_row(
                "SELECT COUNT(*) FROM time_entries WHERE project_id = ?1 AND article_id = ?2 AND invoice_id IS NULL",
                params![id.to_string(), removed.article_id.to_string()],
                |r| r.get(0),
            )?;
            if open > 0 {
                let noun = if open == 1 {
                    "offenen Zeiteintrag"
                } else {
                    "offenen Zeiteinträgen"
                };
                return Err(CoreError::invalid(
                    "rates",
                    format!("{} wird von {open} {noun} genutzt", removed.title),
                ));
            }
        }
        let color = if input.color.is_empty() {
            current.color
        } else {
            input.color.clone()
        };
        let tx = conn.transaction()?;
        if !input.billable {
            // Festpreis: offene Zeit ist ab jetzt Aufwand, nicht mehr abrechenbar.
            tx.execute(
                "UPDATE time_entries SET billable = 0 WHERE project_id = ?1 AND invoice_id IS NULL",
                [id.to_string()],
            )?;
        }
        tx.execute(
            "UPDATE projects SET customer_id=?2, name=?3, number=?4, status=?5, notes=?6, budget_amount=?7,
             budget_hours=?8, billing_increment_minutes=?9, billable=?10, start_date=?11, end_date=?12,
             color=?13, include_time_report=?14, updated_at=?15 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_id.to_string(),
                input.name.trim(),
                input.number.trim(),
                input.status.as_str(),
                input.notes,
                dec_text(input.budget_amount),
                dec_text(input.budget_hours),
                input.billing_increment_minutes,
                input.billable,
                input.start_date.map(|d| d.to_string()),
                input.end_date.map(|d| d.to_string()),
                color,
                input.include_time_report,
                ts(now())
            ],
        )?;
        if current.customer_id != input.customer_id {
            // Nur erreichbar mit `move_offers` (oder ohne Angebote). Die Ansprechperson gehört
            // zum alten Empfänger.
            tx.execute(
                "UPDATE offers SET customer_id = ?2, attention_id = NULL, updated_at = ?3 \
                 WHERE project_id = ?1",
                params![id.to_string(), input.customer_id.to_string(), ts(now())],
            )?;
        }
        write_rates(&tx, id, &input)?;
        if let Some(c) = &contacts {
            write_contacts(&tx, id, c)?;
        }
        if let Some(values) = &input.custom {
            super::custom_fields::write_values(
                &tx,
                crate::model::custom::CustomModel::Project,
                id,
                values,
                true,
            )?;
        }
        tx.commit()?;
        load_project(&conn, id)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let mut conn = self.core.conn();
        load_project(&conn, id)?;
        if count(
            &conn,
            "SELECT COUNT(*) FROM invoices WHERE project_id = ?1",
            id,
        )? > 0
        {
            return Err(CoreError::invalid(
                "id",
                "Projekt hat Rechnungen – stattdessen abschließen",
            ));
        }
        if count(
            &conn,
            "SELECT COUNT(*) FROM time_entries WHERE project_id = ?1",
            id,
        )? > 0
        {
            return Err(CoreError::invalid(
                "id",
                "Projekt hat erfasste Zeit – stattdessen abschließen",
            ));
        }
        if count(
            &conn,
            "SELECT COUNT(*) FROM offers WHERE project_id = ?1",
            id,
        )? > 0
        {
            return Err(CoreError::invalid(
                "id",
                "Projekt hat Angebote – stattdessen abschließen",
            ));
        }
        // Die Begleittabelle hat keinen Cascade: ihre Zeile zuerst entfernen.
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM projects_x WHERE project_id = ?1",
            [id.to_string()],
        )?;
        tx.execute(
            "DELETE FROM project_contacts WHERE project_id = ?1",
            [id.to_string()],
        )?;
        tx.execute(
            "DELETE FROM activity_links WHERE entity = 'project' AND entity_id = ?1",
            [id.to_string()],
        )?;
        tx.execute("DELETE FROM projects WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }
}

fn ratio(value: Decimal, budget: Option<Decimal>) -> Option<Decimal> {
    budget
        .filter(|b| *b > Decimal::ZERO)
        .map(|b| (value / b).round_dp(4).normalize())
}

fn minutes_to_hours(minutes: u32) -> Decimal {
    Decimal::from(minutes) / Decimal::from(60)
}

pub(crate) fn compute_stats(
    conn: &Connection,
    p: &Project,
    today: NaiveDate,
) -> Result<ProjectStats> {
    use crate::model::invoice::{InvoiceKind, InvoiceStatus};
    let ids: Vec<String> = conn
        .prepare("SELECT id FROM invoices WHERE project_id = ?1")?
        .query_map([p.id.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut billed_net = Decimal::ZERO;
    let mut planned_net = Decimal::ZERO;
    let mut open_gross = Decimal::ZERO;
    let mut billed_hours = Decimal::ZERO;
    for id in ids {
        let inv = super::invoice::load_invoice(conn, parse_uuid(&id)?)?;
        match inv.status {
            InvoiceStatus::Draft => planned_net += inv.effective_net(),
            InvoiceStatus::Issued | InvoiceStatus::Paid | InvoiceStatus::Cancelled => {
                billed_net += inv.effective_net();
                billed_hours += inv
                    .lines
                    .iter()
                    .filter(|l| l.unit_code == "HUR")
                    .map(|l| l.quantity)
                    .sum::<Decimal>();
                if inv.status == InvoiceStatus::Issued && inv.kind != InvoiceKind::Cancellation {
                    open_gross += inv.amount_due;
                }
            }
        }
    }

    let mut open_minutes = 0u32;
    let mut nonbillable_minutes = 0u32;
    let mut unbilled = Decimal::ZERO;
    let mut stmt = conn.prepare(
        "SELECT minutes, billable, invoice_id IS NULL, article_id, quantity FROM time_entries
         WHERE project_id = ?1 AND running_since IS NULL",
    )?;
    let rows = stmt.query_map([p.id.to_string()], |r| {
        Ok((
            r.get::<_, u32>(0)?,
            r.get::<_, bool>(1)?,
            r.get::<_, bool>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    })?;
    for row in rows {
        let (minutes, billable, open, article, quantity) = row?;
        if !billable {
            nonbillable_minutes += minutes;
        } else if open {
            open_minutes += minutes;
            let rate = article
                .and_then(|a| p.rates.iter().find(|r| r.article_id.to_string() == a))
                .or_else(|| p.rates.first())
                .map(|r| r.effective_rate)
                .unwrap_or_default();
            unbilled += match quantity {
                Some(q) => Decimal::from_str(&q).map_err(conv)? * rate,
                None => minutes_to_hours(minutes) * rate,
            };
        }
    }

    // Zeit, die schon in einem Entwurf steckt, ist weder offen noch abgerechnet, aber Aufwand.
    let draft_minutes: u32 = conn.query_row(
        "SELECT COALESCE(SUM(t.minutes), 0) FROM time_entries t JOIN invoices i ON i.id = t.invoice_id
         WHERE t.project_id = ?1 AND i.status = 'draft'",
        [p.id.to_string()],
        |r| r.get(0),
    )?;
    let effort_hours =
        billed_hours + minutes_to_hours(open_minutes + nonbillable_minutes + draft_minutes);

    let current_week = today - chrono::Days::new(today.weekday().num_days_from_monday() as u64);
    let first_week = current_week - chrono::Days::new(7 * 11);
    let mut weekly: Vec<WeekMinutes> = (0..12)
        .map(|i| WeekMinutes {
            week_start: first_week + chrono::Days::new(7 * i),
            minutes: 0,
        })
        .collect();
    let mut stmt = conn.prepare(
        "SELECT date, minutes FROM time_entries
         WHERE project_id = ?1 AND running_since IS NULL AND date >= ?2",
    )?;
    let rows = stmt.query_map(params![p.id.to_string(), first_week.to_string()], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
    })?;
    for row in rows {
        let (date, minutes) = row?;
        let date = NaiveDate::from_str(&date).map_err(conv)?;
        let index = (date - first_week).num_days() / 7;
        if let Some(w) = weekly.get_mut(index as usize) {
            w.minutes += minutes;
        }
    }

    Ok(ProjectStats {
        project_id: p.id,
        billed_net,
        planned_net,
        open_gross,
        billed_hours: billed_hours.normalize(),
        open_minutes,
        nonbillable_minutes,
        unbilled_value: (!p.rates.is_empty()).then(|| unbilled.round_dp(2)),
        amount_ratio: ratio(billed_net, p.budget_amount),
        hours_ratio: ratio(effort_hours, p.budget_hours),
        overdue: p.status == ProjectStatus::Active && p.end_date.is_some_and(|e| e < today),
        weekly,
    })
}

impl ProjectService<'_> {
    pub fn stats(&self, id: Uuid, today: NaiveDate) -> Result<ProjectStats> {
        let conn = self.core.conn();
        let p = load_project(&conn, id)?;
        compute_stats(&conn, &p, today)
    }

    pub fn overview(
        &self,
        customer_id: Option<Uuid>,
        include_closed: bool,
        today: NaiveDate,
    ) -> Result<Vec<ProjectOverview>> {
        let projects = self.list(customer_id, include_closed)?;
        let conn = self.core.conn();
        let mut out = projects
            .into_iter()
            .map(|project| {
                let stats = compute_stats(&conn, &project, today)?;
                Ok(ProjectOverview { project, stats })
            })
            .collect::<Result<Vec<_>>>()?;
        let usage = |o: &ProjectOverview| o.stats.amount_ratio.max(o.stats.hours_ratio);
        out.sort_by(|a, b| {
            usage(b).cmp(&usage(a)).then_with(|| {
                a.project
                    .name
                    .to_lowercase()
                    .cmp(&b.project.name.to_lowercase())
            })
        });
        Ok(out)
    }
}

/// Namen der Projekte, die ein Katalog-Produkt als Leistung nutzen.
pub(crate) fn projects_using_article(conn: &Connection, article_id: Uuid) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT p.name FROM project_services s JOIN projects p ON p.id = s.project_id
         WHERE s.article_id = ?1 ORDER BY p.name",
    )?;
    let names = stmt
        .query_map([article_id.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(names)
}

pub(crate) fn customer_has_projects(conn: &Connection, customer_id: Uuid) -> Result<bool> {
    Ok(count(
        conn,
        "SELECT COUNT(*) FROM projects WHERE customer_id = ?1 AND status = 'active'",
        customer_id,
    )? > 0)
}
