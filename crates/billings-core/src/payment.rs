use crate::model::settings::{PaymentKind, PaymentMethod};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub fn compact_iban(iban: &str) -> String {
    iban.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase()
}

/// IBAN in Vierergruppen, wie sie auf Rechnungen und in Formularen steht.
pub fn format_iban(iban: &str) -> String {
    let compact = compact_iban(iban);
    let chars: Vec<char> = compact.chars().collect();
    chars
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum IbanState {
    Empty,
    Incomplete,
    Valid,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IbanCheck {
    pub state: IbanState,
    pub formatted: String,
    pub compact: String,
    pub country: Option<String>,
    pub message: Option<String>,
}

/// (Ländercode, Name, Länge, BBAN nur Ziffern)
const IBAN_COUNTRIES: &[(&str, &str, usize, bool)] = &[
    ("AD", "Andorra", 24, false),
    ("AE", "den Vereinigten Arabischen Emiraten", 23, true),
    ("AT", "Österreich", 20, true),
    ("BE", "Belgien", 16, true),
    ("BG", "Bulgarien", 22, false),
    ("CH", "der Schweiz", 21, false),
    ("CY", "Zypern", 28, false),
    ("CZ", "Tschechien", 24, true),
    ("DE", "Deutschland", 22, true),
    ("DK", "Dänemark", 18, true),
    ("EE", "Estland", 20, true),
    ("ES", "Spanien", 24, true),
    ("FI", "Finnland", 18, true),
    ("FO", "den Färöern", 18, true),
    ("FR", "Frankreich", 27, false),
    ("GB", "dem Vereinigten Königreich", 22, false),
    ("GI", "Gibraltar", 23, false),
    ("GL", "Grönland", 18, true),
    ("GR", "Griechenland", 27, false),
    ("HR", "Kroatien", 21, true),
    ("HU", "Ungarn", 28, true),
    ("IE", "Irland", 22, false),
    ("IL", "Israel", 23, true),
    ("IS", "Island", 26, true),
    ("IT", "Italien", 27, false),
    ("LI", "Liechtenstein", 21, false),
    ("LT", "Litauen", 20, true),
    ("LU", "Luxemburg", 20, false),
    ("LV", "Lettland", 21, false),
    ("MC", "Monaco", 27, false),
    ("MT", "Malta", 31, false),
    ("NL", "den Niederlanden", 18, false),
    ("NO", "Norwegen", 15, true),
    ("PL", "Polen", 28, true),
    ("PT", "Portugal", 25, true),
    ("RO", "Rumänien", 24, false),
    ("SE", "Schweden", 24, true),
    ("SI", "Slowenien", 19, true),
    ("SK", "der Slowakei", 24, true),
    ("SM", "San Marino", 27, false),
    ("TR", "der Türkei", 26, false),
    ("UA", "der Ukraine", 29, false),
    ("VA", "dem Vatikanstaat", 22, true),
];

fn country_display(name: &str) -> String {
    for prefix in ["den ", "dem ", "der "] {
        if let Some(rest) = name.strip_prefix(prefix) {
            let mut c = rest.chars();
            return c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
        }
    }
    name.to_string()
}

fn mod97(iban: &str) -> u32 {
    let rearranged = format!("{}{}", &iban[4..], &iban[..4]);
    let mut rem: u32 = 0;
    for c in rearranged.chars() {
        let v = c.to_digit(36).unwrap_or(0);
        for d in v.to_string().chars() {
            rem = (rem * 10 + d.to_digit(10).unwrap_or(0)) % 97;
        }
    }
    rem
}

/// Prüft eine IBAN während der Eingabe: Länderformat, Länge, Prüfsumme (ISO 13616).
pub fn check_iban(input: &str) -> IbanCheck {
    let compact = compact_iban(input);
    let formatted = format_iban(input);
    let result = |state, country: Option<&str>, message: Option<String>| IbanCheck {
        state,
        formatted: formatted.clone(),
        compact: compact.clone(),
        country: country.map(country_display),
        message,
    };
    if compact.is_empty() {
        return result(IbanState::Empty, None, None);
    }
    if !compact.chars().all(|c| c.is_ascii_alphanumeric()) {
        return result(
            IbanState::Invalid,
            None,
            Some("Nur Buchstaben und Ziffern erlaubt".into()),
        );
    }
    let head: Vec<char> = compact.chars().take(4).collect();
    if head.iter().take(2).any(|c| !c.is_ascii_alphabetic()) {
        return result(
            IbanState::Invalid,
            None,
            Some("Beginnt mit dem Ländercode, z. B. DE".into()),
        );
    }
    if head.len() < 2 {
        return result(IbanState::Incomplete, None, None);
    }
    let code = &compact[..2];
    let Some(&(_, name, len, numeric)) = IBAN_COUNTRIES.iter().find(|(c, ..)| *c == code) else {
        return result(
            IbanState::Invalid,
            None,
            Some(format!("Unbekannter Ländercode {code}")),
        );
    };
    if head.iter().skip(2).any(|c| !c.is_ascii_digit()) {
        return result(
            IbanState::Invalid,
            Some(name),
            Some("Nach dem Ländercode folgen zwei Prüfziffern".into()),
        );
    }
    if numeric && compact.chars().skip(4).any(|c| !c.is_ascii_digit()) {
        return result(
            IbanState::Invalid,
            Some(name),
            Some(format!(
                "Eine IBAN aus {name} enthält nach dem Ländercode nur Ziffern"
            )),
        );
    }
    if compact.len() > len {
        return result(
            IbanState::Invalid,
            Some(name),
            Some(format!("Eine IBAN aus {name} hat {len} Stellen")),
        );
    }
    if compact.len() < len {
        let missing = len - compact.len();
        let unit = if missing == 1 { "Stelle" } else { "Stellen" };
        return result(
            IbanState::Incomplete,
            Some(name),
            Some(format!("Noch {missing} {unit}")),
        );
    }
    if mod97(&compact) != 1 {
        return result(
            IbanState::Invalid,
            Some(name),
            Some("Prüfsumme stimmt nicht – vermutlich ein Tippfehler".into()),
        );
    }
    result(IbanState::Valid, Some(name), None)
}

pub fn validate_iban(iban: &str) -> bool {
    check_iban(iban).state == IbanState::Valid
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

pub fn epc_payload(method: &PaymentMethod, amount: Decimal, remittance: &str) -> Option<String> {
    if method.kind != PaymentKind::Bank
        || amount <= Decimal::ZERO
        || amount > Decimal::new(99_999_999_999, 2)
    {
        return None;
    }
    Some(format!(
        "BCD\n002\n1\nSCT\n{}\n{}\n{}\nEUR{:.2}\n\n\n{}",
        method.bic.trim().to_uppercase(),
        truncate(method.account_holder.trim(), 70),
        compact_iban(&method.iban),
        crate::money::round2(amount),
        truncate(remittance, 140)
    ))
}

pub fn paypal_link(method: &PaymentMethod, amount: Decimal) -> String {
    let name = method
        .paypal_me
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("paypal.me/");
    format!(
        "https://paypal.me/{}/{:.2}EUR",
        name,
        crate::money::round2(amount)
    )
}

pub fn qr_svg(payload: &str) -> Option<String> {
    use qrcode::render::svg;
    let code =
        qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M).ok()?;
    Some(
        code.render::<svg::Color>()
            .quiet_zone(false)
            .min_dimensions(240, 240)
            .build(),
    )
}
