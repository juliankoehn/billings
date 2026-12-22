//! Platzhalter der Mailvorlage: `{Name}` wird durch den Wert ersetzt, Unbekanntes bleibt stehen.

/// Ersetzt `{Name}` je Eintrag in `vars`. Einmal ersetzte Werte werden nicht erneut ausgewertet.
pub fn render(template: &str, vars: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let replaced = tail.find('}').and_then(|end| {
            let name = &tail[1..end];
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (v, end + 1))
        });
        match replaced {
            Some((value, len)) => {
                out.push_str(value);
                rest = &tail[len..];
            }
            None => {
                out.push('{');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Die im UI angebotenen Platzhalter.
pub const PLACEHOLDERS: &[&str] = &["Nummer", "Kunde", "Betrag", "Datum", "Faellig", "Firma"];
