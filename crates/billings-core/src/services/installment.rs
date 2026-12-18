use super::offer::OfferService;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::invoice::{Invoice, InvoiceKind, LineInput};
use crate::model::offer::{BillingMode, InstallmentInput};
use crate::money::round2;
use chrono::NaiveDate;
use rusqlite::Connection;
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use uuid::Uuid;

/// Prozent im deutschen Format ohne überflüssige Nachkommastellen („33,3“).
fn de_percent(p: Decimal) -> String {
    p.normalize().to_string().replace('.', ",")
}

impl OfferService<'_> {
    /// Abschlagsrechnung: je Steuersatz der beauftragten Positionen eine Position, anteilig
    /// nach deren Netto; der Rundungsrest geht auf den höchsten Satz.
    pub fn create_installment(
        &self,
        id: Uuid,
        input: InstallmentInput,
        today: NaiveDate,
    ) -> Result<Invoice> {
        let offer = self.accepted(id)?;
        match live_final_status(&self.core.conn(), id)?.as_deref() {
            None => {}
            Some("draft") => {
                return Err(CoreError::invalid(
                    "status",
                    "Erst den Entwurf der Schlussrechnung löschen",
                ));
            }
            Some(_) => {
                return Err(CoreError::invalid(
                    "status",
                    "Zu diesem Angebot gibt es bereits eine Schlussrechnung",
                ));
            }
        }
        let mut groups: BTreeMap<Decimal, Decimal> = BTreeMap::new();
        for l in offer.lines.iter().filter(|l| l.counts(true)) {
            *groups.entry(l.tax_rate.normalize()).or_default() += l.net;
        }
        let base: Decimal = groups.values().sum();
        let (net, percent) = match (input.percent, input.net) {
            (Some(p), None) => {
                if p <= Decimal::ZERO || p > Decimal::ONE_HUNDRED {
                    return Err(CoreError::invalid("percent", "Zwischen 0 und 100 %"));
                }
                (round2(base * p / Decimal::ONE_HUNDRED), p)
            }
            (None, Some(n)) => {
                if n <= Decimal::ZERO {
                    return Err(CoreError::invalid("net", "Betrag muss größer als 0 sein"));
                }
                if base.is_zero() {
                    return Err(CoreError::invalid(
                        "net",
                        "Das Angebot hat keinen Nettobetrag",
                    ));
                }
                (round2(n), round2(n / base * Decimal::ONE_HUNDRED))
            }
            _ => {
                return Err(CoreError::Validation(vec![ValidationIssue::new(
                    "percent",
                    "Prozent oder Betrag angeben",
                )]));
            }
        };
        // Bisherige Abschläge je Steuersatz; der Abschlag, der 100 % erreicht, nimmt genau den Rest,
        // damit Abschläge und Schlussrechnung ohne Cent-Differenz aufgehen.
        let previous: Vec<Invoice> = {
            let conn = self.core.conn();
            let ids: Vec<String> = conn
                .prepare(
                    "SELECT id FROM invoices WHERE offer_id = ?1 AND kind = 'installment' AND status != 'cancelled'",
                )?
                .query_map([id.to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            ids.iter()
                .map(|i| super::invoice::load_invoice(&conn, crate::model::parse_uuid(i)?))
                .collect::<Result<_>>()?
        };
        let n = previous.len() + 1;
        let mut billed_by_rate: BTreeMap<Decimal, Decimal> = BTreeMap::new();
        for inv in &previous {
            for l in &inv.lines {
                *billed_by_rate.entry(l.tax_rate.normalize()).or_default() += l.net;
            }
        }
        let billed: Decimal = billed_by_rate.values().sum();
        let tolerance = Decimal::new(n as i64, 2);
        let closing = input.percent.is_some() && (billed + net - base).abs() <= tolerance;
        if !closing && billed + net > base {
            let field = if input.percent.is_some() {
                "percent"
            } else {
                "net"
            };
            return Err(CoreError::invalid(
                field,
                format!(
                    "Übersteigt den offenen Betrag von {} €",
                    crate::pdf::document::fmt_money(base - billed)
                ),
            ));
        }
        let number = offer.number.clone().unwrap_or_default();
        let label = input.label.trim();
        let title = if label.is_empty() || label == "Abschlag" {
            format!(
                "Abschlag {n} gemäß Angebot {number} ({} %)",
                de_percent(percent)
            )
        } else {
            format!(
                "Abschlag {n} – {label} gemäß Angebot {number} ({} %)",
                de_percent(percent)
            )
        };
        let top = groups.keys().next_back().copied();
        let mut rest = net;
        let mut shares: Vec<(Decimal, Decimal)> = Vec::new();
        if closing {
            rest = Decimal::ZERO;
            for (rate, group_net) in &groups {
                let open = *group_net - billed_by_rate.get(rate).copied().unwrap_or_default();
                shares.push((*rate, open));
            }
        }
        for (rate, group_net) in groups.iter().filter(|_| !closing) {
            if Some(*rate) == top {
                continue;
            }
            let share = if base.is_zero() {
                Decimal::ZERO
            } else {
                round2(net * group_net / base)
            };
            rest -= share;
            shares.push((*rate, share));
        }
        if let Some(rate) = top.filter(|_| !closing) {
            shares.push((rate, rest));
        }
        shares.sort_by_key(|s| std::cmp::Reverse(s.0));
        let lines: Vec<LineInput> = shares
            .into_iter()
            .map(|(rate, amount)| LineInput {
                article_id: None,
                title: title.clone(),
                description: String::new(),
                quantity: Decimal::ONE,
                unit_code: "C62".into(),
                unit_price: amount,
                tax_rate: rate,
                time_entry_ids: Vec::new(),
                offer_line_id: None,
                quantity_locked: false,
            })
            .collect();
        let intro = format!(
            "Abschlag zu Angebot {number}; die Endabrechnung erfolgt mit der Schlussrechnung."
        );
        self.draft_from_offer(
            &offer,
            InvoiceKind::Installment,
            lines,
            BillingMode::Installments,
            today,
            |draft| {
                draft.intro_text = intro;
                draft.service_time = input.service_time;
            },
        )
    }

    /// Schlussrechnung: alle beauftragten Positionen; bezahlte Abschläge werden abgezogen.
    pub fn create_final_invoice(&self, id: Uuid, today: NaiveDate) -> Result<Invoice> {
        let offer = self.accepted(id)?;
        {
            let conn = self.core.conn();
            let kinds: Vec<String> = conn
                .prepare("SELECT kind FROM invoices WHERE offer_id = ?1 AND status != 'cancelled'")?
                .query_map([id.to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if kinds.iter().any(|k| k == "final") {
                return Err(CoreError::invalid(
                    "status",
                    "Zu diesem Angebot gibt es bereits eine Schlussrechnung",
                ));
            }
            if !kinds.iter().any(|k| k == "installment") {
                return Err(CoreError::invalid(
                    "status",
                    "Ohne Abschläge bitte „Rechnung erstellen“ verwenden",
                ));
            }
            check_installments_settled(&conn, id)?;
        }
        let lines = offer
            .lines
            .iter()
            .filter(|l| l.counts(true))
            .map(|l| LineInput {
                article_id: l.article_id,
                title: l.title.clone(),
                description: l.description.clone(),
                quantity: l.quantity,
                unit_code: l.unit_code.clone(),
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                time_entry_ids: Vec::new(),
                offer_line_id: Some(l.id),
                quantity_locked: false,
            })
            .collect();
        self.draft_from_offer(
            &offer,
            InvoiceKind::Final,
            lines,
            BillingMode::Installments,
            today,
            |_| {},
        )
    }
}

/// Die Schlussrechnung setzt voraus, dass kein Abschlag mehr Entwurf oder offen ist.
pub(crate) fn check_installments_settled(conn: &Connection, offer_id: Uuid) -> Result<()> {
    let rows: Vec<(String, Option<String>)> = conn
        .prepare(
            "SELECT status, number FROM invoices WHERE offer_id = ?1 AND kind = 'installment'
             AND status IN ('draft', 'issued') ORDER BY invoice_date, number",
        )?
        .query_map([offer_id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if rows.iter().any(|(s, _)| s == "draft") {
        return Err(CoreError::invalid(
            "status",
            "Abschlag im Entwurf – erst stellen oder löschen",
        ));
    }
    let open: Vec<String> = rows.into_iter().filter_map(|(_, n)| n).collect();
    match open.len() {
        0 => Ok(()),
        1 => Err(CoreError::invalid(
            "status",
            format!(
                "Abschlag {} ist noch offen – als bezahlt markieren oder stornieren",
                open[0]
            ),
        )),
        _ => Err(CoreError::invalid(
            "status",
            format!(
                "Abschläge {} sind noch offen – als bezahlt markieren oder stornieren",
                open.join(", ")
            ),
        )),
    }
}

/// Storno eines Abschlags ist gesperrt, solange eine nicht stornierte Schlussrechnung existiert.
pub(crate) fn check_installment_cancellable(conn: &Connection, inv: &Invoice) -> Result<()> {
    let (InvoiceKind::Installment, Some(oid)) = (inv.kind, inv.offer_id) else {
        return Ok(());
    };
    match live_final_status(conn, oid)?.as_deref() {
        None => Ok(()),
        Some("draft") => Err(CoreError::invalid(
            "status",
            "Erst den Entwurf der Schlussrechnung löschen",
        )),
        Some(_) => Err(CoreError::invalid(
            "status",
            "Erst die Schlussrechnung stornieren",
        )),
    }
}

/// Status der nicht stornierten Schlussrechnung eines Angebots; gestellte gehen Entwürfen vor.
fn live_final_status(conn: &Connection, offer_id: Uuid) -> Result<Option<String>> {
    let statuses: Vec<String> = conn
        .prepare(
            "SELECT status FROM invoices WHERE offer_id = ?1 AND kind = 'final' AND status != 'cancelled'",
        )?
        .query_map([offer_id.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(statuses
        .iter()
        .find(|s| *s != "draft")
        .or(statuses.first())
        .cloned())
}

/// Vor dem Stellen: keine zweite gestellte Schlussrechnung und alle Abschläge erledigt.
pub(crate) fn check_final_issuable(conn: &Connection, inv: &Invoice) -> Result<()> {
    let (InvoiceKind::Final, Some(oid)) = (inv.kind, inv.offer_id) else {
        return Ok(());
    };
    let issued: i64 = conn.query_row(
        "SELECT COUNT(*) FROM invoices WHERE offer_id = ?1 AND kind = 'final' AND status IN ('issued', 'paid') AND id != ?2",
        [oid.to_string(), inv.id.to_string()],
        |r| r.get(0),
    )?;
    if issued > 0 {
        return Err(CoreError::invalid(
            "status",
            "Zu diesem Angebot gibt es bereits eine Schlussrechnung",
        ));
    }
    check_installments_settled(conn, oid)
}

/// Ein abgezogener Abschlag darf nicht wieder als unbezahlt gelten.
pub(crate) fn check_not_deducted(conn: &Connection, inv: &Invoice) -> Result<()> {
    let (InvoiceKind::Installment, Some(oid)) = (inv.kind, inv.offer_id) else {
        return Ok(());
    };
    let finals: Vec<String> = conn
        .prepare(
            "SELECT id FROM invoices WHERE offer_id = ?1 AND kind = 'final' AND status IN ('issued', 'paid')",
        )?
        .query_map([oid.to_string()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in finals {
        let fin = super::invoice::load_invoice(conn, crate::model::parse_uuid(&id)?)?;
        if fin.deductions.iter().any(|d| d.invoice_id == inv.id) {
            return Err(CoreError::invalid(
                "status",
                format!(
                    "Abschlag ist in Schlussrechnung {} abgezogen",
                    fin.number.unwrap_or_default()
                ),
            ));
        }
    }
    Ok(())
}
