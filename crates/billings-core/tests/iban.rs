use billings_core::payment::{IbanState, check_iban, format_iban};

#[test]
fn formats_in_groups_of_four_and_uppercases() {
    assert_eq!(
        format_iban("de02120300000000202051"),
        "DE02 1203 0000 0000 2020 51"
    );
    assert_eq!(format_iban(" DE02 1203-0000 "), "DE02 1203 0000");
}

#[test]
fn empty_input_is_empty() {
    let c = check_iban("   ");
    assert_eq!(c.state, IbanState::Empty);
    assert_eq!(c.message, None);
}

#[test]
fn valid_german_iban() {
    let c = check_iban("de02 1203 0000 0000 2020 51");
    assert_eq!(c.state, IbanState::Valid);
    assert_eq!(c.formatted, "DE02 1203 0000 0000 2020 51");
    assert_eq!(c.compact, "DE02120300000000202051");
    assert_eq!(c.country.as_deref(), Some("Deutschland"));
}

#[test]
fn valid_foreign_ibans() {
    for iban in [
        "AT611904300234573201",
        "CH9300762011623852957",
        "GB29NWBK60161331926819",
        "NL91ABNA0417164300",
    ] {
        assert_eq!(check_iban(iban).state, IbanState::Valid, "{iban}");
    }
}

#[test]
fn too_short_is_incomplete_with_remaining_count() {
    let c = check_iban("DE02 1203 0000 0000 20");
    assert_eq!(c.state, IbanState::Incomplete);
    assert_eq!(c.message.as_deref(), Some("Noch 4 Stellen"));
}

#[test]
fn single_letter_is_incomplete() {
    assert_eq!(check_iban("D").state, IbanState::Incomplete);
}

#[test]
fn checksum_mismatch_is_invalid() {
    let c = check_iban("DE02 1203 0000 0000 2020 52");
    assert_eq!(c.state, IbanState::Invalid);
    assert_eq!(
        c.message.as_deref(),
        Some("Prüfsumme stimmt nicht – vermutlich ein Tippfehler")
    );
}

#[test]
fn too_long_is_invalid() {
    let c = check_iban("DE02 1203 0000 0000 2020 511");
    assert_eq!(c.state, IbanState::Invalid);
    assert_eq!(
        c.message.as_deref(),
        Some("Eine IBAN aus Deutschland hat 22 Stellen")
    );
}

#[test]
fn must_start_with_country_code() {
    let c = check_iban("1202");
    assert_eq!(c.state, IbanState::Invalid);
    assert_eq!(
        c.message.as_deref(),
        Some("Beginnt mit dem Ländercode, z. B. DE")
    );
}

#[test]
fn unknown_country_is_invalid() {
    let c = check_iban("XX02 1203");
    assert_eq!(c.state, IbanState::Invalid);
    assert_eq!(c.message.as_deref(), Some("Unbekannter Ländercode XX"));
}

#[test]
fn rejects_special_characters() {
    let c = check_iban("DE02 1203 €");
    assert_eq!(c.state, IbanState::Invalid);
    assert_eq!(
        c.message.as_deref(),
        Some("Nur Buchstaben und Ziffern erlaubt")
    );
}

#[test]
fn german_bban_must_be_numeric() {
    let c = check_iban("DE02 1203 0000 0000 2020 5A");
    assert_eq!(c.state, IbanState::Invalid);
}
