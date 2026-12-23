mod common;
use billings_core::model::invoice::ServiceTime;
use billings_core::period_text::fill;
use common::{d, line};
use rust_decimal_macros::dec;

const ALL: &str = "{Leistungszeitraum}|{Monat}|{Quartal}|{Jahr}|{letzter Monat}";

#[test]
fn fills_all_variables_from_service_period_and_invoice_date() {
    let period = ServiceTime::Period {
        from: d(2027, 2, 1),
        to: d(2027, 2, 28),
    };
    assert_eq!(
        fill(ALL, &period, d(2027, 1, 15)),
        "01.02.2027 – 28.02.2027|Februar 2027|Q1 2027|2027|1.–31. Dezember 2026"
    );
}

#[test]
fn single_service_date_and_unknown_braces() {
    let date = ServiceTime::Date {
        date: d(2026, 11, 5),
    };
    assert_eq!(
        fill(
            "{Leistungszeitraum} {Quartal} {Nummer} {kunde.x}",
            &date,
            d(2026, 3, 1)
        ),
        "05.11.2026 Q4 2026 {Nummer} {kunde.x}"
    );
}

#[test]
fn issued_invoice_shows_values_and_duplicate_keeps_placeholders() {
    let t = common::issuable_core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap()
        .id;
    let inv = t.core.invoices().create_draft(c, d(2026, 12, 1)).unwrap();
    let mut position = line("Wartung {Monat}", dec!(1), dec!(100), dec!(19));
    position.description = "Zeitraum {Leistungszeitraum}".into();
    let mut input = common::draft_input(&inv, vec![position]);
    input.intro_text = "Abrechnung für {Monat}".into();
    input.closing_text = "{Jahr}".into();
    input.service_time = ServiceTime::Period {
        from: d(2026, 11, 1),
        to: d(2026, 11, 30),
    };
    t.core.invoices().update_draft(inv.id, input).unwrap();
    // Im Entwurf bleiben die Platzhalter stehen.
    assert_eq!(
        t.core.invoices().get(inv.id).unwrap().lines[0].title,
        "Wartung {Monat}"
    );
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let snap = issued.snapshot.unwrap();
    assert_eq!(snap.intro_text, "Abrechnung für November 2026");
    assert_eq!(snap.closing_text, "2026");
    assert_eq!(snap.lines[0].title, "Wartung November 2026");
    assert_eq!(
        snap.lines[0].description,
        "Zeitraum 01.11.2026 – 30.11.2026"
    );
    let copy = t.core.invoices().duplicate(inv.id, d(2027, 1, 2)).unwrap();
    assert_eq!(copy.lines[0].title, "Wartung {Monat}");
    assert_eq!(copy.lines[0].description, "Zeitraum {Leistungszeitraum}");
}
