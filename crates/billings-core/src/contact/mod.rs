//! Betriebssystemunabhängige Schnittstelle zu Adressbüchern.
//! Adapter (macOS, Linux, CardDAV, vCard …) implementieren [`ContactSource`];
//! der Core kennt nur diese Schnittstelle.

pub mod contract;
pub mod memory;

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactRef {
    pub source: String,
    pub external_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PostalAddress {
    /// Normalisiert: "work", "home" oder frei.
    pub label: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LabeledEmail {
    pub label: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Contact {
    pub reference: ContactRef,
    pub given_name: String,
    pub family_name: String,
    pub organization: String,
    pub addresses: Vec<PostalAddress>,
    pub emails: Vec<LabeledEmail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactSummary {
    pub reference: ContactRef,
    pub label: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Availability {
    Available,
    NeedsPermission,
    Denied,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactSourceInfo {
    pub id: String,
    pub name: String,
    pub availability: Availability,
    /// Ob „In Kontakte öffnen“ für diese Quelle möglich ist.
    pub can_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkChoice {
    pub address_index: u32,
    pub email_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ContactField {
    CompanyName,
    ContactName,
    Street,
    PostalCode,
    City,
    Country,
    Email,
}

impl ContactField {
    pub const ALL: [ContactField; 7] = [
        ContactField::CompanyName,
        ContactField::ContactName,
        ContactField::Street,
        ContactField::PostalCode,
        ContactField::City,
        ContactField::Country,
        ContactField::Email,
    ];

    /// Feldname wie in `CustomerInput` (camelCase).
    pub fn key(self) -> &'static str {
        match self {
            ContactField::CompanyName => "companyName",
            ContactField::ContactName => "contactName",
            ContactField::Street => "street",
            ContactField::PostalCode => "postalCode",
            ContactField::City => "city",
            ContactField::Country => "country",
            ContactField::Email => "email",
        }
    }
}

/// Die aus einem Kontakt abgeleiteten Kundenfelder.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactFields {
    pub company_name: String,
    pub contact_name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub email: String,
}

impl ContactFields {
    pub fn get(&self, field: ContactField) -> &str {
        match field {
            ContactField::CompanyName => &self.company_name,
            ContactField::ContactName => &self.contact_name,
            ContactField::Street => &self.street,
            ContactField::PostalCode => &self.postal_code,
            ContactField::City => &self.city,
            ContactField::Country => &self.country,
            ContactField::Email => &self.email,
        }
    }
}

/// Ländername oder ISO-Code -> ISO-2. Unbekannte Namen ergeben "" (Pflichtfeld-Fehler statt ungültiger Daten).
pub fn normalize_country(raw: &str) -> String {
    let t = raw.trim();
    if t.chars().count() == 2 && t.chars().all(|c| c.is_ascii_alphabetic()) {
        return t.to_ascii_uppercase();
    }
    let key = t.to_lowercase();
    let code = match key.as_str() {
        "deutschland" | "germany" | "allemagne" | "bundesrepublik deutschland" => "DE",
        "österreich" | "oesterreich" | "austria" => "AT",
        "schweiz" | "switzerland" | "suisse" | "svizzera" => "CH",
        "frankreich" | "france" => "FR",
        "niederlande" | "netherlands" | "the netherlands" | "holland" => "NL",
        "belgien" | "belgium" => "BE",
        "luxemburg" | "luxembourg" => "LU",
        "italien" | "italy" | "italia" => "IT",
        "spanien" | "spain" | "españa" => "ES",
        "portugal" => "PT",
        "dänemark" | "denmark" => "DK",
        "schweden" | "sweden" => "SE",
        "norwegen" | "norway" => "NO",
        "finnland" | "finland" => "FI",
        "polen" | "poland" => "PL",
        "tschechien" | "czech republic" | "czechia" => "CZ",
        "irland" | "ireland" => "IE",
        "vereinigtes königreich" | "großbritannien" | "united kingdom" | "uk" | "great britain" => {
            "GB"
        }
        "vereinigte staaten" | "usa" | "united states" | "united states of america" => "US",
        _ => "",
    };
    code.to_string()
}

impl Contact {
    pub fn default_choice(&self) -> LinkChoice {
        let pick = |labels: Vec<&str>| {
            labels
                .iter()
                .position(|l| l.eq_ignore_ascii_case("work"))
                .unwrap_or(0) as u32
        };
        LinkChoice {
            address_index: pick(self.addresses.iter().map(|a| a.label.as_str()).collect()),
            email_index: pick(self.emails.iter().map(|e| e.label.as_str()).collect()),
        }
    }

    pub fn fields(&self, choice: &LinkChoice) -> ContactFields {
        let default = self.default_choice();
        let ai = if (choice.address_index as usize) < self.addresses.len() {
            choice.address_index
        } else {
            default.address_index
        } as usize;
        let ei = if (choice.email_index as usize) < self.emails.len() {
            choice.email_index
        } else {
            default.email_index
        } as usize;
        let a = self.addresses.get(ai);
        let t = |s: &str| s.trim().to_string();
        ContactFields {
            company_name: t(&self.organization),
            contact_name: t(&format!(
                "{} {}",
                self.given_name.trim(),
                self.family_name.trim()
            )),
            street: a.map(|a| t(&a.street)).unwrap_or_default(),
            postal_code: a.map(|a| t(&a.postal_code)).unwrap_or_default(),
            city: a.map(|a| t(&a.city)).unwrap_or_default(),
            country: a.map(|a| normalize_country(&a.country)).unwrap_or_default(),
            email: self
                .emails
                .get(ei)
                .map(|e| t(&e.address))
                .unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContactError {
    #[error("Zugriff auf Kontakte nicht erlaubt")]
    PermissionDenied,
    #[error("Adressbuch nicht verfügbar")]
    Unavailable,
    #[error("Adressbuch-Fehler: {0}")]
    Other(String),
}

impl From<ContactError> for CoreError {
    fn from(e: ContactError) -> Self {
        CoreError::Contacts(e.to_string())
    }
}

/// Ein Adressbuch. Regeln: `external_id` ist stabil; `get` liefert `None` für gelöschte
/// Kontakte (nie einen Fehler); `search` liefert höchstens `limit` Treffer; ein Fehler
/// bedeutet nie „Kontakt gelöscht“.
pub trait ContactSource: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> String;
    fn availability(&self) -> Availability;
    fn request_access(&self) -> Result<Availability, ContactError>;
    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError>;
    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError>;
    fn open_in_app(&self, external_id: &str) -> Result<(), ContactError>;
}
