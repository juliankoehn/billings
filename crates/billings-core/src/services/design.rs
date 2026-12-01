use super::Core;
use crate::error::{CoreError, Result};
use crate::model::design::{AssetRef, LetterheadSlot};
use crate::model::settings::Settings;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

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
                other => format!("{other:?}"),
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

        let mut s = self.core.settings().get()?;
        match slot {
            LetterheadSlot::First => s.design.letterhead_first = Some(r),
            LetterheadSlot::Following => s.design.letterhead_following = Some(r),
        }
        self.core.settings().save(s)
    }

    /// Entfernt das Briefpapier. Ohne Seite-1-Briefpapier müssen Kopf und Fuß wieder sichtbar sein.
    pub fn clear_letterhead(&self, slot: LetterheadSlot) -> Result<Settings> {
        let mut s = self.core.settings().get()?;
        match slot {
            LetterheadSlot::First => {
                s.design.letterhead_first = None;
                s.design.show_header = true;
                s.design.show_footer = true;
            }
            LetterheadSlot::Following => s.design.letterhead_following = None,
        }
        self.core.settings().save(s)
    }
}
