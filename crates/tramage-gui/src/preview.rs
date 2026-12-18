//! Rasterize the generated SVG for on-screen preview.
//!
//! The preview is produced from the exact SVG that gets exported, so the GUI
//! is what-you-see-is-what-you-get.

use iced::widget::image::Handle;

/// A ready-to-display preview image.
#[derive(Clone)]
pub struct PreviewImage {
    pub handle: Handle,
}

impl std::fmt::Debug for PreviewImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreviewImage")
    }
}

/// Rasterize an SVG, scaled so its longest side is at most `max` pixels.
pub fn rasterize_svg(svg: &str, max: u32) -> Option<PreviewImage> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size();
    let (source_width, source_height) = (size.width(), size.height());
    if source_width <= 0.0 || source_height <= 0.0 {
        return None;
    }
    let scale = (max as f32 / source_width).min(max as f32 / source_height);
    let width = (source_width * scale).round().max(1.0) as u32;
    let height = (source_height * scale).round().max(1.0) as u32;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    // Fill white so the preview reads clearly and the premultiplied buffer
    // equals straight RGBA.
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    Some(PreviewImage {
        handle: Handle::from_rgba(width, height, pixmap.data().to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2" viewBox="0 0 4 2">
  <rect x="0" y="0" width="4" height="2" fill="#000000"/>
</svg>"##;

    #[test]
    fn rasterizes_valid_svg_to_requested_max_size() {
        let preview = rasterize_svg(SVG, 8).unwrap();
        match preview.handle {
            Handle::Rgba { width, height, .. } => assert_eq!((width, height), (8, 4)),
            other => panic!("unexpected handle: {other:?}"),
        }
    }

    #[test]
    fn invalid_or_zero_sized_svg_returns_none() {
        assert!(rasterize_svg("not svg", 8).is_none());
        let zero =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" viewBox="0 0 0 0"/>"#;
        assert!(rasterize_svg(zero, 8).is_none());
    }

    #[test]
    fn debug_prints_the_type_name() {
        let preview = PreviewImage {
            handle: Handle::from_rgba(1, 1, vec![0, 0, 0, 255]),
        };
        assert_eq!(format!("{preview:?}"), "PreviewImage");
    }
}
