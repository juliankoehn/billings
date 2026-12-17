use super::Core;
use crate::error::{CoreError, Result, ValidationIssue};
use crate::model::settings::{NumberSequence, Settings};
use crate::model::settings::{PaymentKind, PaymentMethod};
use crate::model::{now, ts};
use crate::numbering::validate_pattern;
use crate::payment::{IbanState, check_iban};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct SettingsService<'a> {
    pub(crate) core: &'a Core,
}

pub(crate) fn load_settings(conn: &Connection) -> Result<Settings> {
    let data: Option<String> = conn
        .query_row("SELECT data FROM settings WHERE id = 1", [], |r| r.get(0))
        .optional()?;
    let mut settings: Settings = match data {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    };
    if settings.payment_methods.is_empty() && !settings.bank.iban.trim().is_empty() {
        settings.payment_methods.push(PaymentMethod {
            id: uuid::Uuid::now_v7(),
            kind: PaymentKind::Bank,
            label: if settings.bank.bank_name.is_empty() {
                "Bankkonto".into()
            } else {
                settings.bank.bank_name.clone()
            },
            account_holder: if settings.bank.account_holder.is_empty() {
                settings.company.name.clone()
            } else {
                settings.bank.account_holder.clone()
            },
            iban: settings.bank.iban.clone(),
            bic: settings.bank.bic.clone(),
            bank_name: settings.bank.bank_name.clone(),
            paypal_me: String::new(),
            show_qr: true,
            default_on: true,
        });
        settings.bank = Default::default();
        let json = serde_json::to_string(&settings)?;
        conn.execute(
            "UPDATE settings SET data = ?1, updated_at = ?2 WHERE id = 1",
            params![json, ts(now())],
        )?;
    }
    Ok(settings)
}

fn validate_payment_methods(methods: &[PaymentMethod]) -> Result<()> {
    let mut issues = Vec::new();
    for (i, m) in methods.iter().enumerate() {
        let f = |name: &str| format!("paymentMethods.{i}.{name}");
        if m.label.trim().is_empty() {
            issues.push(ValidationIssue::new(f("label"), "Bezeichnung fehlt"));
        }
        match m.kind {
            PaymentKind::Bank => {
                let check = check_iban(&m.iban);
                let message = match (check.state, check.message) {
                    (IbanState::Valid, _) => None,
                    (IbanState::Empty, _) => Some("IBAN fehlt".to_string()),
                    (IbanState::Incomplete, Some(m)) => Some(format!("IBAN unvollständig – {m}")),
                    (_, Some(m)) => Some(m),
                    (_, None) => Some("IBAN ist ungültig".to_string()),
                };
                if let Some(message) = message {
                    issues.push(ValidationIssue::new(f("iban"), message));
                }
                if m.account_holder.trim().is_empty() {
                    issues.push(ValidationIssue::new(
                        f("accountHolder"),
                        "Kontoinhaber fehlt",
                    ));
                }
            }
            PaymentKind::Paypal => {
                let name = m.paypal_me.trim();
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    issues.push(ValidationIssue::new(
                        f("paypalMe"),
                        "PayPal.me-Name fehlt oder enthält ungültige Zeichen",
                    ));
                }
            }
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

pub(crate) fn validate_design(d: &crate::model::design::InvoiceDesign) -> Result<()> {
    let mut issues = Vec::new();
    if !crate::model::design::is_hex_color(&d.accent) {
        issues.push(ValidationIssue::new(
            "design.accent",
            "Farbe als Hexwert angeben, z. B. #1e4078",
        ));
    }
    if !(10..=35).contains(&d.logo_height_mm) {
        issues.push(ValidationIssue::new(
            "design.logoHeightMm",
            "Logo-Höhe zwischen 10 und 35 mm",
        ));
    }
    if d.letterhead_first.is_none() {
        if !d.show_header {
            issues.push(ValidationIssue::new(
                "design.showHeader",
                "Kopfbereich kann nur mit eigenem Briefpapier ausgeblendet werden",
            ));
        }
        if !d.show_footer {
            issues.push(ValidationIssue::new(
                "design.showFooter",
                "Fußzeile kann nur mit eigenem Briefpapier ausgeblendet werden",
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(CoreError::Validation(issues))
    }
}

pub(crate) fn load_sequence(conn: &Connection) -> Result<NumberSequence> {
    Ok(conn.query_row(
        "SELECT next_number, year FROM number_sequence WHERE id = 1",
        [],
        |r| {
            Ok(NumberSequence {
                next_number: r.get(0)?,
                year: r.get(1)?,
            })
        },
    )?)
}

impl SettingsService<'_> {
    pub fn get(&self) -> Result<Settings> {
        load_settings(&self.core.conn())
    }

    /// Speichert die Einstellungen. Briefpapier-Verweise ändern sich nur über `DesignService`;
    /// ein veralteter Stand aus der Oberfläche kann sie so weder löschen noch zurückholen.
    pub fn save(&self, mut settings: Settings) -> Result<Settings> {
        let conn = self.core.conn();
        let stored = load_settings(&conn)?;
        settings.design.letterhead_first = stored.design.letterhead_first;
        settings.design.letterhead_following = stored.design.letterhead_following;
        // Die Statusautomatik ändert sich nur über `StatusService`.
        settings.status_after_first_invoice_company = stored.status_after_first_invoice_company;
        settings.status_after_first_invoice_person = stored.status_after_first_invoice_person;
        save_settings(&conn, settings)
    }

    /// Lesen, ändern, schreiben unter einer Sperre (für gezielte Änderungen einzelner Felder).
    pub(crate) fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let conn = self.core.conn();
        let mut settings = load_settings(&conn)?;
        change(&mut settings);
        save_settings(&conn, settings)
    }
}

pub(crate) fn save_settings(conn: &Connection, settings: Settings) -> Result<Settings> {
    {
        validate_pattern(&settings.number_format)?;
        validate_payment_methods(&settings.payment_methods)?;
        validate_design(&settings.design)?;
        validate_pattern(&settings.customer_number_format).map_err(|_| {
            CoreError::invalid(
                "customerNumberFormat",
                "Laufnummer {NNNN} fehlt oder Format ungültig",
            )
        })?;
        if !settings.project_number_format.trim().is_empty() {
            validate_pattern(&settings.project_number_format).map_err(|_| {
                CoreError::invalid(
                    "projectNumberFormat",
                    "Laufnummer {NNNN} fehlt oder Format ungültig",
                )
            })?;
        }
        for (field, pattern) in [
            ("offerNumberFormat", &settings.offer_number_format),
            (
                "confirmationNumberFormat",
                &settings.confirmation_number_format,
            ),
        ] {
            validate_pattern(pattern).map_err(|_| {
                CoreError::invalid(field, "Laufnummer {NNNN} fehlt oder Format ungültig")
            })?;
        }
        for (field, n) in [
            ("nextOfferNumber", settings.next_offer_number),
            ("nextConfirmationNumber", settings.next_confirmation_number),
        ] {
            if n == 0 {
                return Err(CoreError::invalid(field, "muss mindestens 1 sein"));
            }
        }
        if !(1..=365).contains(&settings.offer_valid_days) {
            return Err(CoreError::invalid(
                "offerValidDays",
                "Zwischen 1 und 365 Tagen",
            ));
        }
        if settings.next_project_number == 0 {
            return Err(CoreError::invalid(
                "nextProjectNumber",
                "muss mindestens 1 sein",
            ));
        }
        if settings.next_customer_number == 0 {
            return Err(CoreError::invalid(
                "nextCustomerNumber",
                "muss mindestens 1 sein",
            ));
        }
        if settings.yearly_reset
            && !settings.number_format.contains("{YYYY}")
            && !settings.number_format.contains("{YY}")
        {
            return Err(CoreError::invalid(
                "yearlyReset",
                "Jährlicher Neustart braucht das Jahr ({YYYY} oder {YY}) im Nummernformat, sonst wiederholen sich Nummern",
            ));
        }
        let json = serde_json::to_string(&settings)?;
        conn.execute(
            "INSERT INTO settings (id, data, updated_at) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at",
            params![json, ts(now())],
        )?;
        Ok(settings)
    }
}

impl SettingsService<'_> {
    pub fn set_logo(&self, source: &Path) -> Result<Settings> {
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "svg"))
            .ok_or_else(|| CoreError::invalid("logoFile", "Logo muss PNG, JPG oder SVG sein"))?;
        let name = format!("logo.{ext}");
        let target = self.core.data_dir().join(&name);
        if source != target {
            std::fs::copy(source, &target)?;
        }
        self.update(|s| s.logo_file = Some(name))
    }

    pub fn clear_logo(&self) -> Result<Settings> {
        self.update(|s| s.logo_file = None)
    }

    pub fn sequence(&self) -> Result<NumberSequence> {
        load_sequence(&self.core.conn())
    }

    pub fn set_next_number(&self, next: u32) -> Result<NumberSequence> {
        if next == 0 {
            return Err(CoreError::invalid("nextNumber", "muss mindestens 1 sein"));
        }
        let conn = self.core.conn();
        conn.execute(
            "UPDATE number_sequence SET next_number = ?1 WHERE id = 1",
            params![next],
        )?;
        load_sequence(&conn)
    }
}
