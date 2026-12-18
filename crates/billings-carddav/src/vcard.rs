//! Abbildung einer vCard (2.1/3.0/4.0, auch Apples Gruppen-Properties) auf `Contact`.

use billings_core::contact::{
    Contact, ContactRef, LabeledEmail, LabeledPhone, PostalAddress, normalize_country,
};
use calcard::vcard::{VCard, VCardEntry, VCardKind, VCardParameterName, VCardProperty, VCardValue};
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
    let (mut family_name, given_name) = card
        .entries
        .iter()
        .find(|e| e.name == VCardProperty::N)
        .map(|e| (value_text(e, 0), value_text(e, 1)))
        .unwrap_or_default();
    let organization = card
        .entries
        .iter()
        .find(|e| e.name == VCardProperty::Org)
        .map(|e| value_text(e, 0))
        .unwrap_or_default();
    if family_name.is_empty() && given_name.is_empty() && organization.is_empty() {
        // Nur Anzeigename vorhanden.
        family_name = first_text(&card, |p| *p == VCardProperty::Fn).unwrap_or_default();
    }
    if family_name.is_empty() && given_name.is_empty() && organization.is_empty() {
        return None;
    }

    // Stabil sortiert: `pref` zuerst, dann `work`, sonst Originalreihenfolge.
    let rank = |e: &VCardEntry, label: &str| (!is_pref(e), label != "work");
    let mut addrs: Vec<_> = card
        .entries
        .iter()
        .filter(|e| e.name == VCardProperty::Adr)
        .map(|e| {
            let a = address(&card, e);
            (rank(e, &a.label), a)
        })
        .collect();
    addrs.sort_by_key(|(r, _)| *r);
    let addresses = addrs.into_iter().map(|(_, a)| a).collect();
    let mut mails: Vec<_> = card
        .entries
        .iter()
        .filter(|e| e.name == VCardProperty::Email)
        .filter_map(|e| {
            let address = value_text(e, 0);
            let label = label(&card, e);
            (!address.is_empty()).then(|| (rank(e, &label), LabeledEmail { label, address }))
        })
        .collect();
    mails.sort_by_key(|(r, _)| *r);
    let emails = mails.into_iter().map(|(_, m)| m).collect();
    let mut tels: Vec<_> = card
        .entries
        .iter()
        .filter(|e| e.name == VCardProperty::Tel)
        .filter_map(|e| {
            let raw = value_text(e, 0);
            // vCard 4 schreibt Nummern oft als URI (`tel:+49…`).
            let number = raw.strip_prefix("tel:").unwrap_or(&raw).trim().to_string();
            let label = label(&card, e);
            (!number.is_empty()).then(|| (rank(e, &label), LabeledPhone { label, number }))
        })
        .collect();
    tels.sort_by_key(|(r, _)| *r);
    let phones = tels.into_iter().map(|(_, p)| p).collect();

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
        phones,
        is_company: is_company(&card),
    })
}

/// Ausdrücklich als Firma gekennzeichnet: Apple `X-ABShowAs:COMPANY` oder vCard 4 `KIND:org`.
/// Karten ohne Namen mit Organisation erkennt der Core selbst (`Contact::is_company`).
fn is_company(card: &VCard) -> bool {
    card.entries.iter().any(|e| match &e.name {
        VCardProperty::Kind => match e.values.first() {
            Some(VCardValue::Kind(k)) => *k == VCardKind::Org,
            _ => value_text(e, 0).eq_ignore_ascii_case("org"),
        },
        VCardProperty::Other(n) => {
            n.eq_ignore_ascii_case("X-ABShowAs") && value_text(e, 0).eq_ignore_ascii_case("company")
        }
        _ => false,
    })
}

fn is_group(card: &VCard) -> bool {
    card.entries.iter().any(|e| match &e.name {
        VCardProperty::Kind => match e.values.first() {
            Some(VCardValue::Kind(k)) => *k == VCardKind::Group,
            _ => value_text(e, 0).eq_ignore_ascii_case("group"),
        },
        VCardProperty::Other(n) => {
            n.eq_ignore_ascii_case("X-ADDRESSBOOKSERVER-KIND")
                && value_text(e, 0).eq_ignore_ascii_case("group")
        }
        _ => false,
    })
}

/// Text einer Komponente; mehrteilige Komponenten (`Max,Moritz`) mit Leerzeichen verbunden.
fn value_text(entry: &VCardEntry, index: usize) -> String {
    value_joined(entry, index, " ")
}

/// Wie [`value_text`], aber mehrteilige Adresszeilen mit „, “ verbunden.
fn value_lines(entry: &VCardEntry, index: usize) -> String {
    value_joined(entry, index, ", ")
}

fn value_joined(entry: &VCardEntry, index: usize, sep: &str) -> String {
    match entry.values.get(index) {
        Some(VCardValue::Text(t)) => t.trim().to_string(),
        Some(VCardValue::Component(c)) => c
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(sep),
        _ => String::new(),
    }
}

fn is_pref(entry: &VCardEntry) -> bool {
    entry.params.iter().any(|p| match p.name {
        VCardParameterName::Pref => true,
        VCardParameterName::Type => p
            .value
            .clone()
            .into_text()
            .split(',')
            .any(|t| t.trim().eq_ignore_ascii_case("pref")),
        _ => false,
    })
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
        value_lines(entry, 0),
        value_lines(entry, 1),
        value_lines(entry, 2),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    let country_raw = value_lines(entry, 6);
    let mut country = normalize_country(&country_raw);
    if country.is_empty() {
        country = country_raw;
    }
    PostalAddress {
        label: label(card, entry),
        street,
        postal_code: value_lines(entry, 5),
        city: value_lines(entry, 3),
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
