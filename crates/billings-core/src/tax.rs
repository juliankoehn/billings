use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaxMode {
    #[default]
    Domestic,
    EuReverseCharge,
    ThirdCountry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum TaxCategory {
    S,
    Z,
    AE,
    O,
    E,
}

pub fn tax_category(rate: Decimal, mode: TaxMode, small_business: bool) -> TaxCategory {
    if small_business {
        return TaxCategory::E;
    }
    match mode {
        TaxMode::EuReverseCharge => TaxCategory::AE,
        TaxMode::ThirdCountry => TaxCategory::O,
        TaxMode::Domestic if rate > Decimal::ZERO => TaxCategory::S,
        TaxMode::Domestic => TaxCategory::Z,
    }
}

pub fn effective_rate(rate: Decimal, mode: TaxMode, small_business: bool) -> Decimal {
    if mode == TaxMode::Domestic && !small_business {
        rate
    } else {
        Decimal::ZERO
    }
}
