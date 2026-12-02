use super::Core;
use super::customer::load_customer;
use super::settings::load_settings;
use crate::calc::{LineCalcInput, Totals, compute_totals};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::customer::Customer;
use crate::model::offer::*;
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::money::validate_scale;
use chrono::{Days, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub struct OfferService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "id, number, status, customer_id, project_id, offer_date, valid_until, title, \
    intro_text, closing_text, snapshot, accepted_at, created_at, updated_at";

fn conv<E: std::error::Error + Send + Sync + 'static>(e: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn dec(r: &Row, i: usize) -> rusqlite::Result<Decimal> {
    Decimal::from_str(&r.get::<_, String>(i)?).map_err(conv)
}

fn date(r: &Row, i: usize) -> rusqlite::Result<NaiveDate> {
    NaiveDate::from_str(&r.get::<_, String>(i)?).map_err(conv)
}

fn opt_uuid(r: &Row, i: usize) -> rusqlite::Result<Option<Uuid>> {
    r.get::<_, Option<String>>(i)?
        .map(|s| parse_uuid(&s))
        .transpose()
}

struct Header {
    offer: Offer,
    snapshot: Option<String>,
}

fn header_from_row(r: &Row) -> rusqlite::Result<Header> {
    let status = OfferStatus::parse(&r.get::<_, String>(2)?);
    Ok(Header {
        offer: Offer {
            id: parse_uuid(&r.get::<_, String>(0)?)?,
            number: r.get(1)?,
            status,
            state: OfferState::Draft,
            customer_id: parse_uuid(&r.get::<_, String>(3)?)?,
            customer_name: String::new(),
            project_id: opt_uuid(r, 4)?,
            project_name: None,
            offer_date: date(r, 5)?,
            valid_until: date(r, 6)?,
            title: r.get(7)?,
            intro_text: r.get(8)?,
            closing_text: r.get(9)?,
            lines: Vec::new(),
            totals: Totals::default(),
            accepted_at: r
                .get::<_, Option<String>>(11)?
                .map(|s| parse_ts(&s))
                .transpose()?,
            invoice_ids: Vec::new(),
            confirmations: Vec::new(),
            created_at: parse_ts(&r.get::<_, String>(12)?)?,
            updated_at: parse_ts(&r.get::<_, String>(13)?)?,
        },
        snapshot: r.get(10)?,
    })
}

fn load_lines(conn: &Connection, id: Uuid) -> Result<Vec<OfferLine>> {
    let mut stmt = conn.prepare(
        "SELECT id, position, kind, article_id, title, description, quantity, unit_code, unit_price,
                tax_rate, optional, accepted
         FROM offer_lines WHERE offer_id = ?1 ORDER BY position",
    )?;
    let lines = stmt
        .query_map([id.to_string()], |r| {
            Ok(OfferLine {
                id: parse_uuid(&r.get::<_, String>(0)?)?,
                position: r.get(1)?,
                kind: OfferLineKind::parse(&r.get::<_, String>(2)?),
                article_id: opt_uuid(r, 3)?,
                title: r.get(4)?,
                description: r.get(5)?,
                quantity: dec(r, 6)?,
                unit_code: r.get(7)?,
                unit_price: dec(r, 8)?,
                tax_rate: dec(r, 9)?,
                optional: r.get(10)?,
                accepted: r.get(11)?,
                net: Decimal::ZERO,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lines)
}

/// Summen über die zählenden Positionen; jede Item-Position bekommt ihren Netto.
pub(crate) fn offer_totals(
    lines: &mut [OfferLine],
    customer: &Customer,
    small_business: bool,
    accepted: bool,
) -> Totals {
    let counting: Vec<usize> = (0..lines.len())
        .filter(|i| lines[*i].counts(accepted))
        .collect();
    let inputs: Vec<LineCalcInput> = counting
        .iter()
        .map(|i| LineCalcInput {
            quantity: lines[*i].quantity,
            unit_price: lines[*i].unit_price,
            tax_rate: lines[*i].tax_rate,
        })
        .collect();
    let totals = compute_totals(&inputs, customer.tax_mode, small_business);
    for l in lines.iter_mut() {
        l.net = if l.kind == OfferLineKind::Item {
            crate::money::round2(l.quantity * l.unit_price)
        } else {
            Decimal::ZERO
        };
    }
    for (i, net) in counting.iter().zip(&totals.line_nets) {
        lines[*i].net = *net;
    }
    totals
}

pub(crate) fn load_offer(conn: &Connection, id: Uuid, today: NaiveDate) -> Result<Offer> {
    let header = conn.query_row(
        &format!("SELECT {COLUMNS} FROM offers WHERE id = ?1"),
        [id.to_string()],
        header_from_row,
    )?;
    let mut offer = header.offer;
    if let Some(json) = header.snapshot {
        let snap: OfferSnapshot = serde_json::from_str(&json)?;
        offer.customer_name = snap.customer.display_name();
        offer.project_name = snap.project_name;
        offer.lines = snap.lines;
        offer.totals = snap.totals;
    } else {
        let customer = load_customer(conn, offer.customer_id)?;
        let settings = load_settings(conn)?;
        offer.lines = load_lines(conn, id)?;
        offer.totals = offer_totals(&mut offer.lines, &customer, settings.small_business, false);
        offer.customer_name = customer.display_name();
        if let Some(pid) = offer.project_id {
            offer.project_name = Some(super::project::load_project(conn, pid)?.name);
        }
    }
    offer.state = derive_state(&offer, today);
    Ok(offer)
}

pub(crate) fn derive_state(offer: &Offer, today: NaiveDate) -> OfferState {
    match offer.status {
        OfferStatus::Draft => OfferState::Draft,
        OfferStatus::Open if offer.valid_until < today => OfferState::Expired,
        OfferStatus::Open => OfferState::Open,
        OfferStatus::Accepted => OfferState::Accepted,
        OfferStatus::Rejected => OfferState::Rejected,
    }
}

fn validate(conn: &Connection, input: &OfferInput) -> Result<()> {
    load_customer(conn, input.customer_id)?;
    let rates = load_settings(conn)?.tax_rates;
    let mut issues = Vec::new();
    if input.valid_until < input.offer_date {
        issues.push(ValidationIssue::new(
            "validUntil",
            "Gültig bis liegt vor dem Angebotsdatum",
        ));
    }
    if let Err(CoreError::Validation(mut v)) =
        super::invoice::check_project(conn, input.customer_id, input.project_id, None, true)
    {
        issues.append(&mut v);
    }
    for (i, l) in input.lines.iter().enumerate() {
        if l.kind != OfferLineKind::Item {
            continue;
        }
        for r in [
            validate_scale(l.quantity, 3, &format!("lines.{i}.quantity")),
            validate_scale(l.unit_price, 4, &format!("lines.{i}.unitPrice")),
        ] {
            if let Err(CoreError::Validation(mut v)) = r {
                issues.append(&mut v);
            }
        }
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

fn insert_lines(conn: &Connection, offer_id: Uuid, lines: &[OfferLineInput]) -> Result<()> {
    conn.execute(
        "DELETE FROM offer_lines WHERE offer_id = ?1",
        [offer_id.to_string()],
    )?;
    for (i, l) in lines.iter().enumerate() {
        let item = l.kind == OfferLineKind::Item;
        let zero = |d: Decimal| if item { d } else { Decimal::ZERO };
        conn.execute(
            "INSERT INTO offer_lines (id, offer_id, position, kind, article_id, title, description, quantity,
                unit_code, unit_price, tax_rate, optional, accepted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)",
            params![
                Uuid::now_v7().to_string(),
                offer_id.to_string(),
                i as u32 + 1,
                l.kind.as_str(),
                l.article_id.map(|a| a.to_string()),
                l.title.trim(),
                l.description,
                zero(l.quantity).normalize().to_string(),
                l.unit_code,
                zero(l.unit_price).normalize().to_string(),
                l.tax_rate.normalize().to_string(),
                item && l.optional,
            ],
        )?;
    }
    Ok(())
}

fn today_local() -> NaiveDate {
    chrono::Local::now().date_naive()
}

impl OfferService<'_> {
    pub fn get(&self, id: Uuid) -> Result<Offer> {
        load_offer(&self.core.conn(), id, today_local())
    }

    pub fn create_draft(&self, customer_id: Uuid, today: NaiveDate) -> Result<Offer> {
        let conn = self.core.conn();
        load_customer(&conn, customer_id)?;
        let settings = load_settings(&conn)?;
        let id = Uuid::now_v7();
        let t = ts(now());
        conn.execute(
            &format!(
                "INSERT INTO offers ({COLUMNS}) VALUES (?1, NULL, 'draft', ?2, NULL, ?3, ?4, '', ?5, ?6, NULL, NULL, ?7, ?7)"
            ),
            params![
                id.to_string(),
                customer_id.to_string(),
                today.to_string(),
                (today + Days::new(settings.offer_valid_days as u64)).to_string(),
                settings.offer_intro_text,
                settings.offer_closing_text,
                t
            ],
        )?;
        load_offer(&conn, id, today)
    }

    pub fn update_draft(&self, id: Uuid, input: OfferInput) -> Result<Offer> {
        let mut conn = self.core.conn();
        let current = load_offer(&conn, id, today_local())?;
        if !matches!(current.status, OfferStatus::Draft | OfferStatus::Open) {
            return Err(CoreError::invalid(
                "status",
                "Angenommene oder abgelehnte Angebote können nicht mehr geändert werden",
            ));
        }
        if input
            .expected_updated_at
            .is_some_and(|t| t != current.updated_at)
        {
            return Err(CoreError::invalid(
                "updatedAt",
                "Das Angebot wurde inzwischen geändert – bitte neu laden",
            ));
        }
        validate(&conn, &input)?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE offers SET customer_id=?2, project_id=?3, offer_date=?4, valid_until=?5, title=?6,
             intro_text=?7, closing_text=?8, updated_at=?9 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_id.to_string(),
                input.project_id.map(|p| p.to_string()),
                input.offer_date.to_string(),
                input.valid_until.to_string(),
                input.title.trim(),
                input.intro_text,
                input.closing_text,
                ts(now())
            ],
        )?;
        insert_lines(&tx, id, &input.lines)?;
        tx.commit()?;
        load_offer(&conn, id, today_local())
    }

    pub fn delete_draft(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        let offer = load_offer(&conn, id, today_local())?;
        if offer.status != OfferStatus::Draft {
            return Err(CoreError::invalid(
                "status",
                "Nur Entwürfe können gelöscht werden – abgeschlossene Angebote stattdessen ablehnen",
            ));
        }
        conn.execute("DELETE FROM offers WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }
}

#[allow(dead_code)]
fn exists(conn: &Connection, sql: &str, id: Uuid) -> Result<bool> {
    Ok(conn
        .query_row(sql, [id.to_string()], |r| r.get::<_, i64>(0))
        .optional()?
        .unwrap_or(0)
        > 0)
}
