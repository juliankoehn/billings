use super::custom_fields::{load_fields, read_values};
use super::customer::load_customer;
use super::invoice::{
    InvoiceService, NewInvoice, calc_inputs, custom_records, insert_invoice, load_invoice,
    load_logo, require_draft, resolve_texts, unknown_placeholder_issues,
};
use super::settings::{load_sequence, load_settings};
use crate::calc::compute_totals;
use crate::custom_text::placeholder_values;
use crate::einvoice::{Profile, cii_xml};
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::custom::{CustomModel, FieldStatus};
use crate::model::customer::EInvoiceFormat;
use crate::model::customer::{Customer, CustomerInput};
use crate::model::invoice::*;
use crate::model::settings::Settings;
use crate::model::{now, ts};
use crate::numbering::format_number;
use crate::pdf::{build_snapshot, fmt_date, render_pdf};
use crate::tax::TaxMode;
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IssueCheck {
    pub issues: Vec<ValidationIssue>,
    pub invoice_date_in_past: bool,
    pub earlier_than_last_issued: Option<NaiveDate>,
}

fn customer_input(c: &Customer) -> CustomerInput {
    CustomerInput {
        customer_number: c.customer_number.clone(),
        company_name: c.company_name.clone(),
        contact_name: c.contact_name.clone(),
        street: c.street.clone(),
        postal_code: c.postal_code.clone(),
        city: c.city.clone(),
        country: c.country.clone(),
        email: c.email.clone(),
        vat_id: c.vat_id.clone(),
        leitweg_id: c.leitweg_id.clone(),
        note: c.note.clone(),
        tax_mode: c.tax_mode,
        payment_days: c.payment_days,
        payment_method_ids: c.payment_method_ids.clone(),
        e_invoice_format: c.e_invoice_format,
        custom: None,
    }
}

fn mandatory_issues(
    inv: &Invoice,
    customer: &Customer,
    settings: &Settings,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let co = &settings.company;
    for (field, value, label) in [
        ("company.name", &co.name, "Firmenname"),
        ("company.street", &co.street, "Straße (Firma)"),
        ("company.postalCode", &co.postal_code, "PLZ (Firma)"),
        ("company.city", &co.city, "Ort (Firma)"),
    ] {
        if value.trim().is_empty() {
            issues.push(ValidationIssue::new(
                field,
                format!("{label} fehlt in den Einstellungen"),
            ));
        }
    }
    if co.tax_number.trim().is_empty() && co.vat_id.trim().is_empty() {
        issues.push(ValidationIssue::new(
            "company.taxNumber",
            "Steuernummer oder USt-IdNr. fehlt in den Einstellungen",
        ));
    }
    if customer.tax_mode == TaxMode::EuReverseCharge
        && !settings.small_business
        && co.vat_id.trim().is_empty()
    {
        issues.push(ValidationIssue::new(
            "company.vatId",
            "Eigene USt-IdNr. ist bei Reverse Charge Pflicht",
        ));
    }
    if customer.e_invoice_format == EInvoiceFormat::Xrechnung {
        if inv.buyer_reference.trim().is_empty() {
            issues.push(ValidationIssue::new(
                "buyerReference",
                "XRechnung braucht eine Leitweg-ID bzw. Käuferreferenz",
            ));
        }
        if customer.email.trim().is_empty() {
            issues.push(ValidationIssue::new(
                "customer.email",
                "XRechnung braucht die E-Mail-Adresse des Kunden",
            ));
        }
        if co.email.trim().is_empty() {
            issues.push(ValidationIssue::new(
                "company.email",
                "XRechnung braucht deine E-Mail-Adresse (Einstellungen → Firma)",
            ));
        }
        if co.phone.trim().is_empty() {
            issues.push(ValidationIssue::new(
                "company.phone",
                "XRechnung braucht deine Telefonnummer (Einstellungen → Firma)",
            ));
        }
    }
    let zero_rated = inv
        .totals
        .groups
        .iter()
        .any(|g| g.category == crate::tax::TaxCategory::Z);
    if zero_rated && settings.notes.zero_rate.trim().is_empty() {
        issues.push(ValidationIssue::new(
            "notes.zeroRate",
            "Für Positionen mit 0 % fehlt der Hinweis auf die Steuerbefreiung (Einstellungen → Steuer)",
        ));
    }
    if let Err(CoreError::Validation(v)) = customer_input(customer).validate() {
        issues.extend(
            v.into_iter()
                .map(|i| ValidationIssue::new(format!("customer.{}", i.field), i.message)),
        );
    }
    let chosen = settings
        .payment_methods
        .iter()
        .filter(|m| inv.payment_method_ids.contains(&m.id))
        .count();
    if chosen == 0 {
        issues.push(ValidationIssue::new(
            "paymentMethods",
            "Kein Zahlungsweg ausgewählt (Einstellungen → Zahlung)",
        ));
    }
    if inv.lines.is_empty() {
        issues.push(ValidationIssue::new(
            "lines",
            "Die Rechnung hat keine Positionen",
        ));
    }
    for (i, l) in inv.lines.iter().enumerate() {
        if l.title.trim().is_empty() {
            issues.push(ValidationIssue::new(
                format!("lines.{i}.title"),
                format!("Position {} hat keine Bezeichnung", i + 1),
            ));
        }
        if l.quantity.is_zero() {
            issues.push(ValidationIssue::new(
                format!("lines.{i}.quantity"),
                format!("Position {} hat Menge 0", i + 1),
            ));
        }
    }
    issues
}

fn last_issued_date(conn: &Connection) -> Result<Option<NaiveDate>> {
    let d: Option<String> = conn
        .query_row(
            "SELECT MAX(invoice_date) FROM invoices WHERE status != 'draft'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(d.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()))
}

/// Fehlende Pflichtfelder der Rechnung und unbekannte Platzhalter in ihren Texten.
fn custom_issues(conn: &Connection, inv: &Invoice) -> Result<Vec<ValidationIssue>> {
    let values = read_values(conn, CustomModel::Invoice, Some(inv.id))?
        .remove(&inv.id)
        .unwrap_or_default();
    let mut issues: Vec<ValidationIssue> = load_fields(conn, CustomModel::Invoice)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active && f.required)
        .filter(|f| !values.contains_key(&f.id.to_string()))
        .map(|f| {
            ValidationIssue::new(
                format!("custom.{}", f.id),
                format!("Pflichtfeld „{}“ fehlt", f.label),
            )
        })
        .collect();
    // Nur die Schlüssel zählen; die Währung beeinflusst lediglich die Formatierung.
    let placeholders = placeholder_values(conn, &custom_records(inv), "EUR")?;
    let (mut intro, mut closing) = (inv.intro_text.clone(), inv.closing_text.clone());
    let unknown = resolve_texts(&placeholders, &mut intro, &mut closing);
    issues.extend(unknown_placeholder_issues(&unknown));
    Ok(issues)
}

fn check(conn: &Connection, inv: &Invoice, today: NaiveDate) -> Result<IssueCheck> {
    let customer = load_customer(conn, inv.customer_id)?;
    let settings = load_settings(conn)?;
    let last = last_issued_date(conn)?;
    let mut issues = mandatory_issues(inv, &customer, &settings);
    issues.extend(custom_issues(conn, inv)?);
    Ok(IssueCheck {
        issues,
        invoice_date_in_past: inv.invoice_date < today,
        earlier_than_last_issued: last.filter(|l| *l > inv.invoice_date),
    })
}

pub(crate) fn file_name(number: &str) -> String {
    number
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

struct WrittenFile(Vec<PathBuf>);

impl WrittenFile {
    fn keep(mut self) {
        self.0.clear();
    }
}

impl Drop for WrittenFile {
    fn drop(&mut self) {
        for p in self.0.drain(..) {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub(crate) fn write_durable(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    if path.exists() {
        return Err(CoreError::Io(format!(
            "Datei existiert bereits: {}",
            path.display()
        )));
    }
    let tmp = path.with_extension("tmp");
    let written = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)?;
        if let Some(dir) = path.parent().and_then(|p| std::fs::File::open(p).ok()) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

impl InvoiceService<'_> {
    pub fn issue_check(&self, id: Uuid, today: NaiveDate) -> Result<IssueCheck> {
        let conn = self.core.conn();
        let inv = load_invoice(&conn, id)?;
        require_draft(&inv)?;
        check(&conn, &inv, today)
    }

    pub fn issue(&self, id: Uuid, today: NaiveDate) -> Result<Invoice> {
        let mut conn = self.core.conn();
        let tx = conn.transaction()?;
        let inv = load_invoice(&tx, id)?;
        require_draft(&inv)?;
        super::installment::check_final_issuable(&tx, &inv)?;
        let c = check(&tx, &inv, today)?;
        if !c.issues.is_empty() {
            return Err(CoreError::Validation(c.issues));
        }
        let customer = load_customer(&tx, inv.customer_id)?;
        let settings = load_settings(&tx)?;
        let file = self.finalize(&tx, &inv, &customer, &settings, None)?;
        // Durch Abschläge vollständig beglichen: nichts mehr offen.
        if inv.kind == InvoiceKind::Final && inv.amount_due <= rust_decimal::Decimal::ZERO {
            tx.execute(
                "UPDATE invoices SET status = 'paid', paid_on = ?2 WHERE id = ?1",
                params![id.to_string(), inv.invoice_date.to_string()],
            )?;
        }
        tx.commit()?;
        file.keep();
        load_invoice(&conn, id)
    }

    fn finalize(
        &self,
        conn: &Connection,
        inv: &Invoice,
        customer: &Customer,
        settings: &Settings,
        cancels_number: Option<&str>,
    ) -> Result<WrittenFile> {
        let seq = load_sequence(conn)?;
        let year = inv.invoice_date.year();
        let new_year = settings.yearly_reset && seq.year.is_some_and(|y| year > y);
        let n = if new_year { 1 } else { seq.next_number };
        let seq_year = seq.year.map_or(year, |y| y.max(year));
        let number = format_number(&settings.number_format, n, inv.invoice_date)?;

        let mut snap = build_snapshot(inv, customer, settings, &number, cancels_number);
        super::invoice::attach_project(conn, inv, &mut snap)?;
        super::invoice::attach_time_report(conn, inv, &mut snap)?;
        super::invoice::attach_offer(conn, inv, &mut snap)?;
        super::invoice::attach_custom(conn, inv, &mut snap, true)?;
        super::invoice::attach_design(self.core, settings, &mut snap, true)?;
        let logo = load_logo(self.core, settings);
        snap.logo = logo
            .as_ref()
            .map(|(b, f)| crate::model::invoice::SnapshotLogo::new(b, f));
        let pdf = render_pdf(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            false,
        )?;

        let rel = PathBuf::from("invoices")
            .join(year.to_string())
            .join(format!("{}.pdf", file_name(&number)));
        let abs = self.core.data_dir().join(&rel);
        if abs.exists() {
            return Err(CoreError::Io(format!(
                "Datei existiert bereits: {}",
                abs.display()
            )));
        }
        std::fs::create_dir_all(abs.parent().unwrap())?;
        write_durable(&abs, &pdf)?;
        let mut guard = WrittenFile(vec![abs]);
        let xml_rel = match snap.e_invoice {
            Some(format) => {
                let profile = match format {
                    EInvoiceFormat::Xrechnung => Profile::XRechnung,
                    EInvoiceFormat::Zugferd => Profile::En16931,
                };
                let xml_rel = rel.with_extension("xml");
                let xml_abs = self.core.data_dir().join(&xml_rel);
                write_durable(&xml_abs, cii_xml(&snap, profile).as_bytes())?;
                guard.0.push(xml_abs);
                Some(xml_rel.to_string_lossy().replace('\\', "/"))
            }
            None => None,
        };

        let changed = conn.execute(
            "UPDATE invoices SET status = 'issued', number = ?2, snapshot = ?3, pdf_file = ?4, pdf_sha256 = ?5,
             issued_at = ?6, updated_at = ?6, xml_file = ?7 WHERE id = ?1 AND status = 'draft'",
            params![
                inv.id.to_string(),
                number,
                serde_json::to_string(&snap)?,
                rel.to_string_lossy().replace('\\', "/"),
                hex::encode(Sha256::digest(&pdf)),
                ts(now()),
                xml_rel
            ],
        )?;
        if changed != 1 {
            return Err(CoreError::NotDraft);
        }
        conn.execute(
            "UPDATE number_sequence SET next_number = ?1, year = ?2 WHERE id = 1",
            params![n + 1, seq_year],
        )?;
        Ok(guard)
    }

    pub fn cancel(&self, id: Uuid, today: NaiveDate) -> Result<Invoice> {
        let mut conn = self.core.conn();
        let tx = conn.transaction()?;
        let orig = load_invoice(&tx, id)?;
        let snap = match (&orig.snapshot, orig.status, orig.kind) {
            (
                Some(s),
                InvoiceStatus::Issued | InvoiceStatus::Paid,
                InvoiceKind::Invoice | InvoiceKind::Installment | InvoiceKind::Final,
            ) => s.clone(),
            _ => {
                return Err(CoreError::invalid(
                    "status",
                    "Nur gestellte Rechnungen können storniert werden",
                ));
            }
        };
        super::installment::check_installment_cancellable(&tx, &orig)?;
        let input = DraftInput {
            customer_id: orig.customer_id,
            invoice_date: today,
            service_time: snap.service_time.clone(),
            payment_days: 0,
            buyer_reference: snap.buyer_reference.clone(),
            order_reference: snap.order_reference.clone(),
            intro_text: format!(
                "Hiermit stornieren wir die {} {} vom {}.",
                match orig.kind {
                    InvoiceKind::Installment => "Abschlagsrechnung",
                    InvoiceKind::Final => "Schlussrechnung",
                    _ => "Rechnung",
                },
                snap.number,
                fmt_date(snap.invoice_date)
            ),
            closing_text: snap.closing_text.clone(),
            lines: snap
                .lines
                .iter()
                .map(|l| LineInput {
                    article_id: l.article_id,
                    title: l.title.clone(),
                    description: l.description.clone(),
                    quantity: -l.quantity,
                    unit_code: l.unit_code.clone(),
                    unit_price: l.unit_price,
                    tax_rate: l.tax_rate,
                    time_entry_ids: Vec::new(),
                    offer_line_id: None,
                })
                .collect(),
            payment_method_ids: Vec::new(),
            project_id: orig.project_id,
            time_report: false,
            expected_updated_at: None,
            custom: None,
        };
        let new_id = Uuid::now_v7();
        insert_invoice(
            &tx,
            NewInvoice {
                id: new_id,
                status: InvoiceStatus::Draft,
                kind: InvoiceKind::Cancellation,
                cancels_id: Some(id),
                input: &input,
            },
        )?;
        let mut storno = load_invoice(&tx, new_id)?;
        storno.totals = compute_totals(
            &calc_inputs(&storno.lines),
            snap.buyer.tax_mode,
            snap.small_business,
        );
        for (l, net) in storno.lines.iter_mut().zip(&storno.totals.line_nets) {
            l.net = *net;
        }
        let mut settings = load_settings(&tx)?;
        settings.small_business = snap.small_business;
        let file = self.finalize(&tx, &storno, &snap.buyer, &settings, Some(&snap.number))?;
        tx.execute(
            "UPDATE invoices SET status = 'cancelled', cancelled_by_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), new_id.to_string(), ts(now())],
        )?;
        tx.commit()?;
        file.keep();
        load_invoice(&conn, new_id)
    }

    pub fn mark_paid(&self, id: Uuid, paid_on: NaiveDate) -> Result<Invoice> {
        let conn = self.core.conn();
        let inv = load_invoice(&conn, id)?;
        if inv.status != InvoiceStatus::Issued {
            return Err(CoreError::invalid(
                "status",
                "Nur gestellte, offene Rechnungen können als bezahlt markiert werden",
            ));
        }
        if paid_on < inv.invoice_date {
            return Err(CoreError::invalid(
                "paidOn",
                "Zahlungsdatum liegt vor dem Rechnungsdatum",
            ));
        }
        conn.execute(
            "UPDATE invoices SET status = 'paid', paid_on = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), paid_on.to_string(), ts(now())],
        )?;
        load_invoice(&conn, id)
    }

    pub fn mark_unpaid(&self, id: Uuid) -> Result<Invoice> {
        let conn = self.core.conn();
        let inv = load_invoice(&conn, id)?;
        if inv.status != InvoiceStatus::Paid {
            return Err(CoreError::invalid(
                "status",
                "Rechnung ist nicht als bezahlt markiert",
            ));
        }
        super::installment::check_not_deducted(&conn, &inv)?;
        conn.execute(
            "UPDATE invoices SET status = 'issued', paid_on = NULL, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        load_invoice(&conn, id)
    }
}
