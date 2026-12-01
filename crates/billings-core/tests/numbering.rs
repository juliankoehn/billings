use billings_core::numbering::{format_number, validate_pattern};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn formats_year_and_padded_sequence() {
    assert_eq!(
        format_number("{YYYY}-{NNNN}", 43, d(2026, 12, 1)).unwrap(),
        "2026-0043"
    );
}

#[test]
fn formats_literals_short_year_and_month() {
    assert_eq!(
        format_number("RE-{YY}{MM}-{NNN}", 7, d(2027, 1, 5)).unwrap(),
        "RE-2701-007"
    );
}

#[test]
fn does_not_truncate_long_sequence() {
    assert_eq!(format_number("{NN}", 123, d(2026, 1, 1)).unwrap(), "123");
}

#[test]
fn rejects_pattern_without_sequence() {
    assert!(validate_pattern("{YYYY}").is_err());
}

#[test]
fn rejects_pattern_with_two_sequences() {
    assert!(validate_pattern("{YYYY}-{NNNN}-{NN}").is_err());
}

#[test]
fn rejects_unknown_token() {
    assert!(validate_pattern("{FOO}-{NN}").is_err());
}

#[test]
fn rejects_unclosed_brace() {
    assert!(validate_pattern("{YYYY-{NN}").is_err());
}
