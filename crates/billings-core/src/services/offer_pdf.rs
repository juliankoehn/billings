//! Angebote und Auftragsbestätigungen werden über dieselbe Druckvorlage wie Rechnungen
//! ausgegeben: sie werden dafür in einen `InvoiceSnapshot` mit passendem `DocumentType` übersetzt.

use super::Core;
use super::custom_fields::snapshot_fields;
use super::customer::document_buyer;
use super::invoice::{resolve_texts, unknown_placeholder_issues};
use super::offer::{OfferService, load_offer};
use super::settings::load_settings;
use crate::custom_text::{
    PlaceholderValues, attention_values, document_values, placeholder_values,
};
use crate::error::{CoreError, Result};
use crate::model::custom::CustomModel;
use crate::model::customer::Customer;
use crate::model::invoice::{
    DocumentType, Invoice, InvoiceKind, InvoiceSnapshot, InvoiceStatus, Line, ServiceTime,
    SnapshotProject,
};
use crate::model::offer::{Offer, OfferSnapshot, OfferStatus};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

/// Empfänger wie beim Annehmen eingefroren, sonst der aktuelle samt Ansprechpartner.
pub(crate) fn offer_customer(conn: &Connection, offer: &Offer) -> Result<Customer> {
    let snapshot: Option<String> = conn
        .query_row(
            "SELECT snapshot FROM offers WHERE id = ?1",
            [offer.id.to_string()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    match snapshot {
        Some(json) => Ok(serde_json::from_str::<OfferSnapshot>(&json)?.customer),
        None => document_buyer(conn, offer.customer_id, offer.attention_id),
    }
}

pub(crate) struct DocumentText<'a> {
    pub document: DocumentType,
    pub number: &'a str,
    pub date: NaiveDate,
    pub intro: &'a str,
    pub closing: &'a str,
    /// Unbekannte Platzhalter sind ein Fehler (Auftragsbestätigung), sonst bleibt der Text
    /// unaufgelöst (Vorschau).
    pub strict: bool,
}

/// Datensätze, deren eigene Felder auf dem Angebot erscheinen: Kontakt, Projekt (falls
/// zugeordnet) und das Angebot selbst, in dieser Reihenfolge.
pub(crate) fn offer_custom_records(offer: &Offer) -> [(CustomModel, Option<Uuid>); 3] {
    [
        (CustomModel::Customer, Some(offer.customer_id)),
        (CustomModel::Project, offer.project_id),
        (CustomModel::Offer, Some(offer.id)),
    ]
}

/// Snapshot der Annahme; `None`, solange das Angebot nicht angenommen ist.
fn frozen_snapshot(conn: &Connection, offer: &Offer) -> Result<Option<OfferSnapshot>> {
    let snapshot: Option<String> = conn
        .query_row(
            "SELECT snapshot FROM offers WHERE id = ?1",
            [offer.id.to_string()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(match snapshot {
        Some(json) => Some(serde_json::from_str::<OfferSnapshot>(&json)?),
        None => None,
    })
}

/// Setzt die eigenen Felder von Kontakt, Projekt und Angebot ins Dokument und löst die
/// Platzhalter in Einleitungs- und Schlusstext auf. Ein angenommenes Angebot liest sie aus
/// seinem Snapshot, sonst aus dem aktuellen Stand; das Angebot selbst zeigt dann die beim
/// Annehmen aufgelösten Texte und löst nichts neu auf. Gibt die unbekannten Platzhalter
/// zurück; `strict` macht sie zum Fehler, sonst bleibt der betroffene Text unaufgelöst.
pub(crate) fn attach_offer_custom(
    conn: &Connection,
    offer: &Offer,
    snap: &mut InvoiceSnapshot,
    strict: bool,
) -> Result<Vec<String>> {
    let records = offer_custom_records(offer);
    let values = match frozen_snapshot(conn, offer)? {
        Some(OfferSnapshot {
            custom_fields,
            resolved_intro: Some(intro),
            resolved_closing: Some(closing),
            ..
        }) if snap.document == DocumentType::Offer => {
            snap.custom_fields = custom_fields;
            snap.intro_text = intro;
            snap.closing_text = closing;
            return Ok(Vec::new());
        }
        Some(frozen) => {
            // Bekannt sind die heutigen und die eingefrorenen Felder; Werte nur aus dem Snapshot.
            let mut map = placeholder_values(conn, &records, &snap.currency)?.0;
            map.values_mut().for_each(|v| *v = None);
            for f in &frozen.custom_fields {
                map.insert(
                    format!("{}.{}", f.model.placeholder_prefix(), f.key),
                    Some(f.value.clone()),
                );
            }
            snap.custom_fields = frozen.custom_fields;
            // Der Ansprechpartner ist nicht eingefroren: er wird wie bei der Annahme gesetzt
            // aus seinem aktuellen Stand gelesen.
            map.extend(
                attention_values(
                    conn,
                    Some(offer.customer_id),
                    offer.attention_id,
                    &snap.currency,
                )?
                .0,
            );
            PlaceholderValues(map)
        }
        None => {
            snap.custom_fields = snapshot_fields(conn, &records, &snap.currency)?;
            document_values(conn, &records, offer.attention_id, &snap.currency)?
        }
    };
    let unknown = resolve_texts(&values, &mut snap.intro_text, &mut snap.closing_text);
    if strict && !unknown.is_empty() {
        return Err(CoreError::Validation(unknown_placeholder_issues(&unknown)));
    }
    Ok(unknown.into_iter().flat_map(|(_, u)| u).collect())
}

/// Übersetzt ein Angebot in die Druckdaten. Für die Auftragsbestätigung entfallen
/// nicht beauftragte optionale Positionen; beauftragte werden zu normalen Positionen.
pub(crate) fn offer_snapshot(
    core: &Core,
    conn: &Connection,
    offer: &Offer,
    text: DocumentText,
) -> Result<InvoiceSnapshot> {
    let customer = offer_customer(conn, offer)?;
    let settings = load_settings(conn)?;
    let confirmation = text.document == DocumentType::OrderConfirmation;
    let lines: Vec<Line> = offer
        .lines
        .iter()
        .filter(|l| !confirmation || !l.optional || l.accepted)
        .map(|l| Line {
            id: l.id,
            position: l.position,
            article_id: l.article_id,
            title: l.title.clone(),
            description: l.description.clone(),
            quantity: l.quantity,
            unit_code: l.unit_code.clone(),
            unit_price: l.unit_price,
            tax_rate: l.tax_rate,
            net: l.net,
            time_entry_ids: Vec::new(),
            offer_line_id: None,
            kind: l.kind,
            optional: l.optional && !confirmation,
            quantity_locked: false,
        })
        .collect();
    let carrier = Invoice {
        id: offer.id,
        status: InvoiceStatus::Draft,
        kind: InvoiceKind::Invoice,
        number: None,
        cancels_id: None,
        cancelled_by_id: None,
        customer_id: offer.customer_id,
        attention_id: offer.attention_id,
        invoice_date: text.date,
        service_time: ServiceTime::Date { date: text.date },
        payment_days: 0,
        due_date: text.date,
        buyer_reference: String::new(),
        order_reference: String::new(),
        intro_text: text.intro.to_string(),
        closing_text: text.closing.to_string(),
        lines,
        // Das Angebot zeigt immer die angebotene Summe, auch nach der Annahme.
        totals: if text.document == DocumentType::Offer {
            super::offer::offer_totals(
                &mut offer.lines.clone(),
                &customer,
                settings.small_business,
                false,
            )
        } else {
            offer.totals.clone()
        },
        payment_method_ids: Vec::new(),
        customer_name: offer.customer_name.clone(),
        project_id: offer.project_id,
        project_name: offer.project_name.clone(),
        time_report: false,
        offer_id: None,
        deductions: Vec::new(),
        amount_due: rust_decimal::Decimal::ZERO,
        snapshot: None,
        pdf_file: None,
        pdf_sha256: None,
        xml_file: None,
        issued_at: None,
        paid_on: None,
        created_at: offer.created_at,
        updated_at: offer.updated_at,
    };
    let mut snap = crate::pdf::build_snapshot(&carrier, &customer, &settings, text.number, None);
    snap.document = text.document;
    snap.payment_plan = offer.payment_plan.clone();
    snap.payments = Vec::new();
    snap.e_invoice = None;
    if text.document == DocumentType::Offer {
        snap.valid_until = Some(offer.valid_until);
    } else {
        snap.offer_number = offer.number.clone();
        snap.offer_date = Some(offer.offer_date);
    }
    snap.project = offer.project_name.clone().map(|name| SnapshotProject {
        name,
        number: offer_project_number(conn, offer).unwrap_or_default(),
    });
    attach_offer_custom(conn, offer, &mut snap, text.strict)?;
    super::invoice::attach_design(
        core,
        &settings,
        &mut snap,
        text.document != DocumentType::Offer,
    )?;
    let logo = super::invoice::load_logo(core, &settings);
    snap.logo = logo
        .as_ref()
        .map(|(b, f)| crate::model::invoice::SnapshotLogo::new(b, f));
    Ok(snap)
}

fn offer_project_number(conn: &Connection, offer: &Offer) -> Option<String> {
    let pid = offer.project_id?;
    super::project::load_project(conn, pid)
        .ok()
        .map(|p| p.number)
}

impl OfferService<'_> {
    pub(crate) fn preview_snapshot(&self, id: Uuid) -> Result<(InvoiceSnapshot, bool)> {
        let conn = self.core.conn();
        let offer = load_offer(&conn, id, chrono::Local::now().date_naive())?;
        let draft = offer.status == OfferStatus::Draft;
        let number = offer.number.clone().unwrap_or_default();
        let snap = offer_snapshot(
            self.core,
            &conn,
            &offer,
            DocumentText {
                document: DocumentType::Offer,
                number: &number,
                date: offer.offer_date,
                intro: &offer.intro_text,
                closing: &offer.closing_text,
                strict: false,
            },
        )?;
        Ok((snap, draft))
    }

    pub fn preview_svg(&self, id: Uuid) -> Result<Vec<String>> {
        let (snap, draft) = self.preview_snapshot(id)?;
        let logo = snap.logo.as_ref().map(|l| (l.bytes(), l.format.clone()));
        crate::pdf::render_svg(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            draft,
        )
    }

    pub fn suggested_file_name(&self, id: Uuid) -> Result<String> {
        let offer = self.get(id)?;
        let number = offer.number.unwrap_or_else(|| "Entwurf".into());
        Ok(format!("Angebot-{}.pdf", super::issue::file_name(&number)))
    }

    pub fn export_pdf(&self, id: Uuid, target: &std::path::Path) -> Result<()> {
        let pdf = self.preview_pdf(id)?;
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(target, pdf)?;
        Ok(())
    }

    pub fn preview_pdf(&self, id: Uuid) -> Result<Vec<u8>> {
        let (snap, draft) = self.preview_snapshot(id)?;
        let logo = snap.logo.as_ref().map(|l| (l.bytes(), l.format.clone()));
        crate::pdf::render_pdf(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            draft,
        )
    }
}
