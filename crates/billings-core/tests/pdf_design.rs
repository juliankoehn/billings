mod common;
use billings_core::model::design::{FontChoice, InvoiceDesign, Layout, LogoPosition, TableStyle};
use billings_core::model::invoice::InvoiceSnapshot;
use billings_core::model::settings::Settings;
use billings_core::pdf::{build_snapshot, render_pdf};
use common::{d, line};
use rust_decimal_macros::dec;

const LOGO: &[u8] = include_bytes!("fixtures/logo.png");
const LAYOUTS: [Layout; 4] = [
    Layout::Classic,
    Layout::Modern,
    Layout::Minimal,
    Layout::Compact,
];
const FONTS: [FontChoice; 5] = [
    FontChoice::SourceSans3,
    FontChoice::IbmPlexSans,
    FontChoice::Barlow,
    FontChoice::Lato,
    FontChoice::LibreBaskerville,
];

fn settings() -> Settings {
    let mut s = Settings::default();
    s.company.name = "Julian Köhn Software".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.company.vat_id = "DE123456789".into();
    s
}

fn snapshot(design: Option<InvoiceDesign>) -> InvoiceSnapshot {
    let t = common::core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME GmbH"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let lines = vec![
        line("Beratung", dec!(8), dec!(180), dec!(19)),
        line("Entwicklung", dec!(12), dec!(180), dec!(19)),
    ];
    let inv = t
        .core
        .invoices()
        .update_draft(inv.id, common::draft_input(&inv, lines))
        .unwrap();
    let mut snap = build_snapshot(&inv, &c, &settings(), "2026-0043", None);
    snap.design = design;
    snap
}

fn is_pdfa(pdf: &[u8]) -> bool {
    let raw = String::from_utf8_lossy(pdf);
    pdf.starts_with(b"%PDF") && (raw.contains("pdfaid:part>3") || raw.contains("pdfaid:part=\"3\""))
}

fn text(pdf: &[u8]) -> String {
    pdf_extract::extract_text_from_mem(pdf)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn every_layout_and_font_renders_pdfa() {
    for layout in LAYOUTS {
        for font in FONTS {
            let design = InvoiceDesign {
                layout,
                font,
                ..Default::default()
            };
            let pdf = render_pdf(&snapshot(Some(design)), Some((LOGO, "png")), false)
                .unwrap_or_else(|e| panic!("{layout:?}/{font:?}: {e:?}"));
            assert!(is_pdfa(&pdf), "{layout:?}/{font:?}");
        }
    }
}

#[test]
fn every_layout_table_style_and_logo_position_renders() {
    for layout in LAYOUTS {
        for table_style in [TableStyle::Lines, TableStyle::Striped, TableStyle::Plain] {
            for logo_position in [
                LogoPosition::Left,
                LogoPosition::Center,
                LogoPosition::Right,
            ] {
                let design = InvoiceDesign {
                    layout,
                    table_style,
                    logo_position,
                    logo_height_mm: 35,
                    accent: "#be123c".into(),
                    ..Default::default()
                };
                let pdf = render_pdf(&snapshot(Some(design)), Some((LOGO, "png")), false)
                    .unwrap_or_else(|e| {
                        panic!("{layout:?}/{table_style:?}/{logo_position:?}: {e:?}")
                    });
                assert!(is_pdfa(&pdf));
            }
        }
    }
}

#[test]
fn font_is_embedded() {
    let design = InvoiceDesign {
        font: FontChoice::Lato,
        ..Default::default()
    };
    let pdf = render_pdf(&snapshot(Some(design)), None, false).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("Lato"));
    let pdf = render_pdf(&snapshot(None), None, false).unwrap();
    assert!(!String::from_utf8_lossy(&pdf).contains("Lato"));
}

#[test]
fn default_design_text_unchanged() {
    let without = render_pdf(&snapshot(None), None, false).unwrap();
    let with = render_pdf(&snapshot(Some(InvoiceDesign::default())), None, false).unwrap();
    assert_eq!(text(&without), text(&with));
}

#[test]
fn tax_ids_move_into_info_block_when_footer_off() {
    let design = InvoiceDesign {
        show_footer: false,
        ..Default::default()
    };
    let t = text(&render_pdf(&snapshot(Some(design)), None, false).unwrap());
    assert_eq!(t.matches("215/5555/1234").count(), 1, "{t}");
    assert_eq!(t.matches("DE123456789").count(), 1, "{t}");
}

#[test]
fn modern_with_and_without_logo_renders() {
    let design = InvoiceDesign {
        layout: Layout::Modern,
        ..Default::default()
    };
    for logo in [Some((LOGO, "png")), None] {
        let pdf = render_pdf(&snapshot(Some(design.clone())), logo, false).unwrap();
        assert!(text(&pdf).contains("Julian Köhn Software"));
    }
}

#[test]
#[ignore]
fn write_design_samples() {
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/design-samples");
    std::fs::create_dir_all(out).unwrap();
    for (layout, font, accent) in [
        (Layout::Classic, FontChoice::SourceSans3, "#1e4078"),
        (Layout::Modern, FontChoice::IbmPlexSans, "#0f766e"),
        (Layout::Minimal, FontChoice::LibreBaskerville, "#141414"),
        (Layout::Compact, FontChoice::Lato, "#7c3aed"),
    ] {
        let design = InvoiceDesign {
            layout,
            font,
            accent: accent.into(),
            ..Default::default()
        };
        let snap = snapshot(Some(design));
        let pdf = render_pdf(&snap, Some((LOGO, "png")), false).unwrap();
        std::fs::write(format!("{out}/{layout:?}.pdf"), pdf).unwrap();
        let svgs = billings_core::pdf::render_svg(&snap, Some((LOGO, "png")), false).unwrap();
        std::fs::write(format!("{out}/{layout:?}.svg"), &svgs[0]).unwrap();
    }
}

/// Fängt Layout-Verschiebungen ab: das Standard-Design muss exakt wie die Vorlage vor dem Design-Feature setzen.
#[test]
fn default_design_matches_legacy_layout_exactly() {
    const LEGACY: &str = include_str!("fixtures/invoice-legacy.typ");
    for logo in [None, Some((LOGO, "png"))] {
        for design in [None, Some(InvoiceDesign::default())] {
            let snap = snapshot(design.clone());
            let legacy =
                billings_core::pdf::render_svg_with_template(LEGACY, &snap, logo, false).unwrap();
            let current = billings_core::pdf::render_svg(&snap, logo, false).unwrap();
            assert_eq!(legacy.len(), current.len());
            for (i, (a, b)) in legacy.iter().zip(&current).enumerate() {
                assert!(
                    a == b,
                    "page {} differs (logo: {}, design: {design:?})",
                    i + 1,
                    logo.is_some()
                );
            }
        }
    }
}
