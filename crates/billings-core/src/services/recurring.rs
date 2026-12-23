//! Wiederkehrende Rechnungen: Vorlagen und das Erzeugen fälliger Entwürfe. Stellt und versendet
//! nie. Ohne Bezug zur Oberfläche, damit auch ein Hintergrunddienst `generate` aufrufen kann.

use super::Core;
use super::custom_fields::atomic;
use super::customer::{attention_if_valid, load_customer, recipient_issues};
use super::invoice::{NewInvoice, check_project, insert_invoice, validate_lines};
use super::settings::load_settings;
use crate::calc::{LineCalcInput, compute_totals};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::invoice::{DraftInput, InvoiceKind, InvoiceStatus, LineInput, ServiceTime};
use crate::model::recurring::{PeriodMode, Recurring, RecurringInput};
use crate::model::{now, parse_uuid, ts};
use crate::period::last_day_of_month;
use chrono::{Datelike, Days, Months, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

pub struct RecurringService<'a> {
    pub(crate) core: &'a Core,
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("Tag 1 gibt es in jedem Monat")
}

/// `day` im Monat von `month`, höchstens dessen Letzter; `None` = Monatsletzter.
fn on_day(month: NaiveDate, day: Option<u32>) -> NaiveDate {
    let last = last_day_of_month(month);
    day.and_then(|d| month.with_day(d.min(last.day())))
        .unwrap_or(last)
}

fn add_months(d: NaiveDate, months: u32) -> Result<NaiveDate> {
    d.checked_add_months(Months::new(months))
        .ok_or_else(|| CoreError::invalid("nextDate", "Datum außerhalb des Kalenders"))
}

fn service_period(due: NaiveDate, months: u32, mode: PeriodMode) -> Result<ServiceTime> {
    let month = month_start(due);
    let from = match mode {
        PeriodMode::Previous => month.checked_sub_months(Months::new(months)),
        PeriodMode::Current => Some(month),
        PeriodMode::Next => month.checked_add_months(Months::new(1)),
    }
    .ok_or_else(|| CoreError::invalid("nextDate", "Datum außerhalb des Kalenders"))?;
    let to = add_months(from, months)? - Days::new(1);
    Ok(ServiceTime::Period { from, to })
}

/// Warum aus der Vorlage derzeit kein Entwurf entstehen kann.
fn problem(conn: &Connection, customer_id: Uuid) -> Result<Option<String>> {
    let deleted: bool = conn.query_row(
        "SELECT deleted_at IS NOT NULL FROM customers WHERE id = ?1",
        [customer_id.to_string()],
        |r| r.get(0),
    )?;
    if deleted {
        return Ok(Some("Empfänger wurde gelöscht".into()));
    }
    Ok(recipient_issues(conn, customer_id, None)?
        .into_iter()
        .next()
        .map(|i| i.message))
}

fn load(conn: &Connection, id: Uuid) -> Result<Recurring> {
    let (data, project): (String, Option<String>) = conn
        .query_row(
            "SELECT data, project_id FROM recurring_invoices WHERE id = ?1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(CoreError::NotFound)?;
    let mut data: RecurringInput = serde_json::from_str(&data)?;
    // Die Spalte gilt: ein gelöschtes Projekt leert sie.
    data.project_id = project.map(|p| parse_uuid(&p)).transpose()?;
    let customer = load_customer(conn, data.customer_id)?;
    let settings = load_settings(conn)?;
    let inputs: Vec<LineCalcInput> = data
        .lines
        .iter()
        .map(|l| LineCalcInput {
            quantity: l.quantity,
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
        })
        .collect();
    let totals = compute_totals(&inputs, customer.tax_mode, settings.small_business);
    Ok(Recurring {
        id,
        customer_name: customer.display_name(),
        net_total: totals.net_total,
        problem: problem(conn, data.customer_id)?,
        data,
    })
}

fn load_all(conn: &Connection) -> Result<Vec<Recurring>> {
    let ids: Vec<String> = conn
        .prepare("SELECT id FROM recurring_invoices ORDER BY created_at")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ids.iter().map(|id| load(conn, parse_uuid(id)?)).collect()
}

/// Prüft die Eingabe und bringt sie in die gespeicherte Form. `current` ist das bisherige Projekt.
fn prepare(
    conn: &Connection,
    mut input: RecurringInput,
    current: Option<Uuid>,
) -> Result<RecurringInput> {
    let mut issues = Vec::new();
    input.name = input.name.trim().to_string();
    if input.name.is_empty() {
        issues.push(ValidationIssue::new("name", "Name fehlt"));
    }
    if input.lines.is_empty() {
        issues.push(ValidationIssue::new("lines", "Mindestens eine Position"));
    }
    if !(1..=120).contains(&input.interval_months) {
        issues.push(ValidationIssue::new(
            "intervalMonths",
            "Intervall zwischen 1 und 120 Monaten",
        ));
    }
    if input.day.is_some_and(|d| !(1..=31).contains(&d)) {
        issues.push(ValidationIssue::new("day", "Tag zwischen 1 und 31"));
    }
    if !issues.is_empty() {
        return Err(CoreError::Validation(issues));
    }
    validate_lines(&input.lines, &load_settings(conn)?.tax_rates)?;
    if let Some(reason) = problem(conn, input.customer_id)? {
        return Err(CoreError::invalid("customerId", reason));
    }
    if let Some(issue) = recipient_issues(conn, input.customer_id, input.attention_id)?
        .into_iter()
        .next()
    {
        return Err(CoreError::Validation(vec![issue]));
    }
    check_project(conn, input.customer_id, input.project_id, current, true)?;
    for line in &mut input.lines {
        line.time_entry_ids.clear();
        line.offer_line_id = None;
        line.quantity_locked = false;
    }
    input.next_date = on_day(month_start(input.next_date), input.day);
    Ok(input)
}

fn store(conn: &Connection, id: Uuid, input: &RecurringInput) -> Result<()> {
    conn.execute(
        "INSERT INTO recurring_invoices (id, customer_id, project_id, data, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT(id) DO UPDATE SET customer_id = excluded.customer_id,
           project_id = excluded.project_id, data = excluded.data, updated_at = excluded.updated_at",
        params![
            id.to_string(),
            input.customer_id.to_string(),
            input.project_id.map(|p| p.to_string()),
            serde_json::to_string(input)?,
            ts(now())
        ],
    )?;
    Ok(())
}

/// Legt den Entwurf zum fälligen Termin an und rückt die Vorlage weiter, beides oder nichts.
fn create_due(conn: &Connection, r: &mut Recurring, today: NaiveDate) -> Result<()> {
    let data = &r.data;
    let due = data.next_date;
    let project_open = check_project(conn, data.customer_id, data.project_id, None, true).is_ok();
    let input = DraftInput {
        customer_id: data.customer_id,
        attention_id: attention_if_valid(conn, data.customer_id, data.attention_id)?,
        invoice_date: today,
        service_time: service_period(due, data.interval_months, data.period_mode)?,
        payment_days: data.payment_days,
        buyer_reference: data.buyer_reference.clone(),
        order_reference: data.order_reference.clone(),
        intro_text: data.intro_text.clone(),
        closing_text: data.closing_text.clone(),
        lines: data.lines.clone(),
        payment_method_ids: data.payment_method_ids.clone(),
        project_id: data.project_id.filter(|_| project_open),
        time_report: false,
        expected_updated_at: None,
        custom: None,
    };
    let next = on_day(
        add_months(month_start(due), data.interval_months)?,
        data.day,
    );
    let mut advanced = data.clone();
    advanced.next_date = next;
    atomic(conn, || {
        let id = Uuid::now_v7();
        insert_invoice(
            conn,
            NewInvoice {
                id,
                status: InvoiceStatus::Draft,
                kind: InvoiceKind::Invoice,
                cancels_id: None,
                input: &input,
            },
        )?;
        conn.execute(
            "UPDATE invoices SET recurring_id = ?2 WHERE id = ?1",
            params![id.to_string(), r.id.to_string()],
        )?;
        store(conn, r.id, &advanced)
    })?;
    r.data = advanced;
    Ok(())
}

impl RecurringService<'_> {
    pub fn list(&self) -> Result<Vec<Recurring>> {
        let mut all = load_all(&self.core.conn())?;
        all.sort_by(|a, b| {
            (a.data.next_date, a.data.name.to_lowercase())
                .cmp(&(b.data.next_date, b.data.name.to_lowercase()))
        });
        Ok(all)
    }

    pub fn get(&self, id: Uuid) -> Result<Recurring> {
        load(&self.core.conn(), id)
    }

    pub fn create(&self, input: RecurringInput) -> Result<Recurring> {
        let conn = self.core.conn();
        let input = prepare(&conn, input, None)?;
        let id = Uuid::now_v7();
        store(&conn, id, &input)?;
        load(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: RecurringInput) -> Result<Recurring> {
        let conn = self.core.conn();
        let current = load(&conn, id)?;
        let input = prepare(&conn, input, current.data.project_id)?;
        store(&conn, id, &input)?;
        load(&conn, id)
    }

    /// Erzeugte Rechnungen bleiben erhalten.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load(&conn, id)?;
        conn.execute(
            "DELETE FROM recurring_invoices WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    }

    /// Vorbelegung aus einer Rechnung; gespeichert wird erst mit `create`.
    pub fn from_invoice(&self, invoice_id: Uuid, today: NaiveDate) -> Result<RecurringInput> {
        let src = self.core.invoices().get(invoice_id)?;
        if src.kind != InvoiceKind::Invoice {
            return Err(CoreError::invalid(
                "kind",
                "Nur normale Rechnungen können als Vorlage dienen",
            ));
        }
        let lines: Vec<LineInput> = self.core.invoices().stored_line_inputs(invoice_id)?;
        let next_date = add_months(today, 1)?;
        Ok(RecurringInput {
            name: src.customer_name,
            customer_id: src.customer_id,
            attention_id: src.attention_id,
            project_id: src.project_id,
            lines,
            intro_text: src.intro_text,
            closing_text: src.closing_text,
            payment_days: src.payment_days,
            payment_method_ids: src.payment_method_ids,
            buyer_reference: src.buyer_reference,
            order_reference: src.order_reference,
            interval_months: 1,
            day: Some(next_date.day()),
            next_date,
            end_date: None,
            active: true,
            period_mode: PeriodMode::Previous,
        })
    }

    /// Legt für jeden fälligen Termin (auch verpasste) einen Entwurf an; gibt deren Zahl zurück.
    pub fn generate(&self, today: NaiveDate) -> Result<u32> {
        let conn = self.core.conn();
        let mut created = 0;
        for mut r in load_all(&conn)? {
            while r.data.active
                && r.problem.is_none()
                && r.data.next_date <= today
                && r.data.end_date.is_none_or(|end| r.data.next_date <= end)
            {
                create_due(&conn, &mut r, today)?;
                created += 1;
            }
        }
        Ok(created)
    }
}
