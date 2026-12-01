use billings_core::calc::{LineCalcInput, compute_totals};
use billings_core::error::CoreError;
use billings_core::money::validate_scale;
use billings_core::tax::{TaxCategory, TaxMode};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn line(q: Decimal, p: Decimal, r: Decimal) -> LineCalcInput {
    LineCalcInput {
        quantity: q,
        unit_price: p,
        tax_rate: r,
    }
}

#[test]
fn line_net_rounds_half_up() {
    let t = compute_totals(
        &[
            line(dec!(1.5), dec!(95.00), dec!(19)),
            line(dec!(0.333), dec!(10.0050), dec!(19)),
        ],
        TaxMode::Domestic,
        false,
    );
    assert_eq!(t.line_nets, vec![dec!(142.50), dec!(3.33)]);
}

#[test]
fn tax_rounded_once_per_rate() {
    let t = compute_totals(
        &[
            line(dec!(1), dec!(10.03), dec!(19)),
            line(dec!(1), dec!(10.03), dec!(19)),
        ],
        TaxMode::Domestic,
        false,
    );
    assert_eq!(t.groups.len(), 1);
    let g = &t.groups[0];
    assert_eq!(
        (g.category, g.rate, g.net, g.tax),
        (TaxCategory::S, dec!(19), dec!(20.06), dec!(3.81))
    );
    assert_eq!(t.gross_total, dec!(23.87));
}

#[test]
fn mixed_rates_two_groups() {
    let t = compute_totals(
        &[
            line(dec!(1), dec!(100), dec!(19)),
            line(dec!(1), dec!(50), dec!(7)),
        ],
        TaxMode::Domestic,
        false,
    );
    let got: Vec<_> = t
        .groups
        .iter()
        .map(|g| (g.category, g.rate, g.net, g.tax))
        .collect();
    assert_eq!(
        got,
        vec![
            (TaxCategory::S, dec!(19), dec!(100.00), dec!(19.00)),
            (TaxCategory::S, dec!(7), dec!(50.00), dec!(3.50)),
        ]
    );
    assert_eq!(t.net_total, dec!(150.00));
    assert_eq!(t.tax_total, dec!(22.50));
    assert_eq!(t.gross_total, dec!(172.50));
}

#[test]
fn zero_rate_domestic_is_category_z() {
    let t = compute_totals(
        &[line(dec!(1), dec!(10), dec!(0))],
        TaxMode::Domestic,
        false,
    );
    assert_eq!(t.groups[0].category, TaxCategory::Z);
}

#[test]
fn reverse_charge_zero_tax() {
    let t = compute_totals(
        &[line(dec!(1), dec!(100), dec!(19))],
        TaxMode::EuReverseCharge,
        false,
    );
    let got: Vec<_> = t
        .groups
        .iter()
        .map(|g| (g.category, g.rate, g.net, g.tax))
        .collect();
    assert_eq!(
        got,
        vec![(TaxCategory::AE, dec!(0), dec!(100.00), dec!(0.00))]
    );
    assert_eq!(t.gross_total, dec!(100.00));
}

#[test]
fn third_country_category_o() {
    let t = compute_totals(
        &[line(dec!(2), dec!(50), dec!(19))],
        TaxMode::ThirdCountry,
        false,
    );
    assert_eq!(t.groups[0].category, TaxCategory::O);
    assert_eq!(t.tax_total, dec!(0.00));
    assert_eq!(t.gross_total, dec!(100.00));
}

#[test]
fn small_business_category_e() {
    let t = compute_totals(
        &[
            line(dec!(1), dec!(100), dec!(19)),
            line(dec!(1), dec!(50), dec!(7)),
        ],
        TaxMode::EuReverseCharge,
        true,
    );
    assert_eq!(t.groups.len(), 1);
    assert_eq!(t.groups[0].category, TaxCategory::E);
    assert_eq!(t.gross_total, dec!(150.00));
}

#[test]
fn negative_quantities_round_symmetrically() {
    let t = compute_totals(
        &[
            line(dec!(-1), dec!(10.03), dec!(19)),
            line(dec!(-1), dec!(10.03), dec!(19)),
        ],
        TaxMode::Domestic,
        false,
    );
    assert_eq!(t.tax_total, dec!(-3.81));
    assert_eq!(t.gross_total, dec!(-23.87));
}

#[test]
fn validate_scale_rejects() {
    match validate_scale(dec!(1.2345), 3, "quantity") {
        Err(CoreError::Validation(issues)) => assert_eq!(issues[0].field, "quantity"),
        other => panic!("expected validation error, got {other:?}"),
    }
    assert!(validate_scale(dec!(1.234), 3, "quantity").is_ok());
    assert!(validate_scale(dec!(1.2340), 3, "quantity").is_ok());
}
