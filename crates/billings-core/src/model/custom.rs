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
///
/// Firma (`Company`) und Kontakt (`Person`) sind getrennte Modelle, liegen aber beide in
/// `customers`/`customers_x`; in `custom_fields` stehen sie als Modell `customer` mit festem
/// `applies_to`. `Customer` ist die gemeinsame Sicht auf beide (intern und für ältere Aufrufer):
/// Felder beider Arten, Werte je nach Art des Datensatzes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CustomModel {
    Customer,
    Company,
    Person,
    Article,
    Project,
    Offer,
    Invoice,
    /// Aktivität an Firmen, Kontakten und Projekten; ihre Felder haben keine Platzhalter.
    Activity,
}

impl CustomModel {
    pub const ALL: [CustomModel; 8] = [
        CustomModel::Customer,
        CustomModel::Company,
        CustomModel::Person,
        CustomModel::Article,
        CustomModel::Project,
        CustomModel::Offer,
        CustomModel::Invoice,
        CustomModel::Activity,
    ];

    /// Firma, Kontakt oder die gemeinsame Sicht auf beide.
    pub fn is_customer(self) -> bool {
        matches!(
            self,
            CustomModel::Customer | CustomModel::Company | CustomModel::Person
        )
    }

    /// Modell eines Datensatzes dieser Art.
    pub fn for_kind(kind: crate::model::customer::CustomerKind) -> Self {
        match kind {
            crate::model::customer::CustomerKind::Company => CustomModel::Company,
            crate::model::customer::CustomerKind::Person => CustomModel::Person,
        }
    }

    /// Modellkennung in `custom_fields.model`: Firma und Kontakt sind dort `customer`.
    pub(crate) fn storage(self) -> CustomModel {
        if self.is_customer() {
            CustomModel::Customer
        } else {
            self
        }
    }

    /// Feste Art in `custom_fields.applies_to`; `None` = alle Felder des gespeicherten Modells.
    pub(crate) fn fixed_applies_to(self) -> Option<AppliesTo> {
        match self {
            CustomModel::Company => Some(AppliesTo::Company),
            CustomModel::Person => Some(AppliesTo::Person),
            _ => None,
        }
    }

    pub fn table(self) -> &'static str {
        match self {
            CustomModel::Customer | CustomModel::Company | CustomModel::Person => "customers",
            CustomModel::Article => "articles",
            CustomModel::Project => "projects",
            CustomModel::Offer => "offers",
            CustomModel::Invoice => "invoices",
            CustomModel::Activity => "activities",
        }
    }

    pub fn ext_table(self) -> &'static str {
        match self {
            CustomModel::Customer | CustomModel::Company | CustomModel::Person => "customers_x",
            CustomModel::Article => "articles_x",
            CustomModel::Project => "projects_x",
            CustomModel::Offer => "offers_x",
            CustomModel::Invoice => "invoices_x",
            CustomModel::Activity => "activities_x",
        }
    }

    pub fn id_column(self) -> &'static str {
        match self {
            CustomModel::Customer | CustomModel::Company | CustomModel::Person => "customer_id",
            CustomModel::Article => "article_id",
            CustomModel::Project => "project_id",
            CustomModel::Offer => "offer_id",
            CustomModel::Invoice => "invoice_id",
            CustomModel::Activity => "activity_id",
        }
    }

    pub fn placeholder_prefix(self) -> &'static str {
        match self {
            CustomModel::Customer | CustomModel::Company | CustomModel::Person => "kunde",
            CustomModel::Article => "artikel",
            CustomModel::Project => "projekt",
            CustomModel::Offer => "angebot",
            CustomModel::Invoice => "rechnung",
            // Ohne Platzhalter (`placeholder_prefixes` ist leer); nur für Anzeige und Prüfungen.
            CustomModel::Activity => "aktivitaet",
        }
    }

    /// Alle Platzhalter-Präfixe, deren eigene Felder aus diesem Modell stammen: Empfänger sind
    /// Firmen und Privatkontakte (`{kunde.x}`), Ansprechpartner sind Kontakte
    /// (`{ansprechpartner.x}`).
    pub fn placeholder_prefixes(self) -> &'static [&'static str] {
        match self {
            CustomModel::Customer | CustomModel::Person => &["kunde", ATTENTION_PREFIX],
            CustomModel::Company => &["kunde"],
            CustomModel::Article => &["artikel"],
            CustomModel::Project => &["projekt"],
            CustomModel::Offer => &["angebot"],
            CustomModel::Invoice => &["rechnung"],
            CustomModel::Activity => &[],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CustomModel::Customer => "Firma oder Kontakt",
            CustomModel::Company => "Firma",
            CustomModel::Person => "Kontakt",
            CustomModel::Article => "Artikel",
            CustomModel::Project => "Projekt",
            CustomModel::Offer => "Angebot",
            CustomModel::Invoice => "Rechnung",
            CustomModel::Activity => "Aktivität",
        }
    }

    /// Kennung in der Datenbank (gleich der serde-Darstellung).
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            CustomModel::Customer => "customer",
            CustomModel::Company => "company",
            CustomModel::Person => "person",
            CustomModel::Article => "article",
            CustomModel::Project => "project",
            CustomModel::Offer => "offer",
            CustomModel::Invoice => "invoice",
            CustomModel::Activity => "activity",
        }
    }

    pub(crate) fn from_db(s: &str) -> Option<Self> {
        CustomModel::ALL.into_iter().find(|m| m.as_db() == s)
    }
}

/// Für welche Art von Kontakt ein Feld gilt (Firma oder Person); entspricht dem Modell
/// `Company` bzw. `Person`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppliesTo {
    Company,
    Person,
}

impl AppliesTo {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            AppliesTo::Company => "company",
            AppliesTo::Person => "person",
        }
    }

    /// Bis Migration 012 gab es „both“; das und Unbekanntes ergibt `None`.
    pub(crate) fn from_db(s: &str) -> Option<Self> {
        match s {
            "company" => Some(AppliesTo::Company),
            "person" => Some(AppliesTo::Person),
            _ => None,
        }
    }

    /// Gilt das Feld für einen Datensatz dieser Art?
    pub fn applies(self, kind: crate::model::customer::CustomerKind) -> bool {
        use crate::model::customer::CustomerKind;
        matches!(
            (self, kind),
            (AppliesTo::Company, CustomerKind::Company) | (AppliesTo::Person, CustomerKind::Person)
        )
    }
}

/// Liest `appliesTo` nachsichtig: ältere Revisionen und Aufrufer kennen noch „both“.
fn lenient_applies_to<'de, D>(d: D) -> Result<Option<AppliesTo>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(d)?.and_then(|s| AppliesTo::from_db(&s)))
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
    /// Art bei Firmen- und Kontaktfeldern (gleich dem Modell), sonst `None`.
    #[serde(default, deserialize_with = "lenient_applies_to")]
    pub applies_to: Option<AppliesTo>,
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
    /// Nur für die gemeinsame Sicht `Customer` (ältere Aufrufer): wählt Firma oder Kontakt;
    /// `None` = Firma. Bei `Company`/`Person` ohne Bedeutung.
    #[serde(default, deserialize_with = "lenient_applies_to")]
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
    /// Veraltet und ohne Wirkung: Die Art eines Felds steht mit seinem Modell fest.
    #[serde(default, deserialize_with = "lenient_applies_to")]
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
    /// Listenansichten (Standard und gespeicherte), die das Feld als Spalte oder Filter nutzen.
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

/// Filter einer Liste; mehrere werden mit UND verknüpft. `Status` und `Tags` gibt es nur bei
/// Firmen und Kontakten und treffen Datensätze mit einem der genannten Status bzw. Tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
#[ts(export)]
pub enum ListFilter {
    Field(FieldFilter),
    Status(Vec<Uuid>),
    Tags(Vec<Uuid>),
}

impl From<FieldFilter> for ListFilter {
    fn from(f: FieldFilter) -> Self {
        ListFilter::Field(f)
    }
}

/// Benannte, gespeicherte Ansicht einer Liste: Spalten, Sortierung und Filter. Die Zeile in
/// `list_views` bleibt die Standardansicht der Liste.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedView {
    pub id: Uuid,
    pub list: String,
    pub name: String,
    /// Wie `ListView.columns`: Feld-IDs oder Systemspalten-Schlüssel.
    pub columns: Vec<String>,
    pub sort: Option<ListSort>,
    pub filters: Vec<ListFilter>,
    /// Reihenfolge innerhalb der Liste ab 1.
    pub position: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedViewInput {
    /// Beim Ändern muss die Liste gleich bleiben.
    pub list: String,
    pub name: String,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<ListSort>,
    #[serde(default)]
    pub filters: Vec<ListFilter>,
}

/// Fest eingebautes Feld eines Modells für die Anzeige im Datenmodell. Das Pflicht-Kennzeichen
/// kommt aus derselben Tabelle, die die Validierung prüft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemField {
    pub key: String,
    pub label: String,
    /// `None` bei zusammengesetzten Feldern wie Positionen, die keinem Feldtyp entsprechen.
    pub field_type: Option<FieldType>,
    /// Speichern scheitert, solange das Feld leer ist.
    pub required: bool,
    /// Wann das Feld sonst Pflicht ist, z. B. „Pflicht beim Versand“.
    pub hint: Option<String>,
}
