use super::*;

/// Konformitätstest für jeden Adapter. `known` ist ein Kontakt, der in der Quelle existiert.
/// Panict bei einem Verstoß gegen die Regeln von [`ContactSource`].
pub fn assert_contact_source_contract(source: &dyn ContactSource, known: &Contact) {
    assert_ne!(
        source.availability(),
        Availability::Unsupported,
        "Quelle meldet Unsupported"
    );
    let id = &known.reference.external_id;
    assert_eq!(
        source.get(id).unwrap().as_ref(),
        Some(known),
        "get(bekannt) muss den Kontakt liefern"
    );
    assert!(
        source.get("does-not-exist-☃").unwrap().is_none(),
        "get(unbekannt) muss None liefern"
    );
    let needle = if known.organization.trim().is_empty() {
        known.family_name.clone()
    } else {
        known.organization.clone()
    };
    let hits = source.search(&needle, 5).unwrap();
    assert!(
        hits.iter().any(|h| &h.reference == &known.reference),
        "search muss den bekannten Kontakt finden"
    );
    assert!(
        source.search("", 3).unwrap().len() <= 3,
        "search muss limit beachten"
    );
}
