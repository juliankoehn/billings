use super::report::ReportService;
use crate::error::Result;
use crate::model::invoice::{InvoiceKind, InvoiceStatus};
use crate::model::report::*;
use crate::pdf::document::{fmt_date, fmt_decimal, fmt_money};
use serde_json::json;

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
                b.customer_name.clone(),
                b.customer_number.clone(),
                b.project_name.clone().unwrap_or_default(),
                b.project_number.clone().unwrap_or_default(),
                b.service.clone(),
                b.title.clone(),
                fmt_decimal(b.quantity),
                b.unit_code.clone(),
                fmt_money(b.unit_price),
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
}
