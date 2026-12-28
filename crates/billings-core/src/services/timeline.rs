//! Zeitleiste einer Firma oder eines Kontakts, beim Lesen zusammengesetzt aus erledigten
//! Aktivitäten, Rechnungen, Angeboten und dem Änderungsprotokoll (nichts davon wird doppelt
//! gespeichert).

use super::Core;
use super::crm::load_changes;
use super::customer::load_customer;
use super::invoice::load_invoice;
use super::offer::load_offer;
use crate::error::{CoreError, Result};
use crate::model::customer::CustomerKind;
use crate::model::invoice::InvoiceKind;
use crate::model::offer::OfferStatus;
use crate::model::timeline::{
    TimelineActivity, TimelineChange, TimelineEntry, TimelineInvoice, TimelineOffer, TimelinePage,
};
use crate::model::{parse_ts, parse_uuid, ts};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, params_from_iter};
use std::cmp::Ordering;
use std::collections::HashMap;
use uuid::Uuid;

pub const DEFAULT_LIMIT: u32 = 50;
pub const MAX_LIMIT: u32 = 200;

pub struct TimelineService<'a> {
    pub(crate) core: &'a Core,
}

fn ids_of(conn: &Connection, sql: &str, args: &[String]) -> Result<Vec<Uuid>> {
    let mut stmt = conn.prepare(sql)?;
    let ids = stmt
        .query_map(params_from_iter(args), |r| {
            parse_uuid(&r.get::<_, String>(0)?)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(", ")
}

/// Erledigte Aktivitäten der Datensätze `members` (die erste ID ist der angefragte Datensatz).
/// Eine Aktivität an mehreren von ihnen erscheint einmal, zugeordnet dem ersten in `members`.
fn activities(conn: &Connection, members: &[Uuid]) -> Result<Vec<TimelineEntry>> {
    let args: Vec<String> = members.iter().map(Uuid::to_string).collect();
    let mut stmt = conn.prepare(&format!(
        "SELECT a.id, a.type_id, a.subject, a.description, a.due_date, a.due_time, a.done_at,
           l.entity_id
         FROM activities a JOIN activity_links l ON l.activity_id = a.id
         WHERE a.deleted_at IS NULL AND a.done_at IS NOT NULL
           AND l.entity = 'customer' AND l.entity_id IN ({})",
        marks(args.len())
    ))?;
    let rows = stmt
        .query_map(params_from_iter(&args), |r| {
            Ok(TimelineActivity {
                activity_id: parse_uuid(&r.get::<_, String>(0)?)?,
                type_id: parse_uuid(&r.get::<_, String>(1)?)?,
                subject: r.get(2)?,
                description: r.get(3)?,
                due_date: chrono::NaiveDate::parse_from_str(&r.get::<_, String>(4)?, "%Y-%m-%d")
                    .map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            4,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
                due_time: r.get(5)?,
                at: parse_ts(&r.get::<_, String>(6)?)?,
                customer_id: parse_uuid(&r.get::<_, String>(7)?)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let rank = |id: Uuid| members.iter().position(|m| *m == id).unwrap_or(usize::MAX);
    let mut best: HashMap<Uuid, TimelineActivity> = HashMap::new();
    for a in rows {
        match best.get(&a.activity_id) {
            Some(b) if rank(b.customer_id) <= rank(a.customer_id) => {}
            _ => {
                best.insert(a.activity_id, a);
            }
        }
    }
    Ok(best.into_values().map(TimelineEntry::Activity).collect())
}

fn changes(conn: &Connection, members: &[Uuid]) -> Result<Vec<TimelineEntry>> {
    let mut out = Vec::new();
    for id in members {
        for c in load_changes(conn, *id)? {
            out.push(TimelineEntry::Change(TimelineChange {
                at: c.changed_at,
                customer_id: c.customer_id,
                change_id: c.id,
                field: c.field,
                old_value: c.old_value,
                new_value: c.new_value,
                source: c.source,
            }));
        }
    }
    Ok(out)
}

/// Bedingung für Dokumente des Datensatzes: als Empfänger, ein Kontakt auch als
/// Ansprechpartner.
fn document_clause(kind: CustomerKind) -> &'static str {
    match kind {
        CustomerKind::Company => "customer_id = ?1",
        CustomerKind::Person => "(customer_id = ?1 OR attention_id = ?1)",
    }
}

fn invoices(conn: &Connection, subject: Uuid, kind: CustomerKind) -> Result<Vec<TimelineEntry>> {
    let ids = ids_of(
        conn,
        &format!(
            "SELECT id FROM invoices WHERE status <> 'draft' AND {}",
            document_clause(kind)
        ),
        &[subject.to_string()],
    )?;
    let mut out = Vec::new();
    for id in ids {
        let inv = load_invoice(conn, id)?;
        let Some(issued_at) = inv.issued_at else {
            continue;
        };
        let entry = TimelineInvoice {
            at: issued_at,
            customer_id: subject,
            invoice_id: inv.id,
            invoice_kind: inv.kind,
            number: inv.number.clone(),
            invoice_date: inv.invoice_date,
            gross: inv.totals.gross_total,
            paid_on: inv.paid_on,
            cancellation_id: None,
            cancellation_number: None,
        };
        if inv.kind == InvoiceKind::Cancellation {
            // Der Storno gehört zur Originalrechnung: ein Eintrag „storniert“ statt „gestellt“.
            let Some(orig) = inv.cancels_id else {
                continue;
            };
            let original = load_invoice(conn, orig)?;
            out.push(TimelineEntry::InvoiceCancelled(TimelineInvoice {
                invoice_id: orig,
                invoice_kind: original.kind,
                number: original.number,
                invoice_date: original.invoice_date,
                paid_on: original.paid_on,
                cancellation_id: Some(inv.id),
                cancellation_number: inv.number,
                ..entry
            }));
            continue;
        }
        if let Some(paid_on) = inv.paid_on {
            // Nur ein Datum ist bekannt: Tagesbeginn, aber nie vor dem Stellen.
            let day = paid_on.and_time(chrono::NaiveTime::MIN).and_utc();
            out.push(TimelineEntry::InvoicePaid(TimelineInvoice {
                at: day.max(issued_at + Duration::microseconds(1)),
                ..entry.clone()
            }));
        }
        out.push(TimelineEntry::InvoiceIssued(entry));
    }
    Ok(out)
}

fn offers(conn: &Connection, subject: Uuid, kind: CustomerKind) -> Result<Vec<TimelineEntry>> {
    let ids = ids_of(
        conn,
        &format!(
            "SELECT id FROM offers WHERE status <> 'draft' AND {}",
            document_clause(kind)
        ),
        &[subject.to_string()],
    )?;
    let today = chrono::Local::now().date_naive();
    let mut out = Vec::new();
    for id in ids {
        let o = load_offer(conn, id, today)?;
        let entry = TimelineOffer {
            at: o.created_at,
            customer_id: subject,
            offer_id: o.id,
            number: o.number.clone(),
            title: o.title.clone(),
            offer_date: o.offer_date,
            gross: o.totals.gross_total,
        };
        if let Some(at) = o.accepted_at {
            out.push(TimelineEntry::OfferAccepted(TimelineOffer {
                at,
                ..entry.clone()
            }));
        }
        if o.status == OfferStatus::Rejected {
            out.push(TimelineEntry::OfferRejected(TimelineOffer {
                at: o.updated_at,
                ..entry.clone()
            }));
        }
        out.push(TimelineEntry::OfferCreated(entry));
    }
    Ok(out)
}

/// Sortierschlüssel eines Eintrags: Zeit, Art, Quell-ID.
type Key = (DateTime<Utc>, &'static str, Uuid);

fn key_of(e: &TimelineEntry) -> Key {
    (e.at(), e.kind(), e.source_id())
}

/// Reihenfolge der Zeitleiste: neueste zuerst; bei gleicher Zeit nach Art, dann nach ID.
fn order(a: &Key, b: &Key) -> Ordering {
    b.0.cmp(&a.0)
        .then_with(|| a.1.cmp(b.1))
        .then_with(|| a.2.cmp(&b.2))
}

/// Neueste zuerst; bei gleicher Zeit nach Art, dann nach ID (stabil über Seiten hinweg).
pub(crate) fn sort_entries(entries: &mut [TimelineEntry]) {
    entries.sort_by(|a, b| order(&key_of(a), &key_of(b)));
}

const KINDS: [&str; 8] = [
    "activity",
    "invoiceIssued",
    "invoicePaid",
    "invoiceCancelled",
    "offerCreated",
    "offerAccepted",
    "offerRejected",
    "change",
];

fn encode_cursor(k: &Key) -> String {
    format!("{}|{}|{}", ts(k.0), k.1, k.2)
}

fn decode_cursor(c: &str) -> Result<Key> {
    let bad = || CoreError::invalid("cursor", "Ungültiger Seitenzeiger");
    let mut parts = c.split('|');
    let (Some(at), Some(kind), Some(id), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad());
    };
    let at = parse_ts(at).map_err(|_| bad())?;
    let kind = KINDS.iter().find(|k| **k == kind).ok_or_else(bad)?;
    let id = Uuid::parse_str(id).map_err(|_| bad())?;
    Ok((at, kind, id))
}

impl TimelineService<'_> {
    /// Zeitleiste einer Firma oder eines Kontakts, neueste Einträge zuerst.
    ///
    /// - Eigene erledigte Aktivitäten (ohne gelöschte) und Änderungen; eine Firma mit `include_contacts`
    ///   auch die ihrer (nicht gelöschten) Kontakte.
    /// - Gestellte Rechnungen und abgeschlossene Angebote, deren Empfänger der Datensatz ist;
    ///   bei Kontakten auch, wenn er Ansprechpartner ist.
    /// - `cursor`: `nextCursor` der vorigen Seite; nur Einträge, die in der Sortierung strikt
    ///   danach kommen (Zeit, Art, Quell-ID). `limit`: Vorgabe 50, höchstens 200.
    pub fn for_customer(
        &self,
        id: Uuid,
        include_contacts: bool,
        limit: Option<u32>,
        cursor: Option<&str>,
    ) -> Result<TimelinePage> {
        let after = cursor.map(decode_cursor).transpose()?;
        let conn = self.core.conn();
        let subject = load_customer(&conn, id)?;
        let mut members = vec![id];
        if include_contacts && subject.kind == CustomerKind::Company {
            members.extend(ids_of(
                &conn,
                "SELECT person_id FROM contact_memberships WHERE company_id = ?1
                 ORDER BY person_id",
                &[id.to_string()],
            )?);
        }
        let mut entries = activities(&conn, &members)?;
        entries.extend(changes(&conn, &members)?);
        entries.extend(invoices(&conn, id, subject.kind)?);
        entries.extend(offers(&conn, id, subject.kind)?);
        if let Some(c) = after {
            entries.retain(|e| order(&c, &key_of(e)) == Ordering::Less);
        }
        sort_entries(&mut entries);
        let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT) as usize;
        let more = entries.len() > limit;
        entries.truncate(limit);
        let next_cursor = if more {
            entries.last().map(|e| encode_cursor(&key_of(e)))
        } else {
            None
        };
        Ok(TimelinePage {
            entries,
            next_cursor,
        })
    }
}
