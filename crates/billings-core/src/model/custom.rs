use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;
use ts_rs::TS;
use uuid::Uuid;

/// Platzhalter-Präfix des Ansprechpartners eines Dokuments.
pub const ATTENTION_PREFIX: &str = "ansprechpartner";

/// Feste Platzhalter des Ansprechpartners (`{ansprechpartner.name}` …) neben seinen eigenen
/// Feldern.
pub const ATTENTION_KEYS: [&str; 4] = ["name", "email", "telefon", "position"];

/// Modelle, die eigene Felder tragen können.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CustomModel {
    Customer,
    Article,
    Project,
    Offer,
    Invoice,
}

impl CustomModel {
    pub const ALL: [CustomModel; 5] = [
        CustomModel::Customer,
        CustomModel::Article,
        CustomModel::Project,
        CustomModel::Offer,
        CustomModel::Invoice,
    ];

    pub fn table(self) -> &'static str {
        match self {
            CustomModel::Customer => "customers",
            CustomModel::Article => "articles",
            CustomModel::Project => "projects",
            CustomModel::Offer => "offers",
            CustomModel::Invoice => "invoices",
        }
    }

    pub fn ext_table(self) -> &'static str {
        match self {
            CustomModel::Customer => "customers_x",
            CustomModel::Article => "articles_x",
            CustomModel::Project => "projects_x",
            CustomModel::Offer => "offers_x",
            CustomModel::Invoice => "invoices_x",
        }
    }

    pub fn id_column(self) -> &'static str {
        match self {
            CustomModel::Customer => "customer_id",
            CustomModel::Article => "article_id",
            CustomModel::Project => "project_id",
            CustomModel::Offer => "offer_id",
            CustomModel::Invoice => "invoice_id",
        }
    }

    pub fn placeholder_prefix(self) -> &'static str {
        match self {
            CustomModel::Customer => "kunde",
            CustomModel::Article => "artikel",
            CustomModel::Project => "projekt",
            CustomModel::Offer => "angebot",
            CustomModel::Invoice => "rechnung",
        }
    }

    /// Alle Platzhalter-Präfixe, deren eigene Felder aus diesem Modell stammen: Kundenfelder
    /// gibt es auch für den Ansprechpartner (`{ansprechpartner.x}`).
    pub fn placeholder_prefixes(self) -> &'static [&'static str] {
        match self {
            CustomModel::Customer => &["kunde", ATTENTION_PREFIX],
            CustomModel::Article => &["artikel"],
            CustomModel::Project => &["projekt"],
            CustomModel::Offer => &["angebot"],
            CustomModel::Invoice => &["rechnung"],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CustomModel::Customer => "Kontakt",
            CustomModel::Article => "Artikel",
            CustomModel::Project => "Projekt",
            CustomModel::Offer => "Angebot",
            CustomModel::Invoice => "Rechnung",
        }
    }

    /// Kennung in der Datenbank (gleich der serde-Darstellung).
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            CustomModel::Customer => "customer",
            CustomModel::Article => "article",
            CustomModel::Project => "project",
            CustomModel::Offer => "offer",
            CustomModel::Invoice => "invoice",
        }
    }

    pub(crate) fn from_db(s: &str) -> Option<Self> {
        CustomModel::ALL.into_iter().find(|m| m.as_db() == s)
    }
}

/// Für welche Art von Kontakt ein Feld gilt; nur beim Modell Kunde bedeutsam, sonst `Both`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppliesTo {
    Company,
    Person,
    #[default]
    Both,
}

impl AppliesTo {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            AppliesTo::Company => "company",
            AppliesTo::Person => "person",
            AppliesTo::Both => "both",
        }
    }

    /// Unbekannte Werte gelten für beide Arten.
    pub(crate) fn from_db(s: &str) -> Self {
        match s {
            "company" => AppliesTo::Company,
            "person" => AppliesTo::Person,
            _ => AppliesTo::Both,
        }
    }

    /// Gilt das Feld für einen Datensatz dieser Art?
    pub fn applies(self, kind: crate::model::customer::CustomerKind) -> bool {
        use crate::model::customer::CustomerKind;
        matches!(
            (self, kind),
            (AppliesTo::Both, _)
                | (AppliesTo::Company, CustomerKind::Company)
                | (AppliesTo::Person, CustomerKind::Person)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FieldType {
    Text,
    LongText,
    Number,
    Amount,
    Date,
    Boolean,
    Select,
    MultiSelect,
    Email,
    Phone,
    Url,
    Link,
    /// Typ, den diese Programmversion nicht kennt (z. B. aus einer neueren Version).
    #[serde(other)]
    Unsupported,
}

impl FieldType {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            FieldType::Text => "text",
            FieldType::LongText => "longText",
            FieldType::Number => "number",
            FieldType::Amount => "amount",
            FieldType::Date => "date",
            FieldType::Boolean => "boolean",
            FieldType::Select => "select",
            FieldType::MultiSelect => "multiSelect",
            FieldType::Email => "email",
            FieldType::Phone => "phone",
            FieldType::Url => "url",
            FieldType::Link => "link",
            FieldType::Unsupported => "unsupported",
        }
    }

    /// Unbekannte Typen ergeben `Unsupported`, statt zu scheitern.
    pub(crate) fn from_db(s: &str) -> Self {
        serde_json::from_value(serde_json::Value::String(s.into()))
            .unwrap_or(FieldType::Unsupported)
    }

    /// SQL-Spaltentyp der Begleittabelle.
    pub(crate) fn sql_type(self) -> &'static str {
        match self {
            FieldType::Boolean => "INTEGER",
            _ => "TEXT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FieldStatus {
    Active,
    Archived,
    /// Die Spalte fehlt oder passt nicht zur Definition.
    Damaged,
    /// Typ unbekannt (Daten aus einer neueren Programmversion).
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CustomField {
    pub id: Uuid,
    pub model: CustomModel,
    pub column: String,
    pub key: String,
    pub label: String,
    pub field_type: FieldType,
    pub required: bool,
    pub options: Vec<FieldOption>,
    pub link_model: Option<CustomModel>,
    pub show_on_documents: bool,
    pub position: u32,
    pub status: FieldStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Firma, Person oder beide (nur Modell Kunde); fehlt in älteren Revisionen.
    #[serde(default)]
    pub applies_to: AppliesTo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldInput {
    pub label: String,
    /// Leer/`None`: aus der Beschriftung abgeleitet.
    pub key: Option<String>,
    pub field_type: FieldType,
    pub required: bool,
    pub options: Vec<FieldOption>,
    pub link_model: Option<CustomModel>,
    pub show_on_documents: bool,
    /// Nur Modell Kunde; `None` = beide Arten.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub applies_to: Option<AppliesTo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldPatch {
    pub label: String,
    pub key: String,
    pub required: bool,
    pub options: Vec<FieldOption>,
    pub show_on_documents: bool,
    /// Nur Modell Kunde; `None` lässt den Wert unverändert.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub applies_to: Option<AppliesTo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RevisionKind {
    FieldCreated,
    FieldRenamed,
    FieldChanged,
    FieldReordered,
    FieldArchived,
    FieldRestored,
    FieldDeleted,
    FieldTypeChanged,
    OptionsChanged,
}

impl RevisionKind {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            RevisionKind::FieldCreated => "fieldCreated",
            RevisionKind::FieldRenamed => "fieldRenamed",
            RevisionKind::FieldChanged => "fieldChanged",
            RevisionKind::FieldReordered => "fieldReordered",
            RevisionKind::FieldArchived => "fieldArchived",
            RevisionKind::FieldRestored => "fieldRestored",
            RevisionKind::FieldDeleted => "fieldDeleted",
            RevisionKind::FieldTypeChanged => "fieldTypeChanged",
            RevisionKind::OptionsChanged => "optionsChanged",
        }
    }

    pub(crate) fn from_db(s: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(s.into())).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Revision {
    pub nr: u32,
    pub at: DateTime<Utc>,
    pub kind: RevisionKind,
    pub model: CustomModel,
    /// Bei `FieldReordered` die nil-UUID (die Änderung betrifft das ganze Modell).
    pub field_id: Uuid,
    #[ts(type = "unknown | null")]
    pub before: Option<serde_json::Value>,
    #[ts(type = "unknown | null")]
    pub after: Option<serde_json::Value>,
    /// Dateiname der Sicherung vor der Änderung, falls eine angelegt wurde.
    pub backup: Option<String>,
    pub undoable: bool,
}

/// Wo ein Feld noch verwendet wird (vor dem Archivieren oder Löschen angezeigt).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldUsage {
    /// Datensätze mit einem Wert in diesem Feld.
    pub records: u32,
    /// Vorgabetexte der Einstellungen mit dem Platzhalter, z. B. „Rechnung: Einleitungstext“.
    pub templates: Vec<String>,
    /// Noch bearbeitbare Dokumente mit dem Platzhalter (Entwürfe, offene Angebote), z. B.
    /// „Rechnungsentwurf für Beispiel GmbH“ oder „Angebot AN-2026-0001“.
    pub drafts: Vec<String>,
    /// Gespeicherte Listenansichten, die das Feld als Spalte zeigen.
    pub list_views: u32,
}

/// Ergebnis einer Probe-Umwandlung vor einer Typänderung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TypeChangePreview {
    /// Anzahl gesetzter Werte.
    pub total: u32,
    /// Werte, die sich nicht umwandeln lassen; sie werden beim Ändern geleert.
    pub failures: Vec<ConversionFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConversionFailure {
    pub record_id: Uuid,
    pub value: String,
}

/// Eigenes Feld, wie es beim Stellen eines Dokuments eingefroren wurde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotField {
    pub model: CustomModel,
    pub key: String,
    pub label: String,
    pub field_type: FieldType,
    /// Formatiert, genau wie gedruckt.
    pub value: String,
    pub show_on_documents: bool,
}

/// Leitet aus einer Beschriftung einen Schlüssel `^[a-z][a-z0-9_]{0,39}$` ab.
pub fn derive_key(label: &str) -> String {
    let mut s = String::new();
    for c in label.to_lowercase().chars() {
        match c {
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'ß' => s.push_str("ss"),
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => s.push(c),
            _ => {
                if !s.ends_with('_') {
                    s.push('_');
                }
            }
        }
    }
    let mut key = s.trim_matches('_').to_string();
    if key.is_empty() {
        return "feld".into();
    }
    if !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        key = format!("f_{key}");
    }
    key.truncate(40);
    key.trim_end_matches('_').to_string()
}

pub fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    key.len() <= 40
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Wert eines eigenen Felds. Text, Langtext, E-Mail, Telefon und URL sind `Text`,
/// Zahl und Betrag sind `Number`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "camelCase",
    from = "WireValue"
)]
#[ts(export)]
pub enum CustomValue {
    Text(String),
    Number(#[ts(type = "string")] Decimal),
    Date(NaiveDate),
    Bool(bool),
    /// Options-ID.
    Option(String),
    /// Options-IDs.
    Options(Vec<String>),
    Link(Uuid),
}

/// Eigene Werte eines Datensatzes; Schlüssel ist die Feld-ID. Fehlender Schlüssel = leer.
pub type CustomValues = BTreeMap<String, CustomValue>;

/// Eingabeform von `CustomValue`: Zahlen dürfen auch als Text kommen.
#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum WireValue {
    Text(String),
    Number(WireNumber),
    Date(NaiveDate),
    Bool(bool),
    Option(String),
    Options(Vec<String>),
    Link(Uuid),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireNumber {
    Num(Decimal),
    Str(String),
}

/// Liest eine Zahl in deutscher oder technischer Schreibweise: Sobald ein Komma vorkommt,
/// ist es das Dezimaltrennzeichen und Punkte sind Tausendertrennzeichen (`1.234,50`).
pub fn parse_decimal_input(s: &str) -> Option<Decimal> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let t = if t.contains(',') {
        t.replace('.', "").replace(',', ".")
    } else {
        t
    };
    Decimal::from_str(&t).ok()
}

impl From<WireValue> for CustomValue {
    fn from(w: WireValue) -> Self {
        match w {
            WireValue::Text(s) => CustomValue::Text(s),
            // Nicht lesbare Zahlen bleiben Text; beim Schreiben ergibt das einen Validierungsfehler.
            WireValue::Number(WireNumber::Num(d)) => CustomValue::Number(d),
            WireValue::Number(WireNumber::Str(s)) => match parse_decimal_input(&s) {
                Some(d) => CustomValue::Number(d),
                None => CustomValue::Text(s),
            },
            WireValue::Date(d) => CustomValue::Date(d),
            WireValue::Bool(b) => CustomValue::Bool(b),
            WireValue::Option(o) => CustomValue::Option(o),
            WireValue::Options(o) => CustomValue::Options(o),
            WireValue::Link(l) => CustomValue::Link(l),
        }
    }
}

/// Bedingung an ein eigenes Feld; mehrere Filter werden mit UND verknüpft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldFilter {
    pub field_id: Uuid,
    pub op: FilterOp,
}

/// Filteroperation; welche zu welchem Feldtyp passt, prüft `filter_ids`:
/// `Contains` Text-artige Felder, `Range` Zahl, Betrag und Datum (ISO, beide Grenzen
/// einschließlich), `Is` Ja/Nein, `AnyOf` Auswahl und Mehrfachauswahl (Options-IDs),
/// `LinkIs` Verknüpfung, `Empty` alle Typen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", content = "value", rename_all = "camelCase")]
#[ts(export)]
pub enum FilterOp {
    Contains(String),
    Range {
        from: Option<String>,
        to: Option<String>,
    },
    Is(bool),
    AnyOf(Vec<String>),
    LinkIs(Uuid),
    Empty(bool),
}

/// Gespeicherte Listenansicht. `columns` enthält Feld-IDs eigener Felder oder feste
/// Systemspalten-Schlüssel, nie SQL-Spaltennamen (die ändern sich bei Typänderungen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListView {
    pub columns: Vec<String>,
    pub sort: Option<ListSort>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListSort {
    /// Feld-ID oder Systemspalten-Schlüssel.
    pub column: String,
    pub descending: bool,
}
