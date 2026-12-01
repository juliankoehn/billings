use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

pub fn last_day_of_month(d: NaiveDate) -> NaiveDate {
    let first = d.with_day(1).unwrap();
    first
        .checked_add_months(Months::new(1))
        .unwrap()
        .pred_opt()
        .unwrap()
}

pub fn shift_date(d: NaiveDate) -> NaiveDate {
    d.checked_add_months(Months::new(1)).expect("date in range")
}

pub fn shift_period(p: Period) -> Period {
    let full_month = p.from.day() == 1 && p.to == last_day_of_month(p.from);
    if full_month {
        let from = shift_date(p.from);
        Period {
            from,
            to: last_day_of_month(from),
        }
    } else {
        Period {
            from: shift_date(p.from),
            to: shift_date(p.to),
        }
    }
}

pub fn previous_full_month(today: NaiveDate) -> Period {
    let from = today
        .with_day(1)
        .unwrap()
        .checked_sub_months(Months::new(1))
        .unwrap();
    Period {
        from,
        to: last_day_of_month(from),
    }
}
