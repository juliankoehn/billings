use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ValidationIssue {
    pub field: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("nicht gefunden")]
    NotFound,
    #[error("nur Entwürfe können geändert werden")]
    NotDraft,
    #[error("Eingaben unvollständig oder ungültig")]
    Validation(Vec<ValidationIssue>),
    #[error("Datenbankfehler: {0}")]
    Db(String),
    #[error("PDF-Fehler: {0}")]
    Pdf(String),
    #[error("Dateifehler: {0}")]
    Io(String),
    #[error("{0}")]
    Contacts(String),
    #[error("{0}")]
    Mail(String),
}

impl CoreError {
    pub fn invalid(field: impl Into<String>, message: impl Into<String>) -> Self {
        CoreError::Validation(vec![ValidationIssue::new(field, message)])
    }

    pub fn code(&self) -> &'static str {
        match self {
            CoreError::NotFound => "notFound",
            CoreError::NotDraft => "notDraft",
            CoreError::Validation(_) => "validation",
            CoreError::Db(_) => "db",
            CoreError::Pdf(_) => "pdf",
            CoreError::Io(_) => "io",
            CoreError::Contacts(_) => "contacts",
            CoreError::Mail(_) => "mail",
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
    pub issues: Vec<ValidationIssue>,
}

impl From<&CoreError> for ErrorPayload {
    fn from(e: &CoreError) -> Self {
        let issues = match e {
            CoreError::Validation(i) => i.clone(),
            _ => Vec::new(),
        };
        ErrorPayload {
            code: e.code().into(),
            message: e.to_string(),
            issues,
        }
    }
}

impl Serialize for CoreError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        ErrorPayload::from(self).serialize(s)
    }
}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound,
            other => CoreError::Db(other.to_string()),
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(e: std::io::Error) -> Self {
        CoreError::Io(e.to_string())
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        CoreError::Db(format!("JSON: {e}"))
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
