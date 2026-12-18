use super::Core;
use super::custom_fields::{copy_values, required_issues, snapshot_fields, write_values};
use super::customer::{
    address_issue, attention_if_valid, check_recipient, document_buyer, load_customer,
    recipient_issues, require_address, settle_recipient,
};
use super::invoice::{resolve_texts, unknown_placeholder_issues};
use super::offer_pdf::offer_custom_records;
use super::settings::load_settings;
use super::system_fields::{missing, reject_missing};
use crate::calc::{LineCalcInput, Totals, compute_totals};
use crate::custom_text::document_values;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::CustomModel;
use crate::model::customer::Customer;
use crate::model::invoice::{DraftInput, Invoice, InvoiceKind, InvoiceStatus, LineInput};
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
    intro_text, closing_text, snapshot, accepted_at, created_at, updated_at, attention_id";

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
            attention_id: opt_uuid(r, 14)?,
            project_id: opt_uuid(r, 4)?,
            project_name: None,
            offer_date: date(r, 5)?,
            valid_until: date(r, 6)?,
            title: r.get(7)?,
            intro_text: r.get(8)?,
            closing_text: r.get(9)?,
            lines: Vec::new(),
            totals: Totals::default(),
            payment_plan: Vec::new(),
            accepted_at: r
                .get::<_, Option<String>>(11)?
                .map(|s| parse_ts(&s))
                .transpose()?,
            invoice_ids: Vec::new(),
            invoices: Vec::new(),
            billing: Vec::new(),
            billing_mode: None,
            remaining_net: None,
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
        offer.payment_plan = snap.payment_plan;
    } else {
        let customer = load_customer(conn, offer.customer_id)?;
        let settings = load_settings(conn)?;
        offer.lines = load_lines(conn, id)?;
        offer.totals = offer_totals(&mut offer.lines, &customer, settings.small_business, false);
        let plan: String = conn.query_row(
            "SELECT payment_plan FROM offers WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )?;
        offer.payment_plan = serde_json::from_str(&plan)?;
        offer.customer_name = customer.display_name();
        if let Some(pid) = offer.project_id {
            offer.project_name = Some(super::project::load_project(conn, pid)?.name);
        }
    }
    offer.confirmations = super::confirmation::summaries(conn, id)?;
    let invoices: Vec<(String, String)> = conn
        .prepare("SELECT id, status FROM invoices WHERE offer_id = ?1 ORDER BY created_at")?
        .query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    offer.invoice_ids = invoices
        .iter()
        .map(|(i, _)| parse_uuid(i))
        .collect::<rusqlite::Result<_>>()?;
    offer.invoices = offer
        .invoice_ids
        .iter()
        .map(|iid| {
            let inv = super::invoice::load_invoice(conn, *iid)?;
            Ok(OfferInvoiceRef {
                id: inv.id,
                number: inv.number.clone(),
                status: inv.status,
                invoice_date: inv.invoice_date,
                net_total: inv.effective_net(),
                kind: inv.kind,
            })
        })
        .collect::<Result<_>>()?;
    offer.state = derive_state(&offer, today);
    if offer.status == OfferStatus::Accepted {
        offer.billing = billing_progress(conn, &offer)?;
        let live: Vec<&str> = invoices
            .iter()
            .map(|(_, s)| s.as_str())
            .filter(|s| *s != "cancelled")
            .collect();
        if !live.is_empty() {
            let mode: Option<String> = conn.query_row(
                "SELECT billing_mode FROM offers WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )?;
            let mode = BillingMode::parse(mode.as_deref());
            offer.billing_mode = Some(mode);
            let drafts = live.contains(&"draft");
            offer.state = match mode {
                BillingMode::Full if live.iter().any(|s| *s == "issued" || *s == "paid") => {
                    OfferState::Billed
                }
                BillingMode::Full => OfferState::InBilling,
                BillingMode::Positions
                    if !drafts && offer.billing.iter().all(|b| b.open <= Decimal::ZERO) =>
                {
                    OfferState::Billed
                }
                BillingMode::Positions => OfferState::PartiallyBilled,
                BillingMode::Installments => {
                    let live = || {
                        offer
                            .invoices
                            .iter()
                            .filter(|i| i.status != InvoiceStatus::Cancelled)
                    };
                    let settled = |i: &&OfferInvoiceRef| {
                        matches!(i.status, InvoiceStatus::Issued | InvoiceStatus::Paid)
                    };
                    if live().filter(settled).any(|i| i.kind == InvoiceKind::Final) {
                        OfferState::Billed
                    } else if live()
                        .filter(settled)
                        .any(|i| i.kind == InvoiceKind::Installment)
                    {
                        OfferState::PartiallyBilled
                    } else {
                        OfferState::InBilling
                    }
                }
            };
            if mode == BillingMode::Installments {
                let billed: Decimal = offer
                    .invoices
                    .iter()
                    .filter(|i| {
                        i.kind == InvoiceKind::Installment && i.status != InvoiceStatus::Cancelled
                    })
                    .map(|i| i.net_total)
                    .sum();
                offer.remaining_net = Some(offer.totals.net_total - billed);
            }
        }
    }
    Ok(offer)
}

/// Angeboten, abgerechnet und offen je beauftragter Position; Entwürfe zählen mit,
/// stornierte Rechnungen nicht.
fn billing_progress(conn: &Connection, offer: &Offer) -> Result<Vec<OfferLineBilling>> {
    let mut stmt = conn.prepare(
        "SELECT il.quantity FROM invoice_lines il JOIN invoices i ON i.id = il.invoice_id
         WHERE i.offer_id = ?1 AND i.status != 'cancelled' AND il.offer_line_id = ?2",
    )?;
    offer
        .lines
        .iter()
        .filter(|l| l.counts(true))
        .map(|l| {
            let billed = stmt
                .query_map([offer.id.to_string(), l.id.to_string()], |r| dec(r, 0))?
                .sum::<rusqlite::Result<Decimal>>()?;
            Ok(OfferLineBilling {
                offer_line_id: l.id,
                title: l.title.clone(),
                unit_code: l.unit_code.clone(),
                offered: l.quantity,
                billed: billed.normalize(),
                open: (l.quantity - billed).normalize(),
                over: billed > l.quantity,
            })
        })
        .collect()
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

fn validate(conn: &Connection, input: &OfferInput, current_project: Option<Uuid>) -> Result<()> {
    load_customer(conn, input.customer_id)?;
    let rates = load_settings(conn)?.tax_rates;
    let mut issues = Vec::new();
    if input.valid_until < input.offer_date {
        issues.push(ValidationIssue::new(
            "validUntil",
            "Gültig bis liegt vor dem Angebotsdatum",
        ));
    }
    if let Err(CoreError::Validation(mut v)) = super::invoice::check_project(
        conn,
        input.customer_id,
        input.project_id,
        current_project,
        true,
    ) {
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
    for (i, p) in input.payment_plan.iter().enumerate() {
        if p.label.trim().is_empty() {
            issues.push(ValidationIssue::new(
                format!("paymentPlan.{i}.label"),
                "Bezeichnung fehlt",
            ));
        }
        if p.percent <= Decimal::ZERO || p.percent > Decimal::ONE_HUNDRED {
            issues.push(ValidationIssue::new(
                format!("paymentPlan.{i}.percent"),
                "Zwischen 0 und 100 %",
            ));
        }
    }
    if input
        .payment_plan
        .iter()
        .map(|p| p.percent)
        .sum::<Decimal>()
        > Decimal::ONE_HUNDRED
    {
        issues.push(ValidationIssue::new(
            "paymentPlan",
            "Zusammen mehr als 100 %",
        ));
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
        reject_missing(missing(CustomModel::Offer, |k| {
            k == "customerId" && customer_id.is_nil()
        }))?;
        let conn = self.core.conn();
        check_recipient(&conn, customer_id, None)?;
        let settings = load_settings(&conn)?;
        let id = Uuid::now_v7();
        let t = ts(now());
        conn.execute(
            &format!(
                "INSERT INTO offers ({COLUMNS}) VALUES (?1, NULL, 'draft', ?2, NULL, ?3, ?4, '', ?5, ?6, NULL, NULL, ?7, ?7, NULL)"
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

    pub fn update_draft(&self, id: Uuid, mut input: OfferInput) -> Result<Offer> {
        reject_missing(missing(CustomModel::Offer, |k| input.is_blank(k)))?;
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
        input.attention_id = settle_recipient(
            &conn,
            (current.customer_id, current.attention_id),
            input.customer_id,
            input.attention_id,
        )?;
        validate(&conn, &input, current.project_id)?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE offers SET customer_id=?2, project_id=?3, offer_date=?4, valid_until=?5, title=?6,
             intro_text=?7, closing_text=?8, updated_at=?9, attention_id=?10 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_id.to_string(),
                input.project_id.map(|p| p.to_string()),
                input.offer_date.to_string(),
                input.valid_until.to_string(),
                input.title.trim(),
                input.intro_text,
                input.closing_text,
                ts(now()),
                input.attention_id.map(|a| a.to_string())
            ],
        )?;
        insert_lines(&tx, id, &input.lines)?;
        let plan: Vec<PaymentPlanItem> = input
            .payment_plan
            .iter()
            .map(|p| PaymentPlanItem {
                label: p.label.trim().to_string(),
                percent: p.percent.normalize(),
            })
            .collect();
        tx.execute(
            "UPDATE offers SET payment_plan = ?2 WHERE id = ?1",
            params![id.to_string(), serde_json::to_string(&plan)?],
        )?;
        // Pflichtfelder blockieren erst das Abschließen, nicht das Speichern.
        if let Some(values) = &input.custom {
            write_values(&tx, CustomModel::Offer, id, values, false)?;
        }
        tx.commit()?;
        load_offer(&conn, id, today_local())
    }

    pub fn delete_draft(&self, id: Uuid) -> Result<()> {
        let mut conn = self.core.conn();
        let offer = load_offer(&conn, id, today_local())?;
        if offer.status != OfferStatus::Draft {
            return Err(CoreError::invalid(
                "status",
                "Nur Entwürfe können gelöscht werden – abgeschlossene Angebote stattdessen ablehnen",
            ));
        }
        // Die Begleittabelle hat keinen Cascade: ihre Zeile zuerst entfernen.
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM offers_x WHERE offer_id = ?1", [id.to_string()])?;
        tx.execute("DELETE FROM offers WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }
}

fn count(conn: &Connection, sql: &str, id: Uuid) -> Result<i64> {
    Ok(conn
        .query_row(sql, [id.to_string()], |r| r.get::<_, i64>(0))
        .optional()?
        .unwrap_or(0))
}

/// Nächste freie Nummer aus einem Nummernkreis der Einstellungen.
pub(crate) fn next_number(
    conn: &Connection,
    table: &str,
    pick: fn(&mut crate::model::settings::Settings) -> (&mut String, &mut u32),
    today: NaiveDate,
) -> Result<String> {
    let mut settings = load_settings(conn)?;
    let (format, next) = pick(&mut settings);
    let format = format.clone();
    let mut n = (*next).max(1);
    let number = loop {
        let candidate = crate::numbering::format_number(&format, n, today)?;
        let taken = conn.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE number = ?1)"),
            [&candidate],
            |r| r.get::<_, bool>(0),
        )?;
        n += 1;
        if !taken {
            break candidate;
        }
    };
    *pick(&mut settings).1 = n;
    super::settings::save_settings(conn, settings)?;
    Ok(number)
}

fn set_status(conn: &Connection, id: Uuid, status: OfferStatus) -> Result<()> {
    conn.execute(
        "UPDATE offers SET status = ?2, updated_at = ?3 WHERE id = ?1",
        params![id.to_string(), status.as_str(), ts(now())],
    )?;
    Ok(())
}

/// Fehlende Pflichtfelder des Angebots und unbekannte Platzhalter in seinen Texten.
fn custom_issues(conn: &Connection, offer: &Offer) -> Result<Vec<ValidationIssue>> {
    Ok(resolved_offer_texts(conn, offer)?.0)
}

/// Prüft Pflichtfelder und Platzhalter wie [`custom_issues`] und liefert zusätzlich Einleitungs-
/// und Schlusstext mit aufgelösten Platzhaltern (EUR wie der Druck des Angebots).
fn resolved_offer_texts(
    conn: &Connection,
    offer: &Offer,
) -> Result<(Vec<ValidationIssue>, String, String)> {
    let mut issues = required_issues(conn, CustomModel::Offer, offer.id)?;
    let values = document_values(
        conn,
        &offer_custom_records(offer),
        offer.attention_id,
        "EUR",
    )?;
    let (mut intro, mut closing) = (offer.intro_text.clone(), offer.closing_text.clone());
    let unknown = resolve_texts(&values, &mut intro, &mut closing);
    issues.extend(unknown_placeholder_issues(&unknown));
    Ok((issues, intro, closing))
}

impl OfferService<'_> {
    pub fn finalize(&self, id: Uuid, today: NaiveDate) -> Result<Offer> {
        let mut conn = self.core.conn();
        let offer = load_offer(&conn, id, today)?;
        if offer.status != OfferStatus::Draft {
            return Err(CoreError::invalid(
                "status",
                "Das Angebot ist bereits abgeschlossen",
            ));
        }
        let titles: Vec<ValidationIssue> = offer
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind == OfferLineKind::Item && l.title.trim().is_empty())
            .map(|(i, _)| ValidationIssue::new(format!("lines.{i}.title"), "Bezeichnung fehlt"))
            .collect();
        let mut issues = titles;
        issues.extend(recipient_issues(
            &conn,
            offer.customer_id,
            offer.attention_id,
        )?);
        issues.extend(address_issue(&load_customer(&conn, offer.customer_id)?));
        issues.extend(custom_issues(&conn, &offer)?);
        if !issues.is_empty() {
            return Err(CoreError::Validation(issues));
        }
        if !offer
            .lines
            .iter()
            .any(|l| l.counts(false) && !l.net.is_zero())
        {
            return Err(CoreError::invalid(
                "lines",
                "Das Angebot braucht mindestens eine Position mit Preis",
            ));
        }
        let tx = conn.transaction()?;
        let number = next_number(
            &tx,
            "offers",
            |s| (&mut s.offer_number_format, &mut s.next_offer_number),
            offer.offer_date,
        )?;
        tx.execute(
            "UPDATE offers SET number = ?2, status = 'open', updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), number, ts(now())],
        )?;
        tx.commit()?;
        load_offer(&conn, id, today)
    }

    /// Nimmt das Angebot an; `accepted_optional` sind die beauftragten optionalen Positionen.
    /// Der Inhalt wird eingefroren, weil AB und Abrechnung sich darauf beziehen.
    pub fn accept(
        &self,
        id: Uuid,
        accepted_optional: Vec<Uuid>,
        today: NaiveDate,
    ) -> Result<Offer> {
        let mut conn = self.core.conn();
        let offer = load_offer(&conn, id, today)?;
        if offer.status != OfferStatus::Open {
            return Err(CoreError::invalid(
                "status",
                "Nur abgeschlossene, offene Angebote können angenommen werden",
            ));
        }
        for chosen in &accepted_optional {
            if !offer.lines.iter().any(|l| l.id == *chosen && l.optional) {
                return Err(CoreError::invalid(
                    "lines",
                    "Option gehört nicht zum Angebot",
                ));
            }
        }
        // Offene Angebote sind noch bearbeitbar: Pflichtfelder und Platzhalter erneut prüfen.
        // Die Texte werden aufgelöst eingefroren, damit spätere Feldänderungen das angenommene
        // Angebot nicht verändern.
        let (issues, resolved_intro, resolved_closing) = resolved_offer_texts(&conn, &offer)?;
        if !issues.is_empty() {
            return Err(CoreError::Validation(issues));
        }
        check_recipient(&conn, offer.customer_id, offer.attention_id)?;
        require_address(&load_customer(&conn, offer.customer_id)?)?;
        // Eingefroren wird der Empfänger samt Ansprechpartner, wie er gedruckt wird.
        let customer = document_buyer(&conn, offer.customer_id, offer.attention_id)?;
        let settings = load_settings(&conn)?;
        let mut lines = offer.lines.clone();
        for l in lines.iter_mut() {
            l.accepted = !l.optional || accepted_optional.contains(&l.id);
        }
        let totals = offer_totals(&mut lines, &customer, settings.small_business, true);
        let project = match offer.project_id {
            Some(pid) => Some(super::project::load_project(&conn, pid)?),
            None => None,
        };
        let snapshot = OfferSnapshot {
            customer,
            project_name: project.as_ref().map(|p| p.name.clone()),
            project_number: project.map(|p| p.number).filter(|n| !n.is_empty()),
            lines,
            totals,
            payment_plan: offer.payment_plan.clone(),
            custom_fields: snapshot_fields(&conn, &offer_custom_records(&offer), "EUR")?,
            resolved_intro: Some(resolved_intro),
            resolved_closing: Some(resolved_closing),
        };
        let tx = conn.transaction()?;
        for l in &snapshot.lines {
            tx.execute(
                "UPDATE offer_lines SET accepted = ?2 WHERE id = ?1",
                params![l.id.to_string(), l.accepted],
            )?;
        }
        let t = ts(now());
        tx.execute(
            "UPDATE offers SET status = 'accepted', snapshot = ?2, accepted_at = ?3, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), serde_json::to_string(&snapshot)?, t],
        )?;
        tx.commit()?;
        load_offer(&conn, id, today)
    }

    pub fn reject(&self, id: Uuid) -> Result<Offer> {
        let conn = self.core.conn();
        let offer = load_offer(&conn, id, today_local())?;
        if offer.status != OfferStatus::Open {
            return Err(CoreError::invalid(
                "status",
                "Nur offene Angebote können abgelehnt werden",
            ));
        }
        set_status(&conn, id, OfferStatus::Rejected)?;
        load_offer(&conn, id, today_local())
    }

    /// Zurück auf „offen“: aus „abgelehnt“ immer, aus „angenommen“ nur ohne AB und Rechnung.
    pub fn reopen(&self, id: Uuid) -> Result<Offer> {
        let conn = self.core.conn();
        let offer = load_offer(&conn, id, today_local())?;
        match offer.status {
            OfferStatus::Rejected => set_status(&conn, id, OfferStatus::Open)?,
            OfferStatus::Accepted => {
                let confirmations = count(
                    &conn,
                    "SELECT COUNT(*) FROM order_confirmations WHERE offer_id = ?1",
                    id,
                )?;
                let invoices = count(
                    &conn,
                    "SELECT COUNT(*) FROM invoices WHERE offer_id = ?1",
                    id,
                )?;
                if confirmations + invoices > 0 {
                    return Err(CoreError::invalid(
                        "status",
                        "Angebot hat bereits eine Auftragsbestätigung oder Rechnung",
                    ));
                }
                conn.execute(
                    "UPDATE offers SET status = 'open', snapshot = NULL, accepted_at = NULL, updated_at = ?2 WHERE id = ?1",
                    params![id.to_string(), ts(now())],
                )?;
            }
            _ => {
                return Err(CoreError::invalid(
                    "status",
                    "Nur abgelehnte oder angenommene Angebote können wieder geöffnet werden",
                ));
            }
        }
        load_offer(&conn, id, today_local())
    }

    pub fn duplicate(&self, id: Uuid, today: NaiveDate) -> Result<Offer> {
        let src = self.get(id)?;
        let attention = attention_if_valid(&self.core.conn(), src.customer_id, src.attention_id)?;
        let draft = self.create_draft(src.customer_id, today)?;
        let input = OfferInput {
            customer_id: src.customer_id,
            attention_id: attention,
            project_id: src.project_id,
            offer_date: draft.offer_date,
            valid_until: draft.valid_until,
            title: src.title.clone(),
            intro_text: src.intro_text.clone(),
            closing_text: src.closing_text.clone(),
            lines: src
                .lines
                .iter()
                .map(|l| OfferLineInput {
                    kind: l.kind,
                    article_id: l.article_id,
                    title: l.title.clone(),
                    description: l.description.clone(),
                    quantity: l.quantity,
                    unit_code: l.unit_code.clone(),
                    unit_price: l.unit_price,
                    tax_rate: l.tax_rate,
                    optional: l.optional,
                })
                .collect(),
            payment_plan: src.payment_plan.clone(),
            expected_updated_at: None,
            custom: None,
        };
        let copy = match self.update_draft(draft.id, input.clone()) {
            Ok(o) => o,
            // Ein inzwischen abgeschlossenes Projekt wird nicht übernommen.
            Err(_) => self.update_draft(
                draft.id,
                OfferInput {
                    project_id: None,
                    ..input
                },
            )?,
        };
        // Eigene Werte: aktueller Stand der Quelle, wie bei den Kundendaten.
        copy_values(&self.core.conn(), CustomModel::Offer, id, copy.id)?;
        Ok(copy)
    }

    /// Übernimmt das angenommene Angebot vollständig in einen Rechnungsentwurf.
    pub fn create_invoice(&self, id: Uuid, today: NaiveDate) -> Result<Invoice> {
        let offer = self.accepted(id)?;
        let lines = offer
            .lines
            .iter()
            .filter(|l| l.counts(true))
            .map(|l| invoice_line(l, l.quantity))
            .collect();
        self.draft_from_offer(
            &offer,
            InvoiceKind::Invoice,
            lines,
            BillingMode::Full,
            today,
            |_| {},
        )
    }

    /// Rechnungsentwurf über die angegebenen Mengen beauftragter Positionen.
    /// Mehr als angeboten ist erlaubt; der Abrechnungsstand zeigt es als Mehrmenge.
    pub fn bill_positions(
        &self,
        id: Uuid,
        quantities: Vec<PositionQuantity>,
        today: NaiveDate,
    ) -> Result<Invoice> {
        let offer = self.accepted(id)?;
        let mut issues = Vec::new();
        for (i, q) in quantities.iter().enumerate() {
            if q.quantity < Decimal::ZERO {
                issues.push(ValidationIssue::new(
                    format!("quantities.{i}"),
                    "Menge muss größer als 0 sein",
                ));
            } else if !offer
                .lines
                .iter()
                .any(|l| l.id == q.offer_line_id && l.counts(true))
            {
                issues.push(ValidationIssue::new(
                    format!("quantities.{i}"),
                    "Position gehört nicht zum Angebot",
                ));
            }
        }
        if !issues.is_empty() {
            return Err(CoreError::Validation(issues));
        }
        let lines: Vec<LineInput> = offer
            .lines
            .iter()
            .filter(|l| l.counts(true))
            .flat_map(|l| {
                quantities
                    .iter()
                    .filter(move |q| q.offer_line_id == l.id && !q.quantity.is_zero())
                    .map(move |q| invoice_line(l, q.quantity))
            })
            .collect();
        if lines.is_empty() {
            return Err(CoreError::invalid(
                "quantities",
                "Mindestens eine Position mit Menge angeben",
            ));
        }
        self.draft_from_offer(
            &offer,
            InvoiceKind::Invoice,
            lines,
            BillingMode::Positions,
            today,
            |_| {},
        )
    }

    pub(crate) fn accepted(&self, id: Uuid) -> Result<Offer> {
        let offer = self.get(id)?;
        if offer.status != OfferStatus::Accepted {
            return Err(CoreError::invalid(
                "status",
                "Nur angenommene Angebote können abgerechnet werden",
            ));
        }
        Ok(offer)
    }

    /// Legt den Entwurf an und ordnet ihn dem Angebot zu. Prüfen und Zuordnen
    /// geschehen unter einer Sperre, damit sich die Abrechnungsarten nie mischen.
    pub(crate) fn draft_from_offer(
        &self,
        offer: &Offer,
        kind: InvoiceKind,
        lines: Vec<LineInput>,
        mode: BillingMode,
        today: NaiveDate,
        adjust: impl FnOnce(&mut DraftInput),
    ) -> Result<Invoice> {
        let invoices = self.core.invoices();
        // Der Ansprechpartner des Angebots, sofern er noch zur Firma gehört.
        let attention =
            attention_if_valid(&self.core.conn(), offer.customer_id, offer.attention_id)?;
        let draft = invoices.create_draft(offer.customer_id, today)?;
        let claimed = {
            let conn = self.core.conn();
            claim_for_offer(&conn, draft.id, offer.id, mode).and_then(|r| {
                conn.execute(
                    "UPDATE invoices SET kind = ?2 WHERE id = ?1",
                    params![draft.id.to_string(), kind.as_str()],
                )?;
                Ok(r)
            })
        };
        match claimed {
            Ok(Ok(())) => {}
            Ok(Err(message)) => {
                let _ = invoices.delete_draft(draft.id);
                return Err(CoreError::invalid("status", message));
            }
            Err(e) => {
                let _ = invoices.delete_draft(draft.id);
                return Err(e);
            }
        }
        let result = (|| {
            if offer.project_id.is_some() {
                invoices.assign_project(draft.id, offer.project_id, false)?;
            }
            let current = invoices.get(draft.id)?;
            let mut input = DraftInput {
                customer_id: current.customer_id,
                attention_id: attention,
                invoice_date: current.invoice_date,
                service_time: current.service_time.clone(),
                payment_days: current.payment_days,
                buyer_reference: current.buyer_reference.clone(),
                order_reference: current.order_reference.clone(),
                intro_text: current.intro_text.clone(),
                closing_text: current.closing_text.clone(),
                lines,
                payment_method_ids: current.payment_method_ids.clone(),
                project_id: current.project_id,
                time_report: false,
                expected_updated_at: None,
                custom: None,
            };
            adjust(&mut input);
            invoices.update_draft(draft.id, input)
        })();
        if let Err(e) = result {
            let _ = invoices.delete_draft(draft.id);
            return Err(e);
        }
        invoices.get(draft.id)
    }

    pub fn list(
        &self,
        state: Option<OfferState>,
        customer_id: Option<Uuid>,
        project_id: Option<Uuid>,
        today: NaiveDate,
    ) -> Result<Vec<OfferSummary>> {
        let conn = self.core.conn();
        let ids: Vec<String> = conn
            .prepare("SELECT id FROM offers ORDER BY (status = 'draft') DESC, offer_date DESC, created_at DESC")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for id in ids {
            let o = load_offer(&conn, parse_uuid(&id)?, today)?;
            if state.is_some_and(|s| s != o.state)
                || customer_id.is_some_and(|c| c != o.customer_id)
                || project_id.is_some_and(|p| Some(p) != o.project_id)
            {
                continue;
            }
            out.push(OfferSummary {
                id: o.id,
                number: o.number,
                state: o.state,
                customer_id: o.customer_id,
                customer_name: o.customer_name,
                project_id: o.project_id,
                title: o.title,
                offer_date: o.offer_date,
                valid_until: o.valid_until,
                net_total: o.totals.net_total,
                gross_total: o.totals.gross_total,
            });
        }
        Ok(out)
    }
}

fn invoice_line(l: &OfferLine, quantity: Decimal) -> LineInput {
    LineInput {
        article_id: l.article_id,
        title: l.title.clone(),
        description: l.description.clone(),
        quantity,
        unit_code: l.unit_code.clone(),
        unit_price: l.unit_price,
        tax_rate: l.tax_rate,
        time_entry_ids: Vec::new(),
        offer_line_id: Some(l.id),
        quantity_locked: false,
    }
}

/// Ordnet eine Rechnung einem Angebot zu, sofern sich die Abrechnungsarten nicht mischen.
/// Der Aufrufer hält die Verbindung für Prüfung und Zuordnung, das macht beides atomar.
pub(crate) fn claim_for_offer(
    conn: &Connection,
    invoice_id: Uuid,
    offer_id: Uuid,
    mode: BillingMode,
) -> Result<std::result::Result<(), &'static str>> {
    let live: i64 = conn.query_row(
        "SELECT COUNT(*) FROM invoices WHERE offer_id = ?1 AND status != 'cancelled'",
        [offer_id.to_string()],
        |r| r.get(0),
    )?;
    if live > 0 {
        let stored: Option<String> = conn.query_row(
            "SELECT billing_mode FROM offers WHERE id = ?1",
            [offer_id.to_string()],
            |r| r.get(0),
        )?;
        if mode == BillingMode::Full {
            return Ok(Err("Zu diesem Angebot gibt es bereits eine Rechnung"));
        }
        match BillingMode::parse(stored.as_deref()) {
            m if m == mode => {}
            BillingMode::Full => return Ok(Err("Das Angebot wird bereits als Ganzes abgerechnet")),
            BillingMode::Positions => {
                return Ok(Err("Das Angebot wird bereits nach Positionen abgerechnet"));
            }
            BillingMode::Installments => {
                return Ok(Err("Das Angebot wird bereits in Abschlägen abgerechnet"));
            }
        }
    }
    conn.execute(
        "UPDATE invoices SET offer_id = ?2 WHERE id = ?1",
        params![invoice_id.to_string(), offer_id.to_string()],
    )?;
    conn.execute(
        "UPDATE offers SET billing_mode = ?2, updated_at = ?3 WHERE id = ?1",
        params![offer_id.to_string(), mode.as_str(), ts(now())],
    )?;
    Ok(Ok(()))
}
