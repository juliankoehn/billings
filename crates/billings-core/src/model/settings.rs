use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Company {
    pub name: String,
    pub owner_name: String,
    pub legal_form: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub tax_number: String,
    pub vat_id: String,
    pub register_court: String,
    pub register_number: String,
    pub managing_directors: String,
}

impl Default for Company {
    fn default() -> Self {
        Company {
            name: String::new(),
            owner_name: String::new(),
            legal_form: String::new(),
            street: String::new(),
            postal_code: String::new(),
            city: String::new(),
            country: "DE".into(),
            phone: String::new(),
            email: String::new(),
            website: String::new(),
            tax_number: String::new(),
            vat_id: String::new(),
            register_court: String::new(),
            register_number: String::new(),
            managing_directors: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct BankAccount {
    pub account_holder: String,
    pub iban: String,
    pub bic: String,
    pub bank_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PaymentKind {
    Bank,
    Paypal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PaymentMethod {
    pub id: uuid::Uuid,
    pub kind: PaymentKind,
    pub label: String,
    #[serde(default)]
    pub account_holder: String,
    #[serde(default)]
    pub iban: String,
    #[serde(default)]
    pub bic: String,
    #[serde(default)]
    pub bank_name: String,
    #[serde(default)]
    pub paypal_me: String,
    pub show_qr: bool,
    pub default_on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Unit {
    pub code: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TaxNotes {
    pub small_business: String,
    pub reverse_charge: String,
    pub third_country: String,
    pub zero_rate: String,
}

impl Default for TaxNotes {
    fn default() -> Self {
        TaxNotes {
            small_business: "Gemäß § 19 UStG wird keine Umsatzsteuer berechnet.".into(),
            reverse_charge: "Steuerschuldnerschaft des Leistungsempfängers (Reverse Charge)."
                .into(),
            third_country: "Nicht im Inland steuerbare Leistung.".into(),
            zero_rate: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub company: Company,
    pub bank: BankAccount,
    pub small_business: bool,
    #[ts(type = "string[]")]
    pub tax_rates: Vec<Decimal>,
    pub units: Vec<Unit>,
    pub notes: TaxNotes,
    pub number_format: String,
    pub yearly_reset: bool,
    pub default_payment_days: u32,
    pub intro_text: String,
    pub closing_text: String,
    pub logo_file: Option<String>,
    pub customer_number_format: String,
    pub next_customer_number: u32,
    /// Leer = Projekte bekommen keine automatische Nummer.
    pub project_number_format: String,
    pub next_project_number: u32,
    pub offer_number_format: String,
    pub next_offer_number: u32,
    pub confirmation_number_format: String,
    pub next_confirmation_number: u32,
    pub offer_valid_days: u32,
    pub offer_intro_text: String,
    pub offer_closing_text: String,
    /// Platzhalter {Nummer} und {Datum} beziehen sich auf das Angebot.
    pub confirmation_intro_text: String,
    pub payment_methods: Vec<PaymentMethod>,
    pub zugferd: bool,
    /// Vorlage der Rechnungsmail. Platzhalter: {Nummer} {Kunde} {Betrag} {Datum} {Faellig} {Firma}.
    pub invoice_mail_subject: String,
    pub invoice_mail_body: String,
    /// Vorlage der Angebotsmail. Platzhalter: {Nummer} {Kunde} {Betrag} {Datum} {Gueltig} {Firma}.
    pub offer_mail_subject: String,
    pub offer_mail_body: String,
    pub design: crate::model::design::InvoiceDesign,
    /// Status, auf den eine Firma nach ihrer ersten gestellten Rechnung rückt (`None` = aus).
    /// Ändert sich nur über `StatusService::set_after_first_invoice`.
    #[ts(optional = nullable)]
    pub status_after_first_invoice_company: Option<uuid::Uuid>,
    /// Wie `status_after_first_invoice_company`, für Kontakte.
    #[ts(optional = nullable)]
    pub status_after_first_invoice_person: Option<uuid::Uuid>,
}

impl Default for Settings {
    fn default() -> Self {
        let unit = |c: &str, l: &str| Unit {
            code: c.into(),
            label: l.into(),
        };
        Settings {
            company: Company::default(),
            bank: BankAccount::default(),
            small_business: false,
            tax_rates: vec![dec!(19), dec!(7), dec!(0)],
            units: vec![
                unit("HUR", "Stunde"),
                unit("DAY", "Tag"),
                unit("MON", "Monat"),
                unit("H87", "Stück"),
                unit("LS", "Pauschale"),
            ],
            notes: TaxNotes::default(),
            number_format: "{YYYY}-{NNNN}".into(),
            yearly_reset: false,
            default_payment_days: 14,
            intro_text: "Vielen Dank für Ihren Auftrag. Ich erlaube mir, folgende Leistungen in Rechnung zu stellen:".into(),
            closing_text: "Mit freundlichen Grüßen".into(),
            logo_file: None,
            customer_number_format: "K-{NNNN}".into(),
            next_customer_number: 1,
            project_number_format: "P-{NNNN}".into(),
            next_project_number: 1,
            offer_number_format: "AN-{YYYY}-{NNNN}".into(),
            next_offer_number: 1,
            confirmation_number_format: "AB-{YYYY}-{NNNN}".into(),
            next_confirmation_number: 1,
            offer_valid_days: 30,
            offer_intro_text: String::new(),
            offer_closing_text: String::new(),
            confirmation_intro_text: "Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.".into(),
            payment_methods: Vec::new(),
            zugferd: true,
            invoice_mail_subject: "Rechnung {Nummer}".into(),
            invoice_mail_body: "Guten Tag,\n\nanbei erhalten Sie die Rechnung {Nummer} über {Betrag}. Bitte überweisen Sie den Betrag bis zum {Faellig}.\n\nMit freundlichen Grüßen\n{Firma}".into(),
            offer_mail_subject: "Angebot {Nummer}".into(),
            offer_mail_body: "Guten Tag,\n\nanbei erhalten Sie unser Angebot {Nummer} über {Betrag}. Es ist gültig bis zum {Gueltig}.\n\nMit freundlichen Grüßen\n{Firma}".into(),
            design: Default::default(),
            status_after_first_invoice_company: None,
            status_after_first_invoice_person: None,
        }
    }
}

impl Settings {
    pub fn unit_label(&self, code: &str) -> String {
        self.units
            .iter()
            .find(|u| u.code == code)
            .map(|u| u.label.clone())
            .unwrap_or_else(|| code.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NumberSequence {
    pub next_number: u32,
    pub year: Option<i32>,
}
