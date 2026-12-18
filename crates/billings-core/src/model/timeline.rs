//! Zeitleiste einer Firma oder eines Kontakts: beim Lesen aus erledigten Aktivitäten,
//! Rechnungen, Angeboten und dem Änderungsprotokoll zusammengesetzt.

use crate::model::crm::ChangeSource;
use crate::model::invoice::InvoiceKind;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Ein Eintrag der Zeitleiste. `customerId` ist der Datensatz der angefragten Firma bzw. ihres
/// Kontakts, zu dem der Eintrag gehört (bei Dokumenten der Empfänger oder – falls nur er
/// angefragt ist – der Ansprechpartner).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum TimelineEntry {
    /// Erledigte Aktivität; `at` = `doneAt`.
    Activity(TimelineActivity),
    /// `at` = Zeitpunkt des Stellens.
    InvoiceIssued(TimelineInvoice),
    /// `at` = Zahlungsdatum (Tagesbeginn UTC), frühestens kurz nach dem Stellen.
    InvoicePaid(TimelineInvoice),
    /// `at` = Zeitpunkt, zu dem die Stornorechnung gestellt wurde.
    InvoiceCancelled(TimelineInvoice),
    /// `at` = Anlage des Angebots.
    OfferCreated(TimelineOffer),
    /// `at` = Zeitpunkt der Annahme.
    OfferAccepted(TimelineOffer),
    /// `at` = letzte Änderung des Angebots (ein eigener Zeitpunkt der Ablehnung fehlt).
    OfferRejected(TimelineOffer),
    /// `at` = Zeitpunkt der Änderung.
    Change(TimelineChange),
}

/// Eine Seite der Zeitleiste. `nextCursor` (undurchsichtig) liefert die folgende Seite; fehlt
/// er, gibt es keine weiteren Einträge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelinePage {
    pub entries: Vec<TimelineEntry>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineActivity {
    pub at: DateTime<Utc>,
    pub customer_id: Uuid,
    pub activity_id: Uuid,
    pub type_id: Uuid,
    pub subject: String,
    /// Klartext, wie gespeichert.
    pub description: String,
    pub due_date: NaiveDate,
    pub due_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineInvoice {
    pub at: DateTime<Utc>,
    pub customer_id: Uuid,
    pub invoice_id: Uuid,
    /// Art der Rechnung; nicht `kind`, das ist schon die Art des Eintrags.
    pub invoice_kind: InvoiceKind,
    pub number: Option<String>,
    pub invoice_date: NaiveDate,
    #[ts(type = "string")]
    pub gross: Decimal,
    pub paid_on: Option<NaiveDate>,
    /// Stornorechnung (nur bei `invoiceCancelled`).
    pub cancellation_id: Option<Uuid>,
    pub cancellation_number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineOffer {
    pub at: DateTime<Utc>,
    pub customer_id: Uuid,
    pub offer_id: Uuid,
    pub number: Option<String>,
    pub title: String,
    pub offer_date: NaiveDate,
    #[ts(type = "string")]
    pub gross: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineChange {
    pub at: DateTime<Utc>,
    pub customer_id: Uuid,
    pub change_id: Uuid,
    /// Wie `Change.field`.
    pub field: String,
    pub old_value: String,
    pub new_value: String,
    pub source: ChangeSource,
}

impl TimelineEntry {
    pub fn at(&self) -> DateTime<Utc> {
        match self {
            TimelineEntry::Activity(a) => a.at,
            TimelineEntry::InvoiceIssued(i)
            | TimelineEntry::InvoicePaid(i)
            | TimelineEntry::InvoiceCancelled(i) => i.at,
            TimelineEntry::OfferCreated(o)
            | TimelineEntry::OfferAccepted(o)
            | TimelineEntry::OfferRejected(o) => o.at,
            TimelineEntry::Change(c) => c.at,
        }
    }

    pub fn customer_id(&self) -> Uuid {
        match self {
            TimelineEntry::Activity(a) => a.customer_id,
            TimelineEntry::InvoiceIssued(i)
            | TimelineEntry::InvoicePaid(i)
            | TimelineEntry::InvoiceCancelled(i) => i.customer_id,
            TimelineEntry::OfferCreated(o)
            | TimelineEntry::OfferAccepted(o)
            | TimelineEntry::OfferRejected(o) => o.customer_id,
            TimelineEntry::Change(c) => c.customer_id,
        }
    }

    /// Serde-Kennung (`kind`) des Eintrags.
    pub fn kind(&self) -> &'static str {
        match self {
            TimelineEntry::Activity(_) => "activity",
            TimelineEntry::InvoiceIssued(_) => "invoiceIssued",
            TimelineEntry::InvoicePaid(_) => "invoicePaid",
            TimelineEntry::InvoiceCancelled(_) => "invoiceCancelled",
            TimelineEntry::OfferCreated(_) => "offerCreated",
            TimelineEntry::OfferAccepted(_) => "offerAccepted",
            TimelineEntry::OfferRejected(_) => "offerRejected",
            TimelineEntry::Change(_) => "change",
        }
    }

    /// ID des Quelldatensatzes (Aktivität, Rechnung, Angebot, Protokollzeile).
    pub fn source_id(&self) -> Uuid {
        match self {
            TimelineEntry::Activity(a) => a.activity_id,
            TimelineEntry::InvoiceIssued(i)
            | TimelineEntry::InvoicePaid(i)
            | TimelineEntry::InvoiceCancelled(i) => i.invoice_id,
            TimelineEntry::OfferCreated(o)
            | TimelineEntry::OfferAccepted(o)
            | TimelineEntry::OfferRejected(o) => o.offer_id,
            TimelineEntry::Change(c) => c.change_id,
        }
    }
}
