//! Abbildung einer vCard (2.1/3.0/4.0, auch Apples Gruppen-Properties) auf `Contact`.

use billings_core::contact::{Contact, ContactRef, LabeledEmail, PostalAddress, normalize_country};
use calcard::vcard::{VCard, VCardEntry, VCardParameterName, VCardProperty, VCardValue};
use calcard::{Entry, Parser};

/// Liest eine vCard. `external_id` ist die `UID`, sonst `fallback_id`.
/// Gruppenkarten, Karten ohne Inhalt und unlesbare Daten ergeben `None`.
pub fn map_vcard(source_id: &str, raw: &str, fallback_id: &str) -> Option<Contact> {
    let Entry::VCard(card) = Parser::new(raw).entry() else {
        return None;
    };
    if is_group(&card) {
        return None;
    }

    let uid = first_text(&card, |p| *p == VCardProperty::Uid).filter(|u| !u.is_empty());
    let (mut family_name, mut given_name) = card
        .entries
        .iter()
        .find(|e| e.name == VCardProperty::N)
        .map(|e| (component(e, 0), component(e, 1)))
        .unwrap_or_default();
    let organization = card
        .entries
        .iter()
        .find(|e| e.name == VCardProperty::Org)
        .map(|e| component(e, 0))
        .unwrap_or_default();
    if family_name.is_empty() && given_name.is_empty() && organization.is_empty() {
        // Nur Anzeigename vorhanden.
        family_name = first_text(&card, |p| *p == VCardProperty::Fn).unwrap_or_default();
        given_name.clear();
    }

    let mut addresses: Vec<PostalAddress> = card
        .entries
        .iter()
        .filter(|e| e.name == VCardProperty::Adr)
        .map(|e| address(&card, e))
        .collect();
    let mut emails: Vec<LabeledEmail> = card
        .entries
        .iter()
        .filter(|e| e.name == VCardProperty::Email)
        .filter_map(|e| {
            let address = component(e, 0);
            (!address.is_empty()).then(|| LabeledEmail {
                label: label(&card, e),
                address,
            })
        })
        .collect();
    // Stabil: „work“ zuerst, Reihenfolge sonst unverändert.
    addresses.sort_by_key(|a| a.label != "work");
    emails.sort_by_key(|e| e.label != "work");

    Some(Contact {
        reference: ContactRef {
            source: source_id.to_string(),
            external_id: uid.unwrap_or_else(|| fallback_id.to_string()),
        },
        given_name,
        family_name,
        organization,
        addresses,
        emails,
    })
}

fn is_group(card: &VCard) -> bool {
    card.entries.iter().any(|e| {
        let kind = match &e.name {
            VCardProperty::Kind => true,
            VCardProperty::Other(n) => n.eq_ignore_ascii_case("X-ADDRESSBOOKSERVER-KIND"),
            _ => false,
        };
        kind && value_text(e, 0).eq_ignore_ascii_case("group")
    })
}

fn value_text(entry: &VCardEntry, index: usize) -> String {
    match entry.values.get(index) {
        Some(VCardValue::Text(t)) => t.trim().to_string(),
        Some(VCardValue::Kind(k)) => format!("{k:?}"),
        Some(VCardValue::Component(c)) => {
            c.first().map(|s| s.trim().to_string()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn component(entry: &VCardEntry, index: usize) -> String {
    value_text(entry, index)
}

fn first_text(card: &VCard, pick: impl Fn(&VCardProperty) -> bool) -> Option<String> {
    card.entries
        .iter()
        .find(|e| pick(&e.name))
        .map(|e| value_text(e, 0))
}

fn address(card: &VCard, entry: &VCardEntry) -> PostalAddress {
    // ADR: Postfach; Zusatz; Straße; Ort; Region; PLZ; Land
    let street = [
        component(entry, 0),
        component(entry, 1),
        component(entry, 2),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    let country_raw = component(entry, 6);
    let mut country = normalize_country(&country_raw);
    if country.is_empty() {
        country = country_raw;
    }
    PostalAddress {
        label: label(card, entry),
        street,
        postal_code: component(entry, 5),
        city: component(entry, 3),
        country,
    }
}

/// Apples `X-ABLabel` derselben Gruppe hat Vorrang, sonst die `TYPE`-Parameter.
fn label(card: &VCard, entry: &VCardEntry) -> String {
    if let Some(group) = &entry.group {
        let custom = card.entries.iter().find(|e| {
            e.group.as_deref() == Some(group.as_str())
                && matches!(&e.name, VCardProperty::Other(n) if n.eq_ignore_ascii_case("X-ABLabel"))
        });
        if let Some(c) = custom {
            let l = normalize_label(&value_text(c, 0));
            if !l.is_empty() {
                return l;
            }
        }
    }
    let types: Vec<String> = entry
        .params
        .iter()
        .filter(|p| p.name == VCardParameterName::Type)
        .flat_map(|p| {
            p.value
                .clone()
                .into_text()
                .split(',')
                .map(|t| t.trim().to_lowercase())
                .collect::<Vec<_>>()
        })
        .collect();
    for wanted in ["work", "home"] {
        if types.iter().any(|t| t == wanted) {
            return wanted.to_string();
        }
    }
    const NOISE: [&str; 10] = [
        "internet", "pref", "other", "x400", "postal", "parcel", "dom", "intl", "voice", "",
    ];
    types
        .into_iter()
        .find(|t| !NOISE.contains(&t.as_str()))
        .unwrap_or_default()
}

/// `_$!<Work>!$_` -> `work`; „Büro“ -> `büro`; „Other“ -> leer.
fn normalize_label(raw: &str) -> String {
    let t = raw
        .trim()
        .trim_start_matches("_$!<")
        .trim_end_matches(">!$_")
        .trim()
        .to_lowercase();
    if t == "other" { String::new() } else { t }
}
