mod document;

pub use document::{country_name, fmt_date, fmt_decimal, fmt_iban, fmt_money};

use crate::error::{CoreError, Result};
use crate::model::customer::Customer;
use crate::model::invoice::{Invoice, InvoiceSnapshot};
use crate::model::settings::Settings;
use crate::tax::TaxMode;
use std::sync::OnceLock;
use typst::foundations::{Bytes, Dict, IntoValue};
use typst_layout::PagedDocument;
use typst_as_lib::TypstEngine;
use typst_as_lib::TypstTemplateMainFile;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

static TEMPLATE: &str = include_str!("invoice.typ");
static FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/SourceSans3-Regular.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-Semibold.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-Bold.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-It.otf"),
];

fn engine() -> &'static TypstEngine<TypstTemplateMainFile> {
    static ENGINE: OnceLock<TypstEngine<TypstTemplateMainFile>> = OnceLock::new();
    ENGINE.get_or_init(|| TypstEngine::builder().main_file(TEMPLATE).fonts(FONTS).build())
}

pub fn build_snapshot(
    inv: &Invoice,
    customer: &Customer,
    settings: &Settings,
    number: &str,
    cancels_number: Option<&str>,
) -> InvoiceSnapshot {
    let has_zero_rate = inv.totals.groups.iter().any(|g| g.category == crate::tax::TaxCategory::Z);
    let tax_note = if settings.small_business {
        Some(settings.notes.small_business.clone())
    } else {
        match customer.tax_mode {
            TaxMode::Domestic if has_zero_rate && !settings.notes.zero_rate.trim().is_empty() => {
                Some(settings.notes.zero_rate.clone())
            }
            TaxMode::Domestic => None,
            TaxMode::EuReverseCharge => Some(settings.notes.reverse_charge.clone()),
            TaxMode::ThirdCountry => Some(settings.notes.third_country.clone()),
        }
    };
    InvoiceSnapshot {
        seller: settings.company.clone(),
        bank: settings.bank.clone(),
        small_business: settings.small_business,
        buyer: customer.clone(),
        number: number.to_string(),
        kind: inv.kind,
        cancels_number: cancels_number.map(str::to_string),
        invoice_date: inv.invoice_date,
        service_time: inv.service_time.clone(),
        due_date: inv.due_date,
        payment_days: inv.payment_days,
        buyer_reference: inv.buyer_reference.clone(),
        order_reference: inv.order_reference.clone(),
        intro_text: inv.intro_text.clone(),
        closing_text: inv.closing_text.clone(),
        lines: inv.lines.clone(),
        unit_labels: settings.units.iter().map(|u| (u.code.clone(), u.label.clone())).collect(),
        totals: inv.totals.clone(),
        tax_note,
        currency: "EUR".into(),
        logo: None,
    }
}

fn compile(snap: &InvoiceSnapshot, logo: Option<(&[u8], &str)>, draft: bool) -> Result<PagedDocument> {
    let data = serde_json::to_string(&document::render_data(snap, draft))?;
    let mut inputs = Dict::new();
    inputs.insert("data".into(), data.into_value());
    if let Some((bytes, format)) = logo {
        inputs.insert("logo".into(), Bytes::new(bytes.to_vec()).into_value());
        inputs.insert("logo_format".into(), format.into_value());
    }
    engine().compile_with_input(inputs).output.map_err(|e| CoreError::Pdf(format!("{e:?}")))
}

pub fn render_pdf(snap: &InvoiceSnapshot, logo: Option<(&[u8], &str)>, draft: bool) -> Result<Vec<u8>> {
    let doc = compile(snap, logo, draft)?;
    let options = PdfOptions {
        standards: PdfStandards::new(&[PdfStandard::A_3b]).map_err(|e| CoreError::Pdf(format!("{e:?}")))?,
        ..Default::default()
    };
    typst_pdf::pdf(&doc, &options).map_err(|e| CoreError::Pdf(format!("{e:?}")))
}

pub fn render_svg(snap: &InvoiceSnapshot, logo: Option<(&[u8], &str)>, draft: bool) -> Result<Vec<String>> {
    let doc = compile(snap, logo, draft)?;
    let options = typst_svg::SvgOptions::default();
    Ok(doc.pages().iter().map(|p| typst_svg::svg(p, &options)).collect())
}
