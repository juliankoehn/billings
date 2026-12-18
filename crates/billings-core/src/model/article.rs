use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::CustomValues;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Article {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub unit_code: String,
    #[ts(type = "string")]
    pub unit_price: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArticleInput {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub unit_code: String,
    #[ts(type = "string")]
    pub unit_price: Decimal,
    #[ts(type = "string")]
    pub tax_rate: Decimal,
    /// `None`: eigene Werte unverändert lassen; `Some`: vollständiger Ersatz.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub custom: Option<CustomValues>,
}

impl ArticleInput {
    pub fn validate(&self, rates: &[Decimal]) -> Result<()> {
        let mut issues = Vec::new();
        if self.title.trim().is_empty() {
            issues.push(ValidationIssue::new("title", "Bezeichnung fehlt"));
        }
        if self.unit_price.normalize().scale() > 4 {
            issues.push(ValidationIssue::new(
                "unitPrice",
                "höchstens 4 Nachkommastellen",
            ));
        }
        if !rates.contains(&self.tax_rate) {
            issues.push(ValidationIssue::new("taxRate", "unbekannter Steuersatz"));
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(CoreError::Validation(issues))
        }
    }
}
