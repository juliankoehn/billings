//! Betriebssystemunabhängige Schnittstelle zu Mailprogrammen.
//! Adapter (Apple Mail, Outlook, Linux …) implementieren [`MailClient`]; der Core kennt nur
//! diese Schnittstelle. Ein Adapter bereitet eine Mail vor und versendet sie nie.

pub mod commands;
pub mod contract;
pub mod memory;
pub mod template;

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ts_rs::TS;

/// Ein Mailkonto im Mailprogramm. `id` ist das, was der Adapter zur Auswahl braucht
/// (üblicherweise die Absenderadresse).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailAccount {
    pub id: String,
    pub label: String,
}

/// Ein auf diesem System wählbares Mailprogramm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailClientInfo {
    pub id: String,
    pub name: String,
    /// `false`, wenn das Programm hier nicht gefunden wurde.
    pub available: bool,
    /// Ob der Adapter ein bevorzugtes Konto kennt und wählen kann.
    pub supports_accounts: bool,
}

/// Wahl dieses Rechners: Mailprogramm und bevorzugte Konten (jeweils `None` = keine Wahl).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailSettings {
    #[ts(optional = nullable)]
    pub client: Option<String>,
    #[ts(optional = nullable)]
    pub account: Option<String>,
    /// Konto für Angebote; `None` = wie Rechnungen (`account`).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub offer_account: Option<String>,
}

/// Eine vorbereitete Mail mit genau einem Anhang.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailDraft {
    pub to: Vec<String>,
    pub subject: String,
    pub body: String,
    pub attachment: PathBuf,
    /// Bevorzugtes Konto (Kennung aus [`MailClient::accounts`]); Adapter ohne Kontenwahl ignorieren es.
    pub account: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MailError {
    #[error("Mailprogramm nicht verfügbar")]
    Unavailable,
    #[error("Mail-Fehler: {0}")]
    Other(String),
}

impl From<MailError> for CoreError {
    fn from(e: MailError) -> Self {
        CoreError::Mail(e.to_string())
    }
}

/// Ein Mailprogramm. Regeln: `compose` öffnet ein neues Nachrichtenfenster mit Empfänger,
/// Betreff, Text und Anhang und sendet nie; `accounts` darf leer sein (keine Kontenwahl);
/// ein Fehler heißt, dass nichts vorbereitet wurde.
pub trait MailClient: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> String;
    fn available(&self) -> bool;
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError>;
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError>;
}
