use crate::calc::Totals;
use crate::model::invoice::{DocumentType, InvoiceKind, InvoiceSnapshot, ServiceTime};
use crate::model::offer::OfferLineKind;
use crate::tax::TaxCategory;
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;

pub fn fmt_money(value: Decimal) -> String {
    let v = crate::money::round2(value);
    let negative = v.is_sign_negative() && !v.is_zero();
    let s = format!("{:.2}", v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(c);
    }
    format!("{}{grouped},{frac}", if negative { "-" } else { "" })
}

pub fn fmt_decimal(value: Decimal) -> String {
    if value.is_sign_negative() && !value.is_zero() {
        return format!("-{}", fmt_decimal(-value));
    }
    let n = value.normalize();
    if n.scale() <= 2 && n.fract().is_zero() {
        fmt_money(n).trim_end_matches(",00").to_string()
    } else {
        let s = n.to_string();
        let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
        let int = fmt_money(Decimal::from_str_exact(int).unwrap_or_default());
        let int = int.trim_end_matches(",00");
        format!("{int},{frac}")
    }
}

pub fn fmt_date(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

pub fn fmt_iban(iban: &str) -> String {
    let compact: String = iban
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    compact
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn country_name(code: &str) -> String {
    let name = match code {
        "DE" => "Deutschland",
        "AT" => "Österreich",
        "CH" => "Schweiz",
        "BE" => "Belgien",
        "BG" => "Bulgarien",
        "CY" => "Zypern",
        "CZ" => "Tschechien",
        "DK" => "Dänemark",
        "EE" => "Estland",
        "ES" => "Spanien",
        "FI" => "Finnland",
        "FR" => "Frankreich",
        "GR" => "Griechenland",
        "HR" => "Kroatien",
        "HU" => "Ungarn",
        "IE" => "Irland",
        "IT" => "Italien",
        "LT" => "Litauen",
        "LU" => "Luxemburg",
        "LV" => "Lettland",
        "MT" => "Malta",
        "NL" => "Niederlande",
        "PL" => "Polen",
        "PT" => "Portugal",
        "RO" => "Rumänien",
        "SE" => "Schweden",
        "SI" => "Slowenien",
        "SK" => "Slowakei",
        "GB" => "Vereinigtes Königreich",
        "US" => "Vereinigte Staaten",
        "NO" => "Norwegen",
        "LI" => "Liechtenstein",
        other => other,
    };
    name.to_string()
}

#[derive(Serialize)]
pub struct RenderLine {
    #[serde(skip_serializing_if = "is_item")]
    kind: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    optional: bool,
    pos: String,
    title: String,
    description: String,
    qty: String,
    unit: String,
    price: String,
    rate: String,
    total: String,
}

#[derive(Serialize)]
pub struct RenderPayment {
    label: String,
    lines: Vec<String>,
    qr: Option<usize>,
    qr_caption: String,
}

#[derive(Serialize)]
pub struct RenderData {
    draft: bool,
    title: String,
    number: String,
    date: [i32; 3],
    return_line: String,
    seller_name: String,
    buyer_lines: Vec<String>,
    pub(super) info: Vec<[String; 2]>,
    intro: String,
    closing: String,
    lines: Vec<RenderLine>,
    show_rate: bool,
    net_total: String,
    tax_lines: Vec<[String; 2]>,
    gross_total: String,
    tax_note: Option<String>,
    payment_text: String,
    payments: Vec<RenderPayment>,
    footer: [Vec<String>; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    time_report: Option<RenderTimeReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    deductions: Vec<RenderDeduction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_due: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    payment_plan: Vec<[String; 2]>,
}

#[derive(Serialize)]
pub struct RenderDeduction {
    label: String,
    net: String,
    tax: Vec<String>,
    gross: String,
}

#[derive(Serialize)]
pub struct RenderTimeReport {
    title: String,
    subtitle: String,
    show_service: bool,
    rows: Vec<[String; 4]>,
    groups: Vec<[String; 2]>,
    total: String,
    note: Option<String>,
}

fn is_item(kind: &&'static str) -> bool {
    *kind == "item"
}

fn fmt_duration(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn render_time_report(s: &InvoiceSnapshot, number: &str) -> Option<RenderTimeReport> {
    let entries = s.time_report.as_ref().filter(|e| !e.is_empty())?;
    let mut groups: Vec<(String, u32)> = Vec::new();
    for e in entries {
        match groups.iter_mut().find(|(k, _)| *k == e.service) {
            Some((_, m)) => *m += e.minutes,
            None => groups.push((e.service.clone(), e.minutes)),
        }
    }
    let total: u32 = entries.iter().map(|e| e.minutes).sum();
    let subtitle = match &s.project {
        Some(p) => format!("{} {}", p.number, p.name).trim().to_string(),
        None => String::new(),
    };
    Some(RenderTimeReport {
        title: format!("Stundennachweis zu Rechnung {number}"),
        subtitle,
        show_service: entries.iter().any(|e| !e.service.is_empty()),
        rows: entries
            .iter()
            .map(|e| {
                [
                    fmt_date(e.date),
                    e.service.clone(),
                    e.note.clone(),
                    fmt_duration(e.minutes),
                ]
            })
            .collect(),
        groups: if groups.len() > 1 {
            groups
                .into_iter()
                .map(|(k, m)| {
                    [
                        if k.is_empty() {
                            "Ohne Leistung".into()
                        } else {
                            k
                        },
                        fmt_duration(m),
                    ]
                })
                .collect()
        } else {
            Vec::new()
        },
        total: fmt_duration(total),
        note: s
            .billing_increment
            .filter(|i| *i > 1)
            .map(|i| format!("Abgerechnet im Takt von {i} Minuten je Eintrag.")),
    })
}

fn non_empty(v: impl IntoIterator<Item = String>) -> Vec<String> {
    v.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn tax_lines(t: &Totals) -> Vec<[String; 2]> {
    t.groups
        .iter()
        .filter(|g| g.category == TaxCategory::S || g.category == TaxCategory::Z)
        .map(|g| {
            [
                format!("USt {} % auf {} €", fmt_decimal(g.rate), fmt_money(g.net)),
                format!("{} €", fmt_money(g.tax)),
            ]
        })
        .collect()
}

pub fn render_data(s: &InvoiceSnapshot, draft: bool) -> RenderData {
    let seller = &s.seller;
    let buyer = &s.buyer;
    let number = if draft {
        "—".to_string()
    } else {
        s.number.clone()
    };
    let title = match (s.document, s.kind) {
        (DocumentType::Offer, _) => format!("Angebot {number}"),
        (DocumentType::OrderConfirmation, _) => format!("Auftragsbestätigung {number}"),
        (_, InvoiceKind::Invoice) => format!("Rechnung {number}"),
        (_, InvoiceKind::Installment) => format!("Abschlagsrechnung {number}"),
        (_, InvoiceKind::Final) => format!("Schlussrechnung {number}"),
        (_, InvoiceKind::Cancellation) => format!(
            "Stornorechnung {number} zu Rechnung {}",
            s.cancels_number.clone().unwrap_or_default()
        ),
    };

    let mut buyer_lines = non_empty([
        buyer.company_name.clone(),
        buyer.contact_name.clone(),
        buyer.street.clone(),
    ]);
    buyer_lines.push(
        format!("{} {}", buyer.postal_code, buyer.city)
            .trim()
            .to_string(),
    );
    if buyer.country != "DE" {
        buyer_lines.push(country_name(&buyer.country).to_uppercase());
    }

    let mut info = match s.document {
        DocumentType::Offer => {
            let mut rows = vec![
                ["Angebotsnr.".to_string(), number.clone()],
                ["Angebotsdatum".to_string(), fmt_date(s.invoice_date)],
            ];
            if let Some(until) = s.valid_until {
                rows.push(["Gültig bis".to_string(), fmt_date(until)]);
            }
            rows
        }
        DocumentType::OrderConfirmation => {
            let mut rows = vec![
                ["AB-Nr.".to_string(), number.clone()],
                ["Datum".to_string(), fmt_date(s.invoice_date)],
            ];
            if let (Some(n), Some(d)) = (&s.offer_number, s.offer_date) {
                rows.push(["Zu Angebot".to_string(), format!("{n} vom {}", fmt_date(d))]);
            }
            rows
        }
        DocumentType::Invoice => vec![
            ["Rechnungsnr.".to_string(), number.clone()],
            ["Rechnungsdatum".to_string(), fmt_date(s.invoice_date)],
        ],
    };
    if s.document == DocumentType::Invoice {
        let planned = if s.kind == InvoiceKind::Installment {
            " (geplant)"
        } else {
            ""
        };
        match &s.service_time {
            ServiceTime::Period { from, to } => info.push([
                format!("Leistungszeitraum{planned}"),
                format!("{} – {}", fmt_date(*from), fmt_date(*to)),
            ]),
            ServiceTime::Date { date } => {
                info.push([format!("Leistungsdatum{planned}"), fmt_date(*date)])
            }
        }
    }
    if !buyer.customer_number.is_empty() {
        info.push(["Kundennr.".into(), buyer.customer_number.clone()]);
    }
    if !s.buyer_reference.is_empty() {
        info.push(["Ihre Referenz".into(), s.buyer_reference.clone()]);
    }
    if !s.order_reference.is_empty() {
        info.push(["Bestellnr.".into(), s.order_reference.clone()]);
    }
    if let Some(p) = &s.project {
        let label = format!("{} {}", p.number, p.name).trim().to_string();
        info.push(["Projekt".into(), label]);
    }
    if s.document == DocumentType::Invoice
        && let Some(n) = &s.offer_number
    {
        info.push(["Angebot".into(), n.clone()]);
    }
    if !buyer.vat_id.is_empty() {
        info.push(["Ihre USt-IdNr.".into(), buyer.vat_id.clone()]);
    }
    let footer_hidden = s.design.as_ref().is_some_and(|d| !d.show_footer);
    if footer_hidden && !seller.tax_number.is_empty() {
        info.push(["Unsere Steuernr.".into(), seller.tax_number.clone()]);
    }
    if !seller.vat_id.is_empty() {
        info.push(["Unsere USt-IdNr.".into(), seller.vat_id.clone()]);
    }
    // Eigene Felder in der eingefrorenen Reihenfolge: Kontakt, Projekt, Dokument.
    info.extend(
        s.custom_fields
            .iter()
            .filter(|f| f.show_on_documents && !f.value.trim().is_empty())
            .map(|f| [f.label.clone(), f.value.clone()]),
    );

    let show_rate = {
        let mut rates: Vec<_> = s.lines.iter().map(|l| l.tax_rate).collect();
        rates.dedup();
        rates.len() > 1 && !s.small_business && s.buyer.tax_mode == crate::tax::TaxMode::Domestic
    };
    let mut pos = 0u32;
    let lines = s
        .lines
        .iter()
        .map(|l| RenderLine {
            kind: l.kind.as_str(),
            optional: l.optional,
            pos: if l.kind == OfferLineKind::Item {
                pos += 1;
                pos.to_string()
            } else {
                String::new()
            },
            title: l.title.clone(),
            description: l.description.clone(),
            qty: fmt_decimal(l.quantity),
            unit: s
                .unit_labels
                .get(&l.unit_code)
                .cloned()
                .unwrap_or_else(|| l.unit_code.clone()),
            price: fmt_money_precise(l.unit_price),
            rate: format!("{} %", fmt_decimal(l.tax_rate)),
            total: if l.optional {
                format!("({})", fmt_money(l.net))
            } else {
                fmt_money(l.net)
            },
        })
        .collect();

    let due = s.amount_due();
    let payment_text = if s.document != DocumentType::Invoice
        || (s.kind == InvoiceKind::Cancellation && due.is_zero())
    {
        String::new()
    } else if !s.deductions.is_empty() && due.is_zero() {
        "Der Rechnungsbetrag ist durch die Abschläge vollständig beglichen.".to_string()
    } else if due.is_sign_negative() {
        "Der Betrag wird Ihnen gutgeschrieben.".to_string()
    } else if s.payment_days == 0 {
        "Zahlbar sofort ohne Abzug.".to_string()
    } else {
        format!("Zahlbar bis {} ohne Abzug.", fmt_date(s.due_date))
    };

    let address = format!("{}, {} {}", seller.street, seller.postal_code, seller.city);
    let register = if seller.register_number.is_empty() {
        String::new()
    } else {
        format!("{} {}", seller.register_court, seller.register_number)
    };
    let footer = [
        non_empty([
            seller.name.clone(),
            seller.owner_name.clone(),
            seller.street.clone(),
            format!("{} {}", seller.postal_code, seller.city),
            if seller.managing_directors.is_empty() {
                String::new()
            } else {
                format!("Geschäftsführung: {}", seller.managing_directors)
            },
        ]),
        non_empty([
            seller.phone.clone(),
            seller.email.clone(),
            seller.website.clone(),
            if seller.tax_number.is_empty() {
                String::new()
            } else {
                format!("Steuernr.: {}", seller.tax_number)
            },
            if seller.vat_id.is_empty() {
                String::new()
            } else {
                format!("USt-IdNr.: {}", seller.vat_id)
            },
            register,
        ]),
        footer_bank(s),
    ];

    let time_report = render_time_report(s, &number);
    RenderData {
        draft,
        title,
        number,
        date: [
            s.invoice_date.year(),
            s.invoice_date.month() as i32,
            s.invoice_date.day() as i32,
        ],
        return_line: non_empty([seller.name.clone(), address]).join(" · "),
        seller_name: seller.name.clone(),
        buyer_lines,
        info,
        intro: s.intro_text.clone(),
        closing: s.closing_text.clone(),
        lines,
        show_rate,
        net_total: format!("{} €", fmt_money(s.totals.net_total)),
        tax_lines: tax_lines(&s.totals),
        gross_total: format!("{} €", fmt_money(s.totals.gross_total)),
        tax_note: s.tax_note.clone(),
        payment_text,
        payments: render_payments(s),
        footer,
        time_report,
        deductions: s
            .deductions
            .iter()
            .map(|dd| RenderDeduction {
                label: format!(
                    "Abschlag {} vom {}, bezahlt am {}",
                    dd.number,
                    fmt_date(dd.invoice_date),
                    fmt_date(dd.paid_on)
                ),
                net: format!("{} €", fmt_money(dd.net)),
                tax: dd
                    .groups
                    .iter()
                    .map(|g| format!("{} %: {} €", fmt_decimal(g.rate), fmt_money(g.tax)))
                    .collect(),
                gross: format!("{} €", fmt_money(dd.gross)),
            })
            .collect(),
        amount_due: (!s.deductions.is_empty()).then(|| format!("{} €", fmt_money(due))),
        payment_plan: s
            .payment_plan
            .iter()
            .map(|p| {
                let amount = crate::money::round2(
                    s.totals.net_total * p.percent / rust_decimal::Decimal::ONE_HUNDRED,
                );
                [
                    p.label.clone(),
                    format!("{} % · {} €", fmt_decimal(p.percent), fmt_money(amount)),
                ]
            })
            .collect(),
    }
}

fn footer_bank(s: &InvoiceSnapshot) -> Vec<String> {
    use crate::model::settings::PaymentKind;
    if let Some(p) = s.payments.iter().find(|p| p.kind == PaymentKind::Bank) {
        return non_empty([
            p.bank_name.clone(),
            format!("IBAN: {}", fmt_iban(&p.iban)),
            if p.bic.is_empty() {
                String::new()
            } else {
                format!("BIC: {}", p.bic)
            },
        ]);
    }
    non_empty([
        s.bank.bank_name.clone(),
        if s.bank.iban.is_empty() {
            String::new()
        } else {
            format!("IBAN: {}", fmt_iban(&s.bank.iban))
        },
        if s.bank.bic.is_empty() {
            String::new()
        } else {
            format!("BIC: {}", s.bank.bic)
        },
    ])
}

fn render_payments(s: &InvoiceSnapshot) -> Vec<RenderPayment> {
    use crate::model::settings::PaymentKind;
    let mut qr_index = 0;
    s.payments
        .iter()
        .map(|p| {
            let qr = p.qr_payload.as_ref().map(|_| {
                qr_index += 1;
                qr_index - 1
            });
            match p.kind {
                PaymentKind::Bank => RenderPayment {
                    label: if p.label.is_empty() {
                        "Überweisung".into()
                    } else {
                        format!("Überweisung · {}", p.label)
                    },
                    lines: non_empty([
                        format!("Kontoinhaber: {}", p.account_holder),
                        format!("IBAN: {}", fmt_iban(&p.iban)),
                        if p.bic.is_empty() {
                            String::new()
                        } else {
                            format!("BIC: {}", p.bic)
                        },
                        p.bank_name.clone(),
                        if s.number.is_empty() {
                            String::new()
                        } else {
                            format!("Verwendungszweck: Rechnung {}", s.number)
                        },
                    ]),
                    qr,
                    qr_caption: "GiroCode".into(),
                },
                PaymentKind::Paypal => RenderPayment {
                    label: "PayPal".into(),
                    lines: vec![format!("paypal.me/{}", p.paypal_me.trim())],
                    qr,
                    qr_caption: "Mit PayPal zahlen".into(),
                },
            }
        })
        .collect()
}

pub(crate) fn fmt_money_precise(v: Decimal) -> String {
    if v.is_sign_negative() && !v.is_zero() {
        return format!("-{}", fmt_money_precise(-v));
    }
    let n = v.normalize();
    if n.scale() <= 2 {
        fmt_money(n)
    } else {
        let int = fmt_money(n.trunc());
        let frac = n
            .to_string()
            .split_once('.')
            .map(|(_, f)| f.to_string())
            .unwrap_or_default();
        format!("{},{frac}", int.trim_end_matches(",00"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn negative_fractions_keep_their_sign() {
        assert_eq!(fmt_decimal(dec!(-0.5)), "-0,5");
        assert_eq!(fmt_decimal(dec!(-0.25)), "-0,25");
        assert_eq!(fmt_decimal(dec!(-1.5)), "-1,5");
        assert_eq!(fmt_decimal(dec!(-1234.5)), "-1.234,5");
        assert_eq!(fmt_money_precise(dec!(-0.125)), "-0,125");
        assert_eq!(fmt_money_precise(dec!(1234.1255)), "1.234,1255");
    }
}
