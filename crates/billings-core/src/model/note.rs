//! Notizen: eigene Entität mit Titel, Text, Datum und eigenen Feldern, verknüpft mit Firmen,
//! Kontakten und/oder Projekten.

use crate::model::custom::CustomValues;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Art des verknüpften Datensatzes. `Customer` steht für Firmen und Kontakte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NoteEntity {
    Customer,
    Project,
}

impl NoteEntity {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            NoteEntity::Customer => "customer",
            NoteEntity::Project => "project",
        }
    }

    pub(crate) fn from_db(s: &str) -> Self {
        if s == "project" {
            NoteEntity::Project
        } else {
            NoteEntity::Customer
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoteLink {
    pub entity: NoteEntity,
    pub entity_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: Uuid,
    pub title: String,
    /// Klartext (Markdown erlaubt), unverändert gespeichert; der Core erzeugt kein HTML.
    pub body: String,
    pub noted_at: DateTime<Utc>,
    pub links: Vec<NoteLink>,
    pub custom: CustomValues,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NoteInput {
    pub title: String,
    pub body: String,
    /// `None`: beim Anlegen jetzt, beim Ändern unverändert.
    #[ts(optional = nullable)]
    pub noted_at: Option<DateTime<Utc>>,
    /// Vollständige Liste der Verknüpfungen; leer = lose Notiz.
    pub links: Vec<NoteLink>,
    /// `None`: eigene Werte unverändert lassen; `Some`: vollständiger Ersatz.
    #[ts(optional = nullable)]
    pub custom: Option<CustomValues>,
}

impl NoteInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "title" => self.title.trim().is_empty(),
            "body" => self.body.trim().is_empty(),
            "notedAt" => self.noted_at.is_none(),
            "links" => self.links.is_empty(),
            _ => false,
        }
    }
}

/// Filter für `NoteService::list`; beide Angaben werden mit UND verknüpft.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NoteFilter {
    /// Nur Notizen mit dieser Verknüpfung.
    #[ts(optional = nullable)]
    pub entity: Option<NoteLink>,
    /// Freitext in Titel und Text (ohne Groß-/Kleinschreibung, `ß` = `ss`).
    #[ts(optional = nullable)]
    pub query: Option<String>,
}
