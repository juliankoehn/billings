use super::offer::OfferService;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::invoice::{Invoice, InvoiceKind, LineInput};
use crate::model::offer::{BillingMode, InstallmentInput};
use crate::money::round2;
use chrono::NaiveDate;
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
        let n = {
            let conn = self.core.conn();
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM invoices WHERE offer_id = ?1 AND kind = 'installment' AND status != 'cancelled'",
                [id.to_string()],
                |r| r.get(0),
            )?;
            count + 1
        };
        let number = offer.number.clone().unwrap_or_default();
        let label = if input.label.trim().is_empty() {
            "Abschlag".to_string()
        } else {
            input.label.trim().to_string()
        };
        let title = format!(
            "{label} {n} gemäß Angebot {number} ({} %)",
            de_percent(percent)
        );
        let top = groups.keys().next_back().copied();
        let mut rest = net;
        let mut shares: Vec<(Decimal, Decimal)> = Vec::new();
        for (rate, group_net) in &groups {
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
        if let Some(rate) = top {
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
}
