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

/// Verteilt die gelesenen Einträge: Einer zur Hauptfirma trägt nur abweichende Kontaktdaten.
pub(super) fn assign_links(person: &mut Customer, links: Vec<CompanyLink>) {
    let (main, others): (Vec<_>, Vec<_>) = links
        .into_iter()
        .partition(|l| person.company_id == Some(l.company_id));
    person.main_company_details = main.into_iter().next();
    person.other_companies = others;
}

/// Die Person mit ihren Angaben bei `company`. Bei der Hauptfirma sind das ihre eigenen,
/// außer den Abweichungen in `main_company_details`.
pub(crate) fn at_company(mut person: Customer, company: Uuid) -> Customer {
    if let Some(link) = person
        .main_company_details
        .iter()
        .chain(&person.other_companies)
        .find(|l| l.company_id == company)
        .cloned()
    {
        if person.company_id != Some(company) {
            person.position = link.position;
        }
        if !link.email.is_empty() {
            person.email = link.email;
        }
        if !link.phone.is_empty() {
            person.phone = link.phone;
        }
    }
    person
}

/// Wie [`at_company`], aber ohne Position und Kontaktdaten, wenn die Person `company` nicht
/// (mehr) angehört: Ihre übrigen Angaben gelten dort nicht.
pub(crate) fn known_at_company(person: Customer, company: Uuid) -> Customer {
    let belongs = person.company_id == Some(company)
        || person
            .other_companies
            .iter()
            .any(|l| l.company_id == company);
    let mut person = at_company(person, company);
    if !belongs {
        person.position.clear();
        person.email.clear();
        person.phone.clear();
        person.mobile.clear();
    }
    person
}

/// Wechselt die Hauptfirma: Ohne neue rückt die älteste weitere Firma nach. War die neue schon
/// eine weitere, übernimmt die Person deren Angaben, soweit `input` das Feld nicht selbst
/// ändert. E-Mail und Telefon bleiben, wenn das Adressbuch sie führt (`linked`); abweichende
/// hält dann [`move_links`] fest.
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

/// Zieht die Einträge nach, wenn `input` die Hauptfirma wechselt: Der alte Eintrag entfällt, der
/// neue ebenso, außer seine Kontaktdaten weichen vom Adressbuch ab. Ändert der Wechsel die
/// E-Mail oder das Telefon am Kontakt, behalten übrige Firmen ohne eigene Angabe die bisherige.
pub(super) fn move_links(
    conn: &Connection,
    current: &Customer,
    input: &CustomerInput,
    linked: bool,
) -> Result<()> {
    if input.company_id == current.company_id {
        return Ok(());
    }
    if let Some(old) = current.company_id {
        drop_link(conn, current.id, old)?;
    }
    let Some(company) = input.company_id else {
        return Ok(());
    };
    if linked {
        conn.execute(
            "UPDATE contact_companies SET position = '' WHERE person_id = ?1 AND company_id = ?2",
            params![current.id.to_string(), company.to_string()],
        )?;
        drop_empty_link(conn, current.id, company)?;
    } else {
        drop_link(conn, current.id, company)?;
    }
    if input.email != current.email {
        conn.execute(
            "UPDATE contact_companies SET email = ?2 WHERE person_id = ?1 AND email = ''",
            params![current.id.to_string(), current.email],
        )?;
    }
    if input.phone != current.phone {
        conn.execute(
            "UPDATE contact_companies SET phone = ?2 WHERE person_id = ?1 AND phone = ''",
            params![current.id.to_string(), current.phone],
        )?;
    }
    Ok(())
}

/// Entfernt den Eintrag zur Hauptfirma, wenn er nichts Abweichendes mehr trägt.
fn drop_empty_link(conn: &Connection, person: Uuid, company: Uuid) -> Result<()> {
    conn.execute(
        "DELETE FROM contact_companies
         WHERE person_id = ?1 AND company_id = ?2 AND email = '' AND phone = ''",
        params![person.to_string(), company.to_string()],
    )?;
    Ok(())
}

/// Entfernt alle Einträge einer Person.
pub(super) fn drop_links(conn: &Connection, person: Uuid) -> Result<()> {
    conn.execute(
        "DELETE FROM contact_companies WHERE person_id = ?1",
        [person.to_string()],
    )?;
    Ok(())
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
    let mut stmt = conn.prepare(
        "SELECT l.person_id FROM contact_companies l JOIN customers p ON p.id = l.person_id
         WHERE l.company_id = ?1 AND p.company_id IS NOT l.company_id ORDER BY l.rowid",
    )?;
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
        self.set_company_on(&conn, id, Some(company_id))
    }

    /// Position, E-Mail und Telefon bei einer weiteren Firma. Die der Hauptfirma stehen am
    /// Kontakt selbst; nur schon abweichende Kontaktdaten (`main_company_details`) ändern sich
    /// hier, leere entfallen.
    pub fn update_company_link(
        &self,
        id: Uuid,
        company_id: Uuid,
        input: CompanyLinkInput,
    ) -> Result<Customer> {
        let conn = self.core.conn();
        let person = load_customer(&conn, id)?;
        let main = person.company_id == Some(company_id);
        if !person
            .main_company_details
            .iter()
            .chain(&person.other_companies)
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
                    if main { "" } else { input.position.trim() },
                    input.email.trim(),
                    input.phone.trim()
                ],
            )?;
            if main {
                drop_empty_link(&conn, id, company_id)?;
            }
            Ok(())
        })
    }

    /// Löst einen Kontakt von einer Firma. Bei der Hauptfirma rückt die nächste weitere nach;
    /// ohne weitere wird er Privatkontakt.
    pub fn remove_company(&self, id: Uuid, company_id: Uuid) -> Result<Customer> {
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
        self.set_company_on(&conn, id, None)
    }
}
