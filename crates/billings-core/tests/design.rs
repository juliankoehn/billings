mod common;
use billings_core::error::CoreError;
use billings_core::model::design::{
    AssetRef, FontChoice, InvoiceDesign, Layout, LogoPosition, TableStyle,
};
use billings_core::model::settings::Settings;

fn field_error(r: Result<Settings, CoreError>) -> (String, String) {
    match r {
        Err(CoreError::Validation(i)) => (i[0].field.clone(), i[0].message.clone()),
        other => panic!("expected validation error, got {other:?}"),
    }
}

fn letterhead() -> Option<AssetRef> {
    Some(AssetRef {
        sha256: "abc".into(),
        format: "png".into(),
    })
}

#[test]
fn default_design_matches_todays_look() {
    let d = InvoiceDesign::default();
    assert_eq!(d.layout, Layout::Classic);
    assert_eq!(d.accent, "#1e4078");
    assert_eq!(d.font, FontChoice::SourceSans3);
    assert_eq!(d.logo_position, LogoPosition::Right);
    assert_eq!(d.logo_height_mm, 20);
    assert_eq!(d.table_style, TableStyle::Lines);
    assert!(d.show_header);
    assert!(d.show_footer);
    assert_eq!(d.letterhead_first, None);
    assert_eq!(d.letterhead_following, None);
}

#[test]
fn font_families() {
    assert_eq!(FontChoice::SourceSans3.family(), "Source Sans 3");
    assert_eq!(FontChoice::IbmPlexSans.family(), "IBM Plex Sans");
    assert_eq!(FontChoice::Barlow.family(), "Barlow");
    assert_eq!(FontChoice::Lato.family(), "Lato");
    assert_eq!(FontChoice::LibreBaskerville.family(), "Libre Baskerville");
}

#[test]
fn settings_without_design_field_load_default() {
    let mut v = serde_json::to_value(Settings::default()).unwrap();
    v.as_object_mut().unwrap().remove("design");
    let s: Settings = serde_json::from_value(v).unwrap();
    assert_eq!(s.design, InvoiceDesign::default());
}

#[test]
fn rejects_invalid_accent() {
    let t = common::core();
    for bad in ["#12", "blau", "#gggggg", "1e4078"] {
        let mut s = t.core.settings().get().unwrap();
        s.design.accent = bad.into();
        assert_eq!(
            field_error(t.core.settings().save(s)).0,
            "design.accent",
            "{bad}"
        );
    }
    let mut s = t.core.settings().get().unwrap();
    s.design.accent = "#A1b2C3".into();
    t.core.settings().save(s).unwrap();
}

#[test]
fn rejects_logo_height_out_of_range() {
    let t = common::core();
    for bad in [9, 36] {
        let mut s = t.core.settings().get().unwrap();
        s.design.logo_height_mm = bad;
        assert_eq!(
            field_error(t.core.settings().save(s)).0,
            "design.logoHeightMm"
        );
    }
    for ok in [10, 35] {
        let mut s = t.core.settings().get().unwrap();
        s.design.logo_height_mm = ok;
        t.core.settings().save(s).unwrap();
    }
}

#[test]
fn header_footer_off_requires_letterhead() {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.design.show_footer = false;
    assert_eq!(
        field_error(t.core.settings().save(s)),
        (
            "design.showFooter".into(),
            "Fußzeile kann nur mit eigenem Briefpapier ausgeblendet werden".into()
        )
    );
    let mut s = t.core.settings().get().unwrap();
    s.design.show_header = false;
    assert_eq!(
        field_error(t.core.settings().save(s)),
        (
            "design.showHeader".into(),
            "Kopfbereich kann nur mit eigenem Briefpapier ausgeblendet werden".into()
        )
    );
    let mut s = t.core.settings().get().unwrap();
    s.design.show_header = false;
    s.design.show_footer = false;
    s.design.letterhead_first = letterhead();
    let saved = t.core.settings().save(s).unwrap();
    assert!(!saved.design.show_footer);
}
