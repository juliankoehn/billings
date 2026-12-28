use super::Core;
use super::contact_company::{
    assign_links, at_company, change_links, drop_link, drop_links, links, move_links,
    secondary_contacts, settle_company,
};
use super::crm::{record_changes, record_custom_changes, settle_status};
use super::custom_fields::{atomic, read_values, write_values};
use super::settings::{load_settings, save_settings};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::crm::ChangeSource;
use crate::model::custom::CustomModel;
use crate::model::customer::{
    Customer, CustomerFilter, CustomerInput, CustomerKind, full_name, split_name,
};
use crate::model::{now, parse_ts, parse_uuid, ts};
use crate::numbering::format_number;
use crate::tax::TaxMode;
use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

pub struct CustomerService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str = "id, customer_number, company_name, contact_name, street, postal_code, city, country, \
    email, vat_id, leitweg_id, note, tax_mode, payment_days, created_at, updated_at, payment_methods, e_invoice_format, \
    kind, company_id, first_name, last_name, position, phone, mobile, status_id";

fn tax_mode_str(m: TaxMode) -> &'static str {
    match m {
        TaxMode::Domestic => "domestic",
        TaxMode::EuReverseCharge => "euReverseCharge",
        TaxMode::ThirdCountry => "thirdCountry",
    }
}

fn parse_tax_mode(s: &str) -> TaxMode {
    match s {
        "euReverseCharge" => TaxMode::EuReverseCharge,
        "thirdCountry" => TaxMode::ThirdCountry,
        _ => TaxMode::Domestic,
    }
}

fn from_row(r: &Row) -> rusqlite::Result<Customer> {
    Ok(Customer {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        customer_number: r.get(1)?,
        company_name: r.get(2)?,
        contact_name: r.get(3)?,
        street: r.get(4)?,
        postal_code: r.get(5)?,
        city: r.get(6)?,
        country: r.get(7)?,
        email: r.get(8)?,
        vat_id: r.get(9)?,
        leitweg_id: r.get(10)?,
        note: r.get(11)?,
        tax_mode: parse_tax_mode(&r.get::<_, String>(12)?),
        payment_days: r.get(13)?,
        created_at: parse_ts(&r.get::<_, String>(14)?)?,
        updated_at: parse_ts(&r.get::<_, String>(15)?)?,
        e_invoice_format: crate::model::customer::EInvoiceFormat::parse(&r.get::<_, String>(17)?),
        payment_method_ids: r
            .get::<_, Option<String>>(16)?
            .map(|j| serde_json::from_str(&j))
            .transpose()
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    16,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
        kind: CustomerKind::parse(&r.get::<_, String>(18)?),
        company_id: r
            .get::<_, Option<String>>(19)?
            .map(|s| parse_uuid(&s))
            .transpose()?,
        first_name: r.get(20)?,
        last_name: r.get(21)?,
        position: r.get(22)?,
        phone: r.get(23)?,
        mobile: r.get(24)?,
        status_id: r
            .get::<_, Option<String>>(25)?
            .map(|s| parse_uuid(&s))
            .transpose()?,
        tag_ids: Vec::new(),
        other_companies: Vec::new(),
        main_company_details: None,
    })
}

pub(crate) fn load_customer(conn: &Connection, id: Uuid) -> Result<Customer> {
    let mut c = conn.query_row(
        &format!("SELECT {COLUMNS} FROM customers WHERE id = ?1"),
        [id.to_string()],
        from_row,
    )?;
    c.tag_ids = super::crm::tag_ids(conn, Some(id))?
        .remove(&id)
        .unwrap_or_default();
    let own = links(conn, Some(id))?.remove(&id).unwrap_or_default();
    assign_links(&mut c, own);
    Ok(c)
}

/// Eigene Werte eines Kontakts (gemeinsame Sicht Firma/Kontakt), für das Protokoll.
fn custom_of(conn: &Connection, id: Uuid) -> Result<crate::model::custom::CustomValues> {
    Ok(read_values(conn, CustomModel::Customer, Some(id))?
        .remove(&id)
        .unwrap_or_default())
}

/// Empfänger eines Dokuments, wie er gedruckt und eingefroren wird. Ist er eine Firma mit
/// Ansprechpartner, trägt `contact_name` dessen Namen (zweite Namenszeile, E-Rechnung
/// `DefinedTradeContact`) und `email` dessen E-Mail bei dieser Firma, falls vorhanden.
pub(crate) fn document_buyer(
    conn: &Connection,
    recipient: Uuid,
    attention: Option<Uuid>,
) -> Result<Customer> {
    let mut buyer = load_customer(conn, recipient)?;
    if buyer.kind == CustomerKind::Company
        && let Some(id) = attention
    {
        let person = at_company(load_customer(conn, id)?, recipient);
        buyer.contact_name = person.display_name();
        if !person.email.trim().is_empty() {
            buyer.email = person.email.trim().to_string();
        }
    }
    Ok(buyer)
}

/// Ob `attention` ein nicht gelöschter Kontakt der Firma `recipient` ist.
fn belongs_to(conn: &Connection, recipient: Uuid, attention: Uuid) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT c.kind = 'company' FROM contact_memberships m
             JOIN customers c ON c.id = m.company_id
             WHERE m.company_id = ?1 AND m.person_id = ?2",
            params![recipient.to_string(), attention.to_string()],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

/// Ansprechpartner, sofern er (noch) zur Firma `recipient` gehört, sonst `None`. Für geerbte
/// oder nach einem Empfängerwechsel übernommene Ansprechpartner.
pub(crate) fn attention_if_valid(
    conn: &Connection,
    recipient: Uuid,
    attention: Option<Uuid>,
) -> Result<Option<Uuid>> {
    match attention {
        Some(a) if belongs_to(conn, recipient, a)? => Ok(Some(a)),
        _ => Ok(None),
    }
}

/// Empfänger dürfen Firmen und Personen ohne Firma sein; ein Ansprechpartner muss eine Person
/// der Empfänger-Firma sein. Gibt die Verstöße zurück (für Prüflisten beim Stellen).
pub(crate) fn recipient_issues(
    conn: &Connection,
    recipient: Uuid,
    attention: Option<Uuid>,
) -> Result<Vec<ValidationIssue>> {
    let customer = load_customer(conn, recipient)?;
    if !customer.is_billable() {
        let company = customer
            .company_id
            .and_then(|c| load_customer(conn, c).ok())
            .map(|c| c.display_name())
            .unwrap_or_default();
        return Ok(vec![ValidationIssue::new(
            "customerId",
            format!(
                "{} gehört zur Firma {company} – die Firma als Empfänger und die Person als Ansprechpartner wählen",
                customer.display_name()
            ),
        )]);
    }
    if let Some(a) = attention
        && !belongs_to(conn, recipient, a)?
    {
        return Ok(vec![ValidationIssue::new(
            "attentionId",
            "Ansprechpartner gehört nicht zur Empfänger-Firma",
        )]);
    }
    Ok(Vec::new())
}

/// Wie [`recipient_issues`], als Fehler.
pub(crate) fn check_recipient(
    conn: &Connection,
    recipient: Uuid,
    attention: Option<Uuid>,
) -> Result<()> {
    let issues = recipient_issues(conn, recipient, attention)?;
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

/// Prüft Empfänger und Ansprechpartner beim Ändern eines Dokuments und gibt den zu
/// speichernden Ansprechpartner zurück. Wechselt der Empfänger, bleibt der Ansprechpartner nur,
/// wenn er zur neuen Firma gehört. Unveränderte Angaben werden nicht erneut geprüft: ein
/// inzwischen von der Firma gelöster Ansprechpartner sperrt den Entwurf nicht.
pub(crate) fn settle_recipient(
    conn: &Connection,
    current: (Uuid, Option<Uuid>),
    recipient: Uuid,
    attention: Option<Uuid>,
) -> Result<Option<Uuid>> {
    if recipient != current.0 {
        let attention = attention_if_valid(conn, recipient, attention)?;
        check_recipient(conn, recipient, attention)?;
        return Ok(attention);
    }
    load_customer(conn, recipient)?;
    if attention != current.1 {
        check_recipient(conn, recipient, attention)?;
    }
    Ok(attention)
}

/// Ein Empfänger (Firma oder Person ohne Firma) braucht eine vollständige Anschrift, sobald
/// ein Dokument das Haus verlässt oder eingefroren wird; beim Speichern ist sie nie Pflicht.
pub(crate) fn address_issue(customer: &Customer) -> Option<ValidationIssue> {
    (!customer.has_address()).then(|| {
        ValidationIssue::new(
            "customerId",
            format!(
                "Adresse von {} fehlt – bitte beim Kontakt ergänzen",
                customer.display_name()
            ),
        )
    })
}

/// Wie [`address_issue`], als Fehler.
pub(crate) fn require_address(customer: &Customer) -> Result<()> {
    match address_issue(customer) {
        Some(issue) => Err(CoreError::Validation(vec![issue])),
        None => Ok(()),
    }
}

pub(super) fn normalized(mut input: CustomerInput) -> CustomerInput {
    for s in [
        &mut input.customer_number,
        &mut input.company_name,
        &mut input.contact_name,
        &mut input.street,
        &mut input.postal_code,
        &mut input.city,
        &mut input.email,
        &mut input.vat_id,
        &mut input.leitweg_id,
        &mut input.first_name,
        &mut input.last_name,
        &mut input.position,
        &mut input.phone,
        &mut input.mobile,
    ] {
        *s = s.trim().to_string();
    }
    input.country = input.country.trim().to_ascii_uppercase();
    input.vat_id = input.vat_id.replace(' ', "");
    // Alte Eingabeform (Privatkunde: nur `contact_name`, kein Firmenname) wird zur Person.
    if input.kind == CustomerKind::Company
        && input.company_name.is_empty()
        && input.first_name.is_empty()
        && input.last_name.is_empty()
        && !input.contact_name.is_empty()
    {
        input.kind = CustomerKind::Person;
        (input.first_name, input.last_name) = split_name(&input.contact_name);
    }
    // `contact_name` wird nur noch abgeleitet: Person → voller Name, Firma → leer.
    match input.kind {
        CustomerKind::Person => {
            input.company_name = String::new();
            input.contact_name = full_name(&input.first_name, &input.last_name);
        }
        CustomerKind::Company => {
            input.first_name = String::new();
            input.last_name = String::new();
            input.contact_name = String::new();
        }
    }
    input
}

/// Folgen, wenn Person `id` die Firma `old` verlässt.
pub(super) fn leave_company(conn: &Connection, id: Uuid, old: Uuid) -> Result<()> {
    // Auf den noch live gerenderten Dokumenten der alten Firma ist sie kein Ansprechpartner
    // mehr …
    let t = ts(now());
    conn.execute(
        "UPDATE invoices SET attention_id = NULL, updated_at = ?3
         WHERE customer_id = ?1 AND attention_id = ?2 AND status = 'draft'",
        params![old.to_string(), id.to_string(), t],
    )?;
    conn.execute(
        "UPDATE offers SET attention_id = NULL, updated_at = ?3
         WHERE customer_id = ?1 AND attention_id = ?2 AND snapshot IS NULL",
        params![old.to_string(), id.to_string(), t],
    )?;
    // … und keine Ansprechperson mehr in Projekten der alten Firma.
    super::project::remove_contact(conn, id, Some(old))
}

/// `company_id` muss auf eine nicht gelöschte Firma zeigen (nicht auf sich selbst).
pub(super) fn check_company(
    conn: &Connection,
    input: &CustomerInput,
    own: Option<Uuid>,
) -> Result<()> {
    let Some(company) = input.company_id else {
        return Ok(());
    };
    let ok = own != Some(company)
        && conn
            .query_row(
                "SELECT kind = 'company' AND deleted_at IS NULL FROM customers WHERE id = ?1",
                [company.to_string()],
                |r| r.get::<_, bool>(0),
            )
            .optional()?
            .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(CoreError::invalid("companyId", "Firma nicht gefunden"))
    }
}

/// Nächste freie Kundennummer; zählt `next_customer_number` weiter.
fn next_customer_number(conn: &Connection) -> Result<String> {
    let mut settings = load_settings(conn)?;
    let today = chrono::Local::now().date_naive();
    let mut n = settings.next_customer_number.max(1);
    let number = loop {
        let candidate = format_number(&settings.customer_number_format, n, today)?;
        let taken: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE customer_number = ?1)",
            [&candidate],
            |r| r.get(0),
        )?;
        n += 1;
        if !taken {
            break candidate;
        }
    };
    settings.next_customer_number = n;
    save_settings(conn, settings)?;
    Ok(number)
}

/// Setzt die vom Adressbuch geführten Felder direkt (Adressbuch-Abgleich); umgeht die Sperre
/// bewusst. Was geführt wird, hängt von der Art ab: Personen bekommen Vor- und Nachname (aus
/// `first_name`/`last_name`, sonst aus `contact_name` geteilt) und ihre Adresse nur ohne Firma;
/// `contact_name` bleibt abgeleitet.
pub(crate) fn apply_contact_fields(
    conn: &Connection,
    id: Uuid,
    f: &crate::contact::ContactFields,
) -> Result<()> {
    let current = load_customer(conn, id)?;
    let i = super::contact::apply_fields(CustomerInput::from(&current), f);
    let t = |s: &str| s.trim().to_string();
    atomic(conn, || {
        conn.execute(
            "UPDATE customers SET company_name=?2, contact_name=?3, first_name=?4, last_name=?5,
         street=?6, postal_code=?7, city=?8, country=?9, email=?10, phone=?11, updated_at=?12
         WHERE id=?1",
            params![
                id.to_string(),
                t(&i.company_name),
                i.contact_name,
                i.first_name,
                i.last_name,
                t(&i.street),
                t(&i.postal_code),
                t(&i.city),
                i.country.trim().to_ascii_uppercase(),
                t(&i.email),
                t(&i.phone),
                ts(now())
            ],
        )?;
        let after = load_customer(conn, id)?;
        record_changes(conn, id, Some(&current), &after, ChangeSource::Addressbook)
    })
}

impl CustomerService<'_> {
    pub fn list(&self, query: Option<String>) -> Result<Vec<Customer>> {
        self.list_filtered(CustomerFilter {
            query,
            ..Default::default()
        })
    }

    /// Nicht gelöschte Firmen und Personen, gefiltert und nach Anzeigename sortiert.
    pub fn list_filtered(&self, filter: CustomerFilter) -> Result<Vec<Customer>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} FROM customers WHERE deleted_at IS NULL"
        ))?;
        let mut all: Vec<Customer> = stmt
            .query_map([], from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut tags = super::crm::tag_ids(&conn, None)?;
        let mut others = links(&conn, None)?;
        for c in &mut all {
            c.tag_ids = tags.remove(&c.id).unwrap_or_default();
            let own = others.remove(&c.id).unwrap_or_default();
            assign_links(c, own);
        }
        all.retain(|c| {
            filter.kind.is_none_or(|k| c.kind == k)
                && filter.company_id.is_none_or(|id| {
                    c.company_id == Some(id) || c.other_companies.iter().any(|l| l.company_id == id)
                })
                && (!filter.billable_only || c.is_billable())
                && (filter.status_ids.is_empty()
                    || c.status_id.is_some_and(|s| filter.status_ids.contains(&s)))
                && (filter.tag_ids.is_empty()
                    || c.tag_ids.iter().any(|t| filter.tag_ids.contains(t)))
        });
        if let Some(q) = filter
            .query
            .map(|q| q.trim().to_lowercase())
            .filter(|q| !q.is_empty())
        {
            all.retain(|c| {
                [
                    &c.company_name,
                    &c.contact_name,
                    &c.first_name,
                    &c.last_name,
                    &c.customer_number,
                    &c.city,
                ]
                .iter()
                .any(|f| f.to_lowercase().contains(&q))
            });
        }
        all.sort_by_key(|c| c.display_name().to_lowercase());
        Ok(all)
    }

    /// Nicht gelöschte Personen einer Firma, nach Name sortiert, mit Position, E-Mail und
    /// Telefon bei dieser Firma.
    pub fn contacts_of(&self, company_id: Uuid) -> Result<Vec<Customer>> {
        let list = self.list_filtered(CustomerFilter {
            kind: Some(CustomerKind::Person),
            company_id: Some(company_id),
            ..Default::default()
        })?;
        Ok(list
            .into_iter()
            .map(|p| at_company(p, company_id))
            .collect())
    }

    pub fn get(&self, id: Uuid) -> Result<Customer> {
        load_customer(&self.core.conn(), id)
    }

    pub fn create(&self, input: CustomerInput) -> Result<Customer> {
        let conn = self.core.conn();
        self.create_on(&conn, input)
    }

    /// Wie `create`, aber auf einer bereits gehaltenen Verbindung (für atomare Abläufe).
    pub(crate) fn create_on(&self, conn: &Connection, input: CustomerInput) -> Result<Customer> {
        self.create_with(conn, input, ChangeSource::Manual)
    }

    /// Wie `create_on`; `source` steht in der Protokollzeile `created`.
    pub(crate) fn create_with(
        &self,
        conn: &Connection,
        input: CustomerInput,
        source: ChangeSource,
    ) -> Result<Customer> {
        let mut input = normalized(input);
        input.validate()?;
        check_company(conn, &input, None)?;
        let status = settle_status(conn, input.kind, input.status_id, None)?;
        if !input.is_billable() {
            // Neue Personen einer Firma sind keine Empfänger und bekommen keine Kundennummer.
            input.customer_number = String::new();
        }
        let id = Uuid::now_v7();
        let t = ts(now());
        atomic(conn, || {
            if input.is_billable() && input.customer_number.is_empty() {
                input.customer_number = next_customer_number(conn)?;
            }
            conn.execute(
            &format!("INSERT INTO customers ({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25)"),
            params![
                id.to_string(),
                input.customer_number,
                input.company_name,
                input.contact_name,
                input.street,
                input.postal_code,
                input.city,
                input.country,
                input.email,
                input.vat_id,
                input.leitweg_id,
                input.note,
                tax_mode_str(input.tax_mode),
                input.payment_days,
                t,
                input.payment_method_ids.as_ref().map(serde_json::to_string).transpose()?,
                input.e_invoice_format.as_str(),
                input.kind.as_str(),
                input.company_id.map(|c| c.to_string()),
                input.first_name,
                input.last_name,
                input.position,
                input.phone,
                input.mobile,
                status.map(|s| s.to_string())
            ],
            )?;
            if let Some(values) = &input.custom {
                write_values(conn, CustomModel::Customer, id, values, true)?;
            }
            let created = load_customer(conn, id)?;
            record_changes(conn, id, None, &created, source)
        })?;
        load_customer(conn, id)
    }

    /// Setzt nur den Status (wählbar, zum Modell passend); alle anderen Felder bleiben, wie sie
    /// gespeichert sind. Schreibt bei einer Änderung eine Protokollzeile `status` (manuell).
    pub fn set_status(&self, id: Uuid, status_id: Uuid) -> Result<Customer> {
        let conn = self.core.conn();
        let before = load_customer(&conn, id)?;
        let status = settle_status(&conn, before.kind, Some(status_id), before.status_id)?;
        if status == before.status_id {
            return Ok(before);
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE customers SET status_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), status.map(|s| s.to_string()), ts(now())],
        )?;
        let after = load_customer(&tx, id)?;
        record_changes(&tx, id, Some(&before), &after, ChangeSource::Manual)?;
        tx.commit()?;
        Ok(after)
    }

    pub fn update(&self, id: Uuid, input: CustomerInput) -> Result<Customer> {
        let mut input = normalized(input);
        let conn = self.core.conn();
        let current = load_customer(&conn, id)?;
        let linked = super::contact::is_linked(&conn, id, self.core.machine_id())?;
        settle_company(&current, &mut input, linked);
        input.validate()?;
        check_company(&conn, &input, Some(id))?;
        if current.kind == CustomerKind::Company
            && input.kind == CustomerKind::Person
            && has_contacts(&conn, id)?
        {
            return Err(CoreError::invalid(
                "kind",
                "Firma hat Kontakte – erst von der Firma lösen",
            ));
        }
        if current.is_billable() && !input.is_billable() && is_open_recipient(&conn, id)? {
            return Err(CoreError::invalid(
                "companyId",
                format!(
                    "{} ist Empfänger offener Rechnungsentwürfe, Angebote oder laufender Projekte – \
                     diese erst abschließen oder an die Firma stellen",
                    current.display_name()
                ),
            ));
        }
        if !input.is_billable() || input.customer_number.is_empty() {
            // Eine vergebene Kundennummer bleibt, auch solange die Person zu einer Firma gehört
            // (die Eingabe führt dort keine); löst sie sich wieder, behält sie ihre Nummer.
            input.customer_number = current.customer_number.clone();
        }
        if linked {
            super::contact::ensure_contact_fields_unchanged(&current, &input)?;
        }
        let status = settle_status(&conn, input.kind, input.status_id, current.status_id)?;
        let custom_before = custom_of(&conn, id)?;
        atomic(&conn, || {
            if input.is_billable() && input.customer_number.is_empty() {
                input.customer_number = next_customer_number(&conn)?;
            }
            if let Some(old) = current.company_id
                && input.company_id != Some(old)
            {
                leave_company(&conn, id, old)?;
            }
            if input.kind == CustomerKind::Company {
                for link in &current.other_companies {
                    leave_company(&conn, id, link.company_id)?;
                }
                drop_links(&conn, id)?;
            } else {
                move_links(&conn, &current, &input, linked)?;
            }
            conn.execute(
            "UPDATE customers SET customer_number=?2, company_name=?3, contact_name=?4, street=?5, postal_code=?6,
             city=?7, country=?8, email=?9, vat_id=?10, leitweg_id=?11, note=?12, tax_mode=?13, payment_days=?14,
             updated_at=?15, payment_methods=?16, e_invoice_format=?17, kind=?18, company_id=?19,
             first_name=?20, last_name=?21, position=?22, phone=?23, mobile=?24, status_id=?25 WHERE id=?1",
            params![
                id.to_string(),
                input.customer_number,
                input.company_name,
                input.contact_name,
                input.street,
                input.postal_code,
                input.city,
                input.country,
                input.email,
                input.vat_id,
                input.leitweg_id,
                input.note,
                tax_mode_str(input.tax_mode),
                input.payment_days,
                ts(now()),
                input.payment_method_ids.as_ref().map(serde_json::to_string).transpose()?,
                input.e_invoice_format.as_str(),
                input.kind.as_str(),
                input.company_id.map(|c| c.to_string()),
                input.first_name,
                input.last_name,
                input.position,
                input.phone,
                input.mobile,
                status.map(|s| s.to_string())
            ],
            )?;
            if let Some(values) = &input.custom {
                write_values(&conn, CustomModel::Customer, id, values, true)?;
            }
            let after = load_customer(&conn, id)?;
            record_changes(&conn, id, Some(&current), &after, ChangeSource::Manual)?;
            record_custom_changes(
                &conn,
                id,
                &custom_before,
                &custom_of(&conn, id)?,
                ChangeSource::Manual,
            )
        })?;
        load_customer(&conn, id)
    }

    /// Setzt oder löst die Hauptfirma eines Kontakts (Inline-Bearbeitung); beim Lösen rückt die
    /// nächste weitere Firma nach. Unter einer Sperre frisch geladen; geschrieben werden nur
    /// `company_id`, die Angaben der nachrückenden Firma, bei Bedarf eine neue Kundennummer
    /// (abgelöst und noch ohne) und die Folgen für Dokumente und Projekte der alten Firma.
    /// Alle übrigen Spalten bleiben, wie sie gespeichert sind.
    pub(super) fn set_company(&self, id: Uuid, company_id: Option<Uuid>) -> Result<Customer> {
        self.set_company_on(&self.core.conn(), id, company_id)
    }

    /// Wie [`Self::set_company`], unter einer schon gehaltenen Sperre.
    pub(super) fn set_company_on(
        &self,
        conn: &Connection,
        id: Uuid,
        company_id: Option<Uuid>,
    ) -> Result<Customer> {
        let current = load_customer(conn, id)?;
        if current.kind != CustomerKind::Person {
            return Err(CoreError::invalid(
                "companyId",
                "Feld gibt es bei dieser Art nicht",
            ));
        }
        if current.company_id == company_id {
            return Ok(current);
        }
        let mut input = CustomerInput {
            company_id,
            ..CustomerInput::from(&current)
        };
        let linked = super::contact::is_linked(conn, id, self.core.machine_id())?;
        settle_company(&current, &mut input, linked);
        normalized(input.clone()).validate()?;
        check_company(conn, &input, Some(id))?;
        if current.is_billable() && !input.is_billable() && is_open_recipient(conn, id)? {
            return Err(CoreError::invalid(
                "companyId",
                format!(
                    "{} ist Empfänger offener Rechnungsentwürfe, Angebote oder laufender Projekte – \
                     diese erst abschließen oder an die Firma stellen",
                    current.display_name()
                ),
            ));
        }
        atomic(conn, || {
            let number = if input.is_billable() && current.customer_number.is_empty() {
                Some(next_customer_number(conn)?)
            } else {
                None
            };
            if let Some(old) = current.company_id {
                leave_company(conn, id, old)?;
            }
            write_company(conn, &current, &input, number, linked)?;
            let after = load_customer(conn, id)?;
            record_changes(conn, id, Some(&current), &after, ChangeSource::Manual)
        })?;
        load_customer(conn, id)
    }

    /// Löscht weich. Kontakte einer Firma werden gelöst: Die nächste weitere Firma rückt nach,
    /// ohne eine solche werden sie Privatkontakte mit eigener Kundennummer.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load_customer(&conn, id)?;
        if super::project::customer_has_projects(&conn, id)? {
            return Err(CoreError::invalid(
                "id",
                "Hat laufende Projekte – erst abschließen",
            ));
        }
        let t = ts(now());
        atomic(&conn, || {
            for person in secondary_contacts(&conn, id)? {
                change_links(&conn, person, ChangeSource::System, || {
                    drop_link(&conn, person, id)?;
                    leave_company(&conn, person, id)
                })?;
            }
            let contacts: Vec<(String, String)> = {
                let mut stmt = conn.prepare(
                    "SELECT id, customer_number FROM customers
                     WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY rowid",
                )?;
                stmt.query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for (person, number) in contacts {
                let person_id = parse_uuid(&person)?;
                let before = load_customer(&conn, person_id)?;
                let mut input = CustomerInput {
                    company_id: None,
                    ..CustomerInput::from(&before)
                };
                let linked = super::contact::is_linked(&conn, person_id, self.core.machine_id())?;
                settle_company(&before, &mut input, linked);
                let number = if input.is_billable() && number.is_empty() {
                    Some(next_customer_number(&conn)?)
                } else {
                    None
                };
                write_company(&conn, &before, &input, number, linked)?;
                let after = load_customer(&conn, person_id)?;
                record_changes(
                    &conn,
                    person_id,
                    Some(&before),
                    &after,
                    ChangeSource::System,
                )?;
                leave_company(&conn, person_id, id)?;
            }
            super::project::remove_contact(&conn, id, None)?;
            conn.execute(
                "UPDATE customers SET deleted_at = ?2 WHERE id = ?1",
                params![id.to_string(), t],
            )?;
            // Noch bearbeitbare Dokumente verlieren den gelöschten Ansprechpartner.
            conn.execute(
                "UPDATE invoices SET attention_id = NULL, updated_at = ?2
                 WHERE attention_id = ?1 AND status = 'draft'",
                params![id.to_string(), t],
            )?;
            conn.execute(
                "UPDATE offers SET attention_id = NULL, updated_at = ?2
                 WHERE attention_id = ?1 AND status IN ('draft', 'open')",
                params![id.to_string(), t],
            )?;
            Ok(())
        })
    }
}

/// Ob der Kontakt Empfänger noch bearbeitbarer Dokumente (Rechnungsentwürfe, Angebote ohne
/// Snapshot) oder laufender Projekte ist.
fn is_open_recipient(conn: &Connection, id: Uuid) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM invoices WHERE customer_id = ?1 AND status = 'draft')
             OR EXISTS(SELECT 1 FROM offers WHERE customer_id = ?1 AND snapshot IS NULL)
             OR EXISTS(SELECT 1 FROM projects WHERE customer_id = ?1 AND status = 'active')",
        [id.to_string()],
        |r| r.get(0),
    )?)
}

/// Schreibt Hauptfirma und die Angaben, die [`settle_company`] mitzieht; `number` nur, wenn neu
/// vergeben. Die neue Hauptfirma ist danach keine weitere mehr.
fn write_company(
    conn: &Connection,
    current: &Customer,
    input: &CustomerInput,
    number: Option<String>,
    linked: bool,
) -> Result<()> {
    let id = current.id;
    conn.execute(
        "UPDATE customers SET company_id = ?2, position = ?3, email = ?4, phone = ?5,
           customer_number = COALESCE(?6, customer_number), updated_at = ?7
         WHERE id = ?1",
        params![
            id.to_string(),
            input.company_id.map(|c| c.to_string()),
            input.position,
            input.email,
            input.phone,
            number,
            ts(now())
        ],
    )?;
    move_links(conn, current, input, linked)
}

fn has_contacts(conn: &Connection, company: Uuid) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM contact_memberships WHERE company_id = ?1)",
        [company.to_string()],
        |r| r.get(0),
    )?)
}
