use crate::model::custom::CustomValues;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Projektfarben mit mindestens 3:1 Kontrast auf Weiß.
pub const PROJECT_COLORS: [&str; 8] = [
    "#1e4078", "#b45309", "#047857", "#7c3aed", "#be123c", "#0e7490", "#4d7c0f", "#57534e",
];

pub const BILLING_INCREMENTS: [u32; 4] = [1, 5, 15, 30];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProjectStatus {
    #[default]
    Active,
    Closed,
}

impl ProjectStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ProjectStatus::Active => "active",
            ProjectStatus::Closed => "closed",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s == "closed" {
            ProjectStatus::Closed
        } else {
            ProjectStatus::Active
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectRateInput {
    pub article_id: Uuid,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub hourly_rate: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectRate {
    pub article_id: Uuid,
    pub title: String,
    #[ts(type = "string")]
    pub catalog_price: Decimal,
    #[ts(type = "string | null")]
    pub hourly_rate: Option<Decimal>,
    #[ts(type = "string")]
    pub effective_rate: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    /// Einheit des Produkts: `HUR` = Zeitbuchung, sonst Buchung mit Menge (Tag, Pauschale, Stück …).
    pub unit_code: String,
}

/// Ansprechperson eines Projekts: Kontakt der Empfänger-Firma mit Rolle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectContact {
    pub person_id: Uuid,
    /// Frei, z. B. „Technik“ oder „Einkauf“; leer erlaubt.
    pub role: String,
    /// Reihenfolge ab 0; die erste Person wird Ansprechpartner von Rechnungen aus dem Projekt.
    pub position: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectContactInput {
    pub person_id: Uuid,
    #[serde(default)]
    pub role: String,
}

fn default_increment() -> u32 {
    1
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectInput {
    pub customer_id: Uuid,
    pub name: String,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub status: ProjectStatus,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub budget_amount: Option<Decimal>,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub budget_hours: Option<Decimal>,
    #[serde(default = "default_increment")]
    pub billing_increment_minutes: u32,
    #[serde(default = "yes")]
    pub billable: bool,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    /// Leer = Farbe aus der Palette wählen.
    #[serde(default)]
    pub color: String,
    #[serde(default = "yes")]
    pub include_time_report: bool,
    #[serde(default)]
    pub rates: Vec<ProjectRateInput>,
    /// `None`: eigene Werte unverändert lassen; `Some`: vollständiger Ersatz.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub custom: Option<CustomValues>,
    /// Ansprechpersonen in Reihenfolge. `None`: unverändert (beim Anlegen keine);
    /// `Some`: vollständiger Ersatz.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub contacts: Option<Vec<ProjectContactInput>>,
    /// Beim Wechsel des Empfängers die Angebote des Projekts mitnehmen.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub move_offers: bool,
}

impl ProjectInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "customerId" => self.customer_id.is_nil(),
            "name" => self.name.trim().is_empty(),
            "number" => self.number.trim().is_empty(),
            "notes" => self.notes.trim().is_empty(),
            "budgetAmount" => self.budget_amount.is_none(),
            "budgetHours" => self.budget_hours.is_none(),
            "startDate" => self.start_date.is_none(),
            "endDate" => self.end_date.is_none(),
            "color" => self.color.is_empty(),
            "rates" => self.rates.is_empty(),
            _ => false,
        }
    }
}

impl Default for ProjectInput {
    fn default() -> Self {
        ProjectInput {
            customer_id: Uuid::nil(),
            name: String::new(),
            number: String::new(),
            status: ProjectStatus::Active,
            notes: String::new(),
            budget_amount: None,
            budget_hours: None,
            billing_increment_minutes: 1,
            billable: true,
            start_date: None,
            end_date: None,
            color: String::new(),
            include_time_report: true,
            rates: Vec::new(),
            custom: None,
            contacts: None,
            move_offers: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WeekMinutes {
    /// Montag der Woche.
    pub week_start: NaiveDate,
    pub minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectStats {
    pub project_id: Uuid,
    #[ts(type = "string")]
    pub billed_net: Decimal,
    #[ts(type = "string")]
    pub planned_net: Decimal,
    #[ts(type = "string")]
    pub open_gross: Decimal,
    #[ts(type = "string")]
    pub billed_hours: Decimal,
    pub open_minutes: u32,
    pub nonbillable_minutes: u32,
    #[ts(type = "string | null")]
    pub unbilled_value: Option<Decimal>,
    #[ts(type = "string | null")]
    pub amount_ratio: Option<Decimal>,
    #[ts(type = "string | null")]
    pub hours_ratio: Option<Decimal>,
    pub overdue: bool,
    pub weekly: Vec<WeekMinutes>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectOverview {
    pub project: Project,
    pub stats: ProjectStats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Project {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub name: String,
    pub number: String,
    pub status: ProjectStatus,
    pub notes: String,
    #[ts(type = "string | null")]
    pub budget_amount: Option<Decimal>,
    #[ts(type = "string | null")]
    pub budget_hours: Option<Decimal>,
    pub billing_increment_minutes: u32,
    pub billable: bool,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub color: String,
    pub include_time_report: bool,
    pub rates: Vec<ProjectRate>,
    /// Ansprechpersonen nach `position`.
    pub contacts: Vec<ProjectContact>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
