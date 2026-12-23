use crate::model::invoice::LineInput;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Leistungszeitraum relativ zum Termin: so viele volle Monate wie das Intervall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PeriodMode {
    #[default]
    Previous,
    Current,
    Next,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecurringInput {
    pub name: String,
    pub customer_id: Uuid,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub attention_id: Option<Uuid>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub project_id: Option<Uuid>,
    pub lines: Vec<LineInput>,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub closing_text: String,
    pub payment_days: u32,
    #[serde(default)]
    pub payment_method_ids: Vec<Uuid>,
    #[serde(default)]
    pub buyer_reference: String,
    #[serde(default)]
    pub order_reference: String,
    /// Alle N Monate.
    pub interval_months: u32,
    /// Tag im Monat; `None` = Monatsletzter.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub day: Option<u32>,
    /// Nächster Termin; wird beim Speichern auf `day` in seinem Monat gelegt.
    pub next_date: NaiveDate,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub end_date: Option<NaiveDate>,
    pub active: bool,
    #[serde(default)]
    pub period_mode: PeriodMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recurring {
    pub id: Uuid,
    #[serde(flatten)]
    pub data: RecurringInput,
    pub customer_name: String,
    /// Summe der Positionen ohne Umsatzsteuer.
    #[ts(type = "string")]
    pub net_total: Decimal,
    /// Grund, warum derzeit kein Entwurf erzeugt werden kann.
    pub problem: Option<String>,
}
