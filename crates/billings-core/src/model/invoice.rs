use crate::calc::{TaxGroup, Totals};
use crate::model::custom::{CustomValues, SnapshotField};
use crate::model::customer::Customer;
use crate::model::settings::{BankAccount, Company};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InvoiceStatus {
    Draft,
    Issued,
    Paid,
    Cancelled,
}

impl InvoiceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            InvoiceStatus::Draft => "draft",
            InvoiceStatus::Issued => "issued",
            InvoiceStatus::Paid => "paid",
            InvoiceStatus::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "issued" => InvoiceStatus::Issued,
            "paid" => InvoiceStatus::Paid,
            "cancelled" => InvoiceStatus::Cancelled,
            _ => InvoiceStatus::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InvoiceKind {
    Invoice,
    Cancellation,
    /// Abschlagsrechnung zu einem Angebot.
    Installment,
    /// Schlussrechnung zu einem Angebot; zieht bezahlte Abschläge ab.
    Final,
}

impl InvoiceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            InvoiceKind::Invoice => "invoice",
            InvoiceKind::Cancellation => "cancellation",
            InvoiceKind::Installment => "installment",
            InvoiceKind::Final => "final",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "cancellation" => InvoiceKind::Cancellation,
            "installment" => InvoiceKind::Installment,
            "final" => InvoiceKind::Final,
            _ => InvoiceKind::Invoice,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ServiceTime {
    Period { from: NaiveDate, to: NaiveDate },
    Date { date: NaiveDate },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineInput {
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
    /// Zeiteinträge, aus denen die Position stammt; ihre Menge folgt dann den Einträgen.
    #[serde(default)]
    pub time_entry_ids: Vec<Uuid>,
    /// Menge beim Abrechnen übersteuert: Zeiteinträge bleiben gebunden, die Menge wird nicht neu gerechnet.
    #[serde(default)]
    #[ts(type = "boolean", optional)]
    pub quantity_locked: bool,
    /// Angebotsposition, aus der die Rechnungsposition stammt.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub offer_line_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftInput {
    pub customer_id: Uuid,
    /// Ansprechpartner („z. Hd.“): Person der Empfänger-Firma.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub attention_id: Option<Uuid>,
    pub invoice_date: NaiveDate,
    pub service_time: ServiceTime,
    pub payment_days: u32,
    #[serde(default)]
    pub buyer_reference: String,
    #[serde(default)]
    pub order_reference: String,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub closing_text: String,
    pub lines: Vec<LineInput>,
    #[serde(default)]
    pub payment_method_ids: Vec<Uuid>,
    #[serde(default)]
    pub project_id: Option<Uuid>,
    /// Stundennachweis an die Rechnung hängen.
    #[serde(default)]
    pub time_report: bool,
    /// Stand, auf dem die Eingabe beruht; weicht er ab, wurde der Entwurf inzwischen geändert.
    #[serde(default)]
    #[ts(optional)]
    pub expected_updated_at: Option<DateTime<Utc>>,
    /// Eigene Werte der Rechnung; `None` lässt sie unverändert, `Some` ersetzt sie.
    #[serde(default)]
    #[ts(optional)]
    pub custom: Option<CustomValues>,
}

impl DraftInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "customerId" => self.customer_id.is_nil(),
            "attentionId" => self.attention_id.is_none(),
            "projectId" => self.project_id.is_none(),
            "buyerReference" => self.buyer_reference.trim().is_empty(),
            "orderReference" => self.order_reference.trim().is_empty(),
            "introText" => self.intro_text.trim().is_empty(),
            "closingText" => self.closing_text.trim().is_empty(),
            "lines" => self.lines.is_empty(),
            "paymentMethodIds" => self.payment_method_ids.is_empty(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Line {
    pub id: Uuid,
    pub position: u32,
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
    #[ts(type = "string")]
    pub net: Decimal,
    #[serde(default)]
    pub time_entry_ids: Vec<Uuid>,
    #[serde(default)]
    pub quantity_locked: bool,
    /// Nur Angebote kennen Überschriften, Textblöcke und optionale Positionen.
    #[serde(default)]
    pub kind: crate::model::offer::OfferLineKind,
    #[serde(default)]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_line_id: Option<Uuid>,
}

/// Welches Dokument ein Snapshot darstellt; Angebote und Auftragsbestätigungen nutzen
/// dieselbe Druckvorlage wie Rechnungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DocumentType {
    #[default]
    Invoice,
    Offer,
    OrderConfirmation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvoiceSnapshot {
    pub seller: Company,
    pub bank: BankAccount,
    pub small_business: bool,
    pub buyer: Customer,
    pub number: String,
    pub kind: InvoiceKind,
    pub cancels_number: Option<String>,
    pub invoice_date: NaiveDate,
    pub service_time: ServiceTime,
    pub due_date: NaiveDate,
    pub payment_days: u32,
    pub buyer_reference: String,
    pub order_reference: String,
    pub intro_text: String,
    pub closing_text: String,
    pub lines: Vec<Line>,
    pub unit_labels: BTreeMap<String, String>,
    pub totals: Totals,
    pub tax_note: Option<String>,
    pub currency: String,
    #[serde(default)]
    pub logo: Option<SnapshotLogo>,
    /// Beim Stellen eingefrorenes Rechnungsdesign; fehlt bei alten Rechnungen (= Standard).
    #[serde(default)]
    pub design: Option<crate::model::design::InvoiceDesign>,
    /// Beim Stellen eingebettetes Briefpapier (konvertierte Bytes), unabhängig von Dateien im Datenordner.
    #[serde(default)]
    pub letterheads: Option<SnapshotLetterheads>,
    #[serde(default)]
    pub payments: Vec<SnapshotPayment>,
    #[serde(default)]
    pub e_invoice: Option<crate::model::customer::EInvoiceFormat>,
    /// Beim Stellen zugeordnetes Projekt; nachträgliche Zuordnungen ändern den Snapshot nicht.
    #[serde(default)]
    pub project: Option<SnapshotProject>,
    /// Stundennachweis, beim Stellen eingefroren.
    #[serde(default)]
    pub time_report: Option<Vec<SnapshotTimeEntry>>,
    #[serde(default)]
    pub billing_increment: Option<u32>,
    #[serde(default)]
    pub document: DocumentType,
    #[serde(default)]
    pub valid_until: Option<NaiveDate>,
    /// Angebot, auf das sich AB oder Rechnung beziehen.
    #[serde(default)]
    pub offer_number: Option<String>,
    #[serde(default)]
    pub offer_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deductions: Vec<Deduction>,
    /// Zahlungsplan im Angebot bzw. in der Auftragsbestätigung.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payment_plan: Vec<crate::model::offer::PaymentPlanItem>,
    /// Beim Stellen eingefrorene eigene Felder (Kontakt, Projekt, Dokument); fehlt bei alten
    /// Snapshots.
    #[serde(default)]
    pub custom_fields: Vec<SnapshotField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotTimeEntry {
    pub date: NaiveDate,
    pub service: String,
    pub note: String,
    pub minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotProject {
    pub name: String,
    pub number: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotPayment {
    pub kind: crate::model::settings::PaymentKind,
    pub label: String,
    pub account_holder: String,
    pub iban: String,
    pub bic: String,
    pub bank_name: String,
    pub paypal_me: String,
    pub qr_payload: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotLogo {
    pub format: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotLetterheads {
    pub first: Option<SnapshotLogo>,
    pub following: Option<SnapshotLogo>,
}

impl SnapshotLogo {
    pub fn new(bytes: &[u8], format: &str) -> Self {
        use base64::Engine;
        SnapshotLogo {
            format: format.into(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(&self.data_base64)
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Invoice {
    pub id: Uuid,
    pub status: InvoiceStatus,
    pub kind: InvoiceKind,
    pub number: Option<String>,
    pub cancels_id: Option<Uuid>,
    pub cancelled_by_id: Option<Uuid>,
    pub customer_id: Uuid,
    /// Ansprechpartner („z. Hd.“): Person der Empfänger-Firma.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub attention_id: Option<Uuid>,
    pub invoice_date: NaiveDate,
    pub service_time: ServiceTime,
    pub payment_days: u32,
    pub due_date: NaiveDate,
    pub buyer_reference: String,
    pub order_reference: String,
    pub intro_text: String,
    pub closing_text: String,
    pub lines: Vec<Line>,
    pub totals: Totals,
    pub payment_method_ids: Vec<Uuid>,
    pub customer_name: String,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub time_report: bool,
    /// Angebot, aus dem die Rechnung erstellt wurde.
    pub offer_id: Option<Uuid>,
    /// Abgezogene, bezahlte Abschläge (nur Schlussrechnung und deren Storno).
    #[serde(default)]
    pub deductions: Vec<Deduction>,
    /// Zahlbetrag: Brutto abzüglich der Abschläge; sonst gleich dem Brutto.
    #[ts(type = "string")]
    pub amount_due: Decimal,
    pub snapshot: Option<InvoiceSnapshot>,
    pub pdf_file: Option<String>,
    pub pdf_sha256: Option<String>,
    pub xml_file: Option<String>,
    pub issued_at: Option<DateTime<Utc>>,
    pub paid_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvoiceSummary {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub status: InvoiceStatus,
    pub kind: InvoiceKind,
    pub number: Option<String>,
    pub customer_name: String,
    pub invoice_date: NaiveDate,
    #[ts(type = "string")]
    pub gross_total: Decimal,
    pub due_date: NaiveDate,
    pub paid_on: Option<NaiveDate>,
    pub related_id: Option<Uuid>,
    pub related_number: Option<String>,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub offer_id: Option<Uuid>,
    /// Aus einer wiederkehrenden Vorlage erzeugt und noch nicht gestellt.
    pub due_recurring: bool,
}

/// Bezahlter Abschlag, den eine Schlussrechnung abzieht (§ 14 Abs. 5 S. 2 UStG).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Deduction {
    pub invoice_id: Uuid,
    pub number: String,
    pub invoice_date: NaiveDate,
    pub paid_on: NaiveDate,
    #[ts(type = "string")]
    pub net: Decimal,
    pub groups: Vec<TaxGroup>,
    #[ts(type = "string")]
    pub gross: Decimal,
}

impl Deduction {
    /// Gespiegelt für die Stornorechnung einer Schlussrechnung.
    pub fn negated(&self) -> Self {
        Deduction {
            net: -self.net,
            gross: -self.gross,
            groups: self
                .groups
                .iter()
                .map(|g| TaxGroup {
                    net: -g.net,
                    tax: -g.tax,
                    ..g.clone()
                })
                .collect(),
            ..self.clone()
        }
    }
}

/// Zahlbetrag aus Brutto und Abzügen.
pub fn amount_due(totals: &Totals, deductions: &[Deduction]) -> Decimal {
    totals.gross_total - deductions.iter().map(|d| d.gross).sum::<Decimal>()
}

impl InvoiceSnapshot {
    pub fn amount_due(&self) -> Decimal {
        amount_due(&self.totals, &self.deductions)
    }
}

impl Invoice {
    /// Netto, das in Kennzahlen zählt: bei der Schlussrechnung (und ihrem Storno) nur der Rest
    /// nach Abzug der Abschläge, sonst das volle Netto.
    pub fn effective_net(&self) -> Decimal {
        self.totals.net_total - self.deductions.iter().map(|d| d.net).sum::<Decimal>()
    }
}
