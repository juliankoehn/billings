use super::Core;
use crate::error::{CoreError, Result};
use crate::model::settings::{NumberSequence, Settings};
use crate::model::{now, ts};
use crate::numbering::validate_pattern;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct SettingsService<'a> {
    pub(crate) core: &'a Core,
}

pub(crate) fn load_settings(conn: &Connection) -> Result<Settings> {
    let data: Option<String> = conn.query_row("SELECT data FROM settings WHERE id = 1", [], |r| r.get(0)).optional()?;
    Ok(match data {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    })
}

pub(crate) fn load_sequence(conn: &Connection) -> Result<NumberSequence> {
    Ok(conn.query_row("SELECT next_number, year FROM number_sequence WHERE id = 1", [], |r| {
        Ok(NumberSequence { next_number: r.get(0)?, year: r.get(1)? })
    })?)
}

impl SettingsService<'_> {
    pub fn get(&self) -> Result<Settings> {
        load_settings(&self.core.conn())
    }

    pub fn save(&self, settings: Settings) -> Result<Settings> {
        let conn = self.core.conn();
        save_settings(&conn, settings)
    }
}

pub(crate) fn save_settings(conn: &Connection, settings: Settings) -> Result<Settings> {
    {
        validate_pattern(&settings.number_format)?;
        validate_pattern(&settings.customer_number_format).map_err(|_| {
            CoreError::invalid("customerNumberFormat", "Laufnummer {NNNN} fehlt oder Format ungültig")
        })?;
        if settings.next_customer_number == 0 {
            return Err(CoreError::invalid("nextCustomerNumber", "muss mindestens 1 sein"));
        }
        if settings.yearly_reset && !settings.number_format.contains("{YYYY}") && !settings.number_format.contains("{YY}") {
            return Err(CoreError::invalid(
                "yearlyReset",
                "Jährlicher Neustart braucht das Jahr ({YYYY} oder {YY}) im Nummernformat, sonst wiederholen sich Nummern",
            ));
        }
        let json = serde_json::to_string(&settings)?;
        conn.execute(
            "INSERT INTO settings (id, data, updated_at) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at",
            params![json, ts(now())],
        )?;
        Ok(settings)
    }
}

impl SettingsService<'_> {

    pub fn set_logo(&self, source: &Path) -> Result<Settings> {
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "svg"))
            .ok_or_else(|| CoreError::invalid("logoFile", "Logo muss PNG, JPG oder SVG sein"))?;
        let name = format!("logo.{ext}");
        let target = self.core.data_dir().join(&name);
        if source != target {
            std::fs::copy(source, &target)?;
        }
        let mut s = self.get()?;
        s.logo_file = Some(name);
        self.save(s)
    }

    pub fn sequence(&self) -> Result<NumberSequence> {
        load_sequence(&self.core.conn())
    }

    pub fn set_next_number(&self, next: u32) -> Result<NumberSequence> {
        if next == 0 {
            return Err(CoreError::invalid("nextNumber", "muss mindestens 1 sein"));
        }
        let conn = self.core.conn();
        conn.execute("UPDATE number_sequence SET next_number = ?1 WHERE id = 1", params![next])?;
        load_sequence(&conn)
    }
}
