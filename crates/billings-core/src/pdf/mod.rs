pub(crate) mod document;
pub mod report;

pub use document::{country_name, fmt_date, fmt_decimal, fmt_iban, fmt_money};

use crate::error::{CoreError, Result};
use crate::model::customer::{Customer, EInvoiceFormat};
use crate::model::invoice::{Invoice, InvoiceSnapshot};
use crate::model::settings::Settings;
use crate::tax::TaxMode;
use std::sync::OnceLock;
use typst::foundations::{Bytes, Dict, IntoValue};
use typst_as_lib::TypstEngine;
use typst_as_lib::TypstTemplateMainFile;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

static TEMPLATE: &str = include_str!("invoice.typ");
static FONTS: [&[u8]; 19] = [
    include_bytes!("../../assets/fonts/SourceSans3-Regular.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-Semibold.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-Bold.otf"),
    include_bytes!("../../assets/fonts/SourceSans3-It.otf"),
    include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../assets/fonts/IBMPlexSans-Italic.ttf"),
    include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/IBMPlexSans-Bold.ttf"),
    include_bytes!("../../assets/fonts/Barlow-Regular.ttf"),
    include_bytes!("../../assets/fonts/Barlow-Italic.ttf"),
    include_bytes!("../../assets/fonts/Barlow-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Barlow-Bold.ttf"),
    include_bytes!("../../assets/fonts/Lato-Regular.ttf"),
    include_bytes!("../../assets/fonts/Lato-Italic.ttf"),
    include_bytes!("../../assets/fonts/Lato-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Lato-Bold.ttf"),
    include_bytes!("../../assets/fonts/LibreBaskerville-Regular.ttf"),
    include_bytes!("../../assets/fonts/LibreBaskerville-Italic.ttf"),
    include_bytes!("../../assets/fonts/LibreBaskerville-Bold.ttf"),
];

const LETTERHEAD_CHECK: &str = r#"#set document(title: "Briefpapier", date: datetime(year: 2026, month: 1, day: 1))
#set page(paper: "a4", margin: 0pt)
#image(sys.inputs.img, format: sys.inputs.fmt, width: 100%, height: 100%, fit: "contain")
"#;

/// Prüft, ob ein Briefpapier-Asset in einem PDF/A-3b-Export verwendbar ist.
pub(crate) fn check_letterhead(bytes: &[u8], format: &str) -> Result<()> {
    static CHECK: OnceLock<TypstEngine<TypstTemplateMainFile>> = OnceLock::new();
    let engine = CHECK.get_or_init(|| TypstEngine::builder().main_file(LETTERHEAD_CHECK).build());
    let mut inputs = Dict::new();
    inputs.insert("img".into(), Bytes::new(bytes.to_vec()).into_value());
    inputs.insert("fmt".into(), format.into_value());
    let doc: PagedDocument = engine
        .compile_with_input(inputs)
        .output
        .map_err(|_| CoreError::Pdf("Das Briefpapier lässt sich nicht setzen".into()))?;
    let options = PdfOptions {
        standards: PdfStandards::new(&[PdfStandard::A_3b])
            .map_err(|e| CoreError::Pdf(format!("{e:?}")))?,
        ..Default::default()
    };
    typst_pdf::pdf(&doc, &options)
        .map(|_| ())
        .map_err(|_| CoreError::Pdf("Das Briefpapier ist nicht PDF/A-tauglich".into()))
}

fn engine() -> &'static TypstEngine<TypstTemplateMainFile> {
    static ENGINE: OnceLock<TypstEngine<TypstTemplateMainFile>> = OnceLock::new();
    ENGINE.get_or_init(|| {
        TypstEngine::builder()
            .main_file(TEMPLATE)
            .fonts(FONTS)
            .build()
    })
}

fn payments(
    inv: &Invoice,
    settings: &Settings,
    number: &str,
) -> Vec<crate::model::invoice::SnapshotPayment> {
    use crate::model::settings::PaymentKind;
    let gross = crate::model::invoice::amount_due(&inv.totals, &inv.deductions);
    let remittance = if number.is_empty() {
        "Rechnung".to_string()
    } else {
        format!("Rechnung {number}")
    };
    inv.payment_method_ids
        .iter()
        .filter_map(|id| settings.payment_methods.iter().find(|m| m.id == *id))
        .map(|m| crate::model::invoice::SnapshotPayment {
            kind: m.kind,
            label: m.label.clone(),
            account_holder: m.account_holder.clone(),
            iban: crate::payment::compact_iban(&m.iban),
            bic: m.bic.clone(),
            bank_name: m.bank_name.clone(),
            paypal_me: m.paypal_me.clone(),
            qr_payload: match (m.show_qr, m.kind) {
                (false, _) => None,
                (true, PaymentKind::Bank) => crate::payment::epc_payload(m, gross, &remittance),
                (true, PaymentKind::Paypal) if gross > rust_decimal::Decimal::ZERO => {
                    Some(crate::payment::paypal_link(m, gross))
                }
                (true, PaymentKind::Paypal) => None,
            },
        })
        .collect()
}

pub fn build_snapshot(
    inv: &Invoice,
    customer: &Customer,
    settings: &Settings,
    number: &str,
    cancels_number: Option<&str>,
) -> InvoiceSnapshot {
    let has_zero_rate = inv
        .totals
        .groups
        .iter()
        .any(|g| g.category == crate::tax::TaxCategory::Z);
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
        unit_labels: settings
            .units
            .iter()
            .map(|u| (u.code.clone(), u.label.clone()))
            .collect(),
        totals: inv.totals.clone(),
        tax_note,
        currency: "EUR".into(),
        logo: None,
        design: None,
        letterheads: None,
        payments: payments(inv, settings, number),
        e_invoice: match customer.e_invoice_format {
            EInvoiceFormat::Xrechnung => Some(EInvoiceFormat::Xrechnung),
            EInvoiceFormat::Zugferd if settings.zugferd => Some(EInvoiceFormat::Zugferd),
            EInvoiceFormat::Zugferd => None,
        },
        project: None,
        time_report: None,
        billing_increment: None,
        document: Default::default(),
        valid_until: None,
        offer_number: None,
        offer_date: None,
        deductions: inv.deductions.clone(),
        payment_plan: Vec::new(),
        custom_fields: Vec::new(),
    }
}

/// Zeilen des Infoblocks (Beschriftung, Wert), wie sie gedruckt werden.
pub fn info_rows(snap: &InvoiceSnapshot, draft: bool) -> Vec<[String; 2]> {
    document::render_data(snap, draft).info
}

/// Nur für Regressionstests: rendert mit einer anderen Vorlage (z. B. der vor dem Design-Feature).
#[doc(hidden)]
pub fn render_svg_with_template(
    template: &'static str,
    snap: &InvoiceSnapshot,
    logo: Option<(&[u8], &str)>,
    draft: bool,
) -> Result<Vec<String>> {
    let engine = TypstEngine::builder()
        .main_file(template)
        .fonts(FONTS)
        .build();
    let doc = compile_with(&engine, snap, logo, draft, None)?;
    let options = typst_svg::SvgOptions::default();
    Ok(doc
        .pages()
        .iter()
        .map(|p| typst_svg::svg(p, &options))
        .collect())
}

fn compile(
    snap: &InvoiceSnapshot,
    logo: Option<(&[u8], &str)>,
    draft: bool,
    xml: Option<&str>,
) -> Result<PagedDocument> {
    compile_with(engine(), snap, logo, draft, xml)
}

fn compile_with(
    engine: &TypstEngine<TypstTemplateMainFile>,
    snap: &InvoiceSnapshot,
    logo: Option<(&[u8], &str)>,
    draft: bool,
    xml: Option<&str>,
) -> Result<PagedDocument> {
    let data = serde_json::to_string(&document::render_data(snap, draft))?;
    let mut inputs = Dict::new();
    inputs.insert("data".into(), data.into_value());
    let design = snap.design.clone().unwrap_or_default();
    inputs.insert("font".into(), design.font.family().into_value());
    inputs.insert(
        "design".into(),
        serde_json::to_string(&design)?.into_value(),
    );
    if let Some(xml) = xml {
        inputs.insert(
            "xml".into(),
            Bytes::new(xml.as_bytes().to_vec()).into_value(),
        );
    }
    let qrs: Vec<typst::foundations::Value> = snap
        .payments
        .iter()
        .filter_map(|p| p.qr_payload.as_deref())
        .filter_map(crate::payment::qr_svg)
        .map(|svg| Bytes::new(svg.into_bytes()).into_value())
        .collect();
    inputs.insert(
        "qrs".into(),
        typst::foundations::Array::from(qrs.as_slice()).into_value(),
    );
    if let Some(lh) = &snap.letterheads {
        for (key, asset) in [
            ("letterhead_first", &lh.first),
            ("letterhead_following", &lh.following),
        ] {
            if let Some(a) = asset {
                inputs.insert(key.into(), Bytes::new(a.bytes()).into_value());
                inputs.insert(
                    format!("{key}_format").as_str().into(),
                    a.format.as_str().into_value(),
                );
            }
        }
    }
    if let Some((bytes, format)) = logo {
        inputs.insert("logo".into(), Bytes::new(bytes.to_vec()).into_value());
        inputs.insert("logo_format".into(), format.into_value());
    }
    engine
        .compile_with_input(inputs)
        .output
        .map_err(|e| CoreError::Pdf(format!("{e:?}")))
}

pub fn render_pdf(
    snap: &InvoiceSnapshot,
    logo: Option<(&[u8], &str)>,
    draft: bool,
) -> Result<Vec<u8>> {
    let profile = match (draft, snap.e_invoice) {
        (false, Some(EInvoiceFormat::Xrechnung)) => Some(crate::einvoice::Profile::XRechnung),
        (false, Some(EInvoiceFormat::Zugferd)) => Some(crate::einvoice::Profile::En16931),
        _ => None,
    };
    let xml = profile.map(|p| crate::einvoice::cii_xml(snap, p));
    let doc = compile(snap, logo, draft, xml.as_deref())?;
    let options = PdfOptions {
        standards: PdfStandards::new(&[PdfStandard::A_3b])
            .map_err(|e| CoreError::Pdf(format!("{e:?}")))?,
        ..Default::default()
    };
    let pdf = typst_pdf::pdf(&doc, &options).map_err(|e| CoreError::Pdf(format!("{e:?}")))?;
    match profile {
        Some(p) => factur_x_xmp(pdf, p.factur_x_level()),
        None => Ok(pdf),
    }
}

const FX_NS: &str = "urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#";

fn factur_x_xmp(pdf: Vec<u8>, level: &str) -> Result<Vec<u8>> {
    let err = |e: &dyn std::fmt::Display| CoreError::Pdf(format!("XMP: {e}"));
    let mut doc = lopdf::Document::load_mem(&pdf).map_err(|e| err(&e))?;
    let meta_ref = doc
        .catalog()
        .and_then(|c| c.get(b"Metadata"))
        .and_then(|m| m.as_reference())
        .map_err(|e| err(&e))?;
    let stream = doc
        .get_object_mut(meta_ref)
        .and_then(|o| o.as_stream_mut())
        .map_err(|e| err(&e))?;
    let content = stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone());
    let xmp = String::from_utf8(content).map_err(|e| err(&e))?;
    let property = |name: &str, desc: &str| {
        format!(
            r#"<rdf:li rdf:parseType="Resource"><pdfaProperty:name>{name}</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>{desc}</pdfaProperty:description></rdf:li>"#
        )
    };
    let schema = format!(
        r#"<rdf:li rdf:parseType="Resource"><pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema><pdfaSchema:namespaceURI>{FX_NS}</pdfaSchema:namespaceURI><pdfaSchema:prefix>fx</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq>{}{}{}{}</rdf:Seq></pdfaSchema:property></rdf:li>"#,
        property("DocumentFileName", "The name of the embedded XML document"),
        property(
            "DocumentType",
            "The type of the hybrid document in capital letters, e.g. INVOICE or ORDER"
        ),
        property(
            "Version",
            "The actual version of the standard applying to the embedded XML document"
        ),
        property(
            "ConformanceLevel",
            "The conformance level of the embedded XML document"
        ),
    );
    let description = format!(
        r#"<rdf:Description rdf:about="" xmlns:fx="{FX_NS}"><fx:DocumentType>INVOICE</fx:DocumentType><fx:DocumentFileName>factur-x.xml</fx:DocumentFileName><fx:Version>1.0</fx:Version><fx:ConformanceLevel>{level}</fx:ConformanceLevel></rdf:Description>"#
    );
    let bag_end = "</rdf:Bag></pdfaExtension:schemas>";
    if !xmp.contains(bag_end) || !xmp.contains("</rdf:RDF>") {
        return Err(CoreError::Pdf("XMP: unerwartetes Format".into()));
    }
    let xmp = xmp
        .replacen(bag_end, &format!("{schema}{bag_end}"), 1)
        .replacen("</rdf:RDF>", &format!("{description}</rdf:RDF>"), 1);
    stream.set_plain_content(xmp.into_bytes());
    stream.dict.remove(b"Filter");
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| err(&e))?;
    Ok(out)
}

pub fn render_svg(
    snap: &InvoiceSnapshot,
    logo: Option<(&[u8], &str)>,
    draft: bool,
) -> Result<Vec<String>> {
    let doc = compile(snap, logo, draft, None)?;
    let options = typst_svg::SvgOptions::default();
    Ok(doc
        .pages()
        .iter()
        .map(|p| typst_svg::svg(p, &options))
        .collect())
}
