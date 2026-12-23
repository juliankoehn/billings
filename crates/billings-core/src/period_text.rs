//! Zeitraum-Variablen in Rechnungstexten (`{Monat}` …). Sie haben kein Präfix und kommen
//! sich daher mit den eigenen Feldern (`{kunde.x}`) nicht in die Quere.

use crate::model::invoice::ServiceTime;
use crate::period::last_day_of_month;
use chrono::{Datelike, Months, NaiveDate};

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

fn date(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

fn month_year(d: NaiveDate) -> String {
    format!("{} {}", MONTHS[d.month0() as usize], d.year())
}

/// Voller Monat vor `d`, z. B. „1.–31. Dezember 2025“.
fn previous_month(d: NaiveDate) -> String {
    let from = d
        .with_day(1)
        .and_then(|first| first.checked_sub_months(Months::new(1)))
        .unwrap_or(d);
    format!("1.–{}. {}", last_day_of_month(from).day(), month_year(from))
}

/// Ersetzt die Variablen; alles andere bleibt stehen. `{letzter Monat}` bezieht sich auf das
/// Rechnungsdatum, die übrigen auf den Beginn der Leistung.
pub fn fill(text: &str, service: &ServiceTime, invoice_date: NaiveDate) -> String {
    if !text.contains('{') {
        return text.to_string();
    }
    let (start, range) = match service {
        ServiceTime::Period { from, to } => (*from, format!("{} – {}", date(*from), date(*to))),
        ServiceTime::Date { date: day } => (*day, date(*day)),
    };
    text.replace("{Leistungszeitraum}", &range)
        .replace("{Monat}", &month_year(start))
        .replace(
            "{Quartal}",
            &format!("Q{} {}", start.month0() / 3 + 1, start.year()),
        )
        .replace("{Jahr}", &start.year().to_string())
        .replace("{letzter Monat}", &previous_month(invoice_date))
}
