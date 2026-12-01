use billings_core::period::{Period, shift_date, shift_period};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn p(a: NaiveDate, b: NaiveDate) -> Period {
    Period { from: a, to: b }
}

#[test]
fn full_month_moves_to_next_full_month() {
    assert_eq!(
        shift_period(p(d(2026, 11, 1), d(2026, 11, 30))),
        p(d(2026, 12, 1), d(2026, 12, 31))
    );
    assert_eq!(
        shift_period(p(d(2026, 2, 1), d(2026, 2, 28))),
        p(d(2026, 3, 1), d(2026, 3, 31))
    );
    assert_eq!(
        shift_period(p(d(2026, 12, 1), d(2026, 12, 31))),
        p(d(2027, 1, 1), d(2027, 1, 31))
    );
}

#[test]
fn partial_period_shifts_each_date() {
    assert_eq!(
        shift_period(p(d(2026, 1, 15), d(2026, 2, 14))),
        p(d(2026, 2, 15), d(2026, 3, 14))
    );
    assert_eq!(
        shift_period(p(d(2026, 1, 31), d(2026, 2, 27))),
        p(d(2026, 2, 28), d(2026, 3, 27))
    );
}

#[test]
fn single_date_clamps_to_month_end() {
    assert_eq!(shift_date(d(2027, 1, 31)), d(2027, 2, 28));
    assert_eq!(shift_date(d(2028, 1, 31)), d(2028, 2, 29));
}
