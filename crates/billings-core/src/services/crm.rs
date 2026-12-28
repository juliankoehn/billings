//! CRM an Firmen und Kontakten: Status je Modell, Tags und das Änderungsprotokoll.

use super::Core;
use super::custom_fields::{drop_status_from_views, format_value, load_fields};
use super::customer::load_customer;
use super::settings::load_settings;
use crate::db::fold_case;
use crate::error::{CoreError, Result};
use crate::model::crm::{Change, ChangeSource, CrmColor, CrmModel, CrmStatus, Tag};
use crate::model::custom::{CustomModel, CustomValues, FieldStatus};
use crate::model::customer::{Customer, CustomerKind, EInvoiceFormat};
use crate::model::settings::Settings;
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::tax::TaxMode;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

pub struct StatusService<'a> {
    pub(crate) core: &'a Core,
}

pub struct TagService<'a> {
    pub(crate) core: &'a Core,
}

/// Vorgabe-Status je Modell, in dieser Reihenfolge.
pub(crate) const DEFAULT_STATUSES: [(&str, CrmColor); 4] = [
    ("Lead", CrmColor::Gray),
    ("Interessent", CrmColor::Blue),
    ("Kunde", CrmColor::Green),
    ("Inaktiv", CrmColor::Red),
];

/// Status, auf den „Nach erster Rechnung“ standardmäßig zeigt.
pub(crate) const CUSTOMER_STATUS: &str = "Kunde";

// --- Status ------------------------------------------------------------------------------

const STATUS_COLUMNS: &str = "id, model, label, color, position, archived_at";

fn status_from_row(r: &rusqlite::Row) -> rusqlite::Result<CrmStatus> {
    Ok(CrmStatus {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        model: CrmModel::from_db(&r.get::<_, String>(1)?),
        label: r.get(2)?,
        color: CrmColor::from_db(&r.get::<_, String>(3)?),
        position: r.get(4)?,
        archived: r.get::<_, Option<String>>(5)?.is_some(),
    })
}

pub(crate) fn list_statuses(conn: &Connection, model: CrmModel) -> Result<Vec<CrmStatus>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {STATUS_COLUMNS} FROM crm_statuses WHERE model = ?1 ORDER BY position, created_at"
    ))?;
    let rows = stmt
        .query_map([model.as_db()], status_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn find_status(conn: &Connection, id: Uuid) -> Result<Option<CrmStatus>> {
    Ok(conn
        .query_row(
            &format!("SELECT {STATUS_COLUMNS} FROM crm_statuses WHERE id = ?1"),
            [id.to_string()],
            status_from_row,
        )
        .optional()?)
}

fn load_status(conn: &Connection, id: Uuid) -> Result<CrmStatus> {
    find_status(conn, id)?.ok_or(CoreError::NotFound)
}

/// Erster nicht archivierter Status des Modells: Vorgabe für neue Datensätze.
pub(crate) fn default_status(conn: &Connection, model: CrmModel) -> Result<Option<Uuid>> {
    Ok(list_statuses(conn, model)?
        .into_iter()
        .find(|s| !s.archived)
        .map(|s| s.id))
}

/// Status eines Datensatzes beim Speichern: Ein neu gewählter Status muss zum Modell gehören
/// und wählbar (nicht archiviert) sein. Ohne Wahl oder mit dem bisherigen Status bleibt dieser,
/// sofern er zum Modell passt; wechselt die Art (Firma ↔ Kontakt), gilt die Vorgabe des neuen
/// Modells.
pub(crate) fn settle_status(
    conn: &Connection,
    kind: CustomerKind,
    wanted: Option<Uuid>,
    current: Option<Uuid>,
) -> Result<Option<Uuid>> {
    let model = CrmModel::of(kind);
    match wanted.filter(|w| Some(*w) != current) {
        Some(id) => {
            let ok = find_status(conn, id)?.is_some_and(|s| s.model == model && !s.archived);
            if ok {
                Ok(Some(id))
            } else {
                Err(CoreError::invalid("statusId", "Status ist nicht wählbar"))
            }
        }
        None => match current {
            Some(id) if find_status(conn, id)?.is_some_and(|s| s.model == model) => Ok(Some(id)),
            _ => default_status(conn, model),
        },
    }
}

fn clean_label(label: &str) -> Result<String> {
    let label = label.trim();
    if label.is_empty() {
        return Err(CoreError::invalid("label", "Bezeichnung fehlt"));
    }
    Ok(label.to_string())
}

fn status_label_taken(
    conn: &Connection,
    model: CrmModel,
    label: &str,
    except: Option<Uuid>,
) -> Result<bool> {
    let wanted = fold_case(label);
    Ok(list_statuses(conn, model)?
        .iter()
        .any(|s| Some(s.id) != except && fold_case(&s.label) == wanted))
}

fn insert_status(conn: &Connection, model: CrmModel, label: &str, color: CrmColor) -> Result<Uuid> {
    let id = Uuid::now_v7();
    let position: u32 = conn.query_row(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM crm_statuses WHERE model = ?1",
        [model.as_db()],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO crm_statuses (id, model, label, color, position, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id.to_string(),
            model.as_db(),
            label,
            color.as_db(),
            position,
            ts(now())
        ],
    )?;
    Ok(id)
}

/// Legt die Vorgabe-Status beider Modelle an und gibt je Modell die ID von „Kunde“ zurück.
pub(crate) fn insert_default_statuses(conn: &Connection) -> Result<HashMap<CrmModel, Uuid>> {
    let mut customer = HashMap::new();
    for model in [CrmModel::Company, CrmModel::Person] {
        for (label, color) in DEFAULT_STATUSES {
            let id = insert_status(conn, model, label, color)?;
            if label == CUSTOMER_STATUS {
                customer.insert(model, id);
            }
        }
    }
    Ok(customer)
}

fn after_first_invoice_of(settings: &Settings, model: CrmModel) -> Option<Uuid> {
    match model {
        CrmModel::Company => settings.status_after_first_invoice_company,
        CrmModel::Person => settings.status_after_first_invoice_person,
    }
}

/// Speichert Einstellungen ohne erneute Prüfung (nur gezielte, bereits geprüfte Felder geändert).
pub(crate) fn store_settings(conn: &Connection, settings: &Settings) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (id, data, updated_at) VALUES (1, ?1, ?2) \
         ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at",
        params![serde_json::to_string(settings)?, ts(now())],
    )?;
    Ok(())
}

fn set_after_first_invoice_on(
    conn: &Connection,
    model: CrmModel,
    status: Option<Uuid>,
) -> Result<()> {
    let mut settings = load_settings(conn)?;
    match model {
        CrmModel::Company => settings.status_after_first_invoice_company = status,
        CrmModel::Person => settings.status_after_first_invoice_person = status,
    }
    store_settings(conn, &settings)
}

/// Statusautomatik beim Stellen einer Rechnung: Steht der Empfänger vor dem Status
/// „Nach erster Rechnung“ seines Modells (kleinere Position oder ohne Status), rückt er auf
/// diesen Status. Läuft in der Transaktion des Stellens.
pub(crate) fn apply_first_invoice(conn: &Connection, recipient: Uuid) -> Result<()> {
    let before = load_customer(conn, recipient)?;
    let model = CrmModel::of(before.kind);
    let Some(target) = after_first_invoice_of(&load_settings(conn)?, model) else {
        return Ok(());
    };
    let Some(target) = find_status(conn, target)?.filter(|s| s.model == model && !s.archived)
    else {
        return Ok(());
    };
    let current = match before.status_id {
        Some(id) => find_status(conn, id)?.filter(|s| s.model == model),
        None => None,
    };
    if current.is_some_and(|c| c.position >= target.position) {
        return Ok(());
    }
    conn.execute(
        "UPDATE customers SET status_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![recipient.to_string(), target.id.to_string(), ts(now())],
    )?;
    let after = load_customer(conn, recipient)?;
    record_changes(conn, recipient, Some(&before), &after, ChangeSource::System)
}

impl StatusService<'_> {
    /// Alle Status des Modells (auch archivierte), nach Position.
    pub fn list(&self, model: CrmModel) -> Result<Vec<CrmStatus>> {
        list_statuses(&self.core.conn(), model)
    }

    /// Neuer Status am Ende der Liste.
    pub fn create(&self, model: CrmModel, label: String, color: CrmColor) -> Result<CrmStatus> {
        let label = clean_label(&label)?;
        let conn = self.core.conn();
        if status_label_taken(&conn, model, &label, None)? {
            return Err(CoreError::invalid("label", "Status gibt es bereits"));
        }
        let id = insert_status(&conn, model, &label, color)?;
        load_status(&conn, id)
    }

    pub fn update(&self, id: Uuid, label: String, color: CrmColor) -> Result<CrmStatus> {
        let label = clean_label(&label)?;
        let conn = self.core.conn();
        let status = load_status(&conn, id)?;
        if status_label_taken(&conn, status.model, &label, Some(id))? {
            return Err(CoreError::invalid("label", "Status gibt es bereits"));
        }
        conn.execute(
            "UPDATE crm_statuses SET label = ?2, color = ?3 WHERE id = ?1",
            params![id.to_string(), label, color.as_db()],
        )?;
        load_status(&conn, id)
    }

    /// Setzt die Reihenfolge; `ids` muss genau die Status des Modells enthalten.
    pub fn reorder(&self, model: CrmModel, ids: Vec<Uuid>) -> Result<()> {
        let conn = self.core.conn();
        let current: BTreeSet<Uuid> = list_statuses(&conn, model)?
            .into_iter()
            .map(|s| s.id)
            .collect();
        let given: BTreeSet<Uuid> = ids.iter().copied().collect();
        if given.len() != ids.len() || given != current {
            return Err(CoreError::invalid(
                "ids",
                "Die Reihenfolge muss alle Status des Modells genau einmal enthalten",
            ));
        }
        let tx = conn.unchecked_transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE crm_statuses SET position = ?2 WHERE id = ?1",
                params![id.to_string(), (i + 1) as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Archiviert: an Datensätzen weiter sichtbar, aber nicht mehr wählbar. Mindestens ein
    /// Status des Modells bleibt wählbar.
    pub fn archive(&self, id: Uuid) -> Result<CrmStatus> {
        let conn = self.core.conn();
        let status = load_status(&conn, id)?;
        if status.archived {
            return Ok(status);
        }
        ensure_other_active(&conn, &status)?;
        conn.execute(
            "UPDATE crm_statuses SET archived_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        load_status(&conn, id)
    }

    pub fn unarchive(&self, id: Uuid) -> Result<CrmStatus> {
        let conn = self.core.conn();
        load_status(&conn, id)?;
        conn.execute(
            "UPDATE crm_statuses SET archived_at = NULL WHERE id = ?1",
            [id.to_string()],
        )?;
        load_status(&conn, id)
    }

    /// Löscht einen Status, den kein (nicht gelöschter) Datensatz nutzt. Gelöschte Datensätze
    /// bekommen die Vorgabe des Modells; zeigt „Nach erster Rechnung“ auf ihn, ist die
    /// Automatik danach aus.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        let status = load_status(&conn, id)?;
        let used: i64 = conn.query_row(
            "SELECT COUNT(*) FROM customers WHERE status_id = ?1 AND deleted_at IS NULL",
            [id.to_string()],
            |r| r.get(0),
        )?;
        if used > 0 {
            return Err(CoreError::invalid(
                "id",
                format!(
                    "Status „{}“ wird noch von {used} Datensätzen verwendet – erst umstellen oder archivieren",
                    status.label
                ),
            ));
        }
        if !status.archived {
            ensure_other_active(&conn, &status)?;
        }
        let tx = conn.unchecked_transaction()?;
        let replacement = list_statuses(&tx, status.model)?
            .into_iter()
            .find(|s| !s.archived && s.id != id)
            .map(|s| s.id.to_string());
        tx.execute(
            "UPDATE customers SET status_id = ?2 WHERE status_id = ?1",
            params![id.to_string(), replacement],
        )?;
        if after_first_invoice_of(&load_settings(&tx)?, status.model) == Some(id) {
            set_after_first_invoice_on(&tx, status.model, None)?;
        }
        drop_status_from_views(&tx, id)?;
        tx.execute("DELETE FROM crm_statuses WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    /// Status „Nach erster Rechnung“ des Modells; `None` schaltet die Automatik aus.
    pub fn after_first_invoice(&self, model: CrmModel) -> Result<Option<Uuid>> {
        Ok(after_first_invoice_of(
            &load_settings(&self.core.conn())?,
            model,
        ))
    }

    pub fn set_after_first_invoice(&self, model: CrmModel, status: Option<Uuid>) -> Result<()> {
        let conn = self.core.conn();
        if let Some(id) = status
            && !find_status(&conn, id)?.is_some_and(|s| s.model == model)
        {
            return Err(CoreError::invalid(
                "statusId",
                "Status gehört nicht zu diesem Modell",
            ));
        }
        set_after_first_invoice_on(&conn, model, status)
    }
}

fn ensure_other_active(conn: &Connection, status: &CrmStatus) -> Result<()> {
    let others = list_statuses(conn, status.model)?
        .iter()
        .any(|s| s.id != status.id && !s.archived);
    if others {
        Ok(())
    } else {
        Err(CoreError::invalid(
            "id",
            "Mindestens ein Status muss wählbar bleiben",
        ))
    }
}

// --- Tags --------------------------------------------------------------------------------

fn tag_from_row(r: &rusqlite::Row) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        label: r.get(1)?,
        color: CrmColor::from_db(&r.get::<_, String>(2)?),
        archived: r.get::<_, Option<String>>(3)?.is_some(),
    })
}

fn list_tags(conn: &Connection) -> Result<Vec<Tag>> {
    let mut stmt = conn.prepare("SELECT id, label, color, archived_at FROM tags")?;
    let mut tags = stmt
        .query_map([], tag_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tags.sort_by_key(|t| fold_case(&t.label));
    Ok(tags)
}

fn load_tag(conn: &Connection, id: Uuid) -> Result<Tag> {
    conn.query_row(
        "SELECT id, label, color, archived_at FROM tags WHERE id = ?1",
        [id.to_string()],
        tag_from_row,
    )
    .optional()?
    .ok_or(CoreError::NotFound)
}

fn tag_label_taken(conn: &Connection, label: &str, except: Option<Uuid>) -> Result<bool> {
    let wanted = fold_case(label);
    Ok(list_tags(conn)?
        .iter()
        .any(|t| Some(t.id) != except && fold_case(&t.label) == wanted))
}

/// Tags je Datensatz (nur Datensätze mit Tags), je nach Beschriftung sortiert; `only`
/// beschränkt auf einen Datensatz.
pub(crate) fn tag_ids(conn: &Connection, only: Option<Uuid>) -> Result<HashMap<Uuid, Vec<Uuid>>> {
    let mut sql = String::from(
        "SELECT ct.customer_id, ct.tag_id, t.label FROM customer_tags ct
         JOIN tags t ON t.id = ct.tag_id",
    );
    if only.is_some() {
        sql.push_str(" WHERE ct.customer_id = ?1");
    }
    let mut stmt = conn.prepare(&sql)?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<(Uuid, Uuid, String)> {
        Ok((
            parse_uuid(&r.get::<_, String>(0)?)?,
            parse_uuid(&r.get::<_, String>(1)?)?,
            r.get(2)?,
        ))
    };
    let rows = match only {
        Some(id) => stmt
            .query_map([id.to_string()], map_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?,
        None => stmt
            .query_map([], map_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    };
    let mut by_customer: HashMap<Uuid, Vec<(String, Uuid)>> = HashMap::new();
    for (customer, tag, label) in rows {
        by_customer
            .entry(customer)
            .or_default()
            .push((fold_case(&label), tag));
    }
    Ok(by_customer
        .into_iter()
        .map(|(c, mut tags)| {
            tags.sort();
            (c, tags.into_iter().map(|(_, t)| t).collect())
        })
        .collect())
}

impl TagService<'_> {
    /// Alle Tags (auch archivierte), nach Beschriftung.
    pub fn list(&self) -> Result<Vec<Tag>> {
        list_tags(&self.core.conn())
    }

    pub fn create(&self, label: String, color: CrmColor) -> Result<Tag> {
        let label = clean_label(&label)?;
        let conn = self.core.conn();
        if tag_label_taken(&conn, &label, None)? {
            return Err(CoreError::invalid("label", "Tag gibt es bereits"));
        }
        let id = Uuid::now_v7();
        conn.execute(
            "INSERT INTO tags (id, label, color, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id.to_string(), label, color.as_db(), ts(now())],
        )?;
        load_tag(&conn, id)
    }

    pub fn update(&self, id: Uuid, label: String, color: CrmColor) -> Result<Tag> {
        let label = clean_label(&label)?;
        let conn = self.core.conn();
        load_tag(&conn, id)?;
        if tag_label_taken(&conn, &label, Some(id))? {
            return Err(CoreError::invalid("label", "Tag gibt es bereits"));
        }
        conn.execute(
            "UPDATE tags SET label = ?2, color = ?3 WHERE id = ?1",
            params![id.to_string(), label, color.as_db()],
        )?;
        load_tag(&conn, id)
    }

    /// Archiviert: bleibt an Datensätzen, ist aber nicht mehr neu zuweisbar.
    pub fn archive(&self, id: Uuid) -> Result<Tag> {
        let conn = self.core.conn();
        load_tag(&conn, id)?;
        conn.execute(
            "UPDATE tags SET archived_at = COALESCE(archived_at, ?2) WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        load_tag(&conn, id)
    }

    pub fn unarchive(&self, id: Uuid) -> Result<Tag> {
        let conn = self.core.conn();
        load_tag(&conn, id)?;
        conn.execute(
            "UPDATE tags SET archived_at = NULL WHERE id = ?1",
            [id.to_string()],
        )?;
        load_tag(&conn, id)
    }

    /// Ersetzt die Tags eines Datensatzes. Archivierte Tags dürfen bleiben, aber nicht neu
    /// hinzukommen. Schreibt bei einer Änderung eine Protokollzeile `tags`.
    pub fn set_tags(&self, customer_id: Uuid, tag_ids: Vec<Uuid>) -> Result<Customer> {
        let conn = self.core.conn();
        let before = load_customer(&conn, customer_id)?;
        let mut wanted: Vec<Uuid> = Vec::new();
        for id in tag_ids {
            if wanted.contains(&id) {
                continue;
            }
            let tag = load_tag(&conn, id)
                .map_err(|_| CoreError::invalid("tagIds", "Tag nicht gefunden"))?;
            if tag.archived && !before.tag_ids.contains(&id) {
                return Err(CoreError::invalid(
                    "tagIds",
                    format!("Tag „{}“ ist archiviert", tag.label),
                ));
            }
            wanted.push(id);
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM customer_tags WHERE customer_id = ?1",
            [customer_id.to_string()],
        )?;
        for id in &wanted {
            tx.execute(
                "INSERT INTO customer_tags (customer_id, tag_id) VALUES (?1, ?2)",
                params![customer_id.to_string(), id.to_string()],
            )?;
        }
        let after = load_customer(&tx, customer_id)?;
        record_changes(
            &tx,
            customer_id,
            Some(&before),
            &after,
            ChangeSource::Manual,
        )?;
        tx.commit()?;
        Ok(after)
    }
}

// --- Änderungsprotokoll ------------------------------------------------------------------

pub(crate) fn write_change(
    conn: &Connection,
    customer_id: Uuid,
    field: &str,
    old_value: &str,
    new_value: &str,
    source: ChangeSource,
) -> Result<()> {
    conn.execute(
        "INSERT INTO customer_changes (id, customer_id, field, old_value, new_value, source, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            Uuid::now_v7().to_string(),
            customer_id.to_string(),
            field,
            old_value,
            new_value,
            source.as_db(),
            ts(now())
        ],
    )?;
    Ok(())
}

/// Protokoll eines Datensatzes, neueste Änderung zuerst.
pub(crate) fn load_changes(conn: &Connection, customer_id: Uuid) -> Result<Vec<Change>> {
    let mut stmt = conn.prepare(
        "SELECT id, customer_id, field, old_value, new_value, source, changed_at
         FROM customer_changes WHERE customer_id = ?1 ORDER BY changed_at DESC, rowid DESC",
    )?;
    let rows = stmt
        .query_map([customer_id.to_string()], |r| {
            Ok(Change {
                id: parse_uuid(&r.get::<_, String>(0)?)?,
                customer_id: parse_uuid(&r.get::<_, String>(1)?)?,
                field: r.get(2)?,
                old_value: r.get(3)?,
                new_value: r.get(4)?,
                source: ChangeSource::from_db(&r.get::<_, String>(5)?),
                changed_at: parse_ts(&r.get::<_, String>(6)?)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn status_label(conn: &Connection, id: Option<Uuid>) -> Result<String> {
    Ok(match id {
        Some(id) => find_status(conn, id)?.map(|s| s.label).unwrap_or_default(),
        None => String::new(),
    })
}

fn tag_labels(conn: &Connection, ids: &[Uuid]) -> Result<String> {
    let mut labels = Vec::new();
    for id in ids {
        if let Ok(t) = load_tag(conn, *id) {
            labels.push(t.label);
        }
    }
    labels.sort_by_key(|l| fold_case(l));
    Ok(labels.join(", "))
}

fn company_name(conn: &Connection, id: Option<Uuid>) -> Result<String> {
    Ok(match id {
        Some(id) => conn
            .query_row(
                "SELECT company_name FROM customers WHERE id = ?1",
                [id.to_string()],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_default(),
        None => String::new(),
    })
}

fn tax_mode_text(m: TaxMode) -> &'static str {
    match m {
        TaxMode::Domestic => "Inland",
        TaxMode::EuReverseCharge => "EU (Reverse Charge)",
        TaxMode::ThirdCountry => "Drittland",
    }
}

/// Weitere Firmen als Text, je mit den dort abweichenden Angaben in Klammern.
fn other_companies(conn: &Connection, c: &Customer) -> Result<String> {
    let mut out = Vec::new();
    for l in c.main_company_details.iter().chain(&c.other_companies) {
        let name = company_name(conn, Some(l.company_id))?;
        let details: Vec<&str> = [&l.position, &l.email, &l.phone]
            .into_iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        out.push(if details.is_empty() {
            name
        } else {
            format!("{name} ({})", details.join(", "))
        });
    }
    Ok(out.join(", "))
}

/// Anzeigetexte der protokollierten Felder (Systemnamen wie im TS-Modell).
fn display_fields(
    conn: &Connection,
    c: &Customer,
    settings: &Settings,
) -> Result<Vec<(&'static str, String)>> {
    let payment_methods = c
        .payment_method_ids
        .as_ref()
        .map(|ids| {
            ids.iter()
                .map(|id| {
                    settings
                        .payment_methods
                        .iter()
                        .find(|m| m.id == *id)
                        .map_or_else(|| id.to_string(), |m| m.label.clone())
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    Ok(vec![
        (
            "kind",
            match c.kind {
                CustomerKind::Company => "Firma".into(),
                CustomerKind::Person => "Kontakt".into(),
            },
        ),
        ("customerNumber", c.customer_number.clone()),
        ("companyName", c.company_name.clone()),
        ("firstName", c.first_name.clone()),
        ("lastName", c.last_name.clone()),
        ("companyId", company_name(conn, c.company_id)?),
        ("otherCompanies", other_companies(conn, c)?),
        ("position", c.position.clone()),
        ("email", c.email.clone()),
        ("phone", c.phone.clone()),
        ("mobile", c.mobile.clone()),
        ("street", c.street.clone()),
        ("postalCode", c.postal_code.clone()),
        ("city", c.city.clone()),
        ("country", c.country.clone()),
        ("vatId", c.vat_id.clone()),
        ("leitwegId", c.leitweg_id.clone()),
        ("note", c.note.clone()),
        ("taxMode", tax_mode_text(c.tax_mode).into()),
        (
            "paymentDays",
            c.payment_days.map(|d| d.to_string()).unwrap_or_default(),
        ),
        ("paymentMethodIds", payment_methods),
        (
            "eInvoiceFormat",
            match c.e_invoice_format {
                EInvoiceFormat::Zugferd => "ZUGFeRD".into(),
                EInvoiceFormat::Xrechnung => "XRechnung".into(),
            },
        ),
        ("status", status_label(conn, c.status_id)?),
        ("tags", tag_labels(conn, &c.tag_ids)?),
    ])
}

/// Schreibt je geändertem Feld eine Protokollzeile; ohne Vorstand eine Zeile `created`.
pub(crate) fn record_changes(
    conn: &Connection,
    customer_id: Uuid,
    before: Option<&Customer>,
    after: &Customer,
    source: ChangeSource,
) -> Result<()> {
    let Some(before) = before else {
        return write_change(
            conn,
            customer_id,
            "created",
            "",
            &after.display_name(),
            source,
        );
    };
    let settings = load_settings(conn)?;
    let old = display_fields(conn, before, &settings)?;
    let new = display_fields(conn, after, &settings)?;
    for ((field, a), (_, b)) in old.iter().zip(new.iter()) {
        if a != b {
            write_change(conn, customer_id, field, a, b, source)?;
        }
    }
    Ok(())
}

/// Schreibt je geändertem eigenen Feld eine Zeile `custom:<Feld-ID>` mit Anzeigetexten.
pub(crate) fn record_custom_changes(
    conn: &Connection,
    customer_id: Uuid,
    before: &CustomValues,
    after: &CustomValues,
    source: ChangeSource,
) -> Result<()> {
    if before == after {
        return Ok(());
    }
    for field in load_fields(conn, CustomModel::Customer)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active)
    {
        let key = field.id.to_string();
        let (a, b) = (before.get(&key), after.get(&key));
        if a == b {
            continue;
        }
        let text = |v: Option<&crate::model::custom::CustomValue>| {
            v.map(|v| format_value(conn, &field, v, "EUR"))
                .unwrap_or_default()
        };
        let (a, b) = (text(a), text(b));
        if a != b {
            write_change(conn, customer_id, &format!("custom:{key}"), &a, &b, source)?;
        }
    }
    Ok(())
}

impl super::customer::CustomerService<'_> {
    /// Änderungsprotokoll einer Firma oder eines Kontakts, neueste Änderung zuerst.
    pub fn changes(&self, customer_id: Uuid) -> Result<Vec<Change>> {
        load_changes(&self.core.conn(), customer_id)
    }
}
