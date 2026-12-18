//! Feste Felder der Modelle: Anzeige in den Einstellungen und Pflichtregeln der Validierung.
//!
//! Die Tabellen sind die einzige Quelle für beides. `Need::Required` prüfen die Services beim
//! Speichern über [`missing`]; die UI zeigt dasselbe Kennzeichen. Bedingte Pflichten (etwa die
//! Anschrift erst beim Versand) prüfen eigene Regeln, hier stehen sie nur als Hinweis.

use super::custom_fields::CustomFieldService;
use crate::error::ValidationIssue;
use crate::model::custom::{CustomModel, FieldType, SystemField};
use std::collections::BTreeMap;

use FieldType::{Amount, Boolean, Date, Email, LongText, Number, Phone, Select, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Optional,
    /// Speichern scheitert, solange das Feld leer ist; mit dieser Meldung.
    Required(&'static str),
    /// Nur unter einer Bedingung Pflicht, die eine eigene Regel prüft; der Text nennt sie.
    When(&'static str),
}

use Need::{Optional, Required, When};

type Spec = (&'static str, &'static str, Option<FieldType>, Need);

const SHIPPING: Need = When("Pflicht beim Versand");
const XRECHNUNG: Need = When("Pflicht bei XRechnung");
const ISSUING: Need = When("Pflicht beim Stellen");
const RECIPIENT: Spec = ("customerId", "Empfänger", None, Required("Empfänger fehlt"));

const ADDRESS: [Spec; 4] = [
    ("street", "Straße", Some(Text), SHIPPING),
    ("postalCode", "PLZ", Some(Text), SHIPPING),
    ("city", "Ort", Some(Text), SHIPPING),
    ("country", "Land", Some(Select), SHIPPING),
];

const BILLING: [Spec; 5] = [
    (
        "vatId",
        "USt-IdNr.",
        Some(Text),
        When("Pflicht bei Reverse Charge"),
    ),
    ("leitwegId", "Leitweg-ID", Some(Text), Optional),
    ("taxMode", "Steuermodus", Some(Select), Optional),
    ("paymentDays", "Zahlungsziel", Some(Number), Optional),
    (
        "eInvoiceFormat",
        "E-Rechnungsformat",
        Some(Select),
        Optional,
    ),
];

const STATUS: Spec = ("status", "Status", Some(Select), Optional);

const NAME_OR: Need = When("Vor- oder Nachname ist Pflicht");

fn company() -> Vec<Spec> {
    let mut v = vec![
        (
            "companyName",
            "Name",
            Some(Text),
            Required("Firmenname fehlt"),
        ),
        ("customerNumber", "Kundennummer", Some(Text), Optional),
    ];
    v.extend(ADDRESS);
    v.extend([
        ("email", "E-Mail", Some(Email), XRECHNUNG),
        ("phone", "Telefon", Some(Phone), Optional),
    ]);
    v.extend(BILLING);
    v.push(STATUS);
    v
}

fn person() -> Vec<Spec> {
    let mut v = vec![
        ("firstName", "Vorname", Some(Text), NAME_OR),
        ("lastName", "Nachname", Some(Text), NAME_OR),
        ("companyId", "Firma", None, Optional),
        ("position", "Position", Some(Text), Optional),
        ("customerNumber", "Kundennummer", Some(Text), Optional),
        ("email", "E-Mail", Some(Email), XRECHNUNG),
        ("phone", "Telefon", Some(Phone), Optional),
        ("mobile", "Mobil", Some(Phone), Optional),
    ];
    v.extend(ADDRESS);
    // Privatpersonen haben keine USt-IdNr. und bekommen keine XRechnung an eine Behörde.
    v.extend(
        BILLING
            .into_iter()
            .filter(|s| !matches!(s.0, "vatId" | "leitwegId" | "eInvoiceFormat")),
    );
    v.push(STATUS);
    v
}

fn specs(model: CustomModel) -> Vec<Spec> {
    match model {
        CustomModel::Company => company(),
        CustomModel::Person => person(),
        // Ältere gemeinsame Sicht: Firmenfelder, dann die übrigen Kontaktfelder.
        CustomModel::Customer => {
            let mut v = company();
            for p in person() {
                if !v.iter().any(|c| c.0 == p.0) {
                    v.push(p);
                }
            }
            v
        }
        CustomModel::Activity => vec![
            ("typeId", "Typ", Some(Select), Required("Typ fehlt")),
            ("subject", "Betreff", Some(Text), Optional),
            (
                "dueDate",
                "Fällig am",
                Some(Date),
                Required("Fälligkeit fehlt"),
            ),
            ("dueTime", "Uhrzeit", Some(Text), Optional),
            ("durationMinutes", "Dauer", Some(Number), Optional),
            ("remindOffsetMinutes", "Erinnerung", Some(Select), Optional),
            ("description", "Beschreibung", Some(LongText), Optional),
            ("links", "Verknüpfungen", None, Optional),
            ("done", "Erledigt", Some(Boolean), Optional),
        ],
        CustomModel::Project => vec![
            RECIPIENT,
            ("name", "Name", Some(Text), Required("Name fehlt")),
            ("number", "Projektnummer", Some(Text), Optional),
            ("status", "Status", Some(Select), Optional),
            ("notes", "Notizen", Some(LongText), Optional),
            ("budgetAmount", "Budget", Some(Amount), Optional),
            ("budgetHours", "Budget in Stunden", Some(Number), Optional),
            (
                "billingIncrementMinutes",
                "Abrechnungstakt",
                Some(Select),
                Optional,
            ),
            ("billable", "Abrechenbar", Some(Boolean), Optional),
            ("startDate", "Beginn", Some(Date), Optional),
            ("endDate", "Ende", Some(Date), Optional),
            ("color", "Farbe", Some(Text), Optional),
            ("rates", "Stundensätze", None, Optional),
        ],
        CustomModel::Offer => vec![
            ("number", "Angebotsnummer", Some(Text), Optional),
            RECIPIENT,
            ("attentionId", "Ansprechpartner", None, Optional),
            ("projectId", "Projekt", None, Optional),
            ("offerDate", "Angebotsdatum", Some(Date), Optional),
            ("validUntil", "Gültig bis", Some(Date), Optional),
            ("title", "Titel", Some(Text), Optional),
            ("introText", "Einleitungstext", Some(LongText), Optional),
            ("closingText", "Schlusstext", Some(LongText), Optional),
            (
                "lines",
                "Positionen",
                None,
                When("Pflicht beim Abschließen"),
            ),
            ("paymentPlan", "Zahlungsplan", None, Optional),
        ],
        CustomModel::Invoice => vec![
            ("number", "Rechnungsnummer", Some(Text), Optional),
            RECIPIENT,
            ("attentionId", "Ansprechpartner", None, Optional),
            ("projectId", "Projekt", None, Optional),
            ("invoiceDate", "Rechnungsdatum", Some(Date), Optional),
            ("serviceTime", "Leistungszeitraum", None, Optional),
            ("paymentDays", "Zahlungsziel", Some(Number), Optional),
            ("buyerReference", "Käuferreferenz", Some(Text), XRECHNUNG),
            ("orderReference", "Bestellnummer", Some(Text), Optional),
            ("introText", "Einleitungstext", Some(LongText), Optional),
            ("closingText", "Schlusstext", Some(LongText), Optional),
            ("lines", "Positionen", None, ISSUING),
            ("paymentMethodIds", "Zahlungsarten", None, ISSUING),
        ],
        CustomModel::Article => vec![
            (
                "title",
                "Bezeichnung",
                Some(Text),
                Required("Bezeichnung fehlt"),
            ),
            ("description", "Beschreibung", Some(LongText), Optional),
            ("unitCode", "Einheit", Some(Select), Optional),
            ("unitPrice", "Einzelpreis", Some(Amount), Optional),
            ("taxRate", "Steuersatz", Some(Select), Optional),
        ],
    }
}

/// Meldungen für leere Pflichtfelder des Modells; `blank` sagt, ob ein Feld leer ist.
pub(crate) fn missing(model: CustomModel, blank: impl Fn(&str) -> bool) -> Vec<ValidationIssue> {
    specs(model)
        .into_iter()
        .filter_map(|(key, _, _, need)| match need {
            Required(message) if blank(key) => Some(ValidationIssue::new(key, message)),
            _ => None,
        })
        .collect()
}

/// Wie [`missing`], als Fehler.
pub(crate) fn reject_missing(issues: Vec<ValidationIssue>) -> crate::error::Result<()> {
    if issues.is_empty() {
        Ok(())
    } else {
        Err(crate::error::CoreError::Validation(issues))
    }
}

/// Feste Felder eines Modells in Formularreihenfolge.
pub fn system_fields(model: CustomModel) -> Vec<SystemField> {
    specs(model)
        .into_iter()
        .map(|(key, label, field_type, need)| SystemField {
            key: key.into(),
            label: label.into(),
            field_type,
            required: matches!(need, Required(_)),
            hint: match need {
                When(hint) => Some(hint.into()),
                _ => None,
            },
        })
        .collect()
}

/// Alle Modelle als JSON für die UI-Fakes (`ui/src/lib/api/generated/systemFields.json`).
pub fn system_fields_json() -> String {
    let all: BTreeMap<String, Vec<SystemField>> = CustomModel::ALL
        .into_iter()
        .map(|m| {
            let name = serde_json::to_value(m)
                .ok()
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default();
            (name, system_fields(m))
        })
        .collect();
    let mut json = serde_json::to_string_pretty(&all).unwrap_or_default();
    json.push('\n');
    json
}

impl CustomFieldService<'_> {
    /// Feste Felder eines Modells in Formularreihenfolge; siehe [`system_fields`].
    pub fn system_fields(&self, model: CustomModel) -> Vec<SystemField> {
        system_fields(model)
    }
}
