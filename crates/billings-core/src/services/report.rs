use super::Core;
use super::invoice::load_invoice;
use crate::error::{CoreError, Result};
use crate::model::invoice::{Invoice, InvoiceKind, InvoiceSnapshot};
use crate::model::parse_uuid;
use crate::model::report::*;
use crate::tax::tax_category;
use chrono::Datelike;
use rusqlite::{Connection, OptionalExtension};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

pub struct ReportService<'a> {
    pub(crate) core: &'a Core,
}

pub(crate) const INSTALLMENTS: &str = "installments";
pub(crate) const NO_ARTICLE: &str = "none";
const INSTALLMENTS_LABEL: &str = "Abschläge (verrechnet)";
const NO_ARTICLE_LABEL: &str = "Ohne Produkt";

const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// Eine Rechnung mit ihren passenden Buchungen; Grundlage für Anzahl und Steuer.
struct Contribution {
    invoice: Invoice,
    snapshot: InvoiceSnapshot,
    bookings: Vec<Booking>,
}

impl ReportService<'_> {
    pub fn run(&self, filter: &ReportFilter) -> Result<Report> {
        if filter.from > filter.to {
            return Err(CoreError::invalid("to", "Ende liegt vor dem Anfang"));
        }
        let conn = self.core.conn();
        let contributions = collect(&conn, filter)?;
        Ok(build(filter, contributions))
    }
}

fn collect(conn: &Connection, filter: &ReportFilter) -> Result<Vec<Contribution>> {
    let sql = match filter.basis {
        ReportBasis::InvoiceDate => {
            "SELECT id FROM invoices WHERE status IN ('issued', 'paid', 'cancelled')
             AND invoice_date BETWEEN ?1 AND ?2"
        }
        ReportBasis::PaymentDate => {
            "SELECT id FROM invoices WHERE status = 'paid' AND kind != 'cancellation'
             AND paid_on BETWEEN ?1 AND ?2"
        }
    };
    let ids: Vec<String> = conn
        .prepare(sql)?
        .query_map([filter.from.to_string(), filter.to.to_string()], |r| {
            r.get(0)
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut articles: HashMap<Uuid, Option<String>> = HashMap::new();
    let mut projects: HashMap<Uuid, (String, String)> = HashMap::new();
    let mut out = Vec::new();
    for id in ids {
        let inv = load_invoice(conn, parse_uuid(&id)?)?;
        let Some(snap) = inv.snapshot.clone() else {
            continue;
        };
        if !filter.customer_ids.is_empty() && !filter.customer_ids.contains(&inv.customer_id) {
            continue;
        }
        if !filter.project_ids.is_empty()
            && !inv
                .project_id
                .is_some_and(|p| filter.project_ids.contains(&p))
        {
            continue;
        }
        let date = match filter.basis {
            ReportBasis::InvoiceDate => inv.invoice_date,
            ReportBasis::PaymentDate => inv.paid_on.unwrap_or(inv.invoice_date),
        };
        // Der Storno eines Abschlags verrechnet ebenfalls Abschläge.
        let installment = inv.kind == InvoiceKind::Installment
            || (inv.kind == InvoiceKind::Cancellation
                && match inv.cancels_id {
                    Some(orig) => {
                        conn.query_row(
                            "SELECT kind FROM invoices WHERE id = ?1",
                            [orig.to_string()],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()?
                        .as_deref()
                            == Some("installment")
                    }
                    None => false,
                });
        let project = match inv.project_id {
            Some(pid) => {
                if let std::collections::hash_map::Entry::Vacant(e) = projects.entry(pid) {
                    let p = super::project::load_project(conn, pid)?;
                    e.insert((p.name, p.number));
                }
                projects.get(&pid).cloned()
            }
            None => None,
        };
        let base = |service_key: String, service: String| Booking {
            date,
            invoice_id: inv.id,
            invoice_number: snap.number.clone(),
            invoice_kind: inv.kind,
            invoice_status: inv.status,
            customer_id: inv.customer_id,
            customer_name: snap.buyer.display_name(),
            customer_number: snap.buyer.customer_number.clone(),
            project_id: inv.project_id,
            project_name: project.as_ref().map(|p| p.0.clone()),
            project_number: project
                .as_ref()
                .map(|p| p.1.clone())
                .filter(|n| !n.is_empty()),
            service_key,
            service,
            title: String::new(),
            quantity: Decimal::ZERO,
            unit_code: String::new(),
            unit_price: Decimal::ZERO,
            net: Decimal::ZERO,
            tax_rate: Decimal::ZERO,
            tax_category: crate::tax::TaxCategory::S,
            kind: BookingKind::Line,
        };
        let mut bookings = Vec::new();
        for l in &snap.lines {
            if !filter.article_ids.is_empty()
                && !l
                    .article_id
                    .is_some_and(|a| filter.article_ids.contains(&a))
            {
                continue;
            }
            let (key, label) = if installment {
                (INSTALLMENTS.to_string(), INSTALLMENTS_LABEL.to_string())
            } else if let Some(aid) = l.article_id {
                if let std::collections::hash_map::Entry::Vacant(e) = articles.entry(aid) {
                    let title: Option<String> = conn
                        .query_row(
                            "SELECT title FROM articles WHERE id = ?1 AND deleted_at IS NULL",
                            [aid.to_string()],
                            |r| r.get(0),
                        )
                        .optional()?;
                    e.insert(title);
                }
                let name = articles
                    .get(&aid)
                    .cloned()
                    .flatten()
                    .unwrap_or_else(|| l.title.clone());
                (aid.to_string(), name)
            } else {
                (NO_ARTICLE.to_string(), NO_ARTICLE_LABEL.to_string())
            };
            bookings.push(Booking {
                title: l.title.clone(),
                quantity: l.quantity,
                unit_code: l.unit_code.clone(),
                unit_price: l.unit_price,
                net: l.net,
                tax_rate: l.tax_rate,
                tax_category: tax_category(l.tax_rate, snap.buyer.tax_mode, snap.small_business),
                ..base(key, label)
            });
        }
        if filter.article_ids.is_empty() {
            for dd in &snap.deductions {
                for g in &dd.groups {
                    bookings.push(Booking {
                        title: format!("Abschlag {}", dd.number),
                        quantity: Decimal::ONE,
                        unit_code: "C62".into(),
                        unit_price: -g.net,
                        net: -g.net,
                        tax_rate: g.rate,
                        tax_category: g.category,
                        kind: BookingKind::Deduction,
                        ..base(INSTALLMENTS.into(), INSTALLMENTS_LABEL.into())
                    });
                }
            }
        }
        if !bookings.is_empty() {
            out.push(Contribution {
                invoice: inv,
                snapshot: snap,
                bookings,
            });
        }
    }
    out.sort_by(|a, b| {
        a.bookings[0]
            .date
            .cmp(&b.bookings[0].date)
            .then_with(|| a.snapshot.number.cmp(&b.snapshot.number))
    });
    Ok(out)
}

fn sign(inv: &Invoice) -> i64 {
    if inv.kind == InvoiceKind::Cancellation {
        -1
    } else {
        1
    }
}

fn hours(b: &Booking) -> Decimal {
    if b.unit_code == "HUR" && b.kind == BookingKind::Line {
        b.quantity
    } else {
        Decimal::ZERO
    }
}

fn share(net: Decimal, total: Decimal) -> Decimal {
    if total.is_zero() {
        Decimal::ZERO
    } else {
        (net / total * Decimal::ONE_HUNDRED)
            .round_dp_with_strategy(1, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
            .normalize()
    }
}

#[derive(Default)]
struct Acc {
    label: String,
    net: Decimal,
    hours: Decimal,
    invoices: HashSet<(Uuid, i64)>,
}

fn groups(
    contributions: &[Contribution],
    total: Decimal,
    key: impl Fn(&Booking) -> (String, String),
) -> Vec<ReportGroup> {
    let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
    for c in contributions {
        for b in &c.bookings {
            let (k, label) = key(b);
            let a = acc.entry(k).or_default();
            if a.label.is_empty() {
                a.label = label;
            }
            a.net += b.net;
            a.hours += hours(b);
            if b.kind == BookingKind::Line {
                a.invoices.insert((c.invoice.id, sign(&c.invoice)));
            }
        }
    }
    acc.into_iter()
        .map(|(key, a)| ReportGroup {
            key,
            label: a.label,
            net: a.net.normalize(),
            hours: a.hours.normalize(),
            share: share(a.net, total),
            invoices: a.invoices.iter().map(|(_, s)| s).sum(),
        })
        .collect()
}

fn build(filter: &ReportFilter, contributions: Vec<Contribution>) -> Report {
    let net: Decimal = contributions
        .iter()
        .flat_map(|c| &c.bookings)
        .map(|b| b.net)
        .sum();
    let tax = filter.article_ids.is_empty().then(|| {
        contributions
            .iter()
            .map(|c| {
                c.snapshot.totals.tax_total
                    - c.snapshot
                        .deductions
                        .iter()
                        .flat_map(|d| &d.groups)
                        .map(|g| g.tax)
                        .sum::<Decimal>()
            })
            .sum::<Decimal>()
    });
    let totals = ReportTotals {
        net: net.normalize(),
        tax: tax.map(|t| t.normalize()),
        gross: tax.map(|t| (net + t).normalize()),
        hours: contributions
            .iter()
            .flat_map(|c| &c.bookings)
            .map(hours)
            .sum::<Decimal>()
            .normalize(),
        invoices: contributions.iter().map(|c| sign(&c.invoice)).sum(),
    };
    let by_desc = |mut g: Vec<ReportGroup>| {
        g.sort_by(|a, b| b.net.cmp(&a.net).then(a.label.cmp(&b.label)));
        g
    };
    let by_service = by_desc(groups(&contributions, net, |b| {
        (b.service_key.clone(), b.service.clone())
    }));
    let by_customer = by_desc(groups(&contributions, net, |b| {
        (b.customer_id.to_string(), b.customer_name.clone())
    }));
    let by_month = groups(&contributions, net, |b| {
        (
            format!("{}-{:02}", b.date.year(), b.date.month()),
            format!("{} {}", MONTHS[b.date.month0() as usize], b.date.year()),
        )
    });
    let mut bookings: Vec<Booking> = contributions.into_iter().flat_map(|c| c.bookings).collect();
    bookings.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.invoice_number.cmp(&b.invoice_number))
    });
    Report {
        filter: filter.clone(),
        totals,
        by_service,
        by_customer,
        by_month,
        bookings,
    }
}
