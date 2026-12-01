use crate::model::settings::{PaymentKind, PaymentMethod};
use rust_decimal::Decimal;

pub fn compact_iban(iban: &str) -> String {
    iban.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

pub fn validate_iban(iban: &str) -> bool {
    let iban = compact_iban(iban);
    if iban.len() < 15 || iban.len() > 34 || !iban.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let rearranged = format!("{}{}", &iban[4..], &iban[..4]);
    let mut rem: u32 = 0;
    for c in rearranged.chars() {
        let v = c.to_digit(36).unwrap();
        for d in v.to_string().chars() {
            rem = (rem * 10 + d.to_digit(10).unwrap()) % 97;
        }
    }
    rem == 1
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
