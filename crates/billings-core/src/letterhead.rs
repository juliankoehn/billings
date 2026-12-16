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

/// Größte erlaubte Seitenkante (A3 hoch, in pt). Größere Seiten würden beim Rastern Gigabytes belegen.
const MAX_PAGE_PT: f32 = 1191.0;
/// Rasterbild höchstens so groß wie A4 bei 300 dpi.
const MAX_RASTER_PX: (f32, f32) = (3508.0, 4961.0);

fn raster_scale(width_pt: f32, height_pt: f32) -> f32 {
    (300.0 / 72.0_f32)
        .min(MAX_RASTER_PX.0.max(MAX_RASTER_PX.1) / width_pt.max(height_pt))
        .min(MAX_RASTER_PX.0.min(MAX_RASTER_PX.1) / width_pt.min(height_pt))
}

fn fail(reason: impl Into<String>) -> CoreError {
    CoreError::Pdf(reason.into())
}

/// Fremde Dateien laufen durch PDF- und Bild-Parser; ein Absturz darin wird zur normalen Fehlermeldung.
pub fn convert_letterhead(source: &[u8], ext: &str) -> Result<ConvertedAsset> {
    std::panic::catch_unwind(|| convert(source, ext))
        .unwrap_or_else(|_| Err(fail("Die Datei konnte nicht gelesen werden")))
}

fn convert(source: &[u8], ext: &str) -> Result<ConvertedAsset> {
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
    use hayro::hayro_syntax::LoadPdfError;
    let pdf = hayro::hayro_syntax::Pdf::new(source.to_vec()).map_err(|e| match e {
        LoadPdfError::Decryption(_) => fail("Das PDF ist passwortgeschützt"),
        LoadPdfError::Invalid => fail("Die Datei ist kein gültiges PDF oder beschädigt"),
    })?;
    let page = pdf
        .pages()
        .first()
        .ok_or_else(|| fail("Das PDF enthält keine Seite"))?;
    let (width, height) = page.render_dimensions();
    if !(width > 0.0 && height > 0.0) || width.max(height) > MAX_PAGE_PT {
        return Err(fail("Seitenformat zu groß – bitte A4 verwenden"));
    }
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

    let scale = raster_scale(width, height);
    let pixmap = hayro::render(
        page,
        &hayro::RenderCache::new(),
        &settings,
        &hayro::RenderSettings::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            ..Default::default()
        },
    );
    let png = pixmap
        .into_png()
        .map_err(|_| fail("Das PDF konnte nicht umgewandelt werden"))?;
    crate::pdf::check_letterhead(&png, "png")?;
    Ok(ConvertedAsset {
        bytes: png,
        format: "png",
    })
}

fn convert_image(source: &[u8]) -> Result<ConvertedAsset> {
    let img = image::load_from_memory(source)
        .map_err(|_| fail("Das Bild ist beschädigt oder kein PNG/JPG"))?;
    let img = if img.color().has_alpha() {
        image::DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        image::DynamicImage::ImageRgb8(img.to_rgb8())
    };
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|_| fail("Das Bild konnte nicht umgewandelt werden"))?;
    Ok(ConvertedAsset {
        bytes: out.into_inner(),
        format: "png",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_scale_is_300_dpi_for_a4() {
        assert!((raster_scale(595.0, 842.0) - 300.0 / 72.0).abs() < 1e-4);
    }

    #[test]
    fn raster_scale_caps_pixels_for_large_pages() {
        for (w, h) in [(1191.0, 842.0), (842.0, 1191.0), (1191.0, 1191.0)] {
            let s = raster_scale(w, h);
            let (pw, ph) = (w * s, h * s);
            assert!(
                pw.max(ph) <= 4961.5 && pw.min(ph) <= 3508.5,
                "{w}x{h} -> {pw}x{ph}"
            );
        }
    }
}
