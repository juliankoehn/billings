//! CRM an Firmen und Kontakten: Status, Tags und Änderungsprotokoll.

use crate::model::customer::CustomerKind;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Modell, an dem ein Status hängt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrmModel {
    Company,
    Person,
}

impl CrmModel {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            CrmModel::Company => "company",
            CrmModel::Person => "person",
        }
    }

    pub(crate) fn from_db(s: &str) -> Self {
        if s == "person" {
            CrmModel::Person
        } else {
            CrmModel::Company
        }
    }

    /// Statusmodell eines Datensatzes dieser Art.
    pub fn of(kind: CustomerKind) -> Self {
        match kind {
            CustomerKind::Company => CrmModel::Company,
            CustomerKind::Person => CrmModel::Person,
        }
    }
}

/// Feste Farbpalette für Status und Tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrmColor {
    Gray,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
}

impl CrmColor {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            CrmColor::Gray => "gray",
            CrmColor::Red => "red",
            CrmColor::Orange => "orange",
            CrmColor::Yellow => "yellow",
            CrmColor::Green => "green",
            CrmColor::Teal => "teal",
            CrmColor::Blue => "blue",
            CrmColor::Purple => "purple",
        }
    }

    /// Unbekannte Farben (z. B. aus einer neueren Version) werden grau.
    pub(crate) fn from_db(s: &str) -> Self {
        serde_json::from_value(serde_json::Value::String(s.into())).unwrap_or(CrmColor::Gray)
    }
}

/// Ein Statuswert eines Modells, z. B. „Lead“.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrmStatus {
    pub id: Uuid,
    pub model: CrmModel,
    pub label: String,
    pub color: CrmColor,
    /// Reihenfolge ab 1; die Automatik „Nach erster Rechnung“ hebt nur kleinere Positionen an.
    pub position: u32,
    /// Archiviert: bleibt an Datensätzen sichtbar, ist aber nicht mehr wählbar.
    pub archived: bool,
}

/// Freies, farbiges Schlagwort an Firmen und Kontakten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Tag {
    pub id: Uuid,
    pub label: String,
    pub color: CrmColor,
    pub archived: bool,
}

/// Woher eine Änderung kommt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeSource {
    /// In Billings bearbeitet.
    Manual,
    /// Aus dem Adressbuch übernommen.
    Addressbook,
    /// Von Billings selbst, z. B. Statusautomatik oder Lösen beim Firmenlöschen.
    System,
    /// Beim Aktualisieren der Datenbank.
    Migration,
}

impl ChangeSource {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            ChangeSource::Manual => "manual",
            ChangeSource::Addressbook => "addressbook",
            ChangeSource::System => "system",
            ChangeSource::Migration => "migration",
        }
    }

    pub(crate) fn from_db(s: &str) -> Self {
        match s {
            "addressbook" => ChangeSource::Addressbook,
            "system" => ChangeSource::System,
            "migration" => ChangeSource::Migration,
            _ => ChangeSource::Manual,
        }
    }
}

/// Eine Zeile des Änderungsprotokolls einer Firma oder eines Kontakts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Change {
    pub id: Uuid,
    pub customer_id: Uuid,
    /// Systemname wie im Datenmodell (`city`, `companyId`, `status`, `tags`, …),
    /// `custom:<Feld-ID>` für eigene Felder oder `created` für das Anlegen.
    pub field: String,
    /// Anzeigetext vorher (leer = kein Wert).
    pub old_value: String,
    /// Anzeigetext nachher (leer = kein Wert).
    pub new_value: String,
    pub source: ChangeSource,
    pub changed_at: DateTime<Utc>,
}
