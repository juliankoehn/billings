//! Eigenes Briefpapier: Upload in ein PDF/A-3b-taugliches Asset umwandeln.
//!
//! typst-pdf/krilla verbieten unter PDF/A eingebettete PDFs und CMYK-Bilder ohne Profil.
//! Deshalb wird beim Upload konvertiert: PDF → SVG (scharf), notfalls PDF → PNG (300 dpi);
//! PNG/JPG werden als sRGB-PNG neu kodiert. Gespeichert wird immer das Ergebnis.

use crate::error::{CoreError, Result};
use std::io::Cursor;

pub struct ConvertedAsset {
    pub bytes: Vec<u8>,
    pub format: &'static str,
}

fn fail(reason: impl Into<String>) -> CoreError {
    CoreError::Pdf(reason.into())
}

pub fn convert_letterhead(source: &[u8], ext: &str) -> Result<ConvertedAsset> {
    let asset = match ext.to_ascii_lowercase().as_str() {
        "pdf" => return convert_pdf(source),
        "png" | "jpg" | "jpeg" => convert_image(source)?,
        other => return Err(fail(format!("Dateityp .{other} wird nicht unterstützt"))),
    };
    crate::pdf::check_letterhead(&asset.bytes, asset.format)?;
    Ok(asset)
}

fn convert_pdf(source: &[u8]) -> Result<ConvertedAsset> {
    use hayro::hayro_interpret::InterpreterSettings;
    let pdf = hayro::hayro_syntax::Pdf::new(source.to_vec())
        .map_err(|e| fail(format!("PDF nicht lesbar ({e:?})")))?;
    let page = pdf
        .pages()
        .first()
        .ok_or_else(|| fail("PDF enthält keine Seite"))?;
    let settings = InterpreterSettings::default();

    let svg = hayro_svg::convert(
        page,
        &hayro_svg::RenderCache::new(),
        &settings,
        &hayro_svg::SvgRenderSettings::default(),
    );
    if crate::pdf::check_letterhead(svg.as_bytes(), "svg").is_ok() {
        return Ok(ConvertedAsset {
            bytes: svg.into_bytes(),
            format: "svg",
        });
    }

    let scale = 300.0 / 72.0;
    let pixmap = hayro::render(
        page,
        &hayro::RenderCache::new(),
        &settings,
        &hayro::RenderSettings {
            x_scale: scale,
            y_scale: scale,
            ..Default::default()
        },
    );
    let png = pixmap
        .into_png()
        .map_err(|e| fail(format!("PDF konnte nicht gerastert werden ({e})")))?;
    crate::pdf::check_letterhead(&png, "png")?;
    Ok(ConvertedAsset {
        bytes: png,
        format: "png",
    })
}

fn convert_image(source: &[u8]) -> Result<ConvertedAsset> {
    let img =
        image::load_from_memory(source).map_err(|e| fail(format!("Bild nicht lesbar ({e})")))?;
    let img = if img.color().has_alpha() {
        image::DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        image::DynamicImage::ImageRgb8(img.to_rgb8())
    };
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| fail(format!("Bild konnte nicht umgewandelt werden ({e})")))?;
    Ok(ConvertedAsset {
        bytes: out.into_inner(),
        format: "png",
    })
}
