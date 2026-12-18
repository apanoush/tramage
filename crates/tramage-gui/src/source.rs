//! Source loading and job construction for the GUI.

use std::path::Path;
use std::sync::Arc;

use tramage_core::HalftoneSettings;
use tramage_core::SCREEN_REFERENCE;
use tramage_core::mesh::{self, Mesh};
use tramage_core::pipeline::{Job, Source};
use tramage_core::raster::Raster;
use tramage_core::render3d::{self, Camera};

/// Default canvas for meshes, matching the pipeline.
pub const MESH_DEFAULT_SIZE: u32 = 1024;

/// A decoded image, with a small raster pre-fitted for previews.
///
/// Downscaling a large source with Lanczos is expensive, so it happens once at
/// load time instead of on every parameter change.
#[derive(Debug)]
pub struct LoadedImage {
    /// Full-resolution pixels used for exports.
    pub full: Raster,
    /// Pixels fitted to the preview reference, used for interactive renders.
    pub preview: Raster,
}

impl LoadedImage {
    /// Wrap a decoded raster, building the cached preview.
    pub fn new(full: Raster) -> Self {
        let (width, height) = fit_within(full.width, full.height, SCREEN_REFERENCE);
        let preview = tramage_core::image_source::resize(&full, width, height);
        Self { full, preview }
    }
}

/// The loaded input, kept in memory so settings changes never re-read files.
#[derive(Clone)]
pub enum LoadedSource {
    None,
    Image(Arc<LoadedImage>),
    Mesh(Arc<Mesh>),
}

impl LoadedSource {
    /// Wrap a decoded image.
    pub fn image(source: Arc<LoadedImage>) -> Self {
        Self::Image(source)
    }

    /// Wrap a loaded mesh.
    pub fn mesh(mesh: Mesh) -> Self {
        Self::Mesh(Arc::new(mesh))
    }

    pub fn is_loaded(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn is_mesh(&self) -> bool {
        matches!(self, Self::Mesh(_))
    }

    /// Intrinsic pixel size, when known.
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::None => None,
            Self::Image(image) => Some((image.full.width, image.full.height)),
            Self::Mesh(_) => None,
        }
    }
}

/// Decode an image file and build its preview cache.
pub fn load_image(path: &Path) -> Result<LoadedImage, String> {
    tramage_core::image_source::load(path)
        .map(LoadedImage::new)
        .map_err(|e| e.to_string())
}

/// Load an OBJ file into a mesh.
pub fn load_mesh(path: &Path) -> Result<Mesh, String> {
    mesh::load_obj(path).map_err(|e| e.to_string())
}

/// Scale dimensions down so the longest side is at most `max`.
pub fn fit_within(width: u32, height: u32, max: u32) -> (u32, u32) {
    let width = width.max(1);
    let height = height.max(1);
    let longest = width.max(height);
    if longest <= max {
        return (width, height);
    }
    let scale = max as f32 / longest as f32;
    (
        (width as f32 * scale).round().max(1.0) as u32,
        (height as f32 * scale).round().max(1.0) as u32,
    )
}

/// Export canvas for a mesh.
pub fn mesh_dimensions(width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w),
        (None, Some(h)) => (h, h),
        (None, None) => (MESH_DEFAULT_SIZE, MESH_DEFAULT_SIZE),
    }
}

/// Build a render job.
///
/// `preview_max` caps the canvas for interactive previews; `None` renders at
/// the export resolution.
pub fn build_job(
    source: &LoadedSource,
    settings: &HalftoneSettings,
    camera: &Camera,
    preview_max: Option<u32>,
) -> Option<Job> {
    let mut settings = settings.clone();
    let source = match source {
        LoadedSource::None => return None,
        LoadedSource::Image(image) => {
            let (width, height) = tramage_core::image_source::resolve_dimensions(
                image.full.width,
                image.full.height,
                settings.width,
                settings.height,
            );
            let (width, height, raster) = match preview_max {
                Some(max) => {
                    let (width, height) = fit_within(width, height, max);
                    let raster = tramage_core::image_source::resize(&image.preview, width, height);
                    (width, height, raster)
                }
                None => (width, height, image.full.clone()),
            };
            settings.width = Some(width);
            settings.height = Some(height);
            Source::Raster(raster)
        }
        LoadedSource::Mesh(mesh) => {
            let (width, height) = mesh_dimensions(settings.width, settings.height);
            let (width, height) = match preview_max {
                Some(max) => fit_within(width, height, max),
                None => (width, height),
            };
            settings.width = Some(width);
            settings.height = Some(height);
            Source::Raster(render3d::rasterize(mesh, camera, width, height))
        }
    };
    Some(Job {
        source,
        settings,
        camera: camera.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32) -> LoadedSource {
        LoadedSource::image(Arc::new(LoadedImage::new(Raster::new(width, height))))
    }

    fn image_settings() -> HalftoneSettings {
        HalftoneSettings {
            width: Some(1000),
            height: Some(1000),
            ..HalftoneSettings::default()
        }
    }

    #[test]
    fn preview_cache_is_fitted_to_the_reference() {
        let source = LoadedImage::new(Raster::new(1440, 1080));
        assert_eq!((source.full.width, source.full.height), (1440, 1080));
        assert_eq!((source.preview.width, source.preview.height), (720, 540));
    }

    #[test]
    fn small_sources_are_not_upscaled_in_the_cache() {
        let source = LoadedImage::new(Raster::new(400, 200));
        assert_eq!((source.preview.width, source.preview.height), (400, 200));
    }

    #[test]
    fn preview_fits_the_requested_canvas() {
        let source = image(400, 200);
        let job = build_job(&source, &image_settings(), &Camera::default(), Some(720)).unwrap();
        assert_eq!(
            (job.settings.width, job.settings.height),
            (Some(720), Some(720))
        );
        match job.source {
            Source::Raster(raster) => assert_eq!((raster.width, raster.height), (720, 720)),
            other => panic!("unexpected source: {other:?}"),
        }
    }

    #[test]
    fn preview_uses_the_cached_raster() {
        let source = image(2500, 1500);
        let job = build_job(
            &source,
            &HalftoneSettings::default(),
            &Camera::default(),
            Some(720),
        )
        .unwrap();
        assert_eq!(
            (job.settings.width, job.settings.height),
            (Some(720), Some(432))
        );
        match job.source {
            Source::Raster(raster) => assert_eq!((raster.width, raster.height), (720, 432)),
            other => panic!("unexpected source: {other:?}"),
        }
        // The full-resolution pixels are preserved for exports.
        match &source {
            LoadedSource::Image(image) => {
                assert_eq!((image.full.width, image.full.height), (2500, 1500));
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn export_keeps_the_requested_canvas() {
        let source = image(400, 200);
        let job = build_job(&source, &image_settings(), &Camera::default(), None).unwrap();
        assert_eq!(
            (job.settings.width, job.settings.height),
            (Some(1000), Some(1000))
        );
        match job.source {
            Source::Raster(raster) => assert_eq!((raster.width, raster.height), (400, 200)),
            other => panic!("unexpected source: {other:?}"),
        }
    }

    #[test]
    fn none_source_has_no_dimensions_or_job() {
        let source = LoadedSource::None;
        assert!(!source.is_loaded());
        assert!(!source.is_mesh());
        assert_eq!(source.dimensions(), None);
        assert!(
            build_job(
                &source,
                &HalftoneSettings::default(),
                &Camera::default(),
                None
            )
            .is_none()
        );
    }

    #[test]
    fn image_dimensions_are_reported() {
        let source = image(320, 120);
        assert!(source.is_loaded());
        assert!(!source.is_mesh());
        assert_eq!(source.dimensions(), Some((320, 120)));
    }

    #[test]
    fn mesh_dimensions_default_to_squares() {
        assert_eq!(mesh_dimensions(Some(64), Some(32)), (64, 32));
        assert_eq!(mesh_dimensions(Some(64), None), (64, 64));
        assert_eq!(mesh_dimensions(None, Some(32)), (32, 32));
        assert_eq!(
            mesh_dimensions(None, None),
            (MESH_DEFAULT_SIZE, MESH_DEFAULT_SIZE)
        );
    }

    #[test]
    fn mesh_source_builds_preview_and_export_jobs() {
        let source = LoadedSource::mesh(Mesh {
            positions: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
            indices: vec![[0, 1, 2]],
        });
        assert!(source.is_loaded());
        assert!(source.is_mesh());
        assert_eq!(source.dimensions(), None);

        let settings = HalftoneSettings {
            width: Some(64),
            height: None,
            ..HalftoneSettings::default()
        };
        let preview = build_job(&source, &settings, &Camera::default(), Some(32)).unwrap();
        assert_eq!(
            (preview.settings.width, preview.settings.height),
            (Some(32), Some(32))
        );
        match preview.source {
            Source::Raster(raster) => {
                assert_eq!((raster.width, raster.height), (32, 32));
                assert!(raster.data.chunks_exact(4).any(|p| p[3] == 255));
            }
            other => panic!("unexpected source: {other:?}"),
        }

        let export = build_job(&source, &settings, &Camera::default(), None).unwrap();
        assert_eq!(
            (export.settings.width, export.settings.height),
            (Some(64), Some(64))
        );
        match export.source {
            Source::Raster(raster) => assert_eq!((raster.width, raster.height), (64, 64)),
            other => panic!("unexpected source: {other:?}"),
        }
    }

    #[test]
    fn loads_mesh_files_and_reports_missing_sources() {
        let dir = std::env::temp_dir().join(format!("tramage-source-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let obj = dir.join("triangle.obj");
        std::fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mesh = load_mesh(&obj).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
        assert!(load_mesh(&dir.join("missing.obj")).is_err());
        assert!(load_image(&dir.join("missing.ppm")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
