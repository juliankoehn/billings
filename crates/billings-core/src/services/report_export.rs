use super::report::ReportService;
use crate::error::Result;
use crate::model::invoice::{InvoiceKind, InvoiceStatus};
use crate::model::report::*;
use crate::pdf::document::{fmt_date, fmt_decimal, fmt_money, fmt_money_precise};
use crate::pdf::report::{RenderReport, render};
use crate::services::settings::load_settings;
use chrono::Datelike;
use serde_json::json;
use std::path::Path;

const CSV_HEADER: [&str; 17] = [
    "Datum",
    "Rechnungsnr.",
    "Art",
    "Status",
    "Kunde",
    "Kundennr.",
    "Projekt",
    "Projektnr.",
    "Leistung",
    "Bezeichnung",
    "Menge",
    "Einheit",
    "Einzelpreis",
    "Netto",
    "USt-Satz",
    "Steuerkategorie",
    "Buchungsart",
];

pub(crate) fn kind_label(kind: InvoiceKind) -> &'static str {
    match kind {
        InvoiceKind::Invoice => "Rechnung",
        InvoiceKind::Cancellation => "Stornorechnung",
        InvoiceKind::Installment => "Abschlagsrechnung",
        InvoiceKind::Final => "Schlussrechnung",
    }
}

fn status_label(status: InvoiceStatus) -> &'static str {
    match status {
        InvoiceStatus::Draft => "Entwurf",
        InvoiceStatus::Issued => "gestellt",
        InvoiceStatus::Paid => "bezahlt",
        InvoiceStatus::Cancelled => "storniert",
    }
}

/// CSV-Feld nach RFC 4180: in Anführungszeichen, wenn es Trenner, Anführungszeichen oder Umbrüche enthält.
fn field(s: &str) -> String {
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Textzellen, die Excel als Formel lesen würde, bekommen ein führendes Apostroph (OWASP CSV Injection).
fn text(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

impl ReportService<'_> {
    /// CSV für deutsches Excel: UTF-8 mit BOM, Semikolon, Dezimalkomma.
    pub fn csv(&self, filter: &ReportFilter) -> Result<String> {
        let report = self.run(filter)?;
        let mut out = String::from('\u{feff}');
        out.push_str(&CSV_HEADER.join(";"));
        out.push_str("\r\n");
        for b in &report.bookings {
            let cells = [
                fmt_date(b.date),
                b.invoice_number.clone(),
                kind_label(b.invoice_kind).into(),
                status_label(b.invoice_status).into(),
                text(&b.customer_name),
                text(&b.customer_number),
                text(&b.project_name.clone().unwrap_or_default()),
                text(&b.project_number.clone().unwrap_or_default()),
                text(&b.service),
                text(&b.title),
                fmt_decimal(b.quantity),
                b.unit_code.clone(),
                fmt_money_precise(b.unit_price),
                fmt_money(b.net),
                fmt_decimal(b.tax_rate),
                format!("{:?}", b.tax_category),
                match b.kind {
                    BookingKind::Line => "Position".into(),
                    BookingKind::Deduction => "Abzug Abschlag".into(),
                },
            ];
            out.push_str(&cells.iter().map(|c| field(c)).collect::<Vec<_>>().join(";"));
            out.push_str("\r\n");
        }
        Ok(out)
    }

    /// JSON für eigene Weiterverarbeitung: Beträge als Strings mit Punkt, Datum ISO.
    pub fn json(&self, filter: &ReportFilter) -> Result<String> {
        let r = self.run(filter)?;
        let value = json!({
            "period": { "from": r.filter.from, "to": r.filter.to },
            "basis": r.filter.basis,
            "filters": {
                "articleIds": r.filter.article_ids,
                "customerIds": r.filter.customer_ids,
                "projectIds": r.filter.project_ids,
            },
            "totals": r.totals,
            "groups": {
                "byService": r.by_service,
                "byCustomer": r.by_customer,
                "byMonth": r.by_month,
            },
            "bookings": r.bookings,
        });
        Ok(serde_json::to_string_pretty(&value)?)
    }

    pub fn suggested_file_name(filter: &ReportFilter, format: ReportFormat) -> String {
        let ext = match format {
            ReportFormat::Csv => "csv",
            ReportFormat::Json => "json",
            ReportFormat::Pdf => "pdf",
        };
        format!(
            "Auswertung {}–{}.{ext}",
            fmt_date(filter.from),
            fmt_date(filter.to)
        )
    }

    /// Druck-PDF mit Summen, der gewählten Gruppierung und auf Wunsch den Buchungen.
    pub fn pdf(&self, filter: &ReportFilter, options: &ReportPrintOptions) -> Result<Vec<u8>> {
        let r = self.run(filter)?;
        let (settings, filters) = {
            let conn = self.core.conn();
            let settings = load_settings(&conn)?;
            let names = |sql: &str, ids: &[uuid::Uuid]| -> Result<Vec<String>> {
                ids.iter()
                    .map(|id| {
                        Ok(conn
                            .query_row(sql, [id.to_string()], |row| row.get::<_, String>(0))
                            .unwrap_or_else(|_| id.to_string()))
                    })
                    .collect()
            };
            let mut filters = Vec::new();
            for (label, sql, ids) in [
                (
                    "Leistung",
                    "SELECT title FROM articles WHERE id = ?1",
                    &filter.article_ids,
                ),
                (
                    "Kunde",
                    "SELECT CASE WHEN company_name != '' THEN company_name ELSE contact_name END FROM customers WHERE id = ?1",
                    &filter.customer_ids,
                ),
                (
                    "Projekt",
                    "SELECT name FROM projects WHERE id = ?1",
                    &filter.project_ids,
                ),
            ] {
                if !ids.is_empty() {
                    filters.push(format!("{label}: {}", names(sql, ids)?.join(", ")));
                }
            }
            (settings, filters)
        };
        let euro = |v: rust_decimal::Decimal| format!("{} €", fmt_money(v));
        let mut totals = vec![["Netto".to_string(), euro(r.totals.net)]];
        if let (Some(tax), Some(gross)) = (r.totals.tax, r.totals.gross) {
            totals.push(["USt".into(), euro(tax)]);
            totals.push(["Brutto".into(), euro(gross)]);
        }
        totals.push(["Stunden".into(), fmt_decimal(r.totals.hours)]);
        totals.push(["Rechnungen".into(), r.totals.invoices.to_string()]);
        let (group_title, groups) = match options.group_by {
            ReportGroupBy::Service => ("nach Leistung", &r.by_service),
            ReportGroupBy::Customer => ("nach Kunde", &r.by_customer),
            ReportGroupBy::Month => ("nach Monat", &r.by_month),
        };
        let today = chrono::Local::now().date_naive();
        let data = RenderReport {
            company: settings.company.name.clone(),
            title: format!(
                "Auswertung {} – {}",
                fmt_date(filter.from),
                fmt_date(filter.to)
            ),
            basis: match filter.basis {
                ReportBasis::InvoiceDate => "nach Rechnungsdatum".into(),
                ReportBasis::PaymentDate => "nach Zahlungseingang".into(),
            },
            filters,
            created: format!("Erstellt am {}", fmt_date(today)),
            date: [today.year(), today.month() as i32, today.day() as i32],
            totals,
            note: r
                .totals
                .tax
                .is_none()
                .then(|| "USt und Brutto nur ohne Leistungsfilter".to_string()),
            empty: r.bookings.is_empty(),
            group_title: group_title.into(),
            groups: groups
                .iter()
                .map(|g| {
                    [
                        g.label.clone(),
                        euro(g.net),
                        fmt_decimal(g.hours),
                        format!("{} %", fmt_decimal(g.share)),
                        g.invoices.to_string(),
                    ]
                })
                .collect(),
            bookings: options.with_bookings.then(|| {
                r.bookings
                    .iter()
                    .map(|b| {
                        [
                            fmt_date(b.date),
                            b.invoice_number.clone(),
                            b.customer_name.clone(),
                            b.service.clone(),
                            b.title.clone(),
                            euro(b.net),
                        ]
                    })
                    .collect()
            }),
        };
        let design = settings.design.clone();
        render(&data, design.font.family(), &design.accent)
    }

    /// Schreibt CSV, JSON oder PDF an den gewählten Ort.
    pub fn export(
        &self,
        filter: &ReportFilter,
        format: ReportFormat,
        print: &ReportPrintOptions,
        target: &Path,
    ) -> Result<()> {
        let bytes = match format {
            ReportFormat::Csv => self.csv(filter)?.into_bytes(),
            ReportFormat::Json => self.json(filter)?.into_bytes(),
            ReportFormat::Pdf => self.pdf(filter, print)?,
        };
        std::fs::write(target, bytes)?;
        Ok(())
    }
}
