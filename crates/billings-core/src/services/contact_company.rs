//! Weitere Firmen eines Kontakts neben seiner Hauptfirma (`Customer::company_id`).

use super::crm::record_changes;
use super::custom_fields::atomic;
use super::customer::{CustomerService, check_company, leave_company, load_customer};
use crate::error::{CoreError, Result};
use crate::model::crm::ChangeSource;
use crate::model::customer::{
    CompanyLink, CompanyLinkInput, Customer, CustomerInput, CustomerKind,
};
use crate::model::{now, parse_uuid, ts};
use rusqlite::{Connection, params};
use std::collections::HashMap;
use uuid::Uuid;

/// Weitere Firmen je Person, in der Reihenfolge der Zuordnung.
pub(crate) fn links(
    conn: &Connection,
    person: Option<Uuid>,
) -> Result<HashMap<Uuid, Vec<CompanyLink>>> {
    let mut stmt = conn.prepare(
        "SELECT person_id, company_id, position, email, phone FROM contact_companies
         WHERE ?1 IS NULL OR person_id = ?1 ORDER BY rowid",
    )?;
    let rows = stmt.query_map([person.map(|p| p.to_string())], |r| {
        Ok((
            parse_uuid(&r.get::<_, String>(0)?)?,
            CompanyLink {
                company_id: parse_uuid(&r.get::<_, String>(1)?)?,
                position: r.get(2)?,
                email: r.get(3)?,
                phone: r.get(4)?,
            },
        ))
    })?;
    let mut out: HashMap<Uuid, Vec<CompanyLink>> = HashMap::new();
    for row in rows {
        let (person, link) = row?;
        out.entry(person).or_default().push(link);
    }
    Ok(out)
}

/// Die Person mit ihren Angaben bei `company`. Bei der Hauptfirma sind das ihre eigenen.
pub(crate) fn at_company(mut person: Customer, company: Uuid) -> Customer {
    if let Some(link) = person
        .other_companies
        .iter()
        .find(|l| l.company_id == company)
        .cloned()
    {
        person.position = link.position;
        if !link.email.is_empty() {
            person.email = link.email;
        }
        if !link.phone.is_empty() {
            person.phone = link.phone;
        }
    }
    person
}

/// Wechselt die Hauptfirma: Ohne neue rückt die älteste weitere Firma nach. War die neue schon
/// eine weitere, übernimmt die Person deren Angaben, soweit `input` das Feld nicht selbst
/// ändert. E-Mail und Telefon bleiben, wenn das Adressbuch sie führt (`linked`).
pub(super) fn settle_company(current: &Customer, input: &mut CustomerInput, linked: bool) {
    if input.kind != CustomerKind::Person || input.company_id == current.company_id {
        return;
    }
    if input.company_id.is_none() {
        input.company_id = current.other_companies.first().map(|l| l.company_id);
    }
    let Some(company) = input.company_id else {
        return;
    };
    let there = at_company(current.clone(), company);
    if input.position == current.position {
        input.position = there.position;
    }
    if !linked {
        if input.email == current.email {
            input.email = there.email;
        }
        if input.phone == current.phone {
            input.phone = there.phone;
        }
    }
}

/// Entfernt den Eintrag einer weiteren Firma (ohne Folgen für Dokumente).
pub(super) fn drop_link(conn: &Connection, person: Uuid, company: Uuid) -> Result<()> {
    conn.execute(
        "DELETE FROM contact_companies WHERE person_id = ?1 AND company_id = ?2",
        params![person.to_string(), company.to_string()],
    )?;
    Ok(())
}

/// Personen, für die `company` eine weitere Firma ist.
pub(super) fn secondary_contacts(conn: &Connection, company: Uuid) -> Result<Vec<Uuid>> {
    let mut stmt = conn
        .prepare("SELECT person_id FROM contact_companies WHERE company_id = ?1 ORDER BY rowid")?;
    let rows = stmt.query_map([company.to_string()], |r| {
        parse_uuid(&r.get::<_, String>(0)?)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Ändert die weiteren Firmen einer Person samt Zeitstempel und Protokoll.
pub(super) fn change_links(
    conn: &Connection,
    person: Uuid,
    source: ChangeSource,
    change: impl FnOnce() -> Result<()>,
) -> Result<Customer> {
    let before = load_customer(conn, person)?;
    atomic(conn, || {
        change()?;
        conn.execute(
            "UPDATE customers SET updated_at = ?2 WHERE id = ?1",
            params![person.to_string(), ts(now())],
        )?;
        let after = load_customer(conn, person)?;
        record_changes(conn, person, Some(&before), &after, source)
    })?;
    load_customer(conn, person)
}

impl CustomerService<'_> {
    /// Ordnet einen Kontakt zusätzlich einer Firma zu; seine erste wird die Hauptfirma.
    pub fn add_company(&self, id: Uuid, company_id: Uuid) -> Result<Customer> {
        {
            let conn = self.core.conn();
            let person = load_customer(&conn, id)?;
            if person.company_id == Some(company_id)
                || person
                    .other_companies
                    .iter()
                    .any(|l| l.company_id == company_id)
            {
                return Ok(person);
            }
            if person.kind == CustomerKind::Company {
                return Err(CoreError::invalid(
                    "companyId",
                    "Eine Firma gehört zu keiner Firma",
                ));
            }
            if person.company_id.is_some() {
                let input = CustomerInput {
                    company_id: Some(company_id),
                    ..CustomerInput::from(&person)
                };
                check_company(&conn, &input, Some(id))?;
                return change_links(&conn, id, ChangeSource::Manual, || {
                    conn.execute(
                        "INSERT INTO contact_companies (person_id, company_id) VALUES (?1, ?2)",
                        params![id.to_string(), company_id.to_string()],
                    )?;
                    Ok(())
                });
            }
        }
        self.set_company(id, Some(company_id))
    }

    /// Position, E-Mail und Telefon bei einer weiteren Firma. Die der Hauptfirma stehen am
    /// Kontakt selbst.
    pub fn update_company_link(
        &self,
        id: Uuid,
        company_id: Uuid,
        input: CompanyLinkInput,
    ) -> Result<Customer> {
        let conn = self.core.conn();
        let person = load_customer(&conn, id)?;
        if !person
            .other_companies
            .iter()
            .any(|l| l.company_id == company_id)
        {
            return Err(CoreError::invalid(
                "companyId",
                "Kontakt hat diese Firma nicht als weitere Firma",
            ));
        }
        change_links(&conn, id, ChangeSource::Manual, || {
            conn.execute(
                "UPDATE contact_companies SET position = ?3, email = ?4, phone = ?5
                 WHERE person_id = ?1 AND company_id = ?2",
                params![
                    id.to_string(),
                    company_id.to_string(),
                    input.position.trim(),
                    input.email.trim(),
                    input.phone.trim()
                ],
            )?;
            Ok(())
        })
    }

    /// Löst einen Kontakt von einer Firma. Bei der Hauptfirma rückt die nächste weitere nach;
    /// ohne weitere wird er Privatkontakt.
    pub fn remove_company(&self, id: Uuid, company_id: Uuid) -> Result<Customer> {
        {
            let conn = self.core.conn();
            let person = load_customer(&conn, id)?;
            if person.company_id != Some(company_id) {
                if !person
                    .other_companies
                    .iter()
                    .any(|l| l.company_id == company_id)
                {
                    return Ok(person);
                }
                return change_links(&conn, id, ChangeSource::Manual, || {
                    drop_link(&conn, id, company_id)?;
                    leave_company(&conn, id, company_id)
                });
            }
        }
        self.set_company(id, None)
    }
}
