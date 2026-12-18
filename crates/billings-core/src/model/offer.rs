use crate::calc::Totals;
use crate::model::custom::{CustomValues, SnapshotField};
use crate::model::customer::Customer;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OfferLineKind {
    #[default]
    Item,
    Heading,
    Text,
}

impl OfferLineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OfferLineKind::Item => "item",
            OfferLineKind::Heading => "heading",
            OfferLineKind::Text => "text",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "heading" => OfferLineKind::Heading,
            "text" => OfferLineKind::Text,
            _ => OfferLineKind::Item,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OfferStatus {
    Draft,
    Open,
    Accepted,
    Rejected,
}

impl OfferStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            OfferStatus::Draft => "draft",
            OfferStatus::Open => "open",
            OfferStatus::Accepted => "accepted",
            OfferStatus::Rejected => "rejected",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "open" => OfferStatus::Open,
            "accepted" => OfferStatus::Accepted,
            "rejected" => OfferStatus::Rejected,
            _ => OfferStatus::Draft,
        }
    }
}

/// Angezeigter Zustand: aus Status, Gültigkeit und Rechnungen abgeleitet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OfferState {
    Draft,
    Open,
    Expired,
    Accepted,
    Rejected,
    InBilling,
    PartiallyBilled,
    Billed,
}

/// Wie ein angenommenes Angebot abgerechnet wird; gilt, solange es nicht stornierte
/// Rechnungen dazu gibt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BillingMode {
    Full,
    Positions,
    Installments,
}

impl BillingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            BillingMode::Full => "full",
            BillingMode::Positions => "positions",
            BillingMode::Installments => "installments",
        }
    }

    /// Gespeicherter Modus; ältere Angebote ohne Wert wurden ganz abgerechnet.
    pub fn parse(s: Option<&str>) -> Self {
        match s {
            Some("positions") => BillingMode::Positions,
            Some("installments") => BillingMode::Installments,
            _ => BillingMode::Full,
        }
    }
}

/// Abschlag in Prozent vom Angebotsnetto oder als Nettobetrag (genau eines von beiden).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallmentInput {
    pub label: String,
    #[ts(type = "string | null")]
    pub percent: Option<Decimal>,
    #[ts(type = "string | null")]
    pub net: Option<Decimal>,
    pub service_time: crate::model::invoice::ServiceTime,
}

/// Eintrag im Zahlungsplan eines Angebots: Abschlag in Prozent vom Angebotsnetto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PaymentPlanItem {
    pub label: String,
    #[ts(type = "string")]
    pub percent: Decimal,
}

/// Menge einer Angebotsposition, die jetzt abgerechnet werden soll.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PositionQuantity {
    pub offer_line_id: Uuid,
    #[ts(type = "string")]
    pub quantity: Decimal,
}

/// Abrechnungsstand einer beauftragten Angebotsposition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferLineBilling {
    pub offer_line_id: Uuid,
    pub title: String,
    pub unit_code: String,
    #[ts(type = "string")]
    pub offered: Decimal,
    #[ts(type = "string")]
    pub billed: Decimal,
    #[ts(type = "string")]
    pub open: Decimal,
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferInvoiceRef {
    pub id: Uuid,
    pub number: Option<String>,
    pub status: crate::model::invoice::InvoiceStatus,
    pub invoice_date: NaiveDate,
    #[ts(type = "string")]
    pub net_total: Decimal,
    pub kind: crate::model::invoice::InvoiceKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferLineInput {
    #[serde(default)]
    pub kind: OfferLineKind,
    pub article_id: Option<Uuid>,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[ts(type = "string")]
    pub quantity: Decimal,
    pub unit_code: String,
    #[ts(type = "string")]
    pub unit_price: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferInput {
    pub customer_id: Uuid,
    /// Ansprechpartner („z. Hd.“): Person der Empfänger-Firma.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub attention_id: Option<Uuid>,
    #[serde(default)]
    pub project_id: Option<Uuid>,
    pub offer_date: NaiveDate,
    pub valid_until: NaiveDate,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub closing_text: String,
    pub lines: Vec<OfferLineInput>,
    #[serde(default)]
    pub payment_plan: Vec<PaymentPlanItem>,
    /// Stand, auf dem die Eingabe beruht; weicht er ab, wurde das Angebot inzwischen geändert.
    #[serde(default)]
    #[ts(optional)]
    pub expected_updated_at: Option<DateTime<Utc>>,
    /// Eigene Werte des Angebots; `None` lässt sie unverändert, `Some` ersetzt sie.
    #[serde(default)]
    #[ts(optional)]
    pub custom: Option<CustomValues>,
}

impl OfferInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "customerId" => self.customer_id.is_nil(),
            "attentionId" => self.attention_id.is_none(),
            "projectId" => self.project_id.is_none(),
            "title" => self.title.trim().is_empty(),
            "introText" => self.intro_text.trim().is_empty(),
            "closingText" => self.closing_text.trim().is_empty(),
            "lines" => self.lines.is_empty(),
            "paymentPlan" => self.payment_plan.is_empty(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferLine {
    pub id: Uuid,
    pub position: u32,
    pub kind: OfferLineKind,
    pub article_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    #[ts(type = "string")]
    pub quantity: Decimal,
    pub unit_code: String,
    #[ts(type = "string")]
    pub unit_price: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    pub optional: bool,
    /// Bei optionalen Positionen: beim Annehmen beauftragt.
    pub accepted: bool,
    #[ts(type = "string")]
    pub net: Decimal,
}

impl OfferLine {
    /// Zählt diese Position in die Summe?
    pub fn counts(&self, accepted_offer: bool) -> bool {
        self.kind == OfferLineKind::Item && (!self.optional || (accepted_offer && self.accepted))
    }
}

/// Inhalt eines angenommenen Angebots, eingefroren wie der Snapshot einer Rechnung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferSnapshot {
    pub customer: Customer,
    pub project_name: Option<String>,
    pub project_number: Option<String>,
    pub lines: Vec<OfferLine>,
    pub totals: Totals,
    #[serde(default)]
    pub payment_plan: Vec<PaymentPlanItem>,
    /// Beim Annehmen eingefrorene eigene Felder (Kontakt, Projekt, Angebot); fehlt bei alten
    /// Snapshots.
    #[serde(default)]
    pub custom_fields: Vec<SnapshotField>,
    /// Einleitungstext mit beim Annehmen aufgelösten Platzhaltern, wie er im PDF steht; fehlt
    /// bei alten Snapshots.
    #[serde(default)]
    pub resolved_intro: Option<String>,
    /// Schlusstext mit beim Annehmen aufgelösten Platzhaltern; fehlt bei alten Snapshots.
    #[serde(default)]
    pub resolved_closing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrderConfirmationInput {
    pub date: NaiveDate,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub closing_text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrderConfirmation {
    pub id: Uuid,
    pub offer_id: Uuid,
    pub number: String,
    pub date: NaiveDate,
    pub intro_text: String,
    pub closing_text: String,
    pub pdf_file: Option<String>,
    pub pdf_sha256: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrderConfirmationSummary {
    pub id: Uuid,
    pub number: String,
    pub date: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Offer {
    pub id: Uuid,
    pub number: Option<String>,
    pub status: OfferStatus,
    pub state: OfferState,
    pub customer_id: Uuid,
    pub customer_name: String,
    /// Ansprechpartner („z. Hd.“): Person der Empfänger-Firma.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub attention_id: Option<Uuid>,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub offer_date: NaiveDate,
    pub valid_until: NaiveDate,
    pub title: String,
    pub intro_text: String,
    pub closing_text: String,
    pub lines: Vec<OfferLine>,
    pub totals: Totals,
    pub payment_plan: Vec<PaymentPlanItem>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub invoice_ids: Vec<Uuid>,
    pub invoices: Vec<OfferInvoiceRef>,
    pub billing: Vec<OfferLineBilling>,
    pub billing_mode: Option<BillingMode>,
    /// Im Modus Abschläge: Angebotsnetto abzüglich der nicht stornierten Abschläge.
    #[ts(type = "string | null")]
    pub remaining_net: Option<Decimal>,
    pub confirmations: Vec<OrderConfirmationSummary>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferSummary {
    pub id: Uuid,
    pub number: Option<String>,
    pub state: OfferState,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub project_id: Option<Uuid>,
    pub title: String,
    pub offer_date: NaiveDate,
    pub valid_until: NaiveDate,
    #[ts(type = "string")]
    pub net_total: Decimal,
    #[ts(type = "string")]
    pub gross_total: Decimal,
}
