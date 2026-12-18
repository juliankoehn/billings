use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::{CustomModel, CustomValues};
use crate::services::system_fields::missing;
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
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "title" => self.title.trim().is_empty(),
            "description" => self.description.trim().is_empty(),
            "unitCode" => self.unit_code.trim().is_empty(),
            _ => false,
        }
    }

    pub fn validate(&self, rates: &[Decimal]) -> Result<()> {
        let mut issues = missing(CustomModel::Article, |k| self.is_blank(k));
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
