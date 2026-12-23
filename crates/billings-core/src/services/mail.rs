use super::Core;
use crate::error::{CoreError, Result};
use crate::mail::template::render;
use crate::mail::{MailClient, MailDraft, MailSettings};
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};
use rust_decimal::Decimal;
use uuid::Uuid;

pub struct MailService<'a> {
    pub(crate) core: &'a Core,
}

fn de_date(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

/// `1.234,56 €`
fn de_euro(v: Decimal) -> String {
    let v = crate::money::round2(v);
    let neg = v.is_sign_negative() && !v.is_zero();
    let plain = format!("{:.2}", v.abs());
    let (int, frac) = plain.split_once('.').unwrap_or((&plain, "00"));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{}{grouped},{frac} €", if neg { "-" } else { "" })
}

fn clean(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn recipients(email: &str) -> Vec<String> {
    clean(Some(email.to_string())).into_iter().collect()
}

impl MailService<'_> {
    /// Wahl dieses Rechners; ohne gespeicherte Wahl: kein Mailprogramm.
    pub fn settings(&self) -> Result<MailSettings> {
        let stored = self
            .core
            .conn()
            .query_row(
                "SELECT client, account, offer_account FROM mail_settings WHERE machine_id = ?1",
                [self.core.machine_id().to_string()],
                |r| {
                    Ok(MailSettings {
                        client: r.get(0)?,
                        account: r.get(1)?,
                        offer_account: r.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(stored.unwrap_or_default())
    }

    /// Ohne Mailprogramm werden auch die Konten verworfen.
    pub fn set_settings(&self, settings: MailSettings) -> Result<MailSettings> {
        let client = clean(settings.client);
        let account = client.as_ref().and_then(|_| clean(settings.account));
        let offer_account = client.as_ref().and_then(|_| clean(settings.offer_account));
        self.core.conn().execute(
            "INSERT INTO mail_settings (machine_id, client, account, offer_account)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(machine_id) DO UPDATE SET client = excluded.client,
               account = excluded.account, offer_account = excluded.offer_account",
            params![
                self.core.machine_id().to_string(),
                client,
                account,
                offer_account
            ],
        )?;
        Ok(MailSettings {
            client,
            account,
            offer_account,
        })
    }

    /// Baut die Mail zu einer gestellten Rechnung aus der Vorlage; das PDF ist der Anhang.
    pub fn prepare_invoice(&self, id: Uuid) -> Result<MailDraft> {
        let inv = self.core.invoices().get(id)?;
        let (Some(file), Some(snap)) = (inv.pdf_file.as_ref(), inv.snapshot.as_ref()) else {
            return Err(CoreError::invalid(
                "pdfFile",
                "Nur gestellte Rechnungen können per Mail gesendet werden",
            ));
        };
        let settings = self.core.settings().get()?;
        let vars = [
            ("Nummer", snap.number.clone()),
            ("Kunde", snap.buyer.display_name()),
            ("Betrag", de_euro(inv.amount_due)),
            ("Datum", de_date(snap.invoice_date)),
            ("Faellig", de_date(snap.due_date)),
            ("Firma", snap.seller.name.clone()),
        ];
        Ok(MailDraft {
            to: recipients(&snap.buyer.email),
            subject: render(&settings.invoice_mail_subject, &vars),
            body: render(&settings.invoice_mail_body, &vars),
            attachment: self.core.data_dir().join(file),
            account: self.settings()?.account,
        })
    }

    /// Baut die Mail zu einem abgeschlossenen Angebot; das PDF wird dafür unter
    /// `mail/` im Datenverzeichnis abgelegt, damit das Mailprogramm es lesen kann.
    pub fn prepare_offer(&self, id: Uuid) -> Result<MailDraft> {
        let offers = self.core.offers();
        let (snap, draft) = offers.preview_snapshot(id)?;
        if draft {
            return Err(CoreError::invalid(
                "status",
                "Nur abgeschlossene Angebote können per Mail gesendet werden",
            ));
        }
        let attachment = self
            .core
            .data_dir()
            .join("mail")
            .join(offers.suggested_file_name(id)?);
        offers.export_pdf(id, &attachment)?;
        let settings = self.core.settings().get()?;
        let vars = [
            ("Nummer", snap.number.clone()),
            ("Kunde", snap.buyer.display_name()),
            ("Betrag", de_euro(snap.totals.gross_total)),
            ("Datum", de_date(snap.invoice_date)),
            ("Gueltig", snap.valid_until.map(de_date).unwrap_or_default()),
            ("Firma", snap.seller.name.clone()),
        ];
        Ok(MailDraft {
            to: recipients(&snap.buyer.email),
            subject: render(&settings.offer_mail_subject, &vars),
            body: render(&settings.offer_mail_body, &vars),
            attachment,
            account: {
                let own = self.settings()?;
                own.offer_account.or(own.account)
            },
        })
    }

    /// Übergibt die Angebotsmail an das Mailprogramm. Sendet nicht.
    pub fn compose_offer(&self, id: Uuid, client: &dyn MailClient) -> Result<()> {
        let draft = self.prepare_offer(id)?;
        client.compose(&draft)?;
        Ok(())
    }

    /// Übergibt die Rechnungsmail an das Mailprogramm. Sendet nicht.
    pub fn compose_invoice(&self, id: Uuid, client: &dyn MailClient) -> Result<()> {
        let draft = self.prepare_invoice(id)?;
        client.compose(&draft)?;
        Ok(())
    }
}
