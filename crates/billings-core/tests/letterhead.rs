mod common;
use billings_core::error::CoreError;
use billings_core::letterhead::convert_letterhead;
use billings_core::model::design::LetterheadSlot;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures")).join(name)
}

fn png_color_type(bytes: &[u8]) -> image::ColorType {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .unwrap()
        .color()
}

#[test]
fn pdf_letterhead_converts_and_renders_pdfa() {
    let bytes = std::fs::read(fixture("letterhead.pdf")).unwrap();
    let asset = convert_letterhead(&bytes, "pdf").unwrap();
    assert!(matches!(asset.format, "svg" | "png"), "{}", asset.format);
    assert!(!asset.bytes.is_empty());
}

#[test]
fn rgb_jpg_becomes_png() {
    let bytes = std::fs::read(fixture("letterhead-rgb.jpg")).unwrap();
    let asset = convert_letterhead(&bytes, "jpg").unwrap();
    assert_eq!(asset.format, "png");
    assert!(matches!(
        png_color_type(&asset.bytes),
        image::ColorType::Rgb8 | image::ColorType::Rgba8
    ));
}

#[test]
fn cmyk_jpg_becomes_rgb_png() {
    let bytes = std::fs::read(fixture("letterhead-cmyk.jpg")).unwrap();
    let asset = convert_letterhead(&bytes, "jpeg").unwrap();
    assert_eq!(asset.format, "png");
    assert!(matches!(
        png_color_type(&asset.bytes),
        image::ColorType::Rgb8 | image::ColorType::Rgba8
    ));
}

#[test]
fn broken_pdf_is_rejected_and_settings_unchanged() {
    let t = common::core();
    let before = t.core.settings().get().unwrap();
    match t
        .core
        .design()
        .set_letterhead(LetterheadSlot::First, &fixture("broken.pdf"))
    {
        Err(CoreError::Validation(i)) => {
            assert_eq!(i[0].field, "design.letterheadFirst");
            assert!(
                i[0].message
                    .starts_with("Briefpapier konnte nicht übernommen werden"),
                "{}",
                i[0].message
            );
        }
        other => panic!("expected validation error, got {other:?}"),
    }
    assert_eq!(t.core.settings().get().unwrap(), before);
}

#[test]
fn unsupported_extension_is_rejected() {
    let t = common::core();
    let p = t.dir.path().join("brief.docx");
    std::fs::write(&p, b"x").unwrap();
    match t
        .core
        .design()
        .set_letterhead(LetterheadSlot::Following, &p)
    {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "design.letterheadFollowing"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn too_large_file_is_rejected() {
    let t = common::core();
    let p = t.dir.path().join("big.png");
    std::fs::write(&p, vec![7u8; 11 * 1024 * 1024]).unwrap();
    match t.core.design().set_letterhead(LetterheadSlot::First, &p) {
        Err(CoreError::Validation(i)) => {
            assert_eq!(i[0].field, "design.letterheadFirst");
            assert!(i[0].message.contains("10 MB"), "{}", i[0].message);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn same_file_twice_same_asset() {
    let t = common::core();
    let a = t
        .core
        .design()
        .set_letterhead(LetterheadSlot::First, &fixture("letterhead-rgb.jpg"))
        .unwrap();
    let b = t
        .core
        .design()
        .set_letterhead(LetterheadSlot::Following, &fixture("letterhead-rgb.jpg"))
        .unwrap();
    let first = a.design.letterhead_first.unwrap();
    assert_eq!(Some(first.clone()), b.design.letterhead_following);
    assert!(t.core.design().load_asset(&first).is_some());
    let assets = std::fs::read_dir(t.dir.path().join("assets"))
        .unwrap()
        .count();
    assert_eq!(assets, 1);
}

#[test]
fn clearing_first_letterhead_restores_header_footer() {
    let t = common::core();
    t.core
        .design()
        .set_letterhead(LetterheadSlot::First, &fixture("letterhead-rgb.jpg"))
        .unwrap();
    let mut s = t.core.settings().get().unwrap();
    s.design.show_header = false;
    s.design.show_footer = false;
    t.core.settings().save(s).unwrap();
    let s = t
        .core
        .design()
        .clear_letterhead(LetterheadSlot::First)
        .unwrap();
    assert_eq!(s.design.letterhead_first, None);
    assert!(s.design.show_header && s.design.show_footer);
}

#[test]
fn clear_logo_removes_logo() {
    let t = common::core();
    t.core.settings().set_logo(&fixture("logo.png")).unwrap();
    assert!(t.core.settings().get().unwrap().logo_file.is_some());
    let s = t.core.settings().clear_logo().unwrap();
    assert_eq!(s.logo_file, None);
}

fn raw_pdf(media_box: &str) -> Vec<u8> {
    let content = b"0 0 1 rg 0 0 100 100 re f\n";
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [{media_box}] /Contents 4 0 R >>")
            .into_bytes(),
        [
            format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
            content,
            b"\nendstream",
        ]
        .concat(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn letterhead_error(t: &common::TestCore, name: &str, bytes: &[u8]) -> String {
    let p = t.dir.path().join(name);
    std::fs::write(&p, bytes).unwrap();
    match t.core.design().set_letterhead(LetterheadSlot::First, &p) {
        Err(CoreError::Validation(i)) => i[0].message.clone(),
        other => panic!("expected validation error, got {other:?}"),
    }
}

#[test]
fn a4_pdf_converts() {
    convert_letterhead(&raw_pdf("0 0 595 842"), "pdf").unwrap();
}

#[test]
fn huge_page_pdf_is_rejected_before_rendering() {
    let t = common::core();
    let msg = letterhead_error(&t, "huge.pdf", &raw_pdf("0 0 14400 14400"));
    assert_eq!(
        msg,
        "Briefpapier konnte nicht übernommen werden: Seitenformat zu groß – bitte A4 verwenden"
    );
}

#[test]
fn broken_pdf_message_is_plain_german() {
    let t = common::core();
    let msg = letterhead_error(&t, "kaputt.pdf", b"%PDF-1.7\nnope\n");
    assert_eq!(
        msg,
        "Briefpapier konnte nicht übernommen werden: Die Datei ist kein gültiges PDF oder beschädigt"
    );
}

#[test]
fn broken_image_message_is_plain_german() {
    let t = common::core();
    let msg = letterhead_error(&t, "kaputt.jpg", b"not a jpeg");
    assert_eq!(
        msg,
        "Briefpapier konnte nicht übernommen werden: Das Bild ist beschädigt oder kein PNG/JPG"
    );
}
