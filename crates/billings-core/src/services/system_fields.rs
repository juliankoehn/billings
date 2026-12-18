use super::custom_fields::CustomFieldService;
use crate::model::custom::{CustomModel, FieldType, SystemField};

use FieldType::{Amount, Boolean, Date, Email, LongText, Number, Phone, Select, Text};

type Spec = (&'static str, &'static str, Option<FieldType>, bool);

const ADDRESS: [Spec; 4] = [
    ("street", "Straße", Some(Text), false),
    ("postalCode", "PLZ", Some(Text), false),
    ("city", "Ort", Some(Text), false),
    ("country", "Land", Some(Select), false),
];

const BILLING: [Spec; 5] = [
    ("vatId", "USt-IdNr.", Some(Text), false),
    ("leitwegId", "Leitweg-ID", Some(Text), false),
    ("taxMode", "Steuermodus", Some(Select), true),
    ("paymentDays", "Zahlungsziel", Some(Number), false),
    ("eInvoiceFormat", "E-Rechnungsformat", Some(Select), true),
];

const STATUS: Spec = ("status", "Status", Some(Select), true);

fn company() -> Vec<Spec> {
    let mut v = vec![
        ("companyName", "Name", Some(Text), true),
        ("customerNumber", "Kundennummer", Some(Text), false),
    ];
    v.extend(ADDRESS);
    v.extend([
        ("email", "E-Mail", Some(Email), false),
        ("phone", "Telefon", Some(Phone), false),
    ]);
    v.extend(BILLING);
    v.push(STATUS);
    v
}

fn person() -> Vec<Spec> {
    let mut v = vec![
        ("firstName", "Vorname", Some(Text), false),
        ("lastName", "Nachname", Some(Text), false),
        ("companyId", "Firma", None, false),
        ("position", "Position", Some(Text), false),
        ("customerNumber", "Kundennummer", Some(Text), false),
        ("email", "E-Mail", Some(Email), false),
        ("phone", "Telefon", Some(Phone), false),
        ("mobile", "Mobil", Some(Phone), false),
    ];
    v.extend(ADDRESS);
    v.extend(BILLING);
    v.push(STATUS);
    v
}

fn specs(model: CustomModel) -> Vec<Spec> {
    match model {
        CustomModel::Company => company(),
        CustomModel::Person => person(),
        CustomModel::Customer => {
            let mut v = company();
            for p in person() {
                if !v.iter().any(|c| c.0 == p.0) {
                    v.push(p);
                }
            }
            v
        }
        CustomModel::Note => vec![
            ("title", "Titel", Some(Text), false),
            ("body", "Text", Some(LongText), false),
            ("notedAt", "Datum", Some(Date), false),
            ("links", "Verknüpfungen", None, false),
        ],
        CustomModel::Project => vec![
            ("customerId", "Empfänger", None, true),
            ("name", "Name", Some(Text), true),
            ("number", "Projektnummer", Some(Text), false),
            ("status", "Status", Some(Select), true),
            ("notes", "Notizen", Some(LongText), false),
            ("budgetAmount", "Budget", Some(Amount), false),
            ("budgetHours", "Budget in Stunden", Some(Number), false),
            (
                "billingIncrementMinutes",
                "Abrechnungstakt",
                Some(Select),
                true,
            ),
            ("billable", "Abrechenbar", Some(Boolean), false),
            ("startDate", "Beginn", Some(Date), false),
            ("endDate", "Ende", Some(Date), false),
            ("color", "Farbe", Some(Text), false),
            ("rates", "Stundensätze", None, false),
        ],
        CustomModel::Offer => vec![
            ("number", "Angebotsnummer", Some(Text), false),
            ("customerId", "Empfänger", None, true),
            ("attentionId", "Ansprechpartner", None, false),
            ("projectId", "Projekt", None, false),
            ("offerDate", "Angebotsdatum", Some(Date), true),
            ("validUntil", "Gültig bis", Some(Date), true),
            ("title", "Titel", Some(Text), false),
            ("introText", "Einleitungstext", Some(LongText), false),
            ("closingText", "Schlusstext", Some(LongText), false),
            ("lines", "Positionen", None, true),
            ("paymentPlan", "Zahlungsplan", None, false),
        ],
        CustomModel::Invoice => vec![
            ("number", "Rechnungsnummer", Some(Text), false),
            ("customerId", "Empfänger", None, true),
            ("attentionId", "Ansprechpartner", None, false),
            ("projectId", "Projekt", None, false),
            ("invoiceDate", "Rechnungsdatum", Some(Date), true),
            ("serviceTime", "Leistungszeitraum", None, true),
            ("paymentDays", "Zahlungsziel", Some(Number), true),
            ("buyerReference", "Käuferreferenz", Some(Text), false),
            ("orderReference", "Bestellnummer", Some(Text), false),
            ("introText", "Einleitungstext", Some(LongText), false),
            ("closingText", "Schlusstext", Some(LongText), false),
            ("lines", "Positionen", None, true),
            ("paymentMethodIds", "Zahlungsarten", None, false),
        ],
        CustomModel::Article => vec![
            ("title", "Bezeichnung", Some(Text), true),
            ("description", "Beschreibung", Some(LongText), false),
            ("unitCode", "Einheit", Some(Select), true),
            ("unitPrice", "Einzelpreis", Some(Amount), true),
            ("taxRate", "Steuersatz", Some(Select), true),
        ],
    }
}

impl CustomFieldService<'_> {
    /// Feste Felder eines Modells in Formularreihenfolge; reine Anzeige-Metadaten.
    pub fn system_fields(&self, model: CustomModel) -> Vec<SystemField> {
        specs(model)
            .into_iter()
            .map(|(key, label, field_type, required)| SystemField {
                key: key.into(),
                label: label.into(),
                field_type,
                required,
            })
            .collect()
    }
}
