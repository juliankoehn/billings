//! Platzhalter für eigene Felder in Dokumenttexten (`{kunde.kostenstelle}`) und für den
//! Ansprechpartner (`{ansprechpartner.name}`).

use crate::error::Result;
use crate::model::custom::{ATTENTION_KEYS, ATTENTION_PREFIX, CustomModel, FieldStatus};
use crate::services::custom_fields::{format_value, load_fields, read_values};
use rusqlite::Connection;
use std::collections::BTreeMap;
use uuid::Uuid;

/// Schlüssel `"<prefix>.<key>"`; `None` = bekanntes Feld ohne Wert.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaceholderValues(pub BTreeMap<String, Option<String>>);

/// Alle Präfixe; der UI-Scanner (`PlaceholderMenu.svelte`) folgt demselben Muster.
pub const PREFIXES: [&str; 6] = [
    "kunde",
    "artikel",
    "projekt",
    "angebot",
    "rechnung",
    ATTENTION_PREFIX,
];

/// Länge des Platzhalters ab `s[0] == '{'`, falls `s` mit einem beginnt; sonst `None`.
/// Muster: `{(kunde|artikel|projekt|angebot|rechnung|ansprechpartner).[a-z][a-z0-9_]{0,39}}`.
fn token_len(s: &str) -> Option<usize> {
    let rest = s.strip_prefix('{')?;
    let prefix = PREFIXES.iter().find(|p| rest.starts_with(**p))?;
    let rest = rest[prefix.len()..].strip_prefix('.')?;
    let b = rest.as_bytes();
    if !b.first()?.is_ascii_lowercase() {
        return None;
    }
    let n = b
        .iter()
        .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == b'_')
        .count();
    if n > 40 || b.get(n) != Some(&b'}') {
        return None;
    }
    Some(1 + prefix.len() + 1 + n + 1)
}

/// Platzhalter einer Zeile samt Byte-Bereich, ohne Klammern.
fn scan(line: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = line[i..].find('{') {
        let start = i + off;
        match token_len(&line[start..]) {
            Some(len) => {
                out.push((start, start + len, &line[start + 1..start + len - 1]));
                i = start + len;
            }
            None => i = start + 1,
        }
    }
    out
}

/// Alle Platzhalter des Texts (ohne Klammern, in Reihenfolge, ohne Duplikate).
pub fn placeholders(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        for (_, _, name) in scan(line) {
            if !out.iter().any(|o| o == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Ersetzt Platzhalter. Zeilen mit leerem Wert entfallen ganz. Unbekannte Platzhalter
/// ergeben `Err` mit deren Namen.
pub fn resolve(text: &str, values: &PlaceholderValues) -> std::result::Result<String, Vec<String>> {
    let unknown: Vec<String> = placeholders(text)
        .into_iter()
        .filter(|p| !values.0.contains_key(p))
        .collect();
    if !unknown.is_empty() {
        return Err(unknown);
    }
    let mut lines: Vec<String> = Vec::new();
    'lines: for line in text.split('\n') {
        let mut out = String::new();
        let mut pos = 0;
        for (start, end, name) in scan(line) {
            out.push_str(&line[pos..start]);
            match values.0.get(name) {
                Some(Some(v)) => out.push_str(v),
                _ => continue 'lines,
            }
            pos = end;
        }
        out.push_str(&line[pos..]);
        lines.push(out);
    }
    Ok(lines.join("\n"))
}

/// Trägt einen Platzhalter ein. Firma und Kontakt dürfen denselben Schlüssel haben (je eigenes
/// Feld); ein Datensatz hat nur Werte im Feld seiner Art, also gewinnt ein vorhandener Wert.
fn put(map: &mut BTreeMap<String, Option<String>>, key: String, text: Option<String>) {
    match text {
        Some(t) => {
            map.insert(key, Some(t));
        }
        None => {
            map.entry(key).or_insert(None);
        }
    }
}

/// Werte aktiver Felder der genannten Modelle. Ohne Datensatz (`None`) sind alle Felder
/// des Modells leer, zum Beispiel wenn kein Projekt gewählt ist.
pub fn placeholder_values(
    conn: &Connection,
    models: &[(CustomModel, Option<Uuid>)],
    currency: &str,
) -> Result<PlaceholderValues> {
    let mut map = BTreeMap::new();
    for (model, record) in models {
        let fields = load_fields(conn, *model)?
            .into_iter()
            .filter(|f| f.status == FieldStatus::Active);
        let values = match record {
            Some(id) => read_values(conn, *model, Some(*id))?
                .remove(id)
                .unwrap_or_default(),
            None => Default::default(),
        };
        for f in fields {
            let text = values
                .get(&f.id.to_string())
                .map(|v| format_value(conn, &f, v, currency))
                .filter(|s| !s.trim().is_empty());
            put(
                &mut map,
                format!("{}.{}", model.placeholder_prefix(), f.key),
                text,
            );
        }
    }
    Ok(PlaceholderValues(map))
}

/// Platzhalter des Ansprechpartners: die festen Schlüssel (`name`, `email`, `telefon`,
/// `position`) und die aktiven Kundenfelder unter `ansprechpartner.`. Ohne Ansprechpartner
/// sind alle bekannt, aber leer (die Zeile entfällt). Feste Schlüssel gehen vor gleichnamigen
/// eigenen Feldern. Position, E-Mail und Telefon gelten für die Empfänger-Firma `recipient`;
/// gehört er ihr nicht mehr an, bleiben sie leer.
pub fn attention_values(
    conn: &Connection,
    recipient: Option<Uuid>,
    attention: Option<Uuid>,
    currency: &str,
) -> Result<PlaceholderValues> {
    let mut map = BTreeMap::new();
    let fields = load_fields(conn, CustomModel::Customer)?
        .into_iter()
        .filter(|f| f.status == FieldStatus::Active);
    let values = match attention {
        Some(id) => read_values(conn, CustomModel::Customer, Some(id))?
            .remove(&id)
            .unwrap_or_default(),
        None => Default::default(),
    };
    for f in fields {
        let text = values
            .get(&f.id.to_string())
            .map(|v| format_value(conn, &f, v, currency))
            .filter(|s| !s.trim().is_empty());
        put(&mut map, format!("{ATTENTION_PREFIX}.{}", f.key), text);
    }
    let person = match attention {
        Some(id) => {
            let person = crate::services::customer::load_customer(conn, id)?;
            Some(match recipient {
                Some(r) => crate::services::contact_company::known_at_company(person, r),
                None => person,
            })
        }
        None => None,
    };
    for key in ATTENTION_KEYS {
        let value = person.as_ref().map(|p| match key {
            "name" => p.display_name(),
            "email" => p.email.clone(),
            "telefon" if p.phone.trim().is_empty() => p.mobile.clone(),
            "telefon" => p.phone.clone(),
            _ => p.position.clone(),
        });
        map.insert(
            format!("{ATTENTION_PREFIX}.{key}"),
            value.filter(|v| !v.trim().is_empty()),
        );
    }
    Ok(PlaceholderValues(map))
}

/// Werte eines Dokuments: eigene Felder der genannten Datensätze und der Ansprechpartner.
pub fn document_values(
    conn: &Connection,
    models: &[(CustomModel, Option<Uuid>)],
    attention: Option<Uuid>,
    currency: &str,
) -> Result<PlaceholderValues> {
    let mut values = placeholder_values(conn, models, currency)?;
    let recipient = models
        .iter()
        .find(|(m, _)| *m == CustomModel::Customer)
        .and_then(|(_, id)| *id);
    values
        .0
        .extend(attention_values(conn, recipient, attention, currency)?.0);
    Ok(values)
}
