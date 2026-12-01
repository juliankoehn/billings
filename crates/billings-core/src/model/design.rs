use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Layout {
    Classic,
    Modern,
    Minimal,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FontChoice {
    SourceSans3,
    IbmPlexSans,
    Barlow,
    Lato,
    LibreBaskerville,
}

impl FontChoice {
    /// Familienname, unter dem Typst die mitgelieferte Schrift kennt.
    pub fn family(&self) -> &'static str {
        match self {
            FontChoice::SourceSans3 => "Source Sans 3",
            FontChoice::IbmPlexSans => "IBM Plex Sans",
            FontChoice::Barlow => "Barlow",
            FontChoice::Lato => "Lato",
            FontChoice::LibreBaskerville => "Libre Baskerville",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LogoPosition {
    Left,
    Right,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TableStyle {
    Lines,
    Striped,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LetterheadSlot {
    First,
    Following,
}

/// Verweis auf ein konvertiertes Briefpapier unter `<data_dir>/assets/<sha256>.<format>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssetRef {
    pub sha256: String,
    pub format: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct InvoiceDesign {
    pub layout: Layout,
    pub accent: String,
    pub font: FontChoice,
    pub logo_position: LogoPosition,
    pub logo_height_mm: u8,
    pub table_style: TableStyle,
    pub show_header: bool,
    pub show_footer: bool,
    pub letterhead_first: Option<AssetRef>,
    pub letterhead_following: Option<AssetRef>,
}

impl Default for InvoiceDesign {
    fn default() -> Self {
        InvoiceDesign {
            layout: Layout::Classic,
            accent: "#1e4078".into(),
            font: FontChoice::SourceSans3,
            logo_position: LogoPosition::Right,
            logo_height_mm: 20,
            table_style: TableStyle::Lines,
            show_header: true,
            show_footer: true,
            letterhead_first: None,
            letterhead_following: None,
        }
    }
}

pub fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
