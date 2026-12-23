use super::Core;
use super::custom_fields::{copy_values, snapshot_fields, write_values};
use super::customer::{
    attention_if_valid, check_recipient, document_buyer, load_customer, settle_recipient,
};
use super::settings::load_settings;
use super::system_fields::{missing, reject_missing};
use crate::calc::{LineCalcInput, compute_totals};
use crate::custom_text::{PlaceholderValues, document_values, resolve};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::CustomModel;
use crate::model::invoice::*;
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::money::validate_scale;
use crate::period::{Period, previous_full_month, shift_date, shift_period};
use chrono::{Days, NaiveDate};
use rusqlite::{Connection, Row, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub struct InvoiceService<'a> {
    pub(crate) core: &'a Core,
}

fn conv<E: std::error::Error + Send + Sync + 'static>(e: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn dec(r: &Row, i: usize) -> rusqlite::Result<Decimal> {
    Decimal::from_str(&r.get::<_, String>(i)?).map_err(conv)
}

fn date(s: &str) -> rusqlite::Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(conv)
}

pub(crate) fn due_date(invoice_date: NaiveDate, payment_days: u32) -> NaiveDate {
    invoice_date + Days::new(payment_days as u64)
}

const COLUMNS: &str = "id, status, kind, number, cancels_id, cancelled_by_id, customer_id, invoice_date, service_time, \
    payment_days, buyer_reference, order_reference, intro_text, closing_text, snapshot, pdf_file, pdf_sha256, \
    issued_at, paid_on, created_at, updated_at, payment_methods, xml_file, project_id, time_report, offer_id, attention_id";

struct Header {
    inv: Invoice,
    snapshot_json: Option<String>,
}

fn header_from_row(r: &Row) -> rusqlite::Result<Header> {
    let opt_uuid = |i: usize| -> rusqlite::Result<Option<Uuid>> {
        r.get::<_, Option<String>>(i)?
            .map(|s| parse_uuid(&s))
            .transpose()
    };
    let invoice_date = date(&r.get::<_, String>(7)?)?;
    let payment_days: u32 = r.get(9)?;
    let service_time: ServiceTime = serde_json::from_str(&r.get::<_, String>(8)?).map_err(conv)?;
    Ok(Header {
        inv: Invoice {
            id: parse_uuid(&r.get::<_, String>(0)?)?,
            status: InvoiceStatus::parse(&r.get::<_, String>(1)?),
            kind: InvoiceKind::parse(&r.get::<_, String>(2)?),
            number: r.get(3)?,
            cancels_id: opt_uuid(4)?,
            cancelled_by_id: opt_uuid(5)?,
            customer_id: parse_uuid(&r.get::<_, String>(6)?)?,
            attention_id: opt_uuid(26)?,
            invoice_date,
            service_time,
            payment_days,
            due_date: due_date(invoice_date, payment_days),
            buyer_reference: r.get(10)?,
            order_reference: r.get(11)?,
            intro_text: r.get(12)?,
            closing_text: r.get(13)?,
            lines: Vec::new(),
            totals: Default::default(),
            payment_method_ids: serde_json::from_str(&r.get::<_, String>(21)?).map_err(conv)?,
            customer_name: String::new(),
            project_id: opt_uuid(23)?,
            project_name: None,
            time_report: r.get(24)?,
            offer_id: opt_uuid(25)?,
            deductions: Vec::new(),
            amount_due: Decimal::ZERO,
            snapshot: None,
            pdf_file: r.get(15)?,
            pdf_sha256: r.get(16)?,
            xml_file: r.get(22)?,
            issued_at: r
                .get::<_, Option<String>>(17)?
                .map(|s| parse_ts(&s))
                .transpose()?,
            paid_on: r
                .get::<_, Option<String>>(18)?
                .map(|s| date(&s))
                .transpose()?,
            created_at: parse_ts(&r.get::<_, String>(19)?)?,
            updated_at: parse_ts(&r.get::<_, String>(20)?)?,
        },
        snapshot_json: r.get(14)?,
    })
}

fn load_lines(conn: &Connection, id: Uuid) -> Result<Vec<Line>> {
    let mut stmt = conn.prepare(
        "SELECT id, position, article_id, title, description, quantity, unit_code, unit_price, tax_rate, time_entry_ids, offer_line_id, quantity_locked
         FROM invoice_lines WHERE invoice_id = ?1 ORDER BY position",
    )?;
    let lines = stmt
        .query_map([id.to_string()], |r| {
            Ok(Line {
                id: parse_uuid(&r.get::<_, String>(0)?)?,
                position: r.get(1)?,
                article_id: r
                    .get::<_, Option<String>>(2)?
                    .map(|s| parse_uuid(&s))
                    .transpose()?,
                title: r.get(3)?,
                description: r.get(4)?,
                quantity: dec(r, 5)?,
                unit_code: r.get(6)?,
                unit_price: dec(r, 7)?,
                tax_rate: dec(r, 8)?,
                net: Decimal::ZERO,
                time_entry_ids: serde_json::from_str(&r.get::<_, String>(9)?).map_err(conv)?,
                offer_line_id: r
                    .get::<_, Option<String>>(10)?
                    .map(|s| parse_uuid(&s))
                    .transpose()?,
                quantity_locked: r.get::<_, i64>(11)? != 0,
                kind: Default::default(),
                optional: false,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lines)
}

pub(crate) fn calc_inputs(lines: &[Line]) -> Vec<LineCalcInput> {
    lines
        .iter()
        .map(|l| LineCalcInput {
            quantity: l.quantity,
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
        })
        .collect()
}

pub(crate) fn load_invoice(conn: &Connection, id: Uuid) -> Result<Invoice> {
    let header = conn.query_row(
        &format!("SELECT {COLUMNS} FROM invoices WHERE id = ?1"),
        [id.to_string()],
        header_from_row,
    )?;
    let mut inv = header.inv;
    if let Some(json) = header.snapshot_json {
        let snap: InvoiceSnapshot = serde_json::from_str(&json)?;
        inv.lines = snap.lines.clone();
        inv.totals = snap.totals.clone();
        inv.deductions = snap.deductions.clone();
        inv.customer_name = snap.buyer.display_name();
        inv.snapshot = Some(snap);
    } else {
        let customer = load_customer(conn, inv.customer_id)?;
        let settings = load_settings(conn)?;
        inv.lines = load_lines(conn, id)?;
        inv.totals = compute_totals(
            &calc_inputs(&inv.lines),
            customer.tax_mode,
            settings.small_business,
        );
        for (l, net) in inv.lines.iter_mut().zip(&inv.totals.line_nets) {
            l.net = *net;
        }
        inv.customer_name = customer.display_name();
        inv.deductions = draft_deductions(conn, &inv)?;
    }
    inv.amount_due = crate::model::invoice::amount_due(&inv.totals, &inv.deductions);
    if let Some(pid) = inv.project_id {
        inv.project_name = Some(conn.query_row(
            "SELECT name FROM projects WHERE id = ?1",
            [pid.to_string()],
            |r| r.get(0),
        )?);
    }
    Ok(inv)
}

/// Abzüge eines Entwurfs: die Schlussrechnung zieht die bezahlten Abschläge ihres Angebots ab,
/// der Storno einer Schlussrechnung spiegelt deren eingefrorene Abzüge.
fn draft_deductions(conn: &Connection, inv: &Invoice) -> Result<Vec<Deduction>> {
    match (inv.kind, inv.offer_id, inv.cancels_id) {
        (InvoiceKind::Final, Some(oid), _) => paid_installments(conn, oid),
        (InvoiceKind::Cancellation, _, Some(orig)) => {
            let json: Option<String> = conn.query_row(
                "SELECT snapshot FROM invoices WHERE id = ?1",
                [orig.to_string()],
                |r| r.get(0),
            )?;
            let Some(json) = json else {
                return Ok(Vec::new());
            };
            let snap: InvoiceSnapshot = serde_json::from_str(&json)?;
            Ok(snap.deductions.iter().map(Deduction::negated).collect())
        }
        _ => Ok(Vec::new()),
    }
}

pub(crate) fn paid_installments(conn: &Connection, offer_id: Uuid) -> Result<Vec<Deduction>> {
    let ids: Vec<String> = conn
        .prepare(
            "SELECT id FROM invoices WHERE offer_id = ?1 AND kind = 'installment' AND status = 'paid'
             ORDER BY invoice_date, number",
        )?
        .query_map([offer_id.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ids.iter()
        .map(|id| {
            let inv = load_invoice(conn, parse_uuid(id)?)?;
            Ok(Deduction {
                invoice_id: inv.id,
                number: inv.number.clone().unwrap_or_default(),
                invoice_date: inv.invoice_date,
                paid_on: inv.paid_on.unwrap_or(inv.invoice_date),
                net: inv.totals.net_total,
                groups: inv.totals.groups.clone(),
                gross: inv.totals.gross_total,
            })
        })
        .collect()
}

/// Übernimmt das zugeordnete Projekt in den Snapshot. Eine Stornorechnung übernimmt das Projekt
/// aus dem Snapshot der stornierten Rechnung, damit spätere Umbenennungen nicht durchschlagen.
pub(crate) fn attach_project(
    conn: &Connection,
    inv: &Invoice,
    snap: &mut InvoiceSnapshot,
) -> Result<()> {
    if inv.kind == InvoiceKind::Cancellation
        && let Some(orig) = inv.cancels_id
    {
        snap.project = load_invoice(conn, orig)?.snapshot.and_then(|s| s.project);
        return Ok(());
    }
    snap.project = match inv.project_id {
        Some(pid) => {
            let p = super::project::load_project(conn, pid)?;
            Some(SnapshotProject {
                name: p.name,
                number: p.number,
            })
        }
        None => None,
    };
    Ok(())
}

/// Übernimmt die an die Rechnung gebundenen Zeiteinträge als Stundennachweis.
pub(crate) fn attach_time_report(
    conn: &Connection,
    inv: &Invoice,
    snap: &mut InvoiceSnapshot,
) -> Result<()> {
    snap.time_report = None;
    snap.billing_increment = None;
    if !inv.time_report || inv.kind != InvoiceKind::Invoice {
        return Ok(());
    }
    let mut stmt = conn.prepare(
        "SELECT t.date, COALESCE(a.title, ''), t.note, t.minutes FROM time_entries t
         LEFT JOIN articles a ON a.id = t.article_id
         WHERE t.invoice_id = ?1 AND t.quantity IS NULL ORDER BY t.date, t.created_at",
    )?;
    let entries = stmt
        .query_map([inv.id.to_string()], |r| {
            Ok(SnapshotTimeEntry {
                date: date(&r.get::<_, String>(0)?)?,
                service: r.get(1)?,
                note: r.get(2)?,
                minutes: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if entries.is_empty() {
        return Ok(());
    }
    snap.billing_increment = conn.query_row(
        "SELECT billing_increment FROM invoices WHERE id = ?1",
        [inv.id.to_string()],
        |r| r.get(0),
    )?;
    snap.time_report = Some(entries);
    Ok(())
}

/// Rechnungen aus einem Angebot nennen das Angebot im Infoblock.
pub(crate) fn attach_offer(
    conn: &Connection,
    inv: &Invoice,
    snap: &mut InvoiceSnapshot,
) -> Result<()> {
    if let Some(oid) = inv.offer_id {
        let (number, date): (Option<String>, String) = conn.query_row(
            "SELECT number, offer_date FROM offers WHERE id = ?1",
            [oid.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        snap.offer_number = number;
        snap.offer_date = Some(self::date(&date)?);
    }
    Ok(())
}

/// Datensätze, deren eigene Felder auf der Rechnung erscheinen: Kontakt, Projekt (falls
/// zugeordnet) und die Rechnung selbst, in dieser Reihenfolge.
pub(crate) fn custom_records(inv: &Invoice) -> [(CustomModel, Option<Uuid>); 3] {
    [
        (CustomModel::Customer, Some(inv.customer_id)),
        (CustomModel::Project, inv.project_id),
        (CustomModel::Invoice, Some(inv.id)),
    ]
}

/// Löst die Platzhalter in Einleitungs- und Schlusstext auf. Ein Text mit unbekanntem
/// Platzhalter bleibt unverändert; zurück kommt je Text (`introText`, `closingText`) die Liste
/// der unbekannten Platzhalter.
pub(crate) fn resolve_texts(
    values: &PlaceholderValues,
    intro: &mut String,
    closing: &mut String,
) -> Vec<(&'static str, Vec<String>)> {
    let mut unknown = Vec::new();
    for (field, text) in [("introText", intro), ("closingText", closing)] {
        match resolve(text, values) {
            Ok(r) => *text = r,
            Err(u) => unknown.push((field, u)),
        }
    }
    unknown
}

/// Hinweis „Unbekanntes Feld: {kunde.x}“ je Text mit unbekannten Platzhaltern.
pub(crate) fn unknown_placeholder_issues(
    unknown: &[(&'static str, Vec<String>)],
) -> Vec<ValidationIssue> {
    unknown
        .iter()
        .map(|(field, names)| {
            let list = names
                .iter()
                .map(|n| format!("{{{n}}}"))
                .collect::<Vec<_>>()
                .join(", ");
            let label = if names.len() == 1 {
                "Unbekanntes Feld"
            } else {
                "Unbekannte Felder"
            };
            ValidationIssue::new(*field, format!("{label}: {list}"))
        })
        .collect()
}

fn fill_period_variables(inv: &Invoice, snap: &mut InvoiceSnapshot) {
    let fill = |text: &mut String| {
        *text = crate::period_text::fill(text, &inv.service_time, inv.invoice_date);
    };
    fill(&mut snap.intro_text);
    fill(&mut snap.closing_text);
    for line in &mut snap.lines {
        fill(&mut line.title);
        fill(&mut line.description);
    }
}

/// Friert die eigenen Felder von Kontakt, Projekt und Rechnung ein und löst die Platzhalter
/// in Einleitungs- und Schlusstext auf. Gibt die unbekannten Platzhalter zurück; `strict`
/// (Stellen) macht sie zum Fehler, sonst (Vorschau) bleibt der betroffene Text unaufgelöst.
/// Eine Stornorechnung übernimmt die eingefrorenen Felder der stornierten Rechnung; ihre Texte
/// stammen schon aus deren Snapshot und werden nicht erneut aufgelöst.
pub(crate) fn attach_custom(
    conn: &Connection,
    inv: &Invoice,
    snap: &mut InvoiceSnapshot,
    strict: bool,
) -> Result<Vec<String>> {
    if inv.kind == InvoiceKind::Cancellation
        && let Some(orig) = inv.cancels_id
    {
        snap.custom_fields = load_invoice(conn, orig)?
            .snapshot
            .map(|s| s.custom_fields)
            .unwrap_or_default();
        return Ok(Vec::new());
    }
    let records = custom_records(inv);
    fill_period_variables(inv, snap);
    snap.custom_fields = snapshot_fields(conn, &records, &snap.currency)?;
    let values = document_values(conn, &records, inv.attention_id, &snap.currency)?;
    let unknown = resolve_texts(&values, &mut snap.intro_text, &mut snap.closing_text);
    if strict && !unknown.is_empty() {
        return Err(CoreError::Validation(unknown_placeholder_issues(&unknown)));
    }
    Ok(unknown.into_iter().flat_map(|(_, u)| u).collect())
}

/// Prüft eine Projektzuordnung. `current` ist die bisherige Zuordnung: sie bleibt gültig,
/// auch wenn das Projekt inzwischen abgeschlossen ist.
pub(crate) fn check_project(
    conn: &Connection,
    customer_id: Uuid,
    project_id: Option<Uuid>,
    current: Option<Uuid>,
    require_active: bool,
) -> Result<()> {
    let Some(pid) = project_id else {
        return Ok(());
    };
    let project = super::project::load_project(conn, pid)?;
    if project.customer_id != customer_id {
        return Err(CoreError::invalid(
            "projectId",
            "Projekt gehört zu einem anderen Kunden",
        ));
    }
    if require_active
        && current != Some(pid)
        && project.status == crate::model::project::ProjectStatus::Closed
    {
        return Err(CoreError::invalid("projectId", "Projekt ist abgeschlossen"));
    }
    Ok(())
}

pub(crate) fn require_draft(inv: &Invoice) -> Result<()> {
    if inv.status != InvoiceStatus::Draft {
        Err(CoreError::NotDraft)
    } else {
        Ok(())
    }
}

pub(crate) fn validate_lines(lines: &[LineInput], rates: &[Decimal]) -> Result<()> {
    let mut issues = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let mut check = |r: Result<()>| {
            if let Err(CoreError::Validation(mut v)) = r {
                issues.append(&mut v);
            }
        };
        check(validate_scale(
            l.quantity,
            3,
            &format!("lines.{i}.quantity"),
        ));
        check(validate_scale(
            l.unit_price,
            4,
            &format!("lines.{i}.unitPrice"),
        ));
        if !rates.contains(&l.tax_rate) {
            issues.push(ValidationIssue::new(
                format!("lines.{i}.taxRate"),
                "unbekannter Steuersatz",
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

pub(crate) fn insert_lines(conn: &Connection, invoice_id: Uuid, lines: &[LineInput]) -> Result<()> {
    conn.execute(
        "DELETE FROM invoice_lines WHERE invoice_id = ?1",
        [invoice_id.to_string()],
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO invoice_lines (id, invoice_id, position, article_id, title, description, quantity, unit_code, unit_price, tax_rate, time_entry_ids, offer_line_id, quantity_locked)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for (i, l) in lines.iter().enumerate() {
        stmt.execute(params![
            Uuid::now_v7().to_string(),
            invoice_id.to_string(),
            i as u32 + 1,
            l.article_id.map(|a| a.to_string()),
            l.title.trim(),
            l.description,
            l.quantity.normalize().to_string(),
            l.unit_code,
            l.unit_price.normalize().to_string(),
            l.tax_rate.normalize().to_string(),
            serde_json::to_string(&l.time_entry_ids)?,
            l.offer_line_id.map(|o| o.to_string()),
            l.quantity_locked,
        ])?;
    }
    Ok(())
}

/// Prüft die Stunden-Positionen eines Entwurfs gegen die Zeiteinträge und setzt ihre Menge.
/// Einträge dürfen nur offen oder schon an diese Rechnung gebunden sein.
fn prepare_time_lines(
    conn: &Connection,
    invoice_id: Uuid,
    current: &Invoice,
    input: &mut DraftInput,
) -> Result<Option<u32>> {
    let has_time = input.lines.iter().any(|l| !l.time_entry_ids.is_empty());
    if !has_time {
        return Ok(None);
    }
    if input.customer_id != current.customer_id {
        return Err(CoreError::invalid(
            "customerId",
            "Erst die Stunden-Positionen entfernen",
        ));
    }
    if input.project_id != current.project_id {
        return Err(CoreError::invalid(
            "projectId",
            "Erst die Stunden-Positionen entfernen",
        ));
    }
    let Some(project_id) = input.project_id else {
        return Err(CoreError::invalid("lines", "Zeit gehört zu keinem Projekt"));
    };
    let increment = super::project::load_project(conn, project_id)?.billing_increment_minutes;
    let mut seen = std::collections::HashSet::new();
    for line in input
        .lines
        .iter_mut()
        .filter(|l| !l.time_entry_ids.is_empty())
    {
        let mut minutes = Vec::new();
        let mut quantities: Vec<Decimal> = Vec::new();
        let mut unit: Option<String> = None;
        for entry_id in &line.time_entry_ids {
            if !seen.insert(*entry_id) {
                return Err(CoreError::invalid(
                    "lines",
                    "Zeit ist doppelt in der Rechnung",
                ));
            }
            let e = super::time::load_entry(conn, *entry_id)?;
            if e.project_id != project_id {
                return Err(CoreError::invalid(
                    "lines",
                    "Zeit gehört zu einem anderen Projekt",
                ));
            }
            if !e.billable || e.running_since.is_some() {
                return Err(CoreError::invalid("lines", "Zeit ist nicht abrechenbar"));
            }
            if e.invoice_id.is_some_and(|i| i != invoice_id) {
                return Err(CoreError::invalid("lines", "Zeit ist bereits abgerechnet"));
            }
            match e.quantity {
                Some(q) => {
                    quantities.push(q);
                    if unit.is_none() {
                        unit = e
                            .article_id
                            .and_then(|a| super::time::article_unit(conn, a));
                    }
                }
                None => minutes.push(e.minutes),
            }
        }
        if !quantities.is_empty() && !minutes.is_empty() {
            return Err(CoreError::invalid(
                "lines",
                "Zeit und Mengen gehören in getrennte Positionen",
            ));
        }
        if line.quantity_locked {
            continue;
        }
        if quantities.is_empty() {
            line.quantity = super::time::billed_hours(&minutes, increment);
            line.unit_code = "HUR".into();
        } else {
            line.quantity = quantities.iter().sum();
            if let Some(u) = unit {
                line.unit_code = u;
            }
        }
    }
    Ok(Some(increment))
}

/// Bindet die Einträge der Positionen an die Rechnung und gibt nicht mehr enthaltene frei.
fn bind_time_entries(conn: &Connection, invoice_id: Uuid, lines: &[LineInput]) -> Result<()> {
    let ids: Vec<String> = lines
        .iter()
        .flat_map(|l| l.time_entry_ids.iter().map(|id| id.to_string()))
        .collect();
    conn.execute(
        "UPDATE time_entries SET invoice_id = NULL WHERE invoice_id = ?1 AND id NOT IN (SELECT value FROM json_each(?2))",
        params![invoice_id.to_string(), serde_json::to_string(&ids)?],
    )?;
    conn.execute(
        "UPDATE time_entries SET invoice_id = ?1 WHERE id IN (SELECT value FROM json_each(?2))",
        params![invoice_id.to_string(), serde_json::to_string(&ids)?],
    )?;
    Ok(())
}

pub(crate) struct NewInvoice<'a> {
    pub id: Uuid,
    pub status: InvoiceStatus,
    pub kind: InvoiceKind,
    pub cancels_id: Option<Uuid>,
    pub input: &'a DraftInput,
}

pub(crate) fn insert_invoice(conn: &Connection, n: NewInvoice) -> Result<()> {
    let t = ts(now());
    conn.execute(
        "INSERT INTO invoices (id, status, kind, cancels_id, customer_id, invoice_date, service_time, payment_days,
         buyer_reference, order_reference, intro_text, closing_text, created_at, updated_at, payment_methods, project_id, time_report,
         attention_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13, ?14, ?15, ?16, ?17)",
        params![
            n.id.to_string(),
            n.status.as_str(),
            n.kind.as_str(),
            n.cancels_id.map(|c| c.to_string()),
            n.input.customer_id.to_string(),
            n.input.invoice_date.to_string(),
            serde_json::to_string(&n.input.service_time)?,
            n.input.payment_days,
            n.input.buyer_reference,
            n.input.order_reference,
            n.input.intro_text,
            n.input.closing_text,
            t,
            serde_json::to_string(&n.input.payment_method_ids)?,
            n.input.project_id.map(|p| p.to_string()),
            n.input.time_report,
            n.input.attention_id.map(|a| a.to_string())
        ],
    )?;
    insert_lines(conn, n.id, &n.input.lines)
}

fn link_duplicate_to_offer(conn: &Connection, id: Uuid, offer_id: Option<Uuid>) -> Result<bool> {
    let Some(oid) = offer_id else {
        return Ok(false);
    };
    let (status, mode): (String, Option<String>) = conn.query_row(
        "SELECT status, billing_mode FROM offers WHERE id = ?1",
        [oid.to_string()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if status != "accepted" {
        return Ok(false);
    }
    let mode = crate::model::offer::BillingMode::parse(mode.as_deref());
    Ok(super::offer::claim_for_offer(conn, id, oid, mode)?.is_ok())
}

/// Positionen für eine neue Rechnung (Duplikat): ohne Bindung an Zeiteinträge.
fn to_line_inputs(lines: &[Line]) -> Vec<LineInput> {
    lines
        .iter()
        .map(|l| LineInput {
            article_id: l.article_id,
            title: l.title.clone(),
            description: l.description.clone(),
            quantity: l.quantity,
            unit_code: l.unit_code.clone(),
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
            time_entry_ids: Vec::new(),
            offer_line_id: l.offer_line_id,
            quantity_locked: false,
        })
        .collect()
}

/// Übernimmt das aktuelle Design samt Briefpapier-Bytes in den Snapshot.
/// `strict` (Stellen/Storno): eine fehlende Briefpapier-Datei ist ein Fehler, damit keine
/// Rechnung dauerhaft ohne Briefpapier und mit ausgeblendetem Kopf/Fuß festgeschrieben wird.
pub(crate) fn attach_design(
    core: &Core,
    settings: &crate::model::settings::Settings,
    snap: &mut crate::model::invoice::InvoiceSnapshot,
    strict: bool,
) -> Result<()> {
    use crate::model::invoice::{SnapshotLetterheads, SnapshotLogo};
    let design = settings.design.clone();
    let load =
        |r: &Option<crate::model::design::AssetRef>, field: &str| -> Result<Option<SnapshotLogo>> {
            let Some(r) = r else { return Ok(None) };
            match core.design().load_asset(r) {
                Some(b) => Ok(Some(SnapshotLogo::new(&b, &r.format))),
                None if strict => Err(CoreError::invalid(
                    field,
                    "Briefpapier-Datei fehlt – bitte unter Einstellungen → Design neu hochladen",
                )),
                None => Ok(None),
            }
        };
    let first = load(&design.letterhead_first, "design.letterheadFirst")?;
    let following = load(&design.letterhead_following, "design.letterheadFollowing")?;
    snap.letterheads = (first.is_some() || following.is_some())
        .then_some(SnapshotLetterheads { first, following });
    snap.design = Some(design);
    Ok(())
}

pub(crate) fn load_logo(
    core: &Core,
    settings: &crate::model::settings::Settings,
) -> Option<(Vec<u8>, String)> {
    let file = settings.logo_file.as_ref()?;
    let bytes = std::fs::read(core.data_dir().join(file)).ok()?;
    let ext = file
        .rsplit('.')
        .next()
        .unwrap_or("png")
        .replace("jpeg", "jpg");
    Some((bytes, ext))
}

impl InvoiceService<'_> {
    pub fn preview_pdf(&self, id: Uuid) -> Result<Vec<u8>> {
        let (inv, customer, settings) = {
            let conn = self.core.conn();
            let inv = load_invoice(&conn, id)?;
            if let Some(file) = &inv.pdf_file {
                return Ok(std::fs::read(self.core.data_dir().join(file))?);
            }
            let customer = document_buyer(&conn, inv.customer_id, inv.attention_id)?;
            (inv, customer, load_settings(&conn)?)
        };
        let mut snap = crate::pdf::build_snapshot(&inv, &customer, &settings, "", None);
        {
            let conn = self.core.conn();
            attach_project(&conn, &inv, &mut snap)?;
            attach_time_report(&conn, &inv, &mut snap)?;
            attach_offer(&conn, &inv, &mut snap)?;
            attach_custom(&conn, &inv, &mut snap, false)?;
        }
        attach_design(self.core, &settings, &mut snap, false)?;
        let logo = load_logo(self.core, &settings);
        crate::pdf::render_pdf(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            true,
        )
    }

    pub fn suggested_file_name(&self, id: Uuid) -> Result<String> {
        let inv = load_invoice(&self.core.conn(), id)?;
        let prefix = match inv.kind {
            InvoiceKind::Cancellation => "Stornorechnung",
            InvoiceKind::Installment => "Abschlagsrechnung",
            InvoiceKind::Final => "Schlussrechnung",
            InvoiceKind::Invoice => "Rechnung",
        };
        let number = inv.number.unwrap_or_else(|| "Entwurf".into());
        let safe: String = number
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        Ok(format!("{prefix}-{safe}.pdf"))
    }

    pub fn export_pdf(&self, id: Uuid, target: &std::path::Path) -> Result<()> {
        let inv = load_invoice(&self.core.conn(), id)?;
        let file = inv.pdf_file.ok_or_else(|| {
            CoreError::invalid("pdfFile", "Nur gestellte Rechnungen haben ein PDF")
        })?;
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::copy(self.core.data_dir().join(file), target)?;
        Ok(())
    }

    pub fn preview_svg(&self, id: Uuid) -> Result<Vec<String>> {
        let (snap, draft, settings) = {
            let conn = self.core.conn();
            let inv = load_invoice(&conn, id)?;
            let settings = load_settings(&conn)?;
            match &inv.snapshot {
                Some(s) => (s.clone(), false, settings),
                None => {
                    let customer = document_buyer(&conn, inv.customer_id, inv.attention_id)?;
                    let mut snap = crate::pdf::build_snapshot(&inv, &customer, &settings, "", None);
                    attach_project(&conn, &inv, &mut snap)?;
                    attach_time_report(&conn, &inv, &mut snap)?;
                    attach_offer(&conn, &inv, &mut snap)?;
                    attach_custom(&conn, &inv, &mut snap, false)?;
                    attach_design(self.core, &settings, &mut snap, false)?;
                    (snap, true, settings)
                }
            }
        };
        let logo = if draft {
            load_logo(self.core, &settings)
        } else {
            snap.logo.as_ref().map(|l| (l.bytes(), l.format.clone()))
        };
        crate::pdf::render_svg(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            draft,
        )
    }

    pub fn list(&self, status: Option<InvoiceStatus>) -> Result<Vec<InvoiceSummary>> {
        let conn = self.core.conn();
        let ids: Vec<String> = conn
            .prepare("SELECT id FROM invoices ORDER BY (status = 'draft') DESC, issued_at DESC, created_at DESC")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let generated: std::collections::HashSet<String> = conn
            .prepare("SELECT id FROM invoices WHERE recurring_id IS NOT NULL")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for id in ids {
            let inv = load_invoice(
                &conn,
                Uuid::parse_str(&id).map_err(|e| CoreError::Db(e.to_string()))?,
            )?;
            if status.is_some_and(|s| s != inv.status) {
                continue;
            }
            let related_id = inv.cancelled_by_id.or(inv.cancels_id);
            let related_number = match related_id {
                Some(rid) => load_invoice(&conn, rid)?.number,
                None => None,
            };
            out.push(InvoiceSummary {
                due_recurring: inv.status == InvoiceStatus::Draft
                    && generated.contains(&inv.id.to_string()),
                related_id,
                related_number,
                id: inv.id,
                customer_id: inv.customer_id,
                status: inv.status,
                kind: inv.kind,
                number: inv.number,
                customer_name: inv.customer_name,
                invoice_date: inv.invoice_date,
                gross_total: inv.amount_due,
                due_date: inv.due_date,
                paid_on: inv.paid_on,
                project_id: inv.project_id,
                project_name: inv.project_name,
                offer_id: inv.offer_id,
            });
        }
        Ok(out)
    }

    pub fn get(&self, id: Uuid) -> Result<Invoice> {
        load_invoice(&self.core.conn(), id)
    }

    pub fn create_draft(&self, customer_id: Uuid, today: NaiveDate) -> Result<Invoice> {
        reject_missing(missing(CustomModel::Invoice, |k| {
            k == "customerId" && customer_id.is_nil()
        }))?;
        let conn = self.core.conn();
        check_recipient(&conn, customer_id, None)?;
        let customer = load_customer(&conn, customer_id)?;
        let settings = load_settings(&conn)?;
        let Period { from, to } = previous_full_month(today);
        let input = DraftInput {
            customer_id,
            attention_id: None,
            invoice_date: today,
            service_time: ServiceTime::Period { from, to },
            payment_days: customer
                .payment_days
                .unwrap_or(settings.default_payment_days),
            buyer_reference: customer.leitweg_id.clone(),
            order_reference: String::new(),
            intro_text: settings.intro_text.clone(),
            closing_text: settings.closing_text.clone(),
            lines: Vec::new(),
            payment_method_ids: customer.payment_method_ids.clone().unwrap_or_else(|| {
                settings
                    .payment_methods
                    .iter()
                    .filter(|m| m.default_on)
                    .map(|m| m.id)
                    .collect()
            }),
            project_id: None,
            time_report: false,
            expected_updated_at: None,
            custom: None,
        };
        let id = Uuid::now_v7();
        insert_invoice(
            &conn,
            NewInvoice {
                id,
                status: InvoiceStatus::Draft,
                kind: InvoiceKind::Invoice,
                cancels_id: None,
                input: &input,
            },
        )?;
        load_invoice(&conn, id)
    }

    pub fn update_draft(&self, id: Uuid, mut input: DraftInput) -> Result<Invoice> {
        reject_missing(missing(CustomModel::Invoice, |k| input.is_blank(k)))?;
        let mut conn = self.core.conn();
        let current = load_invoice(&conn, id)?;
        require_draft(&current)?;
        if input
            .expected_updated_at
            .is_some_and(|t| t != current.updated_at)
        {
            return Err(CoreError::invalid(
                "updatedAt",
                "Der Entwurf wurde inzwischen geändert – bitte neu laden",
            ));
        }
        input.attention_id = settle_recipient(
            &conn,
            (current.customer_id, current.attention_id),
            input.customer_id,
            input.attention_id,
        )?;
        check_project(
            &conn,
            input.customer_id,
            input.project_id,
            current.project_id,
            true,
        )?;
        // Neu gewähltes Projekt ohne Ansprechpartner: die erste Ansprechperson des Projekts.
        if input.attention_id.is_none()
            && let Some(pid) = input.project_id.filter(|p| Some(*p) != current.project_id)
        {
            input.attention_id = super::project::first_contact(&conn, pid, input.customer_id)?;
        }
        if let ServiceTime::Period { from, to } = &input.service_time
            && from > to
        {
            return Err(CoreError::invalid(
                "serviceTime",
                "Leistungszeitraum endet vor seinem Beginn",
            ));
        }
        let increment = prepare_time_lines(&conn, id, &current, &mut input)?;
        validate_lines(&input.lines, &load_settings(&conn)?.tax_rates)?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE invoices SET customer_id=?2, invoice_date=?3, service_time=?4, payment_days=?5, buyer_reference=?6,
             order_reference=?7, intro_text=?8, closing_text=?9, updated_at=?10, payment_methods=?11, project_id=?12,
             time_report=?13, billing_increment=?14, attention_id=?15 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_id.to_string(),
                input.invoice_date.to_string(),
                serde_json::to_string(&input.service_time)?,
                input.payment_days,
                input.buyer_reference,
                input.order_reference,
                input.intro_text,
                input.closing_text,
                ts(now()),
                serde_json::to_string(&input.payment_method_ids)?,
                input.project_id.map(|p| p.to_string()),
                input.time_report,
                increment,
                input.attention_id.map(|a| a.to_string())
            ],
        )?;
        insert_lines(&tx, id, &input.lines)?;
        bind_time_entries(&tx, id, &input.lines)?;
        // Pflichtfelder der Rechnung blockieren erst das Stellen, nicht das Speichern.
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Invoice, id, values, false)?;
        }
        tx.commit()?;
        load_invoice(&conn, id)
    }

    pub fn delete_draft(&self, id: Uuid) -> Result<()> {
        let mut conn = self.core.conn();
        require_draft(&load_invoice(&conn, id)?)?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM invoices_x WHERE invoice_id = ?1",
            [id.to_string()],
        )?;
        tx.execute("DELETE FROM invoices WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    /// Die gespeicherten Positionen (mit Variablen), nicht die des Snapshots.
    pub(crate) fn stored_line_inputs(&self, id: Uuid) -> Result<Vec<LineInput>> {
        Ok(to_line_inputs(&load_lines(&self.core.conn(), id)?))
    }

    pub fn duplicate(&self, id: Uuid, today: NaiveDate) -> Result<Invoice> {
        let conn = self.core.conn();
        let src = load_invoice(&conn, id)?;
        if src.kind == InvoiceKind::Cancellation {
            return Err(CoreError::invalid(
                "kind",
                "Stornorechnungen können nicht dupliziert werden",
            ));
        }
        if matches!(src.kind, InvoiceKind::Installment | InvoiceKind::Final) {
            return Err(CoreError::invalid(
                "kind",
                "Abschlags- und Schlussrechnungen werden aus dem Angebot erstellt",
            ));
        }
        let customer = load_customer(&conn, src.customer_id)?;
        let settings = load_settings(&conn)?;
        // Die gespeicherten Zeilen, nicht der Snapshot: so behält die Kopie die Variablen.
        let mut lines = load_lines(&conn, id)?;
        if lines.is_empty() {
            lines = src.lines.clone();
        }
        let service_time = match src.service_time {
            st if src.status == InvoiceStatus::Cancelled => st,
            ServiceTime::Period { from, to } => {
                let p = shift_period(Period { from, to });
                ServiceTime::Period {
                    from: p.from,
                    to: p.to,
                }
            }
            ServiceTime::Date { date } => ServiceTime::Date {
                date: shift_date(date),
            },
        };
        let input = DraftInput {
            customer_id: src.customer_id,
            attention_id: attention_if_valid(&conn, src.customer_id, src.attention_id)?,
            invoice_date: today,
            service_time,
            payment_days: customer
                .payment_days
                .unwrap_or(settings.default_payment_days),
            buyer_reference: src.buyer_reference,
            order_reference: src.order_reference,
            intro_text: src.intro_text,
            closing_text: src.closing_text,
            lines: to_line_inputs(&lines),
            payment_method_ids: src.payment_method_ids,
            project_id: src.project_id.filter(|pid| {
                check_project(&conn, src.customer_id, Some(*pid), None, true).is_ok()
            }),
            time_report: false,
            expected_updated_at: None,
            custom: None,
        };
        let new_id = Uuid::now_v7();
        insert_invoice(
            &conn,
            NewInvoice {
                id: new_id,
                status: InvoiceStatus::Draft,
                kind: InvoiceKind::Invoice,
                cancels_id: None,
                input: &input,
            },
        )?;
        // Eigene Werte: aktueller Stand der Quelle, wie bei den Kundendaten.
        copy_values(&conn, CustomModel::Invoice, id, new_id)?;
        // Kopien von Teilrechnungen (und Neuauflagen stornierter Rechnungen) gehören weiter
        // zum Angebot, sonst stünde dort dauerhaft zu viel offen.
        if !link_duplicate_to_offer(&conn, new_id, src.offer_id)? {
            conn.execute(
                "UPDATE invoice_lines SET offer_line_id = NULL WHERE invoice_id = ?1",
                [new_id.to_string()],
            )?;
        }
        load_invoice(&conn, new_id)
    }

    /// Ordnet eine Rechnung (jeden Status) einem Projekt zu oder löst sie. Ändert nur die interne
    /// Verknüpfung, nie PDF, XML oder Snapshot; die verknüpfte Storno-/Originalrechnung folgt.
    pub fn set_project(&self, id: Uuid, project_id: Option<Uuid>) -> Result<Invoice> {
        let inv = load_invoice(&self.core.conn(), id)?;
        self.assign_project(id, project_id, inv.status == InvoiceStatus::Draft)
    }

    /// Wie `set_project`; `require_active` entfällt, wenn Zeit eines abgeschlossenen Projekts
    /// abgerechnet wird.
    pub(crate) fn assign_project(
        &self,
        id: Uuid,
        project_id: Option<Uuid>,
        require_active: bool,
    ) -> Result<Invoice> {
        let mut conn = self.core.conn();
        let inv = load_invoice(&conn, id)?;
        check_project(
            &conn,
            inv.customer_id,
            project_id,
            inv.project_id,
            require_active,
        )?;
        let related: Vec<Uuid> = [Some(id), inv.cancels_id, inv.cancelled_by_id]
            .into_iter()
            .flatten()
            .collect();
        for rid in &related {
            let foreign: i64 = conn.query_row(
                "SELECT COUNT(*) FROM time_entries WHERE invoice_id = ?1 AND project_id IS NOT ?2",
                params![rid.to_string(), project_id.map(|p| p.to_string())],
                |r| r.get(0),
            )?;
            if foreign > 0 {
                return Err(CoreError::invalid(
                    "projectId",
                    "Rechnung enthält erfasste Zeit des Projekts – erst die Stunden-Positionen entfernen",
                ));
            }
        }
        // Entwurf ohne Ansprechpartner bekommt die erste Ansprechperson des neuen Projekts.
        let attention = match project_id {
            Some(pid)
                if inv.status == InvoiceStatus::Draft
                    && inv.attention_id.is_none()
                    && inv.project_id != Some(pid) =>
            {
                super::project::first_contact(&conn, pid, inv.customer_id)?
            }
            _ => None,
        };
        let tx = conn.transaction()?;
        for target in related {
            tx.execute(
                "UPDATE invoices SET project_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![
                    target.to_string(),
                    project_id.map(|p| p.to_string()),
                    ts(now())
                ],
            )?;
        }
        if let Some(a) = attention {
            tx.execute(
                "UPDATE invoices SET attention_id = ?2 WHERE id = ?1",
                params![id.to_string(), a.to_string()],
            )?;
        }
        tx.commit()?;
        load_invoice(&conn, id)
    }
}
