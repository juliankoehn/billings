use super::offer::{OfferService, load_offer, next_number};
use super::offer_pdf::{DocumentText, offer_snapshot};
use crate::error::{CoreError, Result};
use crate::model::invoice::DocumentType;
use crate::model::offer::{
    OfferStatus, OrderConfirmation, OrderConfirmationInput, OrderConfirmationSummary,
};
use crate::model::{now, parse_ts, parse_uuid, ts};
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, Row, params};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::str::FromStr;
use uuid::Uuid;

const COLUMNS: &str =
    "id, offer_id, number, date, intro_text, closing_text, pdf_file, pdf_sha256, created_at";

fn from_row(r: &Row) -> rusqlite::Result<OrderConfirmation> {
    Ok(OrderConfirmation {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        offer_id: parse_uuid(&r.get::<_, String>(1)?)?,
        number: r.get(2)?,
        date: NaiveDate::from_str(&r.get::<_, String>(3)?).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?,
        intro_text: r.get(4)?,
        closing_text: r.get(5)?,
        pdf_file: r.get(6)?,
        pdf_sha256: r.get(7)?,
        created_at: parse_ts(&r.get::<_, String>(8)?)?,
    })
}

pub(crate) fn confirmations_of(
    conn: &Connection,
    offer_id: Uuid,
) -> Result<Vec<OrderConfirmation>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM order_confirmations WHERE offer_id = ?1 ORDER BY created_at"
    ))?;
    let list = stmt
        .query_map([offer_id.to_string()], from_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(list)
}

pub(crate) fn summaries(
    conn: &Connection,
    offer_id: Uuid,
) -> Result<Vec<OrderConfirmationSummary>> {
    Ok(confirmations_of(conn, offer_id)?
        .into_iter()
        .map(|c| OrderConfirmationSummary {
            id: c.id,
            number: c.number,
            date: c.date,
        })
        .collect())
}

fn fill(text: &str, number: &str, date: NaiveDate) -> String {
    text.replace("{Nummer}", number)
        .replace("{Datum}", &date.format("%d.%m.%Y").to_string())
}

impl OfferService<'_> {
    /// Erstellt eine Auftragsbestätigung aus einem angenommenen Angebot; Nummer, Inhalt und
    /// PDF werden sofort eingefroren.
    pub fn confirm(
        &self,
        offer_id: Uuid,
        input: OrderConfirmationInput,
    ) -> Result<OrderConfirmation> {
        let mut conn = self.core.conn();
        let offer = load_offer(&conn, offer_id, input.date)?;
        if offer.status != OfferStatus::Accepted {
            return Err(CoreError::invalid(
                "status",
                "Nur angenommene Angebote können bestätigt werden",
            ));
        }
        // Gedruckt wird der eingefrorene Empfänger: er braucht eine Anschrift.
        super::customer::require_address(&super::offer_pdf::offer_customer(&conn, &offer)?)?;
        let offer_number = offer.number.clone().unwrap_or_default();
        let intro = fill(&input.intro_text, &offer_number, offer.offer_date);
        let closing = fill(&input.closing_text, &offer_number, offer.offer_date);
        let tx = conn.transaction()?;
        let number = next_number(
            &tx,
            "order_confirmations",
            |s| {
                (
                    &mut s.confirmation_number_format,
                    &mut s.next_confirmation_number,
                )
            },
            input.date,
        )?;
        let snap = offer_snapshot(
            self.core,
            &tx,
            &offer,
            DocumentText {
                document: DocumentType::OrderConfirmation,
                number: &number,
                date: input.date,
                intro: &intro,
                closing: &closing,
                strict: true,
            },
        )?;
        // Gespeichert wird der aufgelöste Text, wie er im PDF steht.
        let (intro, closing) = (snap.intro_text.clone(), snap.closing_text.clone());
        let logo = snap.logo.as_ref().map(|l| (l.bytes(), l.format.clone()));
        let pdf = crate::pdf::render_pdf(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            false,
        )?;
        let rel = PathBuf::from("confirmations")
            .join(input.date.year().to_string())
            .join(format!("{}.pdf", super::issue::file_name(&number)));
        let abs = self.core.data_dir().join(&rel);
        if abs.exists() {
            return Err(CoreError::Io(format!(
                "Datei existiert bereits: {}",
                abs.display()
            )));
        }
        std::fs::create_dir_all(abs.parent().unwrap())?;
        super::issue::write_durable(&abs, &pdf)?;
        let id = Uuid::now_v7();
        let stored = tx.execute(
            &format!("INSERT INTO order_confirmations ({COLUMNS}, snapshot) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
            params![
                id.to_string(),
                offer_id.to_string(),
                number,
                input.date.to_string(),
                intro,
                closing,
                rel.to_string_lossy(),
                hex::encode(Sha256::digest(&pdf)),
                ts(now()),
                serde_json::to_string(&snap)?
            ],
        );
        // Ohne Datenbankeintrag darf keine verwaiste PDF-Datei liegen bleiben.
        let committed = stored
            .map_err(CoreError::from)
            .and_then(|_| Ok(tx.commit()?));
        if let Err(e) = committed {
            let _ = std::fs::remove_file(&abs);
            return Err(e);
        }
        Ok(conn.query_row(
            &format!("SELECT {COLUMNS} FROM order_confirmations WHERE id = ?1"),
            [id.to_string()],
            from_row,
        )?)
    }

    pub fn confirmations(&self, offer_id: Uuid) -> Result<Vec<OrderConfirmation>> {
        confirmations_of(&self.core.conn(), offer_id)
    }

    pub fn confirmation_pdf_path(&self, id: Uuid) -> Result<PathBuf> {
        let file: Option<String> = self.core.conn().query_row(
            "SELECT pdf_file FROM order_confirmations WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )?;
        let file = file.ok_or_else(|| CoreError::invalid("pdfFile", "Kein PDF vorhanden"))?;
        Ok(self.core.data_dir().join(file))
    }
}
