//! Raster export: rasterize the rendered SVG to PNG or JPEG.
//!
//! This reuses the same SVG string that [`crate::pipeline::render`] returns, so
//! a PNG or JPEG is pixel-for-pixel the vector result. JPEG has no alpha
//! channel, so it is composited over the requested background first.

use std::io::Cursor;

use crate::color::Rgba;
use crate::error::{Error, Result};

/// Raster output format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
}

/// Rasterize `svg` at `width` x `height` and encode it.
///
/// `background` is composited under the image for JPEG and ignored for PNG,
/// which keeps the SVG's transparency.
pub fn render(
    svg: &str,
    width: u32,
    height: u32,
    format: Format,
    background: Rgba,
) -> Result<Vec<u8>> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options)
        .map_err(|e| Error::Export(format!("invalid SVG: {e}")))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| Error::Export(format!("invalid canvas {width}x{height}")))?;

    if format == Format::Jpeg {
        let [r, g, b] = background.over_white();
        pixmap.fill(resvg::tiny_skia::Color::from_rgba8(r, g, b, 255));
    }

    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return Err(Error::Export("SVG has empty size".into()));
    }
    let scale_x = width as f32 / size.width();
    let scale_y = height as f32 / size.height();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale_x, scale_y),
        &mut pixmap.as_mut(),
    );

    // tiny-skia stores premultiplied RGBA; PNG expects straight alpha.
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        pixels.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    let image = image::RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| Error::Export("pixel buffer does not match the canvas".into()))?;

    let mut out = Cursor::new(Vec::new());
    let encoded = match format {
        Format::Png => {
            image::DynamicImage::ImageRgba8(image).write_to(&mut out, image::ImageFormat::Png)
        }
        Format::Jpeg => image::DynamicImage::ImageRgba8(image)
            .to_rgb8()
            .write_to(&mut out, image::ImageFormat::Jpeg),
    };
    encoded.map_err(|e| Error::Export(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4">
  <rect x="0" y="0" width="4" height="4" fill="#000000"/>
</svg>
"##;

    #[test]
    fn png_has_a_png_signature() {
        let bytes = render(SVG, 4, 4, Format::Png, Rgba::WHITE).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn jpeg_has_a_jpeg_signature() {
        let bytes = render(SVG, 4, 4, Format::Jpeg, Rgba::WHITE).unwrap();
        assert_eq!(&bytes[..3], &[0xff, 0xd8, 0xff]);
    }

    #[test]
    fn empty_canvas_is_an_error() {
        let error = render(SVG, 0, 4, Format::Png, Rgba::WHITE).unwrap_err();
        assert!(matches!(error, Error::Export(_)));
    }

    #[test]
    fn zero_size_svg_is_an_error() {
        let svg =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" viewBox="0 0 0 0"/>"#;
        let error = render(svg, 4, 4, Format::Png, Rgba::WHITE).unwrap_err();
        assert!(matches!(error, Error::Export(_)));
        assert!(error.to_string().contains("size"), "{error}");
    }

    #[test]
    fn broken_svg_is_an_error() {
        let error = render("not svg", 4, 4, Format::Png, Rgba::WHITE).unwrap_err();
        assert!(matches!(error, Error::Export(_)));
        assert!(error.to_string().contains("invalid SVG"), "{error}");
    }
}
