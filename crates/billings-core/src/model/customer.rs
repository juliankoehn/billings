use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::{CustomModel, CustomValues};
use crate::services::system_fields::missing;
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

/// Art eines Datensatzes in `customers`: Firma (Organisation) oder Person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum CustomerKind {
    #[default]
    Company,
    Person,
}

impl CustomerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CustomerKind::Company => "company",
            CustomerKind::Person => "person",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s == "person" {
            CustomerKind::Person
        } else {
            CustomerKind::Company
        }
    }
}

/// Teilt einen vollen Namen: letztes Wort → Nachname, Rest → Vorname; ein Wort → Nachname.
/// Mehrfache Leerzeichen werden zusammengefasst.
pub fn split_name(full: &str) -> (String, String) {
    let mut words: Vec<&str> = full.split_whitespace().collect();
    match words.pop() {
        None => (String::new(), String::new()),
        Some(last) => (words.join(" "), last.to_string()),
    }
}

/// „Vorname Nachname“, ohne doppelte oder äußere Leerzeichen.
pub fn full_name(first: &str, last: &str) -> String {
    first
        .split_whitespace()
        .chain(last.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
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
    // Neue Felder mit serde-Default: eingefrorene Stände (Snapshots) älterer Versionen bleiben lesbar.
    #[serde(default)]
    pub kind: CustomerKind,
    /// Nur bei Personen: Hauptfirma. Weitere stehen in `other_companies`.
    #[serde(default)]
    pub company_id: Option<Uuid>,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    /// Rolle der Person, z. B. „Buchhaltung“.
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub mobile: String,
    /// CRM-Status (je Modell Firma/Kontakt); nach Migration 012 immer gesetzt.
    #[serde(default)]
    pub status_id: Option<Uuid>,
    /// Tags, nach Beschriftung sortiert.
    #[serde(default)]
    pub tag_ids: Vec<Uuid>,
    /// Nur bei Personen: weitere Firmen neben der Hauptfirma `company_id`.
    #[serde(default)]
    pub other_companies: Vec<CompanyLink>,
    /// Abweichende E-Mail und Telefonnummer bei der Hauptfirma. Nur gesetzt, wenn eine weitere
    /// Firma zur Hauptfirma wurde und das Adressbuch die Angaben am Kontakt selbst führt.
    #[serde(default)]
    pub main_company_details: Option<CompanyLink>,
}

/// Weitere Firma eines Kontakts mit seinen Angaben dort.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompanyLink {
    pub company_id: Uuid,
    pub position: String,
    /// Leer: Es gilt die E-Mail des Kontakts.
    pub email: String,
    /// Leer: Es gilt das Telefon des Kontakts.
    pub phone: String,
}

/// Angaben eines Kontakts bei einer weiteren Firma.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CompanyLinkInput {
    pub position: String,
    pub email: String,
    pub phone: String,
}

impl Customer {
    pub fn display_name(&self) -> String {
        let name = match self.kind {
            CustomerKind::Person => full_name(&self.first_name, &self.last_name),
            CustomerKind::Company => self.company_name.trim().to_string(),
        };
        // Alte Stände (Privatkunde ohne Art, Snapshots) tragen den Namen nur in `contact_name`.
        if name.is_empty() {
            self.contact_name.clone()
        } else {
            name
        }
    }

    /// Darf Empfänger von Dokumenten sein: Firma oder Person ohne Firma.
    pub fn is_billable(&self) -> bool {
        self.kind == CustomerKind::Company || self.company_id.is_none()
    }

    /// Vollständige Anschrift (Straße, PLZ, Ort, Land).
    pub fn has_address(&self) -> bool {
        [&self.street, &self.postal_code, &self.city, &self.country]
            .iter()
            .all(|s| !s.trim().is_empty())
    }
}

/// Filter für `CustomerService::list_filtered`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CustomerFilter {
    /// Freitext über Name, Kundennummer und Ort.
    #[ts(optional = nullable)]
    pub query: Option<String>,
    #[ts(optional = nullable)]
    pub kind: Option<CustomerKind>,
    /// Nur Personen dieser Firma.
    #[ts(optional = nullable)]
    pub company_id: Option<Uuid>,
    /// Nur mögliche Empfänger (Firmen und Personen ohne Firma).
    pub billable_only: bool,
    /// Nur Datensätze mit einem dieser Status (leer = alle).
    #[ts(as = "Option<Vec<Uuid>>", optional)]
    pub status_ids: Vec<Uuid>,
    /// Nur Datensätze mit mindestens einem dieser Tags (leer = alle).
    #[ts(as = "Option<Vec<Uuid>>", optional)]
    pub tag_ids: Vec<Uuid>,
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
    pub kind: CustomerKind,
    #[ts(optional = nullable)]
    pub company_id: Option<Uuid>,
    pub first_name: String,
    pub last_name: String,
    pub position: String,
    pub phone: String,
    pub mobile: String,
    /// `None`: eigene Werte unverändert lassen; `Some`: vollständiger Ersatz.
    #[ts(optional = nullable)]
    pub custom: Option<CustomValues>,
    /// CRM-Status; `None` = unverändert, beim Anlegen der erste nicht archivierte Status.
    #[ts(optional = nullable)]
    pub status_id: Option<Uuid>,
}

impl From<&Customer> for CustomerInput {
    fn from(c: &Customer) -> Self {
        CustomerInput {
            customer_number: c.customer_number.clone(),
            company_name: c.company_name.clone(),
            contact_name: c.contact_name.clone(),
            street: c.street.clone(),
            postal_code: c.postal_code.clone(),
            city: c.city.clone(),
            country: c.country.clone(),
            email: c.email.clone(),
            vat_id: c.vat_id.clone(),
            leitweg_id: c.leitweg_id.clone(),
            note: c.note.clone(),
            tax_mode: c.tax_mode,
            payment_days: c.payment_days,
            payment_method_ids: c.payment_method_ids.clone(),
            e_invoice_format: c.e_invoice_format,
            kind: c.kind,
            company_id: c.company_id,
            first_name: c.first_name.clone(),
            last_name: c.last_name.clone(),
            position: c.position.clone(),
            phone: c.phone.clone(),
            mobile: c.mobile.clone(),
            custom: None,
            status_id: c.status_id,
        }
    }
}

impl CustomerInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        let text = match key {
            "customerNumber" => &self.customer_number,
            "companyName" => &self.company_name,
            "street" => &self.street,
            "postalCode" => &self.postal_code,
            "city" => &self.city,
            "country" => &self.country,
            "email" => &self.email,
            "vatId" => &self.vat_id,
            "leitwegId" => &self.leitweg_id,
            "firstName" => &self.first_name,
            "lastName" => &self.last_name,
            "position" => &self.position,
            "phone" => &self.phone,
            "mobile" => &self.mobile,
            "companyId" => return self.company_id.is_none(),
            "paymentDays" => return self.payment_days.is_none(),
            _ => return false,
        };
        text.trim().is_empty()
    }

    /// Darf Empfänger von Dokumenten sein: Firma oder Person ohne Firma.
    pub fn is_billable(&self) -> bool {
        self.kind == CustomerKind::Company || self.company_id.is_none()
    }

    /// Prüft die Felder je Art. Ob `company_id` auf eine Firma zeigt, prüft der Service.
    /// Die Anschrift ist beim Speichern nie Pflicht, erst wenn ein Dokument das Haus verlässt.
    pub fn validate(&self) -> Result<()> {
        let blank = |s: &str| s.trim().is_empty();
        let model = match self.kind {
            CustomerKind::Company => CustomModel::Company,
            CustomerKind::Person => CustomModel::Person,
        };
        let mut issues = missing(model, |k| self.is_blank(k));
        match self.kind {
            CustomerKind::Company => {
                if self.company_id.is_some() {
                    issues.push(ValidationIssue::new(
                        "companyId",
                        "Eine Firma gehört zu keiner Firma",
                    ));
                }
            }
            CustomerKind::Person => {
                if blank(&self.first_name) && blank(&self.last_name) {
                    issues.push(ValidationIssue::new(
                        "lastName",
                        "Vor- oder Nachname angeben",
                    ));
                }
            }
        }
        // Rechnungsfelder gelten nur für mögliche Empfänger; bei Personen mit Firma werden sie ignoriert.
        if self.is_billable() && self.tax_mode == TaxMode::EuReverseCharge && blank(&self.vat_id) {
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

/// Letzte gestellte Rechnung (für die Übersicht).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LastInvoice {
    pub id: Uuid,
    pub number: Option<String>,
    pub invoice_date: chrono::NaiveDate,
    #[ts(type = "string")]
    pub gross: rust_decimal::Decimal,
}

/// Kennzahlen einer Firma (inkl. ihrer Kontakte als Empfänger) oder eines Kontakts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomerSummary {
    /// Netto der im laufenden Kalenderjahr datierten gestellten Rechnungen (ohne Stornierte).
    #[ts(type = "string")]
    pub revenue_year: rust_decimal::Decimal,
    /// Zahlbetrag der gestellten, unbezahlten Rechnungen.
    #[ts(type = "string")]
    pub open_amount: rust_decimal::Decimal,
    pub last_invoice: Option<LastInvoice>,
    /// Abgeschlossene, weder angenommene noch abgelehnte Angebote.
    pub open_offers: u32,
    /// Brutto der offenen Angebote.
    #[ts(type = "string")]
    pub open_offers_amount: rust_decimal::Decimal,
}
