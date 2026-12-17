use super::Core;
use super::customer::{apply_contact_fields, load_customer};
use crate::contact::{
    CompanyChoice, Contact, ContactField, ContactFields, ContactSource, LinkChoice,
};
use crate::db::fold_case;
use crate::error::{CoreError, Result};
use crate::model::customer::{
    Customer, CustomerInput, CustomerKind, EInvoiceFormat, full_name, split_name,
};
use crate::model::{now, parse_ts, ts};
use crate::tax::TaxMode;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub struct ContactService<'a> {
    pub(crate) core: &'a Core,
}

/// Billings-eigene Felder, die beim Übernehmen eines Kontakts mitgegeben werden.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CustomerExtras {
    pub vat_id: String,
    pub leitweg_id: String,
    pub note: String,
    pub tax_mode: TaxMode,
    pub payment_days: Option<u32>,
    pub payment_method_ids: Option<Vec<Uuid>>,
    pub e_invoice_format: EInvoiceFormat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkInfo {
    pub customer_id: Uuid,
    pub source: String,
    pub external_id: String,
    pub address_index: u32,
    pub email_index: u32,
    pub linked_at: DateTime<Utc>,
    pub checked_at: DateTime<Utc>,
}

pub(crate) fn is_linked(conn: &Connection, customer_id: Uuid, machine: Uuid) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM contact_links WHERE customer_id = ?1 AND machine_id = ?2)",
        params![customer_id.to_string(), machine.to_string()],
        |r| r.get(0),
    )?)
}

fn field_value(c: &Customer, f: ContactField) -> &str {
    match f {
        ContactField::CompanyName => &c.company_name,
        ContactField::ContactName => &c.contact_name,
        ContactField::FirstName => &c.first_name,
        ContactField::LastName => &c.last_name,
        ContactField::Street => &c.street,
        ContactField::PostalCode => &c.postal_code,
        ContactField::City => &c.city,
        ContactField::Country => &c.country,
        ContactField::Email => &c.email,
        ContactField::Phone => &c.phone,
    }
}

/// Felder, die das Adressbuch bei diesem Datensatz führt (Abgleich, Sperre, Verknüpfen):
/// Firma → Name, Adresse, E-Mail, Telefon; Person → Vorname, Nachname, E-Mail, Telefon und die
/// Adresse nur ohne Firma. `contact_name` ist abgeleitet und wird nie verglichen.
fn compared(c: &Customer, f: ContactField) -> bool {
    led(c.kind, c.company_id.is_some(), f)
}

fn led(kind: CustomerKind, has_company: bool, f: ContactField) -> bool {
    match (kind, f) {
        (_, ContactField::ContactName) => false,
        (_, ContactField::Email | ContactField::Phone) => true,
        (CustomerKind::Company, ContactField::CompanyName) => true,
        (CustomerKind::Company, ContactField::FirstName | ContactField::LastName) => false,
        (CustomerKind::Person, ContactField::CompanyName) => false,
        (CustomerKind::Person, ContactField::FirstName | ContactField::LastName) => true,
        (CustomerKind::Company, f) => f.is_address(),
        (CustomerKind::Person, f) => f.is_address() && !has_company,
    }
}

fn input_value(i: &CustomerInput, f: ContactField) -> &str {
    match f {
        ContactField::CompanyName => &i.company_name,
        ContactField::ContactName => &i.contact_name,
        ContactField::FirstName => &i.first_name,
        ContactField::LastName => &i.last_name,
        ContactField::Street => &i.street,
        ContactField::PostalCode => &i.postal_code,
        ContactField::City => &i.city,
        ContactField::Country => &i.country,
        ContactField::Email => &i.email,
        ContactField::Phone => &i.phone,
    }
}

/// Verknüpfte Kunden: Kontaktfelder dürfen nur dort geändert werden, wo das Adressbuch führt.
pub(crate) fn ensure_contact_fields_unchanged(
    current: &Customer,
    input: &CustomerInput,
) -> Result<()> {
    let issues: Vec<_> = ContactField::ALL
        .iter()
        .filter(|f| compared(current, **f) && field_value(current, **f) != input_value(input, **f))
        .map(|f| crate::error::ValidationIssue::new(f.key(), "Wird vom Adressbuch geführt"))
        .collect();
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldChange {
    pub field: ContactField,
    pub billings: String,
    pub contact: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeStatus {
    Changed,
    ContactMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactChange {
    pub customer_id: Uuid,
    pub customer_name: String,
    pub status: ChangeStatus,
    pub fields: Vec<FieldChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldDecision {
    pub field: ContactField,
    pub take: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MatchReason {
    Email,
    NameAndPostalCode,
    /// Person: gleicher Name und gleiche Firma.
    NameAndCompany,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomerMatch {
    pub customer_id: Uuid,
    pub customer_name: String,
    pub customer_number: String,
    pub reason: MatchReason,
}

const MAX_MATCHES: usize = 5;

/// Vergleichsform: getrimmt, Leerraumfolgen zu einem Leerzeichen, Groß-/Kleinschreibung
/// gefaltet (`fold_case`, `ß` = `ss`).
fn norm(s: &str) -> String {
    fold_case(&s.split_whitespace().collect::<Vec<_>>().join(" "))
}

struct LinkRow {
    customer_id: Uuid,
    external_id: String,
    choice: LinkChoice,
    base: ContactFields,
    /// Abgleichsstand von vor der Trennung in Vor- und Nachname (ohne `firstName`).
    legacy: bool,
}

fn fields_of(c: &Customer) -> ContactFields {
    ContactFields {
        company_name: c.company_name.clone(),
        contact_name: c.contact_name.clone(),
        first_name: c.first_name.clone(),
        last_name: c.last_name.clone(),
        street: c.street.clone(),
        postal_code: c.postal_code.clone(),
        city: c.city.clone(),
        country: c.country.clone(),
        email: c.email.clone(),
        phone: c.phone.clone(),
        is_company: c.kind == CustomerKind::Company,
    }
}

fn set_field(f: &mut ContactFields, field: ContactField, value: &str) {
    let v = value.to_string();
    match field {
        ContactField::CompanyName => f.company_name = v,
        ContactField::ContactName => f.contact_name = v,
        ContactField::FirstName => f.first_name = v,
        ContactField::LastName => f.last_name = v,
        ContactField::Street => f.street = v,
        ContactField::PostalCode => f.postal_code = v,
        ContactField::City => f.city = v,
        ContactField::Country => f.country = v,
        ContactField::Email => f.email = v,
        ContactField::Phone => f.phone = v,
    }
}

/// Vor- und Nachname aus den Feldern; fehlen beide, aus `contact_name` geteilt.
pub(crate) fn name_parts(f: &ContactFields) -> (String, String) {
    if f.first_name.trim().is_empty() && f.last_name.trim().is_empty() {
        split_name(&f.contact_name)
    } else {
        (
            f.first_name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            f.last_name.split_whitespace().collect::<Vec<_>>().join(" "),
        )
    }
}

/// Übernimmt die vom Adressbuch geführten Felder in die Eingabe, je nach Art des Datensatzes
/// (siehe [`led`]). `contact_name` und der Firmenname einer Person bleiben abgeleitet.
pub(crate) fn apply_fields(mut input: CustomerInput, f: &ContactFields) -> CustomerInput {
    let has_company = input.company_id.is_some();
    match input.kind {
        CustomerKind::Company => {
            input.company_name = f.company_name.clone();
        }
        CustomerKind::Person => {
            (input.first_name, input.last_name) = name_parts(f);
            input.contact_name = full_name(&input.first_name, &input.last_name);
        }
    }
    if led(input.kind, has_company, ContactField::Street) {
        input.street = f.street.clone();
        input.postal_code = f.postal_code.clone();
        input.city = f.city.clone();
        input.country = f.country.clone();
    }
    input.email = f.email.clone();
    input.phone = f.phone.clone();
    input
}

/// Liest einen gespeicherten Abgleichsstand; `legacy`, wenn ihm Vor- und Nachname fehlen.
fn parse_base(raw: &str) -> Result<(ContactFields, bool)> {
    let value: serde_json::Value = serde_json::from_str(raw)?;
    let legacy = value.get("firstName").is_none();
    Ok((serde_json::from_value(value)?, legacy))
}

/// Ergänzt einen alten Abgleichsstand um die damals unbekannten Felder, damit der erste Abgleich
/// nach dem Update nichts meldet, was sich im Adressbuch nicht geändert hat: Hieß der Kontakt
/// schon so, gilt die heutige Teilung des Namens; sonst die Teilung des alten Namens. Telefon war
/// nie geführt und gilt als unverändert.
fn upgrade_base(base: &mut ContactFields, now: &ContactFields) {
    if norm(&base.contact_name) == norm(&now.contact_name) {
        base.first_name = now.first_name.clone();
        base.last_name = now.last_name.clone();
    } else {
        (base.first_name, base.last_name) = split_name(&base.contact_name);
    }
    base.phone = now.phone.clone();
}

/// Kunde, dessen Verknüpfung beim Quellenwechsel nicht übertragen werden konnte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReleasedCustomer {
    pub customer_id: Uuid,
    pub customer_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SwitchReport {
    pub relinked: u32,
    pub released: Vec<ReleasedCustomer>,
}

const SUFFIX: &str = ":ABPerson";
const SWITCH_SEARCH_LIMIT: usize = 25;

fn same_email(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Sucht den Kontakt der neuen Quelle zu einer alten Verknüpfung: erst über die Kennung (mit und
/// ohne Apple-Suffix), dann über die gespeicherte E-Mail-Adresse, wenn sie genau einen Kontakt trifft.
fn find_counterpart(new: &dyn ContactSource, row: &LinkRow) -> Result<Option<(String, Contact)>> {
    let old = row.external_id.as_str();
    let bare = old.strip_suffix(SUFFIX).unwrap_or(old);
    let candidates = vec![old.to_string(), bare.to_string(), format!("{bare}{SUFFIX}")];
    let mut seen = Vec::new();
    for id in candidates {
        if seen.contains(&id) {
            continue;
        }
        if let Some(c) = new.get(&id)? {
            return Ok(Some((id, c)));
        }
        seen.push(id);
    }
    let email = row.base.email.trim();
    if email.is_empty() {
        return Ok(None);
    }
    let name = if row.base.company_name.trim().is_empty() {
        row.base.contact_name.trim()
    } else {
        row.base.company_name.trim()
    };
    let mut ids: Vec<String> = Vec::new();
    for query in [email, name] {
        if query.is_empty() {
            continue;
        }
        for hit in new.search(query, SWITCH_SEARCH_LIMIT)? {
            if !ids.contains(&hit.reference.external_id) {
                ids.push(hit.reference.external_id);
            }
        }
    }
    let mut found: Vec<(String, Contact)> = Vec::new();
    for id in ids {
        if let Some(c) = new.get(&id)?
            && c.emails.iter().any(|e| same_email(&e.address, email))
        {
            found.push((id, c));
        }
    }
    Ok(if found.len() == 1 { found.pop() } else { None })
}

/// Wahl im Kontakt der neuen Quelle, die dem Abgleichsstand entspricht: Adresse mit gleicher
/// Straße und PLZ, E-Mail mit gleicher Adresse (ohne Groß-/Kleinschreibung); sonst die Vorgabe.
/// Die Reihenfolge der Adressen unterscheidet sich zwischen Quellen.
fn choice_for(contact: &Contact, base: &ContactFields) -> LinkChoice {
    let default = contact.default_choice();
    let address_index = contact
        .addresses
        .iter()
        .position(|a| {
            norm(&a.street) == norm(&base.street) && norm(&a.postal_code) == norm(&base.postal_code)
        })
        .map_or(default.address_index, |i| i as u32);
    let email_index = contact
        .emails
        .iter()
        .position(|e| same_email(&e.address, &base.email))
        .map_or(default.email_index, |i| i as u32);
    LinkChoice {
        address_index,
        email_index,
        company: CompanyChoice::None,
    }
}

fn fetch(source: &dyn ContactSource, external_id: &str) -> Result<Contact> {
    source
        .get(external_id)?
        .ok_or_else(|| CoreError::invalid("externalId", "Kontakt nicht gefunden"))
}

impl ContactService<'_> {
    /// Gespeicherte Wahl dieser Maschine, sonst `default`. Eine gespeicherte Zeile ohne Wert
    /// heißt „Keine“ und schlägt die Vorgabe.
    pub fn active_source(&self, default: Option<&str>) -> Result<Option<String>> {
        let stored: Option<Option<String>> = self
            .core
            .conn()
            .query_row(
                "SELECT active_source FROM contact_settings WHERE machine_id = ?1",
                [self.core.machine_id().to_string()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match stored {
            Some(choice) => choice,
            None => default.map(str::to_string),
        })
    }

    /// `None` wählt „Keine“. `carddav` setzt ein gespeichertes Konto voraus.
    pub fn set_active_source(&self, source: Option<&str>) -> Result<()> {
        if source == Some("carddav") && self.core.contact_accounts().get("carddav")?.is_none() {
            return Err(CoreError::invalid(
                "source",
                "Zuerst ein CardDAV-Konto verbinden",
            ));
        }
        self.core.conn().execute(
            "INSERT INTO contact_settings (machine_id, active_source) VALUES (?1, ?2)
             ON CONFLICT(machine_id) DO UPDATE SET active_source = excluded.active_source",
            params![self.core.machine_id().to_string(), source],
        )?;
        Ok(())
    }

    fn ensure_free(
        &self,
        conn: &Connection,
        source: &str,
        external_id: &str,
        except: Option<Uuid>,
    ) -> Result<()> {
        // Gelöschte Kunden geben ihren Kontakt wieder frei.
        conn.execute(
            "DELETE FROM contact_links WHERE source=?1 AND external_id=?2 AND machine_id=?3
             AND customer_id IN (SELECT id FROM customers WHERE deleted_at IS NOT NULL)",
            params![source, external_id, self.core.machine_id().to_string()],
        )?;
        let holder: Option<String> = conn
            .query_row(
                "SELECT customer_id FROM contact_links WHERE source=?1 AND external_id=?2 AND machine_id=?3",
                params![source, external_id, self.core.machine_id().to_string()],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                e => Err(e),
            })?;
        match holder {
            Some(h) if Some(h.clone()) != except.map(|e| e.to_string()) => Err(CoreError::invalid(
                "externalId",
                "Kontakt ist bereits verknüpft",
            )),
            _ => Ok(()),
        }
    }

    fn store_link(
        &self,
        conn: &Connection,
        customer_id: Uuid,
        source: &str,
        external_id: &str,
        choice: &LinkChoice,
        base: &ContactFields,
    ) -> Result<()> {
        let t = ts(now());
        conn.execute(
            "INSERT INTO contact_links
             (customer_id, machine_id, source, external_id, address_index, email_index, base, linked_at, checked_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)
             ON CONFLICT(customer_id, machine_id) DO UPDATE SET
               source=excluded.source, external_id=excluded.external_id, address_index=excluded.address_index,
               email_index=excluded.email_index, base=excluded.base, linked_at=excluded.linked_at, checked_at=excluded.checked_at",
            params![
                customer_id.to_string(),
                self.core.machine_id().to_string(),
                source,
                external_id,
                choice.address_index,
                choice.email_index,
                serde_json::to_string(base)?,
                t
            ],
        )?;
        Ok(())
    }

    pub fn create_customer(
        &self,
        source: &dyn ContactSource,
        external_id: &str,
        choice: LinkChoice,
        extra: CustomerExtras,
    ) -> Result<Customer> {
        let contact = fetch(source, external_id)?;
        let fields = contact.fields(&choice);
        // Rechnungsfelder gehören zum Empfänger: zur Karte selbst oder zur neuen Firma.
        let billing = CustomerInput {
            vat_id: extra.vat_id,
            leitweg_id: extra.leitweg_id,
            note: extra.note,
            tax_mode: extra.tax_mode,
            payment_days: extra.payment_days,
            payment_method_ids: extra.payment_method_ids,
            e_invoice_format: extra.e_invoice_format,
            ..Default::default()
        };
        // Prüfen, anlegen und verknüpfen unter einer Sperre und in einer Transaktion.
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        self.ensure_free(&tx, source.id(), external_id, None)?;
        let input = if fields.is_company {
            CustomerInput {
                kind: CustomerKind::Company,
                ..billing
            }
        } else {
            let company_id = match choice.company {
                CompanyChoice::None => None,
                CompanyChoice::Existing { id } => Some(id),
                CompanyChoice::Create => {
                    if fields.company_name.is_empty() {
                        return Err(CoreError::invalid(
                            "companyName",
                            "Der Kontakt hat keine Firma",
                        ));
                    }
                    // Firmen brauchen eine Anschrift; ohne sie scheitert der Import wie bei einer
                    // Firmenkarte, mit Hinweis auf die Auswege statt einzelner Adressfelder.
                    if [
                        &fields.street,
                        &fields.postal_code,
                        &fields.city,
                        &fields.country,
                    ]
                    .iter()
                    .any(|v| v.trim().is_empty())
                    {
                        return Err(CoreError::invalid(
                            "company",
                            format!(
                                "Die Karte hat keine vollständige Anschrift für die neue Firma {} – \
                                 im Adressbuch ergänzen oder „Ohne Firma“ bzw. „Bestehende Firma“ wählen",
                                fields.company_name
                            ),
                        ));
                    }
                    // Adresse der Karte geht an die Firma; E-Mail und Telefon bleiben bei der Person.
                    let company = self.core.customers().create_on(
                        &tx,
                        CustomerInput {
                            kind: CustomerKind::Company,
                            company_name: fields.company_name.clone(),
                            street: fields.street.clone(),
                            postal_code: fields.postal_code.clone(),
                            city: fields.city.clone(),
                            country: fields.country.clone(),
                            ..billing.clone()
                        },
                    )?;
                    Some(company.id)
                }
            };
            // Personen mit Firma sind keine Empfänger; ihre Rechnungsfelder blieben ungenutzt.
            let base = if company_id.is_none() {
                billing
            } else {
                CustomerInput::default()
            };
            CustomerInput {
                kind: CustomerKind::Person,
                company_id,
                ..base
            }
        };
        let customer = self
            .core
            .customers()
            .create_on(&tx, apply_fields(input, &fields))?;
        self.store_link(&tx, customer.id, source.id(), external_id, &choice, &fields)?;
        tx.commit()?;
        load_customer(&conn, customer.id)
    }

    /// Bestehende, nicht gelöschte Firma mit diesem Namen (Groß-/Kleinschreibung und Leerraum
    /// gefaltet), für den Vorschlag „Zu Firma X hinzufügen“.
    pub fn suggest_company(&self, organization: &str) -> Result<Option<Customer>> {
        let wanted = norm(organization);
        if wanted.is_empty() {
            return Ok(None);
        }
        Ok(self
            .core
            .customers()
            .list_filtered(crate::model::customer::CustomerFilter {
                kind: Some(CustomerKind::Company),
                ..Default::default()
            })?
            .into_iter()
            .find(|c| norm(&c.company_name) == wanted))
    }

    pub fn link(
        &self,
        customer_id: Uuid,
        source: &dyn ContactSource,
        external_id: &str,
        choice: LinkChoice,
    ) -> Result<Customer> {
        let contact = fetch(source, external_id)?;
        let fields = contact.fields(&choice);
        let conn = self.core.conn();
        let current = load_customer(&conn, customer_id)?;
        self.ensure_free(&conn, source.id(), external_id, Some(customer_id))?;
        let lost: Vec<_> = ContactField::ALL
            .iter()
            .filter(|f| {
                compared(&current, **f)
                    && !field_value(&current, **f).is_empty()
                    && fields.get(**f).is_empty()
            })
            .map(|f| {
                crate::error::ValidationIssue::new(
                    f.key(),
                    "Der Kontakt hat dafür keinen Wert; hier würden Daten verloren gehen",
                )
            })
            .collect();
        if !lost.is_empty() {
            return Err(CoreError::Validation(lost));
        }
        apply_fields(CustomerInput::from(&current), &fields).validate()?;
        let tx = conn.unchecked_transaction()?;
        apply_contact_fields(&tx, customer_id, &fields)?;
        self.store_link(&tx, customer_id, source.id(), external_id, &choice, &fields)?;
        tx.commit()?;
        load_customer(&conn, customer_id)
    }

    /// Wie `link`, ändert den Kunden aber nicht. Der Kunde bleibt Ausgangsstand, die Unterschiede
    /// zum Kontakt meldet danach `check`.
    pub fn link_keeping(
        &self,
        customer_id: Uuid,
        source: &dyn ContactSource,
        external_id: &str,
        choice: LinkChoice,
    ) -> Result<Customer> {
        fetch(source, external_id)?;
        let conn = self.core.conn();
        let current = load_customer(&conn, customer_id)?;
        self.ensure_free(&conn, source.id(), external_id, Some(customer_id))?;
        let tx = conn.unchecked_transaction()?;
        self.store_link(
            &tx,
            customer_id,
            source.id(),
            external_id,
            &choice,
            &fields_of(&current),
        )?;
        tx.commit()?;
        load_customer(&conn, customer_id)
    }

    /// Unverknüpfte, nicht gelöschte Kunden, die zum Kontakt passen: erst E-Mail-Treffer, dann
    /// Name mit Postleitzahl, höchstens fünf.
    pub fn matches(&self, contact: &Contact, choice: LinkChoice) -> Result<Vec<CustomerMatch>> {
        let fields = contact.fields(&choice);
        let emails: Vec<String> = contact
            .emails
            .iter()
            .map(|e| norm(&e.address))
            .filter(|e| !e.is_empty())
            .collect();
        let plz = norm(&fields.postal_code);
        let org = norm(&fields.company_name);
        // Firmenkarte: Firmenname; Personenkarte: voller Name.
        let (kind, name) = if fields.is_company {
            (CustomerKind::Company, org.clone())
        } else {
            (CustomerKind::Person, norm(&fields.contact_name))
        };
        let customers = self.core.customers().list(None)?;
        let company_names: std::collections::HashMap<Uuid, String> = customers
            .iter()
            .filter(|c| c.kind == CustomerKind::Company)
            .map(|c| (c.id, norm(&c.company_name)))
            .collect();
        let conn = self.core.conn();
        let mut by_email = Vec::new();
        let mut by_name = Vec::new();
        for c in customers {
            if is_linked(&conn, c.id, self.core.machine_id())? {
                continue;
            }
            let email = norm(&c.email);
            let same_name = !name.is_empty() && c.kind == kind && norm(&c.display_name()) == name;
            let reason = if !email.is_empty() && emails.contains(&email) {
                MatchReason::Email
            } else if same_name
                && kind == CustomerKind::Person
                && !org.is_empty()
                && c.company_id.and_then(|id| company_names.get(&id)) == Some(&org)
            {
                MatchReason::NameAndCompany
            } else if same_name
                && !plz.is_empty()
                && norm(&c.postal_code) == plz
                // Personen ohne Firma (Privatkunden) über Name und PLZ, wie bisher.
                && (kind == CustomerKind::Company || (org.is_empty() && c.company_id.is_none()))
            {
                MatchReason::NameAndPostalCode
            } else {
                continue;
            };
            let m = CustomerMatch {
                customer_id: c.id,
                customer_name: c.display_name(),
                customer_number: c.customer_number.clone(),
                reason,
            };
            match reason {
                MatchReason::Email => by_email.push(m),
                MatchReason::NameAndPostalCode | MatchReason::NameAndCompany => by_name.push(m),
            }
        }
        by_email.extend(by_name);
        by_email.truncate(MAX_MATCHES);
        Ok(by_email)
    }

    /// Wechselt die aktive Quelle dieser Maschine. Verknüpfungen der bisherigen aktiven Quelle
    /// werden – mit altem Abgleichsstand – auf die neue Quelle übertragen; nicht eindeutig
    /// zuordenbare werden gelöst. `None` wählt „Keine“ und löst alle. Die alte Quelle wird nicht
    /// befragt; ein Fehler der neuen bricht den Wechsel ab, ohne etwas zu ändern.
    pub fn switch_source(&self, to: Option<&dyn ContactSource>) -> Result<SwitchReport> {
        if let Some(new) = to
            && new.availability() != crate::contact::Availability::Available
        {
            return Err(CoreError::Contacts(
                "Die neue Kontaktquelle ist nicht verfügbar".into(),
            ));
        }
        let old = self.active_source(None)?;
        if let (Some(old), Some(new)) = (&old, to)
            && new.id() == old
        {
            // Dieselbe Quelle: nichts neu zuordnen, nichts lösen.
            self.set_active_source(Some(old))?;
            return Ok(SwitchReport {
                relinked: 0,
                released: Vec::new(),
            });
        }
        let rows = match &old {
            Some(old) => self.rows(&self.core.conn(), old, None)?,
            None => Vec::new(),
        };
        // Zuordnung ohne Datenbanksperre und ohne Änderung berechnen.
        let mut plan: Vec<(LinkRow, Option<(String, LinkChoice)>)> = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        for row in rows {
            let target = match to {
                Some(new) => find_counterpart(new, &row)?,
                None => None,
            };
            let target = target
                .filter(|(id, _)| {
                    let free = !taken.contains(id);
                    if free {
                        taken.push(id.clone());
                    }
                    free
                })
                .map(|(id, c)| {
                    let choice = choice_for(&c, &row.base);
                    (id, choice)
                });
            plan.push((row, target));
        }
        let conn = self.core.conn();
        let tx = conn.unchecked_transaction()?;
        let machine = self.core.machine_id().to_string();
        let mut relinked = 0;
        let mut released = Vec::new();
        for (row, target) in plan {
            let target = match (&target, to) {
                (Some((id, choice)), Some(new)) => {
                    match self.ensure_free(&tx, new.id(), id, Some(row.customer_id)) {
                        Ok(()) => Some((new.id(), id.clone(), *choice)),
                        // Nur „Kontakt bereits verknüpft“ löst den Kunden; alles andere bricht ab.
                        Err(CoreError::Validation(v))
                            if v.iter().any(|i| i.field == "externalId") =>
                        {
                            None
                        }
                        Err(e) => return Err(e),
                    }
                }
                _ => None,
            };
            match target {
                Some((source, id, choice)) => {
                    tx.execute(
                        "UPDATE contact_links SET source=?1, external_id=?2, address_index=?3,
                         email_index=?4 WHERE customer_id=?5 AND machine_id=?6",
                        params![
                            source,
                            id,
                            choice.address_index,
                            choice.email_index,
                            row.customer_id.to_string(),
                            machine
                        ],
                    )?;
                    relinked += 1;
                }
                None => {
                    released.push(ReleasedCustomer {
                        customer_id: row.customer_id,
                        customer_name: load_customer(&tx, row.customer_id)?.display_name(),
                    });
                    tx.execute(
                        "DELETE FROM contact_links WHERE customer_id=?1 AND machine_id=?2",
                        params![row.customer_id.to_string(), machine],
                    )?;
                }
            }
        }
        if let Some(old) = &old {
            // Reste der alten Quelle (z. B. von gelöschten Kunden) freigeben.
            tx.execute(
                "DELETE FROM contact_links WHERE source=?1 AND machine_id=?2",
                params![old, machine],
            )?;
        }
        tx.execute(
            "INSERT INTO contact_settings (machine_id, active_source) VALUES (?1, ?2)
             ON CONFLICT(machine_id) DO UPDATE SET active_source = excluded.active_source",
            params![machine, to.map(|n| n.id())],
        )?;
        tx.commit()?;
        Ok(SwitchReport { relinked, released })
    }

    pub fn unlink(&self, customer_id: Uuid) -> Result<()> {
        self.core.conn().execute(
            "DELETE FROM contact_links WHERE customer_id = ?1 AND machine_id = ?2",
            params![customer_id.to_string(), self.core.machine_id().to_string()],
        )?;
        Ok(())
    }

    pub fn link_of(&self, customer_id: Uuid) -> Result<Option<LinkInfo>> {
        let conn = self.core.conn();
        let row = conn.query_row(
            "SELECT source, external_id, address_index, email_index, linked_at, checked_at
             FROM contact_links WHERE customer_id = ?1 AND machine_id = ?2",
            params![customer_id.to_string(), self.core.machine_id().to_string()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u32>(2)?,
                    r.get::<_, u32>(3)?,
                    parse_ts(&r.get::<_, String>(4)?)?,
                    parse_ts(&r.get::<_, String>(5)?)?,
                ))
            },
        );
        match row {
            Ok((source, external_id, address_index, email_index, linked_at, checked_at)) => {
                Ok(Some(LinkInfo {
                    customer_id,
                    source,
                    external_id,
                    address_index,
                    email_index,
                    linked_at,
                    checked_at,
                }))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn rows(&self, conn: &Connection, source: &str, only: Option<Uuid>) -> Result<Vec<LinkRow>> {
        let mut stmt = conn.prepare(
            "SELECT l.customer_id, l.external_id, l.address_index, l.email_index, l.base
             FROM contact_links l JOIN customers c ON c.id = l.customer_id
             WHERE l.machine_id = ?1 AND l.source = ?2 AND c.deleted_at IS NULL",
        )?;
        let raw = stmt
            .query_map(params![self.core.machine_id().to_string(), source], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u32>(2)?,
                    r.get::<_, u32>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = Vec::new();
        for (cid, external_id, address_index, email_index, base) in raw {
            let customer_id =
                crate::model::parse_uuid(&cid).map_err(|e| CoreError::Db(e.to_string()))?;
            if only.is_some_and(|o| o != customer_id) {
                continue;
            }
            let (base, legacy) = parse_base(&base)?;
            out.push(LinkRow {
                customer_id,
                external_id,
                choice: LinkChoice {
                    address_index,
                    email_index,
                    company: CompanyChoice::None,
                },
                base,
                legacy,
            });
        }
        Ok(out)
    }

    /// Zahl der Kunden dieser Maschine, die mit `source` verknüpft sind; gelöschte zählen nicht.
    /// Genau diese Verknüpfungen fasst ein Quellenwechsel an.
    pub fn count_links(&self, source: &str) -> Result<u32> {
        Ok(self.core.conn().query_row(
            "SELECT COUNT(*) FROM contact_links l JOIN customers c ON c.id = l.customer_id
             WHERE l.machine_id = ?1 AND l.source = ?2 AND c.deleted_at IS NULL",
            params![self.core.machine_id().to_string(), source],
            |r| r.get(0),
        )?)
    }

    pub fn list_links(&self) -> Result<Vec<LinkInfo>> {
        let ids: Vec<String> = {
            let conn = self.core.conn();
            let mut stmt =
                conn.prepare("SELECT customer_id FROM contact_links WHERE machine_id = ?1")?;
            stmt.query_map([self.core.machine_id().to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut out = Vec::new();
        for id in ids {
            if let Ok(uuid) = Uuid::parse_str(&id) {
                out.extend(self.link_of(uuid)?);
            }
        }
        Ok(out)
    }

    /// Meldet Kunden, deren Kontakt sich seit dem letzten Abgleich geändert hat. Schreibt nur
    /// einen alten Abgleichsstand hochgestuft zurück, damit spätere Änderungen der damals nicht
    /// geführten Felder (Telefon, Vor-/Nachname) gemeldet werden.
    pub fn check(&self, source: &dyn ContactSource) -> Result<Vec<ContactChange>> {
        let rows = self.rows(&self.core.conn(), source.id(), None)?;
        let mut out = Vec::new();
        for row in rows {
            let contact = match source.get(&row.external_id) {
                Ok(c) => c,
                // Ohne Berechtigung gibt es nichts zu prüfen; ein einzelner defekter Kontakt blockiert die anderen nicht.
                Err(crate::contact::ContactError::PermissionDenied) => {
                    return Err(crate::contact::ContactError::PermissionDenied.into());
                }
                Err(_) => continue,
            };
            let conn = self.core.conn();
            let customer = load_customer(&conn, row.customer_id)?;
            let Some(contact) = contact else {
                out.push(ContactChange {
                    customer_id: customer.id,
                    customer_name: customer.display_name(),
                    status: ChangeStatus::ContactMissing,
                    fields: Vec::new(),
                });
                continue;
            };
            let now_fields = contact.fields(&row.choice);
            let mut base = row.base;
            if row.legacy {
                upgrade_base(&mut base, &now_fields);
                conn.execute(
                    "UPDATE contact_links SET base = ?4
                     WHERE customer_id = ?1 AND machine_id = ?2 AND source = ?3",
                    params![
                        row.customer_id.to_string(),
                        self.core.machine_id().to_string(),
                        source.id(),
                        serde_json::to_string(&base)?
                    ],
                )?;
            }
            let fields: Vec<FieldChange> = ContactField::ALL
                .iter()
                .filter(|f| {
                    compared(&customer, **f)
                        && now_fields.get(**f) != base.get(**f)
                        && now_fields.get(**f) != field_value(&customer, **f)
                })
                .map(|f| FieldChange {
                    field: *f,
                    billings: field_value(&customer, *f).to_string(),
                    contact: now_fields.get(*f).to_string(),
                })
                .collect();
            if !fields.is_empty() {
                out.push(ContactChange {
                    customer_id: customer.id,
                    customer_name: customer.display_name(),
                    status: ChangeStatus::Changed,
                    fields,
                });
            }
        }
        Ok(out)
    }

    /// Übernimmt oder behält je Feld und schreibt den Kontaktstand als neuen Abgleichsstand.
    pub fn resolve(
        &self,
        customer_id: Uuid,
        source: &dyn ContactSource,
        decisions: Vec<FieldDecision>,
    ) -> Result<Customer> {
        let rows = self.rows(&self.core.conn(), source.id(), Some(customer_id))?;
        let row = rows.into_iter().next().ok_or(CoreError::NotFound)?;
        let contact = fetch(source, &row.external_id)?;
        let now_fields = contact.fields(&row.choice);
        let conn = self.core.conn();
        let customer = load_customer(&conn, customer_id)?;
        let mut target = fields_of(&customer);
        for d in decisions.iter().filter(|d| d.take) {
            set_field(&mut target, d.field, now_fields.get(d.field));
        }
        apply_fields(CustomerInput::from(&customer), &target).validate()?;
        apply_contact_fields(&conn, customer_id, &target)?;
        conn.execute(
            "UPDATE contact_links SET base = ?3, checked_at = ?4 WHERE customer_id = ?1 AND machine_id = ?2",
            params![
                customer_id.to_string(),
                self.core.machine_id().to_string(),
                serde_json::to_string(&now_fields)?,
                ts(now())
            ],
        )?;
        load_customer(&conn, customer_id)
    }
}
