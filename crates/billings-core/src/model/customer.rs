use crate::error::{CoreError, Result, ValidationIssue};
use crate::tax::TaxMode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum EInvoiceFormat {
    #[default]
    Zugferd,
    Xrechnung,
}

impl EInvoiceFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            EInvoiceFormat::Zugferd => "zugferd",
            EInvoiceFormat::Xrechnung => "xrechnung",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s == "xrechnung" {
            EInvoiceFormat::Xrechnung
        } else {
            EInvoiceFormat::Zugferd
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Customer {
    pub id: Uuid,
    pub customer_number: String,
    pub company_name: String,
    pub contact_name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub email: String,
    pub vat_id: String,
    pub leitweg_id: String,
    pub note: String,
    pub tax_mode: TaxMode,
    pub payment_days: Option<u32>,
    pub payment_method_ids: Option<Vec<Uuid>>,
    #[serde(default)]
    pub e_invoice_format: EInvoiceFormat,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Customer {
    pub fn display_name(&self) -> String {
        if self.company_name.trim().is_empty() {
            self.contact_name.clone()
        } else {
            self.company_name.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CustomerInput {
    pub customer_number: String,
    pub company_name: String,
    pub contact_name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub email: String,
    pub vat_id: String,
    pub leitweg_id: String,
    pub note: String,
    pub tax_mode: TaxMode,
    pub payment_days: Option<u32>,
    pub payment_method_ids: Option<Vec<Uuid>>,
    pub e_invoice_format: EInvoiceFormat,
}

impl CustomerInput {
    pub fn validate(&self) -> Result<()> {
        let mut issues = Vec::new();
        let blank = |s: &str| s.trim().is_empty();
        if blank(&self.company_name) && blank(&self.contact_name) {
            issues.push(ValidationIssue::new(
                "companyName",
                "Firmenname oder Ansprechpartner angeben",
            ));
        }
        for (field, value, label) in [
            ("street", &self.street, "Straße"),
            ("postalCode", &self.postal_code, "PLZ"),
            ("city", &self.city, "Ort"),
            ("country", &self.country, "Land"),
        ] {
            if blank(value) {
                issues.push(ValidationIssue::new(field, format!("{label} fehlt")));
            }
        }
        if self.tax_mode == TaxMode::EuReverseCharge && blank(&self.vat_id) {
            issues.push(ValidationIssue::new(
                "vatId",
                "USt-IdNr. ist bei Reverse Charge Pflicht",
            ));
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(CoreError::Validation(issues))
        }
    }
}
