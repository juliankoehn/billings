use crate::error::{CoreError, Result};
use rust_decimal::{Decimal, RoundingStrategy};

pub fn round2(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

pub fn validate_scale(value: Decimal, max_scale: u32, field: &str) -> Result<()> {
    if value.normalize().scale() > max_scale {
        return Err(CoreError::invalid(
            field,
            format!("höchstens {max_scale} Nachkommastellen"),
        ));
    }
    Ok(())
}
