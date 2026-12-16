use super::Core;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::{now, parse_ts, ts};
use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const ICLOUD_URL: &str = "https://contacts.icloud.com/";

pub struct ContactAccountService<'a> {
    pub(crate) core: &'a Core,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardDavProvider {
    ICloud,
    Generic,
}

impl CardDavProvider {
    fn as_db(self) -> &'static str {
        match self {
            CardDavProvider::ICloud => "icloud",
            CardDavProvider::Generic => "generic",
        }
    }

    fn from_db(s: &str) -> Result<Self> {
        match s {
            "icloud" => Ok(CardDavProvider::ICloud),
            "generic" => Ok(CardDavProvider::Generic),
            other => Err(CoreError::Db(format!("unbekannter Anbieter: {other}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactAccount {
    pub source: String,
    pub provider: CardDavProvider,
    pub server_url: String,
    pub username: String,
    pub addressbook_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactAccountInput {
    pub provider: CardDavProvider,
    pub server_url: String,
    pub username: String,
    pub addressbook_url: Option<String>,
}

fn is_https(url: &str) -> bool {
    url.len() > 8
        && url
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
}

/// Bereinigt die Eingabe und prüft sie; bei iCloud ist die Server-URL fest.
fn normalize(input: ContactAccountInput) -> Result<ContactAccountInput> {
    let mut issues = Vec::new();
    let username = input.username.trim().to_string();
    if username.is_empty() {
        issues.push(ValidationIssue::new("username", "Benutzername fehlt"));
    }
    let server_url = match input.provider {
        CardDavProvider::ICloud => ICLOUD_URL.to_string(),
        CardDavProvider::Generic => {
            let url = input.server_url.trim().to_string();
            if !is_https(&url) {
                issues.push(ValidationIssue::new(
                    "serverUrl",
                    "Die Server-Adresse muss mit https:// beginnen",
                ));
            }
            url
        }
    };
    let addressbook_url = input
        .addressbook_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    if addressbook_url.as_deref().is_some_and(|u| !is_https(u)) {
        issues.push(ValidationIssue::new(
            "addressbookUrl",
            "Die Adresse des Adressbuchs muss mit https:// beginnen",
        ));
    }
    if issues.is_empty() {
        Ok(ContactAccountInput {
            provider: input.provider,
            server_url,
            username,
            addressbook_url,
        })
    } else {
        Err(CoreError::Validation(issues))
    }
}

impl ContactAccountService<'_> {
    pub fn get(&self, source: &str) -> Result<Option<ContactAccount>> {
        let conn = self.core.conn();
        let row = conn
            .query_row(
                "SELECT provider, server_url, username, addressbook_url, created_at, updated_at
                 FROM contact_accounts WHERE machine_id = ?1 AND source = ?2",
                params![self.core.machine_id().to_string(), source],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        parse_ts(&r.get::<_, String>(4)?)?,
                        parse_ts(&r.get::<_, String>(5)?)?,
                    ))
                },
            )
            .optional()?;
        row.map(
            |(provider, server_url, username, addressbook_url, created_at, updated_at)| {
                Ok(ContactAccount {
                    source: source.to_string(),
                    provider: CardDavProvider::from_db(&provider)?,
                    server_url,
                    username,
                    addressbook_url,
                    created_at,
                    updated_at,
                })
            },
        )
        .transpose()
    }

    /// Legt das Konto an oder bestätigt es unverändert. Identität (Anbieter, Server, Benutzer,
    /// Adressbuch) lässt sich nur nach `remove` ändern, damit Verknüpfungen nicht ins Leere zeigen.
    pub fn save(&self, source: &str, input: ContactAccountInput) -> Result<ContactAccount> {
        let input = normalize(input)?;
        let t = ts(now());
        if let Some(existing) = self.get(source)? {
            let changed = [
                ("provider", existing.provider != input.provider),
                ("serverUrl", existing.server_url != input.server_url),
                ("username", existing.username != input.username),
                (
                    "addressbookUrl",
                    existing.addressbook_url != input.addressbook_url,
                ),
            ];
            let issues: Vec<_> = changed
                .iter()
                .filter(|(_, c)| *c)
                .map(|(f, _)| ValidationIssue::new(*f, "Zum Ändern erst die Verbindung trennen"))
                .collect();
            if !issues.is_empty() {
                return Err(CoreError::Validation(issues));
            }
            self.core.conn().execute(
                "UPDATE contact_accounts SET updated_at = ?3 WHERE machine_id = ?1 AND source = ?2",
                params![self.core.machine_id().to_string(), source, t],
            )?;
        } else {
            self.core.conn().execute(
                "INSERT INTO contact_accounts
                 (machine_id, source, provider, server_url, username, addressbook_url, created_at, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
                params![
                    self.core.machine_id().to_string(),
                    source,
                    input.provider.as_db(),
                    input.server_url,
                    input.username,
                    input.addressbook_url,
                    t
                ],
            )?;
        }
        self.get(source)?.ok_or(CoreError::NotFound)
    }

    /// Trennt die Verbindung: Konto und Verknüpfungen dieser Quelle fallen weg, Kunden bleiben
    /// unverändert. War die Quelle aktiv, ist danach „Keine“ gewählt.
    pub fn remove(&self, source: &str) -> Result<()> {
        let machine = self.core.machine_id().to_string();
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM contact_links WHERE machine_id = ?1 AND source = ?2",
            params![machine, source],
        )?;
        tx.execute(
            "DELETE FROM contact_accounts WHERE machine_id = ?1 AND source = ?2",
            params![machine, source],
        )?;
        tx.execute(
            "UPDATE contact_settings SET active_source = NULL WHERE machine_id = ?1 AND active_source = ?2",
            params![machine, source],
        )?;
        tx.commit()?;
        Ok(())
    }
}
