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
}
