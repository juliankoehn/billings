use super::Core;
use crate::error::{CoreError, Result};
use crate::model::design::{AssetRef, InvoiceDesign, LetterheadSlot};
use crate::model::settings::Settings;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use uuid::Uuid;

type Logo = (Vec<u8>, String);

const MAX_LETTERHEAD_BYTES: u64 = 10 * 1024 * 1024;

pub struct DesignService<'a> {
    pub(crate) core: &'a Core,
}

fn field(slot: LetterheadSlot) -> &'static str {
    match slot {
        LetterheadSlot::First => "design.letterheadFirst",
        LetterheadSlot::Following => "design.letterheadFollowing",
    }
}

impl DesignService<'_> {
    fn asset_path(&self, r: &AssetRef) -> Option<PathBuf> {
        let safe = !r.sha256.is_empty()
            && r.sha256.chars().all(|c| c.is_ascii_hexdigit())
            && matches!(r.format.as_str(), "svg" | "png");
        safe.then(|| {
            self.core
                .data_dir()
                .join("assets")
                .join(format!("{}.{}", r.sha256, r.format))
        })
    }

    pub fn load_asset(&self, r: &AssetRef) -> Option<Vec<u8>> {
        std::fs::read(self.asset_path(r)?).ok()
    }

    pub fn set_letterhead(&self, slot: LetterheadSlot, source: &Path) -> Result<Settings> {
        let field = field(slot);
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| matches!(e.as_str(), "pdf" | "png" | "jpg" | "jpeg"))
            .ok_or_else(|| CoreError::invalid(field, "Briefpapier muss PDF, PNG oder JPG sein"))?;
        if std::fs::metadata(source)?.len() > MAX_LETTERHEAD_BYTES {
            return Err(CoreError::invalid(
                field,
                "Briefpapier ist größer als 10 MB",
            ));
        }
        let bytes = std::fs::read(source)?;
        let asset = crate::letterhead::convert_letterhead(&bytes, &ext).map_err(|e| {
            let reason = match e {
                CoreError::Pdf(r) => r,
                _ => "Die Datei konnte nicht verarbeitet werden".to_string(),
            };
            CoreError::invalid(
                field,
                format!("Briefpapier konnte nicht übernommen werden: {reason}"),
            )
        })?;

        let r = AssetRef {
            sha256: hex::encode(Sha256::digest(&asset.bytes)),
            format: asset.format.into(),
        };
        let path = self.asset_path(&r).expect("valid asset ref");
        if !path.exists() {
            std::fs::create_dir_all(path.parent().expect("assets dir"))?;
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, &asset.bytes)?;
            std::fs::rename(&tmp, &path)?;
        }

        self.core.settings().update(|s| match slot {
            LetterheadSlot::First => s.design.letterhead_first = Some(r),
            LetterheadSlot::Following => s.design.letterhead_following = Some(r),
        })
    }

    /// Entfernt das Briefpapier. Ohne Seite-1-Briefpapier müssen Kopf und Fuß wieder sichtbar sein.
    pub fn clear_letterhead(&self, slot: LetterheadSlot) -> Result<Settings> {
        self.core.settings().update(|s| match slot {
            LetterheadSlot::First => {
                s.design.letterhead_first = None;
                s.design.show_header = true;
                s.design.show_footer = true;
            }
            LetterheadSlot::Following => s.design.letterhead_following = None,
        })
    }
}

impl DesignService<'_> {
    /// Beispielrechnung mit echten Firmendaten und dem übergebenen (ungespeicherten) Design.
    fn sample_snapshot(
        &self,
        design: &InvoiceDesign,
    ) -> Result<(crate::model::invoice::InvoiceSnapshot, Option<Logo>)> {
        use crate::model::customer::{Customer, EInvoiceFormat};
        use crate::model::invoice::{Invoice, InvoiceKind, InvoiceStatus, Line, ServiceTime};
        use crate::tax::TaxMode;
        use rust_decimal_macros::dec;

        crate::services::settings::validate_design(design)?;
        let mut settings = self.core.settings().get()?;
        settings.design = design.clone();

        let now = crate::model::now();
        let today = chrono::Local::now().date_naive();
        let customer = Customer {
            id: Uuid::nil(),
            customer_number: "K-0001".into(),
            company_name: "Muster GmbH".into(),
            contact_name: String::new(),
            street: "Musterstraße 1".into(),
            postal_code: "50667".into(),
            city: "Köln".into(),
            country: "DE".into(),
            email: String::new(),
            vat_id: String::new(),
            leitweg_id: String::new(),
            note: String::new(),
            tax_mode: TaxMode::Domestic,
            payment_days: None,
            payment_method_ids: None,
            e_invoice_format: EInvoiceFormat::default(),
            created_at: now,
            updated_at: now,
            kind: Default::default(),
            company_id: None,
            first_name: String::new(),
            last_name: String::new(),
            position: String::new(),
            phone: String::new(),
            mobile: String::new(),
            status_id: None,
            tag_ids: Vec::new(),
            other_companies: Vec::new(),
            main_company_details: None,
        };
        let line = |position: u32, title: &str, description: &str, qty, unit: &str, price| Line {
            id: Uuid::nil(),
            position,
            article_id: None,
            title: title.into(),
            description: description.into(),
            quantity: qty,
            unit_code: unit.into(),
            unit_price: price,
            tax_rate: dec!(19),
            net: crate::money::round2(qty * price),
            time_entry_ids: Vec::new(),
            offer_line_id: None,
            kind: Default::default(),
            optional: false,
            quantity_locked: false,
        };
        let lines = vec![
            line(
                1,
                "Beratung Softwarearchitektur",
                "Workshop und Konzeptpapier",
                dec!(8),
                "HUR",
                dec!(180),
            ),
            line(
                2,
                "Entwicklung Schnittstelle",
                "",
                dec!(12),
                "HUR",
                dec!(180),
            ),
            line(3, "Beirat", "", dec!(1), "MON", dec!(1500)),
        ];
        let totals = crate::calc::compute_totals(
            &crate::services::invoice::calc_inputs(&lines),
            TaxMode::Domestic,
            settings.small_business,
        );
        let payment_days = settings.default_payment_days;
        let inv = Invoice {
            id: Uuid::nil(),
            status: InvoiceStatus::Draft,
            kind: InvoiceKind::Invoice,
            number: None,
            cancels_id: None,
            cancelled_by_id: None,
            customer_id: customer.id,
            attention_id: None,
            invoice_date: today,
            service_time: ServiceTime::Date { date: today },
            payment_days,
            due_date: today + chrono::Days::new(payment_days.into()),
            buyer_reference: String::new(),
            order_reference: String::new(),
            intro_text: settings.intro_text.clone(),
            closing_text: settings.closing_text.clone(),
            lines,
            totals,
            payment_method_ids: settings
                .payment_methods
                .iter()
                .filter(|m| m.default_on)
                .map(|m| m.id)
                .collect(),
            customer_name: customer.display_name(),
            project_id: None,
            project_name: None,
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
            created_at: now,
            updated_at: now,
        };
        let mut snap = crate::pdf::build_snapshot(&inv, &customer, &settings, "2026-0001", None);
        snap.e_invoice = None;
        crate::services::invoice::attach_design(self.core, &settings, &mut snap, false)?;
        let logo = crate::services::invoice::load_logo(self.core, &settings);
        Ok((snap, logo))
    }

    pub fn preview(&self, design: &InvoiceDesign) -> Result<Vec<String>> {
        let (snap, logo) = self.sample_snapshot(design)?;
        crate::pdf::render_svg(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            false,
        )
    }

    pub fn preview_pdf(&self, design: &InvoiceDesign) -> Result<Vec<u8>> {
        let (snap, logo) = self.sample_snapshot(design)?;
        crate::pdf::render_pdf(
            &snap,
            logo.as_ref().map(|(b, f)| (b.as_slice(), f.as_str())),
            false,
        )
    }
}
