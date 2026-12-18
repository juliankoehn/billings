//! Aktivitäten (Anruf, Termin, Aufgabe, E-Mail, Frist, Notiz …) mit Fälligkeit, Erledigt-Haken
//! und Erinnerung, verknüpft mit Firmen, Kontakten und/oder Projekten.
//!
//! Zeitangaben: `dueDate`/`dueTime` sind lokale Wanduhrzeit ohne Zeitzone. Ohne Uhrzeit gilt
//! 09:00 als Fälligkeitszeitpunkt. „Jetzt“ wird den Abfragen als lokale Zeit übergeben.

use crate::model::crm::CrmColor;
use crate::model::custom::CustomValues;
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Uhrzeit, die ohne `dueTime` als Fälligkeitszeitpunkt gilt.
pub const DEFAULT_DUE_TIME: &str = "09:00";

/// Art des verknüpften Datensatzes. `Customer` steht für Firmen und Kontakte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ActivityEntity {
    Customer,
    Project,
}

impl ActivityEntity {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            ActivityEntity::Customer => "customer",
            ActivityEntity::Project => "project",
        }
    }

    pub(crate) fn from_db(s: &str) -> Self {
        if s == "project" {
            ActivityEntity::Project
        } else {
            ActivityEntity::Customer
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityLink {
    pub entity: ActivityEntity,
    pub entity_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Activity {
    pub id: Uuid,
    pub type_id: Uuid,
    pub subject: String,
    /// Klartext (Markdown erlaubt), unverändert gespeichert; der Core erzeugt kein HTML.
    pub description: String,
    pub due_date: NaiveDate,
    /// `HH:MM`; `None` = ganztägig (Fälligkeitszeitpunkt 09:00).
    pub due_time: Option<String>,
    pub duration_minutes: Option<u32>,
    pub done_at: Option<DateTime<Utc>>,
    /// `None` = keine Erinnerung; 0 = zur Fälligkeit; sonst Minuten vorher.
    pub remind_offset_minutes: Option<u32>,
    pub reminded_at: Option<DateTime<Utc>>,
    pub links: Vec<ActivityLink>,
    pub custom: CustomValues,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Activity {
    /// Fälligkeitszeitpunkt in lokaler Wanduhrzeit (ohne Uhrzeit 09:00).
    pub fn due_at(&self) -> NaiveDateTime {
        due_point(self.due_date, self.due_time.as_deref())
    }

    pub fn is_done(&self) -> bool {
        self.done_at.is_some()
    }

    /// Offen und Fälligkeitszeitpunkt vor `now`.
    pub fn is_overdue(&self, now: NaiveDateTime) -> bool {
        !self.is_done() && self.due_at() < now
    }
}

/// Fälligkeitszeitpunkt aus Datum und optionaler Uhrzeit `HH:MM`.
pub(crate) fn due_point(date: NaiveDate, time: Option<&str>) -> NaiveDateTime {
    let time = time
        .and_then(parse_time)
        .or_else(|| parse_time(DEFAULT_DUE_TIME))
        .unwrap_or(NaiveTime::MIN);
    date.and_time(time)
}

/// `HH:MM` (24 Stunden, zweistellig).
pub(crate) fn parse_time(s: &str) -> Option<NaiveTime> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ActivityInput {
    /// Pflicht; ein neu gewählter Typ darf nicht archiviert sein.
    #[ts(optional = nullable)]
    pub type_id: Option<Uuid>,
    /// Leer → Name des Typs.
    pub subject: String,
    pub description: String,
    /// Pflicht.
    #[ts(optional = nullable)]
    pub due_date: Option<NaiveDate>,
    /// `HH:MM`; leer/`None` = ganztägig.
    #[ts(optional = nullable)]
    pub due_time: Option<String>,
    #[ts(optional = nullable)]
    pub duration_minutes: Option<u32>,
    #[ts(optional = nullable)]
    pub remind_offset_minutes: Option<u32>,
    /// Erledigt; beim Ändern bleibt ein bestehender Erledigt-Zeitpunkt erhalten.
    pub done: bool,
    /// Zeitpunkt des Erledigens (nur mit `done`); `None` = bisheriger, sonst jetzt.
    #[ts(optional = nullable)]
    pub done_at: Option<DateTime<Utc>>,
    /// Vollständige Liste der Verknüpfungen; leer = lose Aktivität.
    pub links: Vec<ActivityLink>,
    /// `None`: eigene Werte unverändert lassen; `Some`: vollständiger Ersatz.
    #[ts(optional = nullable)]
    pub custom: Option<CustomValues>,
}

impl ActivityInput {
    /// Ob ein Systemfeld leer ist (für die Pflichtfelder aus `system_fields`).
    pub(crate) fn is_blank(&self, key: &str) -> bool {
        match key {
            "typeId" => self.type_id.is_none(),
            "subject" => self.subject.trim().is_empty(),
            "description" => self.description.trim().is_empty(),
            "dueDate" => self.due_date.is_none(),
            "dueTime" => self.due_time.as_deref().is_none_or(|t| t.trim().is_empty()),
            "durationMinutes" => self.duration_minutes.is_none(),
            "remindOffsetMinutes" => self.remind_offset_minutes.is_none(),
            "links" => self.links.is_empty(),
            _ => false,
        }
    }
}

impl From<&Activity> for ActivityInput {
    fn from(a: &Activity) -> Self {
        ActivityInput {
            type_id: Some(a.type_id),
            subject: a.subject.clone(),
            description: a.description.clone(),
            due_date: Some(a.due_date),
            due_time: a.due_time.clone(),
            duration_minutes: a.duration_minutes,
            remind_offset_minutes: a.remind_offset_minutes,
            done: a.done_at.is_some(),
            done_at: a.done_at,
            links: a.links.clone(),
            custom: None,
        }
    }
}

/// Zeitfilter der Aktivitätenliste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ActivityBucket {
    /// Offen, Fälligkeitszeitpunkt vor jetzt.
    Overdue,
    /// Offen, fällig heute (jede Uhrzeit).
    Today,
    /// Offen, fällig heute bis einschließlich heute + 6 Tage.
    Week,
    /// Alle offenen.
    Planned,
    /// Alle erledigten.
    Done,
}

/// Filter für `ActivityService::list`; alle Angaben werden mit UND verknüpft.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ActivityFilter {
    /// `None` = offene und erledigte.
    #[ts(optional = nullable)]
    pub bucket: Option<ActivityBucket>,
    /// Nur diese Typen (leer = alle).
    #[ts(as = "Option<Vec<Uuid>>", optional)]
    pub type_ids: Vec<Uuid>,
    /// Nur Aktivitäten mit dieser Verknüpfung; eine Firma umfasst die ihrer Kontakte.
    #[ts(optional = nullable)]
    pub entity: Option<ActivityLink>,
    /// Freitext in Betreff und Beschreibung (ohne Groß-/Kleinschreibung, `ß` = `ss`).
    #[ts(optional = nullable)]
    pub query: Option<String>,
}

/// Zähler für die Navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityCounts {
    pub overdue: u32,
    pub today: u32,
}

/// Ergebnis der Erinnerungsrunde.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DueReminders {
    /// Anzuzeigen: Erinnerungszeitpunkt in den letzten 24 Stunden, nach Fälligkeit sortiert.
    pub reminders: Vec<Activity>,
    /// Ältere, still als erinnert markierte Erinnerungen (für eine Sammelmeldung).
    pub skipped_stale: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityType {
    pub id: Uuid,
    pub name: String,
    /// Name eines Lucide-Symbols, z. B. `phone`.
    pub icon: String,
    pub color: CrmColor,
    pub position: u32,
    /// Archivierte Typen sind nicht neu wählbar; bestehende Aktivitäten behalten sie.
    pub archived: bool,
    /// Vorgabetyp (`call`, `meeting`, `task`, `email`, `deadline`, `note`); eigene: `None`.
    pub system_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityTypeInput {
    pub name: String,
    pub icon: String,
    pub color: CrmColor,
}
