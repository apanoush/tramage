//! End-to-end rendering pipeline shared by the CLI and the GUI.

use std::path::PathBuf;

use crate::color::Rgba;
use crate::coverage::CoverageMap;
use crate::error::Result;
use crate::halftone::{self, PatternOptions};
use crate::image_source;
use crate::mesh;
use crate::palette::ColorSet;
use crate::raster::Raster;
use crate::render3d::{self, Camera};
use crate::settings::{ColorMode, Family, HalftoneSettings, SCREEN_REFERENCE};
use crate::shape::{Layer, layers_from_marks};
use crate::svg::SvgDoc;
use crate::tone::Tone;

/// Where a render takes its pixels from.
#[derive(Clone, Debug)]
pub enum Source {
    /// An image file decoded by the `image` crate.
    Image(PathBuf),
    /// An OBJ mesh rendered with the software rasterizer.
    Mesh(PathBuf),
    /// An in-memory raster, useful for previews and tests.
    Raster(Raster),
}

/// A complete render request.
#[derive(Clone, Debug)]
pub struct Job {
    pub source: Source,
    pub settings: HalftoneSettings,
    pub camera: Camera,
}

impl Job {
    pub fn image(path: impl Into<PathBuf>, settings: HalftoneSettings) -> Self {
        Self {
            source: Source::Image(path.into()),
            settings,
            camera: Camera::default(),
        }
    }

    pub fn mesh(path: impl Into<PathBuf>, settings: HalftoneSettings) -> Self {
        Self {
            source: Source::Mesh(path.into()),
            settings,
            camera: Camera::default(),
        }
    }
}

/// The result of a render.
#[derive(Clone, Debug)]
pub struct RenderOutput {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    pub shapes: usize,
}

impl RenderOutput {
    pub fn is_empty(&self) -> bool {
        self.shapes == 0
    }
}

/// Default canvas for meshes, which have no intrinsic pixel size.
const MESH_DEFAULT_SIZE: u32 = 1024;

/// Render a job into an SVG document.
pub fn render(job: &Job) -> Result<RenderOutput> {
    job.settings.validate()?;
    let (raster, dims) = source_raster(job)?;

    let tone = Tone::from_settings(&job.settings);
    let layers = build_layers(&raster, &job.settings, &tone);

    let mut doc = SvgDoc::new(dims.0, dims.1);
    doc.background = job.settings.background;
    doc.layers = layers;
    let doc = if job.settings.crop {
        doc.cropped(job.settings.crop_margin)
    } else {
        doc
    };

    Ok(RenderOutput {
        width: doc.width,
        height: doc.height,
        shapes: doc.shape_count(),
        svg: doc.to_svg(),
    })
}

fn source_raster(job: &Job) -> Result<(Raster, (u32, u32))> {
    match &job.source {
        Source::Image(path) => {
            image_source::load_for_canvas(path, job.settings.width, job.settings.height)
        }
        Source::Mesh(path) => {
            let mesh = mesh::load_obj(path)?;
            let dims = mesh_canvas(job.settings.width, job.settings.height);
            let raster = render3d::rasterize(&mesh, &job.camera, dims.0, dims.1);
            Ok((raster, dims))
        }
        Source::Raster(raster) => {
            let dims = image_source::resolve_dimensions(
                raster.width,
                raster.height,
                job.settings.width,
                job.settings.height,
            );
            Ok((image_source::resize(raster, dims.0, dims.1), dims))
        }
    }
}

fn mesh_canvas(width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w),
        (None, Some(h)) => (h, h),
        (None, None) => (MESH_DEFAULT_SIZE, MESH_DEFAULT_SIZE),
    }
}

/// Cell size in output pixels, scaled from the reference canvas.
///
/// Canvases at or below [`SCREEN_REFERENCE`] keep the literal cell size so
/// small images stay sharp; larger canvases scale it up so the pattern keeps
/// the same number of cells across the image.
fn effective_cell_size(settings: &HalftoneSettings, raster: &Raster) -> f32 {
    let long_side = raster.width.max(raster.height) as f32;
    let scale = (long_side / SCREEN_REFERENCE as f32).max(1.0);
    settings.cell_size * scale
}

/// Build the ink layers for a raster.
pub fn build_layers(raster: &Raster, settings: &HalftoneSettings, tone: &Tone) -> Vec<Layer> {
    let cell = effective_cell_size(settings, raster);
    let opts = PatternOptions {
        cell,
        angle: settings.angle,
        max_scale: settings.max_dot_scale,
        bayer_size: settings.bayer_size,
    };

    // A Palette style with a real palette quantizes cell colors. Ink keeps the
    // older coverage-based behavior for the same styles.
    if settings.style.family() == Family::Palette && settings.color_set != ColorSet::Ink {
        let marks =
            halftone::quantize::render(settings.style, raster, tone, opts, settings.color_set);
        return layers_from_marks(marks);
    }

    match settings.color_mode {
        ColorMode::Mono => {
            let map = CoverageMap::mono(raster, tone);
            let shapes = halftone::render(settings.style, &map, opts);
            vec![Layer::new("ink", settings.foreground, shapes)]
        }
        ColorMode::Cmyk => {
            let maps = CoverageMap::cmyk(raster, tone);
            // Classic process angles: cyan 15, magenta 75, yellow 0, black 45.
            let offsets = [15.0f32, 75.0, 0.0, 45.0];
            let names = ["cyan", "magenta", "yellow", "black"];
            let colors = [
                Rgba::rgb(0, 174, 239),
                Rgba::rgb(236, 0, 140),
                Rgba::rgb(255, 242, 0),
                Rgba::BLACK,
            ];
            maps.iter()
                .enumerate()
                .map(|(index, map)| {
                    let shapes = halftone::render(
                        settings.style,
                        map,
                        PatternOptions {
                            angle: settings.angle + offsets[index],
                            ..opts
                        },
                    );
                    Layer::new(names[index], colors[index], shapes)
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(value: u8, size: u32) -> Raster {
        let mut raster = Raster::new(size, size);
        for y in 0..size {
            for x in 0..size {
                raster.set_pixel(x, y, Rgba::rgb(value, value, value));
            }
        }
        raster
    }

    fn job(raster: Raster) -> Job {
        Job {
            source: Source::Raster(raster),
            settings: HalftoneSettings {
                width: Some(8),
                height: Some(8),
                cell_size: 4.0,
                angle: 0.0,
                ..HalftoneSettings::default()
            },
            camera: Camera::default(),
        }
    }

    /// A square black canvas at `size` px, for screen-frequency tests.
    fn solid_job(size: u32, cell_size: f32) -> Job {
        Job {
            source: Source::Raster(solid(0, 8)),
            settings: HalftoneSettings {
                width: Some(size),
                height: Some(size),
                cell_size,
                angle: 0.0,
                ..HalftoneSettings::default()
            },
            camera: Camera::default(),
        }
    }

    #[test]
    fn black_image_gives_dots() {
        let result = render(&job(solid(0, 8))).unwrap();
        assert_eq!(result.shapes, 4);
        assert!(result.svg.contains("<circle"));
        assert!(result.svg.contains("viewBox=\"0 0 8 8\""));
    }

    #[test]
    fn cell_size_scales_with_the_reference_canvas() {
        let settings = HalftoneSettings {
            cell_size: 6.0,
            ..HalftoneSettings::default()
        };
        let at_reference = effective_cell_size(&settings, &Raster::new(SCREEN_REFERENCE, 9));
        let above = effective_cell_size(&settings, &Raster::new(SCREEN_REFERENCE * 2, 9));
        let below = effective_cell_size(&settings, &Raster::new(SCREEN_REFERENCE / 2, 9));
        assert_eq!(at_reference, 6.0);
        assert_eq!(above, 12.0);
        // Small canvases keep the literal cell size so they stay sharp.
        assert_eq!(below, 6.0);
    }

    #[test]
    fn large_canvases_keep_the_same_cell_count() {
        let reference = solid_job(SCREEN_REFERENCE, 6.0);
        let large = solid_job(SCREEN_REFERENCE * 2, 6.0);
        let reference = render(&reference).unwrap();
        let large = render(&large).unwrap();
        let ratio = large.shapes as f32 / reference.shapes as f32;
        assert!((ratio - 1.0).abs() < 0.05, "shape ratio was {ratio}");
    }

    #[test]
    fn small_canvases_are_not_scaled() {
        let small = render(&solid_job(SCREEN_REFERENCE / 2, 6.0)).unwrap();
        let reference = render(&solid_job(SCREEN_REFERENCE, 6.0)).unwrap();
        let ratio = reference.shapes as f32 / small.shapes as f32;
        assert!((ratio - 4.0).abs() < 0.4, "shape ratio was {ratio}");
    }

    #[test]
    fn white_image_gives_empty_svg() {
        let result = render(&job(solid(255, 8))).unwrap();
        assert!(result.is_empty());
        assert!(!result.svg.contains("<circle"));
    }

    #[test]
    fn cmyk_black_uses_only_the_k_layer() {
        let mut j = job(solid(0, 8));
        j.settings.color_mode = ColorMode::Cmyk;
        let result = render(&j).unwrap();
        // Four layers exist; only black has ink for pure black pixels.
        assert!(result.shapes > 0);
        assert!(result.svg.contains("id=\"black\""));
        assert!(!result.svg.contains("id=\"cyan\""));
        assert!(!result.svg.contains("id=\"magenta\""));
        assert!(!result.svg.contains("id=\"yellow\""));
    }

    #[test]
    fn crop_trims_to_the_ink() {
        let mut raster = Raster::new(64, 64);
        for y in 20..44 {
            for x in 20..44 {
                raster.set_pixel(x, y, Rgba::rgb(0, 0, 0));
            }
        }
        let mut job = Job {
            source: Source::Raster(raster),
            settings: HalftoneSettings {
                width: Some(64),
                height: Some(64),
                cell_size: 4.0,
                angle: 0.0,
                crop: true,
                crop_margin: 0.0,
                ..HalftoneSettings::default()
            },
            camera: Camera::default(),
        };
        let cropped = render(&job).unwrap();
        assert!(
            cropped.width < 64 && cropped.height < 64,
            "cropped to {}x{}",
            cropped.width,
            cropped.height
        );
        assert!(cropped.width > 16 && cropped.height > 16);
        assert!(cropped.svg.contains(&format!(
            "viewBox=\"0 0 {} {}\"",
            cropped.width, cropped.height
        )));

        job.settings.crop = false;
        let full = render(&job).unwrap();
        assert_eq!((full.width, full.height), (64, 64));
    }

    #[test]
    fn palette_render_groups_marks_into_color_layers() {
        let mut j = job(solid(128, 16));
        j.settings.style = crate::settings::PatternStyle::Ordered;
        j.settings.color_set = ColorSet::Mono;
        let result = render(&j).unwrap();
        assert!(result.svg.contains("id=\"ink-000000\""), "{}", result.svg);
        assert!(result.svg.contains("id=\"ink-ffffff\""), "{}", result.svg);
    }

    #[test]
    fn ink_palette_keeps_the_single_ink_layer() {
        let mut j = job(solid(128, 16));
        j.settings.style = crate::settings::PatternStyle::Ordered;
        let result = render(&j).unwrap();
        assert!(result.svg.contains("id=\"ink\""));
        assert!(!result.svg.contains("id=\"ink-"));
    }

    #[test]
    fn mesh_canvas_defaults_to_square() {
        assert_eq!(mesh_canvas(Some(100), Some(80)), (100, 80));
        assert_eq!(mesh_canvas(Some(100), None), (100, 100));
        assert_eq!(mesh_canvas(None, Some(80)), (80, 80));
        assert_eq!(
            mesh_canvas(None, None),
            (MESH_DEFAULT_SIZE, MESH_DEFAULT_SIZE)
        );
    }

    #[test]
    fn all_styles_render() {
        for style in [
            crate::settings::PatternStyle::Circle,
            crate::settings::PatternStyle::Square,
            crate::settings::PatternStyle::Diamond,
            crate::settings::PatternStyle::Ellipse,
            crate::settings::PatternStyle::Cross,
            crate::settings::PatternStyle::Lines,
            crate::settings::PatternStyle::Crosshatch,
            crate::settings::PatternStyle::Ordered,
            crate::settings::PatternStyle::FloydSteinberg,
            crate::settings::PatternStyle::Riemersma,
            crate::settings::PatternStyle::Atkinson,
            crate::settings::PatternStyle::Ramp,
        ] {
            let mut j = job(solid(80, 16));
            j.settings.style = style;
            let result = render(&j).unwrap();
            assert!(!result.is_empty(), "style {style} produced nothing");
        }
    }
}
