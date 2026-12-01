use crate::money::round2;
use crate::tax::{TaxCategory, TaxMode, effective_rate, tax_category};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy)]
pub struct LineCalcInput {
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaxGroup {
    pub category: TaxCategory,
    #[ts(type = "string")]
    pub rate: Decimal,
    #[ts(type = "string")]
    pub net: Decimal,
    #[ts(type = "string")]
    pub tax: Decimal,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Totals {
    #[ts(type = "string[]")]
    pub line_nets: Vec<Decimal>,
    pub groups: Vec<TaxGroup>,
    #[ts(type = "string")]
    pub net_total: Decimal,
    #[ts(type = "string")]
    pub tax_total: Decimal,
    #[ts(type = "string")]
    pub gross_total: Decimal,
}

pub fn compute_totals(lines: &[LineCalcInput], mode: TaxMode, small_business: bool) -> Totals {
    let line_nets: Vec<Decimal> = lines
        .iter()
        .map(|l| round2(l.quantity * l.unit_price))
        .collect();

    let mut groups: Vec<TaxGroup> = Vec::new();
    for (l, net) in lines.iter().zip(&line_nets) {
        let rate = effective_rate(l.tax_rate, mode, small_business);
        let category = tax_category(l.tax_rate, mode, small_business);
        match groups
            .iter_mut()
            .find(|g| g.category == category && g.rate == rate)
        {
            Some(g) => g.net += *net,
            None => groups.push(TaxGroup {
                category,
                rate,
                net: *net,
                tax: Decimal::ZERO,
            }),
        }
    }
    for g in &mut groups {
        g.net = round2(g.net);
        g.tax = round2(g.net * g.rate / Decimal::ONE_HUNDRED);
    }
    groups.sort_by(|a, b| b.rate.cmp(&a.rate).then(a.category.cmp(&b.category)));

    let net_total = round2(groups.iter().map(|g| g.net).sum());
    let tax_total = round2(groups.iter().map(|g| g.tax).sum());
    Totals {
        line_nets,
        groups,
        net_total,
        tax_total,
        gross_total: net_total + tax_total,
    }
}
