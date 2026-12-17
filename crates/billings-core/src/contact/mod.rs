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
pub struct LabeledPhone {
    pub label: String,
    pub number: String,
}

/// Wird mit der abgeleiteten Einordnung [`Contact::is_company`] als `isCompany` serialisiert,
/// damit die Oberfläche sie nicht nachbauen muss (siehe `Serialize`-Implementierung unten).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Contact {
    pub reference: ContactRef,
    pub given_name: String,
    pub family_name: String,
    pub organization: String,
    pub addresses: Vec<PostalAddress>,
    pub emails: Vec<LabeledEmail>,
    #[serde(default)]
    pub phones: Vec<LabeledPhone>,
    /// Die Quelle kennzeichnet die Karte ausdrücklich als Firma (Apple `X-ABShowAs:COMPANY`,
    /// vCard 4 `KIND:org`, macOS `CNContactType.organization`). Serialisiert wird die abgeleitete
    /// Einordnung: Karten ohne Namen, aber mit Organisation sind auch ohne Kennzeichen Firmen.
    #[serde(default)]
    pub is_company: bool,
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

/// Was beim Übernehmen einer Personenkarte mit Firma passiert. Firmenkarten ignorieren die Wahl.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum CompanyChoice {
    /// Person ohne Firma; sie bekommt die Adresse der Karte.
    #[default]
    None,
    /// Person zu dieser bestehenden Firma.
    Existing { id: uuid::Uuid },
    /// Neue Firma aus der Organisation der Karte (mit deren Adresse) und Person dazu.
    Create,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkChoice {
    pub address_index: u32,
    pub email_index: u32,
    /// Nur beim Übernehmen; fehlt sie, gilt „ohne Firma“.
    #[serde(default)]
    #[ts(as = "Option<CompanyChoice>", optional)]
    pub company: CompanyChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ContactField {
    CompanyName,
    ContactName,
    FirstName,
    LastName,
    Street,
    PostalCode,
    City,
    Country,
    Email,
    Phone,
}

impl ContactField {
    pub const ALL: [ContactField; 10] = [
        ContactField::CompanyName,
        ContactField::ContactName,
        ContactField::FirstName,
        ContactField::LastName,
        ContactField::Street,
        ContactField::PostalCode,
        ContactField::City,
        ContactField::Country,
        ContactField::Email,
        ContactField::Phone,
    ];

    /// Adressfelder: bei Personen mit Firma nicht vom Adressbuch geführt.
    pub fn is_address(self) -> bool {
        matches!(
            self,
            ContactField::Street
                | ContactField::PostalCode
                | ContactField::City
                | ContactField::Country
        )
    }

    /// Feldname wie in `CustomerInput` (camelCase).
    pub fn key(self) -> &'static str {
        match self {
            ContactField::CompanyName => "companyName",
            ContactField::ContactName => "contactName",
            ContactField::FirstName => "firstName",
            ContactField::LastName => "lastName",
            ContactField::Street => "street",
            ContactField::PostalCode => "postalCode",
            ContactField::City => "city",
            ContactField::Country => "country",
            ContactField::Email => "email",
            ContactField::Phone => "phone",
        }
    }
}

/// Die aus einem Kontakt abgeleiteten Kundenfelder. Auch als Abgleichsstand gespeichert; ältere
/// Stände kennen Vorname, Nachname, Telefon und Art noch nicht (serde-Default).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ContactFields {
    /// Organisation der Karte (bei Personen der Name ihrer Firma).
    pub company_name: String,
    /// „Vorname Nachname“.
    pub contact_name: String,
    pub first_name: String,
    pub last_name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub email: String,
    pub phone: String,
    /// Die Karte ist eine Firma, keine Person.
    pub is_company: bool,
}

impl ContactFields {
    pub fn get(&self, field: ContactField) -> &str {
        match field {
            ContactField::CompanyName => &self.company_name,
            ContactField::ContactName => &self.contact_name,
            ContactField::FirstName => &self.first_name,
            ContactField::LastName => &self.last_name,
            ContactField::Street => &self.street,
            ContactField::PostalCode => &self.postal_code,
            ContactField::City => &self.city,
            ContactField::Country => &self.country,
            ContactField::Email => &self.email,
            ContactField::Phone => &self.phone,
        }
    }
}

/// Ländername oder ISO-Code -> ISO-2. Unbekannte Namen ergeben "" (unvollständige Anschrift statt
/// ungültiger Daten).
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

/// Index des ersten Eintrags mit Label `work`, sonst 0.
fn pick_work<'a>(labels: impl Iterator<Item = &'a str>) -> usize {
    labels
        .collect::<Vec<_>>()
        .iter()
        .position(|l| l.eq_ignore_ascii_case("work"))
        .unwrap_or(0)
}

impl Serialize for Contact {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("Contact", 8)?;
        st.serialize_field("reference", &self.reference)?;
        st.serialize_field("givenName", &self.given_name)?;
        st.serialize_field("familyName", &self.family_name)?;
        st.serialize_field("organization", &self.organization)?;
        st.serialize_field("addresses", &self.addresses)?;
        st.serialize_field("emails", &self.emails)?;
        st.serialize_field("phones", &self.phones)?;
        st.serialize_field("isCompany", &self.is_company())?;
        st.end()
    }
}

impl Contact {
    /// Firma: ausdrücklich gekennzeichnet, oder ohne Namen, aber mit Organisation.
    pub fn is_company(&self) -> bool {
        self.is_company
            || (self.given_name.trim().is_empty()
                && self.family_name.trim().is_empty()
                && !self.organization.trim().is_empty())
    }

    pub fn default_choice(&self) -> LinkChoice {
        LinkChoice {
            address_index: pick_work(self.addresses.iter().map(|a| a.label.as_str())) as u32,
            email_index: pick_work(self.emails.iter().map(|e| e.label.as_str())) as u32,
            company: CompanyChoice::None,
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
        let phone = self
            .phones
            .get(pick_work(self.phones.iter().map(|p| p.label.as_str())))
            .map(|p| t(&p.number))
            .unwrap_or_default();
        ContactFields {
            company_name: t(&self.organization),
            contact_name: crate::model::customer::full_name(&self.given_name, &self.family_name),
            first_name: t(&self.given_name),
            last_name: t(&self.family_name),
            street: a.map(|a| t(&a.street)).unwrap_or_default(),
            postal_code: a.map(|a| t(&a.postal_code)).unwrap_or_default(),
            city: a.map(|a| t(&a.city)).unwrap_or_default(),
            country: a.map(|a| normalize_country(&a.country)).unwrap_or_default(),
            email: self
                .emails
                .get(ei)
                .map(|e| t(&e.address))
                .unwrap_or_default(),
            phone,
            is_company: self.is_company(),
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
