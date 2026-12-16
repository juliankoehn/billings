use super::FONTS;
use crate::error::{CoreError, Result};
use serde::Serialize;
use std::sync::OnceLock;
use typst::foundations::{Dict, IntoValue};
use typst_as_lib::{TypstEngine, TypstTemplateMainFile};
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

static TEMPLATE: &str = include_str!("report.typ");

/// Fertig formatierte Druckdaten der Auswertung.
#[derive(Serialize)]
pub struct RenderReport {
    pub company: String,
    pub title: String,
    pub basis: String,
    pub filters: Vec<String>,
    pub created: String,
    /// Erstellungsdatum (Jahr, Monat, Tag); PDF/A verlangt ein Dokumentdatum.
    pub date: [i32; 3],
    pub totals: Vec<[String; 2]>,
    pub note: Option<String>,
    pub empty: bool,
    pub group_title: String,
    pub groups: Vec<[String; 5]>,
    pub bookings: Option<Vec<[String; 6]>>,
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

pub fn render(data: &RenderReport, font: &str, accent: &str) -> Result<Vec<u8>> {
    let mut inputs = Dict::new();
    inputs.insert("data".into(), serde_json::to_string(data)?.into_value());
    inputs.insert("font".into(), font.into_value());
    inputs.insert("accent".into(), accent.into_value());
    let doc = engine()
        .compile_with_input(inputs)
        .output
        .map_err(|e| CoreError::Pdf(format!("{e:?}")))?;
    let options = PdfOptions {
        standards: PdfStandards::new(&[PdfStandard::A_3b])
            .map_err(|e| CoreError::Pdf(format!("{e:?}")))?,
        ..Default::default()
    };
    typst_pdf::pdf(&doc, &options).map_err(|e| CoreError::Pdf(format!("{e:?}")))
}
