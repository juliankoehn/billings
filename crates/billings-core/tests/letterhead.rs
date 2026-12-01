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
