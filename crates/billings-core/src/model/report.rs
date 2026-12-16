use crate::model::invoice::{InvoiceKind, InvoiceStatus};
use crate::tax::TaxCategory;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Wann eine Buchung zum Zeitraum zählt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportBasis {
    InvoiceDate,
    PaymentDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportFilter {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub basis: ReportBasis,
    #[serde(default)]
    pub article_ids: Vec<Uuid>,
    #[serde(default)]
    pub customer_ids: Vec<Uuid>,
    #[serde(default)]
    pub project_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BookingKind {
    /// Rechnungsposition.
    Line,
    /// Abzug eines Abschlags in einer Schlussrechnung.
    Deduction,
}

/// Eine Zeile der Auswertung: eine Rechnungsposition oder ein Abschlagsabzug.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Booking {
    pub date: NaiveDate,
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub invoice_kind: InvoiceKind,
    pub invoice_status: InvoiceStatus,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub customer_number: String,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub project_number: Option<String>,
    /// Produkt-ID, `none` (ohne Produkt) oder `installments` (Abschläge, verrechnet).
    pub service_key: String,
    pub service: String,
    pub title: String,
    #[ts(type = "string")]
    pub quantity: Decimal,
    pub unit_code: String,
    #[ts(type = "string")]
    pub unit_price: Decimal,
    #[ts(type = "string")]
    pub net: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    pub tax_category: TaxCategory,
    pub kind: BookingKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportTotals {
    #[ts(type = "string")]
    pub net: Decimal,
    /// Nur ohne Leistungsfilter: Steuer pro Position wäre nur gerundet.
    #[ts(type = "string | null")]
    pub tax: Option<Decimal>,
    #[ts(type = "string | null")]
    pub gross: Option<Decimal>,
    #[ts(type = "string")]
    pub hours: Decimal,
    #[ts(type = "number")]
    pub invoices: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportGroup {
    pub key: String,
    pub label: String,
    #[ts(type = "string")]
    pub net: Decimal,
    #[ts(type = "string")]
    pub hours: Decimal,
    /// Netto-Anteil in Prozent, eine Nachkommastelle.
    #[ts(type = "string")]
    pub share: Decimal,
    #[ts(type = "number")]
    pub invoices: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Report {
    pub filter: ReportFilter,
    pub totals: ReportTotals,
    pub by_service: Vec<ReportGroup>,
    pub by_customer: Vec<ReportGroup>,
    pub by_month: Vec<ReportGroup>,
    pub bookings: Vec<Booking>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportFormat {
    Csv,
    Json,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportGroupBy {
    Service,
    Customer,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportPrintOptions {
    pub group_by: ReportGroupBy,
    pub with_bookings: bool,
}
