use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimeEntryInput {
    pub project_id: Uuid,
    pub date: NaiveDate,
    pub minutes: u32,
    #[serde(default)]
    pub note: String,
    /// Leistung des Eintrags; ohne Angabe die Standard-Leistung des Projekts.
    #[serde(default)]
    pub article_id: Option<Uuid>,
    #[serde(default = "yes")]
    pub billable: bool,
    /// Menge bei Tages-, Mengen- und Pauschalbuchungen (Leistung nicht in Stunden); bei Zeit ignoriert.
    #[serde(default)]
    #[ts(type = "string | null", optional)]
    pub quantity: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimeEntry {
    pub id: Uuid,
    pub project_id: Uuid,
    pub date: NaiveDate,
    pub minutes: u32,
    pub note: String,
    pub user: String,
    pub running_since: Option<DateTime<Utc>>,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub article_id: Option<Uuid>,
    pub service_title: Option<String>,
    pub billable: bool,
    /// Gesetzt bei Tages-, Mengen- und Pauschalbuchungen; dann ist `minutes` 0.
    #[ts(type = "string | null")]
    pub quantity: Option<Decimal>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunningTimer {
    pub entry: TimeEntry,
    pub project_name: String,
    pub project_color: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BillGrouping {
    PerEntry,
    PerDay,
    Single,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BillHoursInput {
    pub project_id: Uuid,
    pub entry_ids: Vec<Uuid>,
    pub grouping: BillGrouping,
    /// Bestehender Entwurf des Projekts; ohne Angabe entsteht ein neuer Entwurf.
    #[serde(default)]
    pub draft_id: Option<Uuid>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub unit_price: Option<Decimal>,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub tax_rate: Option<Decimal>,
    #[serde(default)]
    pub time_report: bool,
    /// Übersteuerung je Leistung beim Abrechnen (Einheit, Menge, Preis).
    #[serde(default)]
    #[ts(as = "Option<Vec<BillOverride>>", optional)]
    pub overrides: Vec<BillOverride>,
}

/// Übersteuert beim Abrechnen, wie die Buchungen einer Leistung in der Rechnung erscheinen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BillOverride {
    /// Leistung; `None` für Zeit ohne Leistung.
    #[serde(default)]
    pub article_id: Option<Uuid>,
    #[serde(default)]
    pub unit_code: Option<String>,
    /// Feste Menge statt der aus den Buchungen berechneten; nur bei einer Position je Leistung.
    #[serde(default)]
    #[ts(type = "string | null")]
    pub quantity: Option<Decimal>,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub unit_price: Option<Decimal>,
}
